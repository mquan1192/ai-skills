//! Port of plugins/q-flow/scripts/agents/ma_run.py @477dc1e8f7de.
//!
//! `q flow ma-run`: run ONE task of the task protocol as ONE Claude Managed Agents session (beta API).
//!
//! plan      builds every request from <tasks.dir>/<ID>/TASK.json + the agent template; writes
//!           <process_log>/agents/<ID>.plan.json; no network. The plan carries no time, so the same files give the same
//!           plan SHA-256.
//! estimate  cost table for that plan from the price table; writes <process_log>/agents/<ID>.estimate.json; no network.
//!           An upper bound: no cache discount.
//! run       the only command that uses the network. Refused (every missing point named) unless
//!             1. api.enabled is true;
//!             2. the variable named by api.key_env is set (its value is never printed, logged or written);
//!             3. --approved-usd >= the estimate total, and the estimate was made for the plan the files give now;
//!             4. sessions <= api.max_sessions and session hours <= api.max_session_hours.
//!           Then: create environment, agent, session (with a session budget = the approved amount), send the task as
//!           one user.message, read events until the session is idle or terminated or the hour limit is reached (then
//!           user.interrupt). Writes <process_log>/agents/<ID>.run.json. Nothing is deleted: the IDs let the owner
//!           archive or delete the resources.
//!
//! The network is the system `curl`: the binary has no TLS code of its own. The key goes to curl through its standard
//! input, never through an argument, which other programs could read.
//!
//! Exit codes: 0 done, 1 refused / error (on stderr), 3 the session stopped and needs a person.

mod money;

use crate::core::{self, s};
use crate::{tasks, tiers};
use money::Usd;
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::proc;
use qlib::pyjson::{self, Map, Value, repr};
use qlib::re::StaticRe;
use qlib::{obj, re_static, text};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const NEEDS_PERSON: i32 = 3;
const PLAN_VERSION: i64 = 1;
const MAX_INPUT_BYTES: usize = 200_000; // all inputs of one task, sent inside the kickoff message
const POLL_TRIES: u32 = 5; // failed polls in a row before the run gives the session up
const MASK: &str = "[MASKED]";
const HELP: &str = include_str!("data/help/ma-run.txt");
/// Never a file of the project: the address the key is sent to does not come from there.
const API: &str = include_str!("data/agents/api.json");
const PRICES: &[u8] = include_bytes!("data/agents/prices.json");
const MODELS: &[u8] = include_bytes!("data/agents/models.json");
const TEMPLATE: &[u8] = include_bytes!("data/agents/agent.example.json");
re_static!(ENV_NAME, r"^[A-Za-z_][A-Za-z0-9_]{0,63}$");
// The project config names the variable, and its value goes out as the API key: only a name made for this API.
re_static!(API_NAME, r"^(?:ANTHROPIC|CLAUDE)_");
re_static!(LOOKS_SECRET, r"(?i)^(?:sk-|xox|ghp_|gho_|AKIA|AIza|eyJ)");
// no word boundary in front: a key can stand right behind a letter of a text without blanks
re_static!(SECRET_TEXT, r"sk-ant-[A-Za-z0-9_\-]{20,}|\bsk-[A-Za-z0-9]{32,}");
re_static!(API_ID, r"^[A-Za-z0-9_\-]{1,200}$");

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&ENV_NAME, &API_NAME, &LOOKS_SECRET, &SECRET_TEXT, &API_ID]
}

// ---------------------------------------------------------------- the world outside, replaced in the tests

/// One request. The key is a field of its own and there is no `Debug`: nothing can print it by accident.
struct Request<'a> {
    method: &'a str,
    url: String,
    headers: [(&'a str, &'a str); 3],
    key: &'a str,
    body: Option<String>,
    timeout: Duration,
}

/// Method, path and body of one request to the API; its JSON answer.
type Call<'a> = dyn Fn(&str, &str, Option<&Value>) -> Result<Value, QErr> + 'a;

/// HTTP status and body, or why there was no answer.
type Reply = Result<(u16, String), String>;

struct World<'a> {
    env: &'a dyn Fn(&str) -> Option<String>,
    send: &'a dyn Fn(&Request) -> Reply,
    sleep: &'a dyn Fn(Duration),
    /// Seconds of a clock that never goes back.
    clock: &'a dyn Fn() -> f64,
}

/// A value of a curl config file.
fn quoted(t: &str) -> String {
    let mut q = String::with_capacity(t.len() + 2);
    q.push('"');
    for c in t.chars() {
        match c {
            '\\' => q.push_str("\\\\"),
            '"' => q.push_str("\\\""),
            '\n' => q.push_str("\\n"),
            '\r' => q.push_str("\\r"),
            '\t' => q.push_str("\\t"),
            c => q.push(c),
        }
    }
    q.push('"');
    q
}

/// The curl config of a request, given on stdin: the key is in no argument and in no file. The body is a file beside
/// it, `BODY`, because older versions of curl refuse a config line of more than 100 KB.
fn config(r: &Request) -> String {
    let mut config = format!("url = {}\nrequest = {}\n", quoted(&r.url), quoted(r.method));
    for (name, value) in r.headers.iter().copied().chain([("x-api-key", r.key)]) {
        config += &format!("header = {}\n", quoted(&format!("{name}: {value}")));
    }
    if r.body.is_some() {
        config += &format!("data-binary = \"@{BODY}\"\n");
    }
    config
}

const BODY: &str = "body.json";

/// A folder for one body, removed when dropped. On Unix only the user can read it.
struct BodyDir(PathBuf);

impl BodyDir {
    fn new(body: &str) -> Result<BodyDir, QErr> {
        let dir = BodyDir(qlib::fs::temp_dir("ma-run-")?);
        #[cfg(unix)]
        std::fs::set_permissions(&dir.0, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        std::fs::write(dir.0.join(BODY), body)?;
        Ok(dir)
    }
}

impl Drop for BodyDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The request through the system curl; `protocol` is the only one it may use.
fn curl(r: &Request, protocol: &str) -> Reply {
    let program = proc::which("curl").ok_or("curl not found (install it, or use a system that has it)")?;
    let dir = r.body.as_deref().map(BodyDir::new).transpose().map_err(|e| e.msg)?;
    let limit = r.timeout.as_secs().to_string();
    // -q comes first: the .curlrc of the user can print headers
    let args =
        ["-q", "--silent", "--show-error", "--proto", protocol, "--max-time", &limit, "--write-out", "\n%{http_code}"];
    let opts = proc::Opts {
        cwd: dir.as_ref().map(|d| d.0.clone()), // a relative name: curl on Windows cannot open every path
        stdin: Some(config(r).into_bytes()),
        ..proc::Opts::default()
    };
    let o = proc::run(&program, &[&args[..], &["--config", "-"]].concat(), &opts).map_err(|e| e.msg)?;
    if o.code != Some(0) {
        let why = core::one_line(&String::from_utf8_lossy(&o.stderr));
        return Err(if why.is_empty() { "curl failed".into() } else { why });
    }
    let shown = String::from_utf8_lossy(&o.stdout);
    let (body, status) = shown.rsplit_once('\n').ok_or("no status from curl")?;
    Ok((status.parse().map_err(|_| "no status from curl")?, body.to_owned()))
}

// ---------------------------------------------------------------- masking: every output line and file goes through it

#[derive(Default)]
struct Masker(RefCell<Vec<String>>);

impl Masker {
    fn add(&self, value: &str) {
        if value.len() >= 4 {
            self.0.borrow_mut().push(value.to_owned());
        }
    }

    fn text(&self, t: &str) -> String {
        let t = self.0.borrow().iter().fold(t.to_owned(), |t, v| t.replace(v, MASK));
        SECRET_TEXT.get().map_or(MASK.into(), |r| r.sub_fn(&t, 0, |_| MASK.into()))
    }

    /// Every text of a JSON value: in the file a key could be written with escapes.
    fn json(&self, v: &Value) -> Value {
        match v {
            Value::String(t) => self.text(t).into(),
            Value::Array(a) => a.iter().map(|v| self.json(v)).collect::<Vec<Value>>().into(),
            Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (self.text(k), self.json(v))).collect()),
            v => v.clone(),
        }
    }
}

// ---------------------------------------------------------------- project: config, api block, file lookup

/// The content of a file and its name; a file of the project wins over the copy in the program.
struct Source {
    name: String,
    data: Vec<u8>,
}

struct Run<'a> {
    ctx: tasks::Ctx,
    world: &'a World<'a>,
    mask: &'a Masker,
    key_env: String,
    /// api.max_sessions and api.max_session_hours as written.
    max_sessions: Value,
    max_hours: Value,
    id: &'a str,
}

fn now() -> String {
    tasks::fmt(tasks::utc_now())
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn parse_json(data: &[u8], what: &str) -> Result<Value, QErr> {
    pyjson::loads_bytes(data).map_err(|_| QErr::refused(format!("{what} is not valid JSON.")))
}

/// The keys that must hold something.
fn need(v: &Value, keys: &[&str], what: &str) -> Result<(), QErr> {
    match keys.iter().find(|k| v.get(**k).is_none_or(|v| !pyjson::truthy(v))) {
        Some(k) => core::refuse(format!("{what} has no {k}.")),
        None => Ok(()),
    }
}

fn api() -> Result<Value, QErr> {
    let api = parse_json(API.as_bytes(), "api.json")?;
    need(&api, &["base_url", "anthropic_version", "beta", "paths", "checked_at"], "api.json")?;
    Ok(api)
}

fn canonical(v: &Value) -> String {
    pyjson::dumps(v, pyjson::Opts { sort_keys: true, compact: true, ..pyjson::Opts::utf8() })
}

impl<'a> Run<'a> {
    fn new(root: &str, id: &'a str, world: &'a World<'a>, mask: &'a Masker) -> Result<Run<'a>, QErr> {
        let ctx = tasks::Ctx::new(&core::resolve_root(root)?, "")?;
        let schema = ctx.p.cfg.get("schema").cloned().unwrap_or_default();
        if schema != 3 {
            return core::refuse(format!("config schema must be 3 (found {}); upgrade it first.", repr(&schema)));
        }
        let api = |key: &str| ctx.p.cfg.get("api").and_then(|a| a.get(key)).cloned();
        // api.key_env holds the NAME of a variable. Something that looks like a key is refused without showing it.
        let key_env = api("key_env").unwrap_or_else(|| "ANTHROPIC_API_KEY".into());
        let name = key_env.as_str().unwrap_or("");
        let matches = |re: &'static StaticRe| re.get().is_some_and(|r| r.match_start(name).is_some());
        if !matches(&ENV_NAME) || matches(&LOOKS_SECRET) {
            return core::refuse(
                "api.key_env must be the NAME of an environment variable (letters, digits, _), never a key value; the \
                 value is not shown.",
            );
        }
        if !matches(&API_NAME) {
            return core::refuse(format!(
                "api.key_env is {name}: only a variable whose name starts with ANTHROPIC_ or CLAUDE_ is read, so that \
                 a project cannot send another secret of this machine."
            ));
        }
        let limit = |key: &str| match api(key).unwrap_or_else(|| 1.into()) {
            v if v.as_f64().is_some_and(|n| n >= 0.0) => Ok(v),
            v => core::refuse(format!("api.{key} must be a number >= 0 (found {}).", repr(&v))),
        };
        mask.add(&(world.env)(name).unwrap_or_default());
        let (max_sessions, max_hours) = (limit("max_sessions")?, limit("max_session_hours")?);
        Ok(Run { world, mask, key_env: name.to_owned(), max_sessions, max_hours, id: tasks::check_id(id)?, ctx })
    }

    fn say(&self, t: impl AsRef<str>) {
        core::out(self.mask.text(t.as_ref()));
    }

    /// The file given on the command line, else the one of the project, else the copy in the program.
    fn source(&self, given: &str, rel: &str, name: &str, copy: &[u8]) -> Result<Source, QErr> {
        let own = core::join(&self.ctx.p.root, rel);
        let path = if !given.is_empty() {
            PathBuf::from(given)
        } else if own.is_file() {
            own
        } else {
            return Ok(Source { name: name.into(), data: copy.to_vec() });
        };
        Ok(Source { name: core::file_name(&path), data: core::read_bytes(&path)? })
    }

    fn file(&self, kind: &str) -> PathBuf {
        self.ctx.log_dir.join("agents").join(format!("{}.{kind}.json", self.id))
    }

    fn rel(&self, kind: &str) -> Result<String, QErr> {
        Ok(format!("{}/agents/{}.{kind}.json", self.ctx.p.rel("process_log")?, self.id))
    }

    fn write(&self, kind: &str, data: &Value) -> Result<(), QErr> {
        core::ensure_dir(&self.ctx.log_dir.join("agents"))?;
        let opts = pyjson::Opts { indent: Some(2), sort_keys: true, ..pyjson::Opts::utf8() };
        core::write_text(&self.file(kind), &(pyjson::dumps(&self.mask.json(data), opts) + "\n"), false)
    }

    fn read(&self, kind: &str, what: &str) -> Result<Value, QErr> {
        let path = self.file(kind);
        if !path.is_file() {
            return core::refuse(format!("{what} not found ({}).", self.rel(kind)?));
        }
        parse_json(&core::read_bytes(&path)?, what)
    }

    fn log(&self, line: &str) -> Result<(), QErr> {
        let dir = self.ctx.log_dir.join("agents");
        core::ensure_dir(&dir)?;
        core::add_line(&dir.join("ma_run.log"), &self.mask.text(&format!("{} {} {line}", now(), self.id)))
    }

    // ------------------------------------------------------------ plan

    /// The entries of the plan and the text of the kickoff message for the input files of the task.
    fn inputs(&self, task: &Value) -> Result<(Vec<Value>, String), QErr> {
        let root = &self.ctx.p.root;
        let real = |p: &Path| std::fs::canonicalize(p).map_err(|e| core::os_error(&e, p));
        let (mut rows, mut blocks, mut total) = (Vec::new(), Vec::new(), 0);
        for item in core::as_values(task.get("inputs")) {
            let rel = s(item.get("path")).replace('\\', "/");
            if rel.is_empty() {
                return core::refuse("TASK.json inputs: every entry needs a path.");
            }
            let refuse = |why: &str| core::refuse(format!("TASK.json input {rel}: {why}."));
            if tasks::norm_path(&rel).is_err() {
                return refuse("outside the project");
            }
            let full = core::join(root, &rel);
            if !full.is_file() {
                return refuse("file not found");
            }
            if !real(&full)?.starts_with(real(root)?) {
                return refuse("outside the project (a link)");
            }
            let data = core::read_bytes(&full)?;
            let got = core::sha256_file(&full)?;
            let recorded = s(item.get("sha256")).to_lowercase();
            if !recorded.is_empty() && recorded != got {
                return refuse("SHA-256 differs from the one recorded at task new");
            }
            total += data.len();
            if total > MAX_INPUT_BYTES {
                return core::refuse(format!(
                    "inputs are larger than {MAX_INPUT_BYTES} bytes; split the task or mount files yourself."
                ));
            }
            let Some((t, _)) = qlib::enc::decode_any(&data) else {
                return refuse("not a text file, or its encoding is not known");
            };
            blocks.push(format!("--- {rel} (sha256 {})\n{t}", core::short(&got)));
            rows.push(obj! {"path" => rel, "sha256" => got, "bytes" => data.len()});
        }
        Ok((rows, if blocks.is_empty() { "(no input files)".into() } else { blocks.join("\n\n") }))
    }

    /// The plan the files give now, and its SHA-256.
    fn plan(&self, agent: &str) -> Result<(Value, String), QErr> {
        let (api, id) = (api()?, self.id);
        let task_path = self.ctx.dir.join(id).join("TASK.json");
        if !task_path.is_file() {
            return core::refuse(format!("task {id} not found ({}/{id}/TASK.json).", self.ctx.rel));
        }
        let task = parse_json(&core::read_bytes(&task_path)?, "TASK.json")?;
        if s(task.get("id")) != id {
            return core::refuse(format!("TASK.json id is {}, not {id}.", text::repr(&s(task.get("id")))));
        }
        let file = self.source(agent, ".workflow/agents/agent.json", "agent.example.json", TEMPLATE)?;
        let what = format!("agent template {}", file.name);
        let template = parse_json(&file.data, &what)?;
        need(&template, &["name", "system", "tools", "environment", "kickoff"], &what)?;
        let of = |key: &str| s(template.get(key));
        let part = |key: &str| template.get(key).cloned().unwrap_or_default();

        let cfg = &self.ctx.p.cfg;
        let table = s(cfg.get("tiers").and_then(|t| t.get("table")));
        let table = if table.is_empty() { ".workflow/models.json" } else { &table };
        let table = self.source("", table, "models.json", MODELS)?;
        let table = parse_json(&table.data, "model table")?;
        let own = |key: &str| Some(of(key)).filter(|v| !matches!(v.as_str(), "" | "auto"));
        let model = || {
            let p = tiers::pick(task.get("tier_inputs"), task.get("label"), Some(cfg))?;
            let (tier, reason) = match own("tier") {
                Some(tier) => (tier, "agent template tier".into()),
                None => (p.tier.to_owned(), p.reason),
            };
            let effort = own("effort").unwrap_or_else(|| p.effort.into());
            let (model, effort) = tiers::resolve(&tier, &effort, &tiers::check_table(&table)?)?;
            Ok((tier, reason, model, effort))
        };
        let (tier, reason, model, effort) =
            model().map_err(|why: String| QErr::refused(format!("tier / model table: {why}.")))?;

        let (inputs, input_text) = self.inputs(&task)?;
        let title = s(task.get("title"));
        let write_set = core::as_values(task.get("write_set"));
        let paths = write_set.iter().map(|w| core::sv(w)).collect::<Vec<String>>().join(", ");
        let kickoff = [
            ("{id}", id),
            ("{title}", &title),
            ("{done_when}", &s(task.get("done_when"))),
            ("{write_set}", if paths.is_empty() { "(none)" } else { &paths }),
            ("{inputs}", &input_text),
        ]
        .iter()
        .fold(of("kickoff"), |t, (key, value)| t.replace(key, value));
        let path = |key: &str| s(api.get("paths").and_then(|p| p.get(key)));
        let request = |step: &str, key: &str, body: Value| obj! {"step" => step, "method" => "POST", "path" => path(key), "body" => body};
        let waiting = s(template.get("session").and_then(|t| t.get("async_tools")));
        let agent_body = obj! {
            "name" => format!("{} {id}", of("name")), "model" => obj! {"id" => model.as_str(), "effort" => effort},
            "system" => part("system"), "tools" => part("tools"),
        };
        let budget = obj! {"amount" => "{approved_cents}", "currency" => "USD"};
        let session_body = obj! {
            "agent" => obj! {"type" => "agent", "id" => "{agent_id}"}, "environment_id" => "{environment_id}",
            "title" => text::slice(&format!("{id} {title}"), 0, Some(200)),
            "async_tools" => obj! {"type" => if waiting.is_empty() { "disabled" } else { &waiting }},
            "budget" => obj! {"type" => "limit", "max_list_cost" => budget},
        };
        let prompt_chars = text::len(&of("system")) + text::len(&kickoff);
        let content = vec![obj! {"type" => "text", "text" => kickoff}];
        let message = obj! {"events" => vec![obj! {"type" => "user.message", "content" => content}]};
        let requests = vec![
            request("environment", "environments", part("environment")),
            request("agent", "agents", agent_body),
            request("session", "sessions", session_body),
            request("message", "events", message),
        ];
        let sum = qlib::hash::sha256_hex(&file.data);
        let plan = obj! {
            "plan_version" => PLAN_VERSION, "task" => id, "task_sha256" => core::sha256_file(&task_path)?,
            "tier" => tier, "effort" => effort, "model" => model, "reason" => reason, "inputs" => inputs,
            "write_set" => write_set.into_iter().cloned().collect::<Vec<Value>>(), "sessions" => 1,
            "template" => obj! {"file" => file.name, "sha256" => sum},
            "api" => obj! {
                "base_url" => s(api.get("base_url")), "anthropic_version" => s(api.get("anthropic_version")),
                "beta" => s(api.get("beta")), "checked_at" => s(api.get("checked_at")),
            },
            "prompt_chars" => prompt_chars, "requests" => requests,
        };
        let digest = core::sha256_text(&canonical(&plan));
        Ok((plan, digest))
    }

    fn cmd_plan(&self, a: &Args) -> Result<i32, QErr> {
        let (plan, digest) = self.plan(val(a, "agent"))?;
        let of = |key: &str| s(plan.get(key));
        let line = format!(
            "OK: plan {} sha256 {}: 1 session, model {} effort {} ({}), {} input file(s), prompt {} chars; no network; \
             file {}",
            self.id,
            core::short(&digest),
            of("model"),
            of("effort"),
            of("reason"),
            core::as_values(plan.get("inputs")).len(),
            of("prompt_chars"),
            self.rel("plan")?
        );
        self.write("plan", &obj! {"plan_sha256" => digest, "generated_at" => now(), "plan" => plan})?;
        self.say(line);
        Ok(0)
    }

    // ------------------------------------------------------------ estimate

    fn cmd_estimate(&self, a: &Args) -> Result<i32, QErr> {
        let id = self.id;
        let saved = self.read("plan", &format!("plan of {id} (run plan first)"))?;
        let plan = saved.get("plan").cloned().unwrap_or_default();
        let digest = s(saved.get("plan_sha256"));
        if core::sha256_text(&canonical(&plan)) != digest {
            return core::refuse(format!("plan file of {id} was edited by hand; run plan again."));
        }
        let prices = self.source(val(a, "prices"), ".workflow/prices.json", "prices.json", PRICES)?;
        let prices = parse_json(&prices.data, "prices.json")?;
        need(&prices, &["models", "checked_at", "estimate_defaults"], "prices.json")?;
        let hours = match a.value("hours") {
            Some(t) => text::py_float(t).filter(|h| h.is_finite() && *h > 0.0),
            None => Some(number(&self.max_hours)).filter(|h| *h > 0.0),
        };
        let Some(hours) = hours else {
            return core::refuse("--hours must be more than 0.");
        };
        let whole = |name: &str, default: &str| {
            let given = a.value(name).map(str::to_owned);
            let t = given.unwrap_or_else(|| s(prices.get("estimate_defaults").and_then(|d| d.get(default))));
            match text::strip(&t).parse::<i64>() {
                Ok(n) if n >= 1 => Ok(n),
                Ok(_) => core::refuse(format!("--{name} must be 1 or more.")),
                Err(_) => core::refuse(format!("--{name} must be a whole number.")),
            }
        };
        let (turns, per_turn) = (whole("turns", "turns")?, whole("output-per-turn", "output_tokens_per_turn")?);
        let mut est = estimate(&plan, &prices, hours, turns, per_turn)?;
        set(&mut est, "plan_sha256", digest.as_str());
        set(&mut est, "generated_at", now());
        self.write("estimate", &est)?;
        let of = |key: &str| match est.get(key) {
            Some(Value::Number(n)) => pyjson::number(n), // 1.0 hours, not 1
            v => s(v),
        };
        self.say("| Item | Value |\n|---|---|");
        for (name, key) in [
            ("Sessions", "sessions"),
            ("Session hours (each)", "session_hours"),
            ("Model", "model"),
            ("Turns (assumed)", "turns"),
            ("Input tokens (upper bound)", "input_tokens"),
            ("Output tokens", "output_tokens"),
            ("Tokens USD", "token_usd"),
            ("Session runtime USD", "runtime_usd"),
            ("Total USD (to approve)", "total_usd"),
        ] {
            self.say(format!("| {name} | {} |", of(key)));
        }
        for line in self.over_caps(hours, number(est.get("sessions").unwrap_or(&Value::Null))) {
            self.say(format!("WARN {line}: run will refuse"));
        }
        self.say(format!(
            "OK: estimate {id} total {} USD for plan {} (prices of {}); no network; file {}",
            of("total_usd"),
            core::short(&digest),
            of("prices_checked_at"),
            self.rel("estimate")?
        ));
        Ok(0)
    }

    /// The limits of the config that this estimate goes over.
    fn over_caps(&self, hours: f64, sessions: f64) -> Vec<String> {
        let mut over = Vec::new();
        if hours > number(&self.max_hours) {
            over.push(format!(
                "session hours {} > api.max_session_hours {}",
                pyjson::float(hours),
                repr(&self.max_hours)
            ));
        }
        if sessions > number(&self.max_sessions) {
            over.push(format!("sessions {sessions} > api.max_sessions {}", repr(&self.max_sessions)));
        }
        over
    }

    // ------------------------------------------------------------ run: the four rules, then the network

    /// Everything a run needs, or a refusal that names every missing point.
    fn check_run(&self, a: &Args) -> Result<Approved, QErr> {
        let id = self.id;
        let mut missing: Vec<String> = Vec::new();
        if self.ctx.p.cfg.get("api").and_then(|a| a.get("enabled")) != Some(&Value::Bool(true)) {
            missing.push("api.enabled is not true".into());
        }
        let key = (self.world.env)(&self.key_env).unwrap_or_default();
        if key.is_empty() {
            missing.push(format!("variable {} is not set", self.key_env));
        } else if key.chars().any(|c| c.is_control() || !c.is_ascii()) {
            missing.push(format!("variable {} holds a line break or another character no key has", self.key_env));
        }
        let given = text::strip(val(a, "approved-usd"));
        let approved = Usd::parse(given).filter(|n| n.floor_cents() >= 1);
        if given.is_empty() {
            missing.push("--approved-usd is missing".into());
        } else if approved.is_none() {
            missing.push("--approved-usd must be a positive amount in USD (0.01 or more)".into());
        }
        let (plan, digest) = self.plan(val(a, "agent"))?;
        let (mut total, mut hours) = (String::new(), 0.0);
        if self.file("estimate").is_file() {
            let est = self.read("estimate", "estimate")?;
            total = s(est.get("total_usd"));
            if s(est.get("plan_sha256")) != digest {
                missing.push(
                    "estimate was made for another plan (files changed since); run plan and estimate again".into(),
                );
            } else {
                match (approved, Usd::parse(&total)) {
                    (_, None) => missing.push("the estimate has no total; run estimate again".into()),
                    (Some(n), Some(t)) if !covers(n, t) => {
                        missing.push(format!("--approved-usd {given} is below the estimate {total} USD"));
                    }
                    _ => {}
                }
            }
            hours = est.get("session_hours").map_or(0.0, number);
            missing.extend(self.over_caps(hours, 0.0));
        } else {
            missing.push(format!("no estimate for {id} (run plan, then estimate)"));
        }
        missing.extend(self.over_caps(0.0, plan.get("sessions").map_or(0.0, number)));
        match approved {
            Some(amount) if missing.is_empty() => {
                Ok(Approved { plan, digest, total, hours, amount, given: given.into(), key })
            }
            _ => core::refuse(format!("run {id} refused: {}.", missing.join("; "))),
        }
    }

    fn cmd_run(&self, a: &Args) -> Result<i32, QErr> {
        let poll = text::py_float(a.value("poll-seconds").unwrap_or("10"));
        let Some(poll) = poll.filter(|n| (1.0..=3600.0).contains(n)) else {
            return core::refuse("--poll-seconds must be 1..3600.");
        };
        let ok = self.check_run(a)?;
        let mut record = obj! {
            "task" => self.id, "plan_sha256" => ok.digest.as_str(), "approved_usd" => ok.given.as_str(),
            "estimate_usd" => ok.total.as_str(), "model" => s(ok.plan.get("model")), "started_at" => now(),
            "ids" => Value::Object(Map::new()), "status" => "", "stop_reason" => "", "messages" => Vec::<Value>::new(),
            "usage" => Value::Null,
        };
        let ended = self.drive(&ok, Duration::from_secs_f64(poll), &mut record);
        if let Err(e) = &ended {
            set(&mut record, "error", e.msg.as_str());
        }
        set(&mut record, "ended_at", now());
        // the record holds the IDs of what was made: write it whatever happened
        let written = self.write("run", &record);
        ended?;
        written?;
        let of = |key: &str| s(record.get(key));
        let (status, reason) = (of("status"), of("stop_reason"));
        let reason = if reason.is_empty() { "-" } else { &reason };
        let code = match (status.as_str(), reason) {
            ("idle", "end_turn") => 0,
            ("terminated", _) => 1,
            _ => NEEDS_PERSON,
        };
        self.say(format!(
            "{}: run {} session {} status {status} {reason}; {} message(s); budget {} USD; file {}",
            if code == 0 { "OK" } else { "STOPPED" },
            self.id,
            s(record.get("ids").and_then(|i| i.get("session"))),
            core::as_values(record.get("messages")).len(),
            ok.given,
            self.rel("run")?
        ));
        if code == NEEDS_PERSON {
            self.say(format!("NEXT: the session needs a person ({reason}); open it in the Console."));
        }
        Ok(code)
    }

    /// Runs the plan. When it fails with a session made, that session is told to stop: it costs money while it runs.
    fn drive(&self, ok: &Approved, poll: Duration, record: &mut Value) -> Result<(), QErr> {
        let api = api()?;
        let call = |method: &str, path: &str, body: Option<&Value>| self.call(&api, &ok.key, method, path, body);
        let ended = self.steps(ok, poll, record, &call);
        let session = s(record.get("ids").and_then(|i| i.get("session")));
        ended.map_err(|mut e| {
            if !session.is_empty() {
                e.msg += &match call("POST", &format!("/v1/sessions/{session}/events"), Some(&interrupt())) {
                    Ok(_) => format!(" Session {session}: interrupt sent."),
                    Err(_) => format!(" Session {session} may still run: stop it in the Console."),
                };
            }
            e
        })
    }

    /// Creates the resources, sends the task and reads the events; what happened goes to `record`.
    fn steps(&self, ok: &Approved, poll: Duration, record: &mut Value, call: &Call) -> Result<(), QErr> {
        let mut values = vec![("{approved_cents}".to_owned(), ok.amount.floor_cents().to_string())];
        let mut events = String::new();
        for r in core::as_values(ok.plan.get("requests")) {
            let (step, mut path) = (s(r.get("step")), s(r.get("path")));
            let body = r.get("body").cloned().unwrap_or_default();
            if step == "message" {
                let session = values.last().map_or("", |(_, id)| id.as_str());
                path = path.replace("{session_id}", session);
                call("POST", &path, Some(&body))?;
                events = path;
                continue;
            }
            let made = s(call("POST", &path, Some(&fill(&body, &values)))?.get("id"));
            if API_ID.get().is_none_or(|re| re.match_start(&made).is_none()) {
                return core::refuse(format!("{step} create gave no id."));
            }
            if let Some(ids) = record.get_mut("ids") {
                set(ids, &step, made.as_str());
            }
            // now, not at the end: a run that is killed must not lose the IDs
            self.write("run", record)?;
            values.push((format!("{{{step}_id}}"), made));
        }
        let deadline = (self.world.clock)() + ok.hours.min(number(&self.max_hours)) * 3600.0;
        let (mut page, mut seen, mut failed) = (String::new(), Vec::new(), 0);
        loop {
            let query = if page.is_empty() { String::new() } else { format!("?page={}", percent(&page)) };
            let answer = match call("GET", &(events.clone() + &query), None) {
                Err(e) if failed + 1 >= POLL_TRIES => return Err(e),
                Err(_) => {
                    failed += 1;
                    Value::Null
                }
                Ok(answer) => {
                    failed = 0;
                    answer
                }
            };
            for event in core::as_values(answer.get("data")) {
                let id = event.get("id").map_or_else(|| canonical(event), core::sv);
                if !seen.contains(&id) {
                    seen.push(id);
                    note_event(event, record);
                }
            }
            if let Some(next) = answer.get("next_page").filter(|n| pyjson::truthy(n)) {
                page = core::sv(next);
            }
            if record.get("status").is_some_and(pyjson::truthy) {
                return Ok(());
            }
            if (self.world.clock)() >= deadline {
                call("POST", &events, Some(&interrupt()))?;
                set(record, "status", "interrupted");
                set(record, "stop_reason", "hour_limit");
                return Ok(());
            }
            (self.world.sleep)(poll);
        }
    }

    /// One request; the answer as JSON (an empty one is {}).
    fn call(&self, api: &Value, key: &str, method: &str, path: &str, body: Option<&Value>) -> Result<Value, QErr> {
        let of = |name: &str| s(api.get(name));
        let (version, beta) = (of("anthropic_version"), of("beta"));
        let request = Request {
            method,
            url: of("base_url").trim_end_matches('/').to_owned() + path,
            headers: [("content-type", "application/json"), ("anthropic-version", &version), ("anthropic-beta", &beta)],
            key,
            body: body.map(|b| pyjson::dumps(b, pyjson::Opts::utf8())),
            timeout: Duration::from_secs(api.get("timeout_seconds").and_then(Value::as_u64).unwrap_or(60)),
        };
        let (status, t) = match (self.world.send)(&request) {
            Ok(reply) => reply,
            Err(why) => {
                self.log(&format!("{method} {path} -> no answer ({why})"))?;
                return core::refuse(format!("{method} {path}: no answer ({}).", self.mask.text(&why)));
            }
        };
        self.log(&format!("{method} {path} -> {status}"))?;
        if !(200..300).contains(&status) {
            // masked first, then cut: a cut key would not be recognised
            let shown = core::one_line(&self.mask.text(&t));
            return core::refuse(format!("{method} {path}: HTTP {status}: {}", text::slice(&shown, 0, Some(300))));
        }
        if text::strip(&t).is_empty() {
            return Ok(Value::Object(Map::new()));
        }
        pyjson::loads(&t).map_err(|_| QErr::refused(format!("{method} {path}: answer is not JSON.")))
    }
}

/// The approved amount is enough for the total; two amounts that cannot be compared are not.
fn covers(approved: Usd, total: Usd) -> bool {
    approved >= total
}

/// What the four rules let through.
struct Approved {
    plan: Value,
    digest: String,
    /// The total of the estimate.
    total: String,
    /// The session hours of the estimate: the run is not longer.
    hours: f64,
    amount: Usd,
    /// The approved amount as written.
    given: String,
    key: String,
}

fn interrupt() -> Value {
    obj! {"events" => vec![obj! {"type" => "user.interrupt"}]}
}

fn note_event(event: &Value, record: &mut Value) {
    match s(event.get("type")).as_str() {
        "agent.message" => {
            let texts = core::as_values(event.get("content")).into_iter().filter(|b| s(b.get("type")) == "text");
            let t: String = texts.map(|b| s(b.get("text"))).collect();
            if let Some(list) = record.get_mut("messages").and_then(Value::as_array_mut) {
                list.push(t.into());
            }
        }
        "session.usage" => set(record, "usage", event.get("usage").unwrap_or(event).clone()),
        kind @ ("session.status_idle" | "session.status_terminated") => {
            set(record, "status", if kind.ends_with("idle") { "idle" } else { "terminated" });
            set(record, "stop_reason", s(event.get("stop_reason").and_then(|r| r.get("type"))));
        }
        _ => {}
    }
}

/// The body with every value that IS a placeholder replaced. A text that only mentions one stays as it is.
fn fill(v: &Value, values: &[(String, String)]) -> Value {
    match v {
        Value::String(t) => values.iter().find(|(key, _)| key == t).map_or(t, |(_, value)| value).as_str().into(),
        Value::Array(a) => a.iter().map(|v| fill(v, values)).collect::<Vec<Value>>().into(),
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), fill(v, values))).collect()),
        v => v.clone(),
    }
}

/// A query value: everything but letters, digits and `-_.~` as %XX.
fn percent(t: &str) -> String {
    let one = |b: u8| match b {
        b if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) => char::from(b).to_string(),
        b => format!("%{b:02X}"),
    };
    t.bytes().map(one).collect()
}

/// Sets one field of a JSON object.
fn set(v: &mut Value, key: &str, to: impl Into<Value>) {
    if let Some(m) = v.as_object_mut() {
        m.insert(key.to_owned(), to.into());
    }
}

/// The cost table of one plan. Upper bound: every turn reads the whole context again (no cache discount).
fn estimate(plan: &Value, prices: &Value, hours: f64, turns: i64, per_turn: i64) -> Result<Value, QErr> {
    let model = s(plan.get("model"));
    let Some(row) = prices.get("models").and_then(|m| m.get(&model)) else {
        return core::refuse(format!("prices.json has no price for {model}."));
    };
    let no = |what: &str| QErr::refused(format!("prices.json has no usable {what}."));
    let default = |key: &str| prices.get("estimate_defaults").and_then(|d| d.get(key)).and_then(Value::as_f64);
    let chars = default("chars_per_token").filter(|n| *n > 0.0).ok_or_else(|| no("chars_per_token"))?;
    let overhead = default("overhead_tokens").filter(|n| *n >= 0.0).ok_or_else(|| no("overhead_tokens"))?;
    let sessions = plan.get("sessions").and_then(Value::as_i64).unwrap_or(1);
    let too_large = || QErr::refused("the numbers of this estimate are too large.");
    let prompt = (number(plan.get("prompt_chars").unwrap_or(&Value::Null)) / chars).ceil() + overhead.trunc();
    let prompt = if prompt < 1e15 { prompt as i64 } else { return Err(too_large()) };
    let tokens = || {
        let again = per_turn.checked_mul(turns)?.checked_mul(turns - 1)? / 2;
        let input = turns.checked_mul(prompt)?.checked_add(again)?;
        Some((input, turns.checked_mul(per_turn)?, prompt.checked_add((turns - 1).checked_mul(per_turn)?)?))
    };
    let (input, output, longest) = tokens().ok_or_else(too_large)?;
    let long = row
        .get("long_context")
        .filter(|l| l.get("over_prompt_tokens").and_then(Value::as_i64).is_some_and(|over| longest > over));
    let price = |from: &Value, key: &str| {
        let written = from.get(key).filter(|v| v.is_number()).map(|v| pyjson::dumps(v, pyjson::Opts::default()));
        written.and_then(|t| Usd::parse(&t)).filter(|n| *n >= Usd::ZERO).ok_or_else(|| no(key))
    };
    let rate = long.unwrap_or(row);
    let (rate_in, rate_out) = (price(rate, "input_per_mtok")?, price(rate, "output_per_mtok")?);
    let hour = price(prices, "session_hour_usd")?;
    let cost = || {
        let of_input = Usd::whole(input).times(rate_in)?;
        let for_words = of_input.plus(Usd::whole(output).times(rate_out)?)?.millionth()?;
        let runtime = Usd::whole(sessions).times(Usd::parse(&pyjson::float(hours))?)?.times(hour)?;
        Some((for_words.up_to_cent()?, runtime.up_to_cent()?, for_words.plus(runtime)?.up_to_cent()?))
    };
    let (token_usd, runtime_usd, total_usd) = cost().ok_or_else(too_large)?;
    let assumptions = [
        "upper bound: every turn re-reads the whole context, no cache discount",
        "batch discount does not apply to Managed Agents",
        "session runtime billed per session-hour at session_hour_usd",
    ];
    Ok(obj! {
        "task" => s(plan.get("task")), "model" => model, "sessions" => sessions,
        "session_hours" => pyjson::f64_value(hours), "turns" => turns, "output_tokens_per_turn" => per_turn,
        "prompt_tokens" => prompt, "input_tokens" => input, "output_tokens" => output,
        "long_context_price" => long.is_some(), "token_usd" => token_usd, "runtime_usd" => runtime_usd,
        "total_usd" => total_usd, "prices_checked_at" => s(prices.get("checked_at")),
        "assumptions" => assumptions.to_vec(),
    })
}

// ---------------------------------------------------------------- command line

fn val<'a>(a: &'a Args, name: &str) -> &'a str {
    a.value(name).unwrap_or("")
}

const ID: &[Pos] = &[Pos::one("id")];
const ROOT: Opt = Opt::value("root");
const AGENT: Opt = Opt::value("agent");
const PRICE_FILE: Opt = Opt::value("prices");

type Cmd = for<'a> fn(&Run<'a>, &Args) -> Result<i32, QErr>;
const COMMANDS: &[(&str, Spec, Cmd)] = &[
    ("plan", Spec::new("q flow ma-run plan", &[ROOT, AGENT, PRICE_FILE], ID), |r, a| r.cmd_plan(a)),
    (
        "estimate",
        Spec::new(
            "q flow ma-run estimate",
            &[ROOT, AGENT, PRICE_FILE, Opt::value("hours"), Opt::value("turns"), Opt::value("output-per-turn")],
            ID,
        ),
        |r, a| r.cmd_estimate(a),
    ),
    (
        "run",
        Spec::new(
            "q flow ma-run run",
            &[ROOT, AGENT, PRICE_FILE, Opt::value("approved-usd"), Opt::value("poll-seconds")],
            ID,
        ),
        |r, a| r.cmd_run(a),
    ),
];

fn run(argv: &[String], world: &World) -> Result<i32, QErr> {
    if argv.iter().any(|w| w == "-h" || w == "--help") {
        qlib::out::text(HELP);
        return Ok(0);
    }
    let Some((name, rest)) = argv.split_first() else {
        return Err(QErr::code(1, "usage: q flow ma-run plan|estimate|run <ID> ... (see --help)"));
    };
    let Some((_, spec, cmd)) = COMMANDS.iter().find(|(n, ..)| n == name) else {
        let known = "(choose from 'plan', 'estimate', 'run')";
        return Err(QErr::usage(format!("q flow ma-run: invalid choice: {} {known}", text::repr(name))));
    };
    let Some(a) = args::parse(spec, rest)? else {
        return Ok(0);
    };
    let mask = Masker::default();
    let done = Run::new(val(&a, "root"), a.pos("id").unwrap_or(""), world, &mask).and_then(|r| cmd(&r, &a));
    done.map_err(|e| QErr { kind: e.kind, msg: mask.text(&e.msg) })
}

/// `q flow ma-run …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let start = Instant::now();
    run(
        argv,
        &World {
            env: &|name| std::env::var(name).ok(),
            send: &|r| curl(r, "=https"),
            sleep: &std::thread::sleep,
            clock: &|| start.elapsed().as_secs_f64(),
        },
    )
}

#[cfg(test)]
mod tests;
