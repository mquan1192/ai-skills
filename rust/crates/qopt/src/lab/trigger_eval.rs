//! Port of plugins/q-lab/skills/eval/scripts/trigger_eval.py @52a81c3020f2 (RS-15).
//!
//! `validate PLUGIN` and `plan PLUGIN` are offline; `run PLUGIN --yes --out FILE` starts `claude -p` once per run
//! (spends tokens); `score FILE` reads the results.

use crate::video::os_error_text;
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::re::{Re, StaticRe, flags};
use qlib::time::Clock;
use qlib::{fs, hash, obj, out, proc, re_static, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::time::Duration;

const VERSION: &str = "1.0.0";
const ALL_LANGS: [&str; 3] = ["vi", "en", "ja"];
const MAX_QUERY_CHARS: usize = 600;
const TOP_KEYS: [&str; 4] = ["cases", "invocation", "plugin", "skill"];
const CASE_KEYS: [&str; 4] = ["id", "lang", "query", "should_trigger"];
const OPTIONAL_CASE: [&str; 3] = ["near", "note", "on_topic"];
const DEFAULT_TOKENS_PER_RUN: i64 = 25000;

re_static!(
    VI_MARKS,
    r"[ăâđêôơưĂÂĐÊÔƠƯàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]",
    flags::I
);
re_static!(JA_CHARS, r"[぀-ヿ一-鿿]");
re_static!(PLACEHOLDER, r"\b(TODO|FIXME|TBD)\b|lorem ipsum", flags::I);
re_static!(SPACES, r"\s+");
re_static!(FRONT, r"^---\r?\n(.*?)\r?\n---", flags::S);
re_static!(MANUAL, r"^disable-model-invocation:\s*true\s*$", flags::M);
re_static!(PLAIN_ARG, r"^[\w@%+=:,./\\-]+$", flags::PY_DOLLAR);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&VI_MARKS, &JA_CHARS, &PLACEHOLDER, &SPACES, &FRONT, &MANUAL, &PLAIN_ARG]
}

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

const SPEC: Spec = Spec::new(
    "q lab trigger-eval",
    &[
        Opt::value("langs"),
        Opt::value("min-pos").int(),
        Opt::value("min-neg").int(),
        Opt::append("skill"),
        Opt::append("lang").choices(&ALL_LANGS),
        Opt::value("part").choices(&["train", "test"]),
        Opt::value("runs").int(),
        Opt::value("tokens-per-run").int(),
        Opt::value("timeout").int(),
        Opt::value("min-pass"),
        Opt::value("out"),
        Opt::value("claude"),
        Opt::flag("yes"),
        Opt::flag("resume"),
    ],
    &[Pos::one("command"), Pos::one("target")],
);

/// A `ValueError` of the script: `trigger_eval: <message>`, exit 2.
enum Fail {
    Value(String),
    Internal(QErr),
}

impl From<QErr> for Fail {
    fn from(e: QErr) -> Fail {
        Fail::Internal(e)
    }
}

/// `str(value)`.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => pyjson::repr(other),
    }
}

/// `repr(value)`.
fn py_repr(v: &Value) -> String {
    match v {
        Value::String(s) => text::repr(s),
        other => pyjson::repr(other),
    }
}

fn quoted_list(items: &[&str]) -> String {
    format!("[{}]", items.iter().map(|i| text::repr(i)).collect::<Vec<_>>().join(", "))
}

fn read_json(path: &Path) -> Result<Value, String> {
    let shown = path.to_string_lossy();
    let raw = std::fs::read(path).map_err(|e| os_error_text(&e, &shown))?;
    let body = String::from_utf8(raw).map_err(|e| e.to_string())?;
    pyjson::loads(&body).map_err(|e| e.msg)
}

fn plugin_name(plugin: &str) -> Result<String, Fail> {
    let data = read_json(&Path::new(plugin).join(".claude-plugin").join("plugin.json")).ok();
    match data.as_ref().and_then(|d| d.get("name")) {
        Some(name) if pyjson::truthy(name) => Ok(py_str(name)),
        _ => Err(Fail::Value(format!(
            "{plugin}/.claude-plugin/plugin.json is missing or has no name; give a plugin folder"
        ))),
    }
}

/// `manual` when SKILL.md says `disable-model-invocation: true`, `model` when not, `None` when unreadable.
fn skill_invocation(plugin: &str, skill: &str) -> Result<Option<&'static str>, Fail> {
    let path = Path::new(plugin).join("skills").join(skill).join("SKILL.md");
    let Ok(raw) = std::fs::read(path) else { return Ok(None) };
    let body = String::from_utf8(raw).map_err(|e| Fail::Value(e.to_string()))?;
    let body = fs::universal_newlines(&body);
    let Some(m) = re(&FRONT)?.match_start(&body) else { return Ok(None) };
    Ok(Some(if re(&MANUAL)?.search(m.group_str(1)).is_some() { "manual" } else { "model" }))
}

fn listdir(folder: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn skill_names(plugin: &str) -> BTreeSet<String> {
    let base = Path::new(plugin).join("skills");
    listdir(&base).into_iter().filter(|d| base.join(d).join("SKILL.md").is_file()).collect()
}

fn eval_files(plugin: &str) -> Vec<String> {
    listdir(&Path::new(plugin).join("evals")).into_iter().filter(|n| n.ends_with(".triggers.json")).collect()
}

fn language_ok(lang: &str, body: &str) -> Result<bool, QErr> {
    let (vi, ja) = (re(&VI_MARKS)?.is_match(body), re(&JA_CHARS)?.is_match(body));
    Ok(match lang {
        "vi" => vi && !ja,
        "ja" => ja,
        _ => !vi && !ja,
    })
}

/// train = 60 % of the cases, test = 40 %, by the SHA-256 of the id.
fn in_part(case_id: &str, part: &str) -> bool {
    let digest = hash::sha256_hex(case_id.as_bytes());
    let bucket = digest.chars().filter_map(|c| c.to_digit(16)).fold(0u32, |acc, d| (acc * 16 + d) % 10);
    (bucket < 4) == (part == "test")
}

/// `set(required) <= set(obj)` and nothing outside `required` and `optional`.
fn keys_ok(obj: &Map<String, Value>, required: &[&str], optional: &[&str]) -> bool {
    required.iter().all(|k| obj.contains_key(*k))
        && obj.keys().all(|k| required.contains(&k.as_str()) || optional.contains(&k.as_str()))
}

struct Seen {
    ids: HashMap<String, String>,
    queries: HashMap<String, String>,
}

/// Counts of one language: should-trigger, near misses, on-topic.
type Count = [i64; 3];

struct Checker<'a> {
    pname: &'a str,
    names: BTreeSet<String>,
    errors: Vec<String>,
    seen: Seen,
}

impl Checker<'_> {
    fn case(
        &mut self,
        rel: &str,
        index: usize,
        skill: &str,
        invocation: &str,
        case: &Value,
        count: &mut [Count; 3],
    ) -> Result<(), QErr> {
        let numbered = format!("{rel} case {index}");
        let Some(o) = case.as_object().filter(|o| keys_ok(o, &CASE_KEYS, &OPTIONAL_CASE)) else {
            self.errors.push(format!(
                "{numbered}: keys must be {} + optional {}",
                quoted_list(&CASE_KEYS),
                quoted_list(&OPTIONAL_CASE)
            ));
            return Ok(());
        };
        let null = Value::Null;
        let field = |k: &str| o.get(k).unwrap_or(&null);
        let cid = py_str(field("id"));
        let at = format!("{rel} {cid}");
        let Some(lang) = field("lang").as_str().and_then(|l| ALL_LANGS.iter().position(|a| *a == l)) else {
            self.errors.push(format!("{at}: lang must be vi, en or ja"));
            return Ok(());
        };
        let code = ALL_LANGS.get(lang).copied().unwrap_or("vi");
        let (Value::Bool(should), Some(query)) =
            (field("should_trigger"), field("query").as_str().filter(|q| !text::strip(q).is_empty()))
        else {
            self.errors.push(format!("{at}: should_trigger must be true or false and query must not be empty"));
            return Ok(());
        };
        let should = *should;
        let pattern = format!(r"^{}-(vi|en|ja)-([tno])(\d\d)$", qlib::re::escape(skill));
        let id_rx = Re::new(&pattern, flags::PY_DOLLAR)?;
        let Some(m) = id_rx.match_start(&cid).filter(|m| m.group_str(1) == code) else {
            self.errors.push(format!("{at}: id must be {skill}-<lang>-<t|n|o><two digits> with lang {code}"));
            return Ok(());
        };
        let kind = m.group_str(2);
        if (kind == "t") != should || (kind == "o") != (*field("on_topic") == Value::Bool(true)) {
            self.errors.push(format!("{at}: id letter {kind} does not match should_trigger / on_topic"));
        }
        if should && invocation == "manual" {
            self.errors.push(format!(
                "{at}: a manual-only skill is never called by the model (should_trigger must be false)"
            ));
        }
        if kind == "n" && !field("near").as_str().is_some_and(|n| self.names.contains(n)) {
            self.errors.push(format!("{at}: near must name a skill of the plugin or 'none'"));
        }
        if let Some(first) = self.seen.ids.get(&cid) {
            self.errors.push(format!("{at}: id also in {first}"));
        }
        self.seen.ids.insert(cid.clone(), rel.to_owned());
        let low = text::strip(query).to_lowercase();
        let normal = re(&SPACES)?.sub(" ", &low, 0)?;
        if let Some(first) = self.seen.queries.get(&normal) {
            self.errors.push(format!("{at}: same query as {first}"));
        }
        self.seen.queries.insert(normal, at.clone());
        if query.chars().count() > MAX_QUERY_CHARS {
            self.errors.push(format!("{at}: query longer than {MAX_QUERY_CHARS} characters"));
        }
        if re(&PLACEHOLDER)?.is_match(query) {
            self.errors.push(format!("{at}: the query is still a placeholder; write a realistic request"));
        }
        if text::lstrip(query).starts_with('/') || query.to_lowercase().contains(&format!("{}:{skill}", self.pname)) {
            self.errors.push(format!("{at}: the query must not call the skill by name (slash command or plugin:skill)"));
        }
        if !language_ok(code, query)? {
            self.errors.push(format!("{at}: query does not look like {code}"));
        }
        let slot = match kind {
            "t" => 0,
            "n" => 1,
            _ => 2,
        };
        if let Some(n) = count.get_mut(lang).and_then(|c| c.get_mut(slot)) {
            *n += 1;
        }
        Ok(())
    }
}

/// `(errors, summary lines)`.
fn validate(plugin: &str, langs: &[&str], min_pos: i64, min_neg: i64) -> Result<(Vec<String>, Vec<String>), Fail> {
    let pname = plugin_name(plugin)?;
    let skills = skill_names(plugin);
    let mut names = skills.clone();
    names.insert("none".to_owned());
    let seen = Seen { ids: HashMap::new(), queries: HashMap::new() };
    let mut c = Checker { pname: &pname, names, errors: Vec::new(), seen };
    let (mut summary, mut covered) = (Vec::new(), BTreeSet::new());
    for file in eval_files(plugin) {
        let rel = format!("evals/{file}");
        let Ok(data) = read_json(&Path::new(plugin).join("evals").join(&file)) else {
            c.errors.push(format!("{rel}: not valid JSON"));
            continue;
        };
        let parts = data.as_object().filter(|o| keys_ok(o, &TOP_KEYS, &["note"])).and_then(|o| {
            Some((o.get("plugin")?, o.get("skill")?, o.get("invocation")?, o.get("cases")?))
        });
        let Some((plugin_of, skill_of, invocation_of, cases)) = parts else {
            c.errors.push(format!("{rel}: keys must be {} (and optional note)", quoted_list(&TOP_KEYS)));
            continue;
        };
        let skill = py_str(skill_of);
        if plugin_of.as_str() != Some(pname.as_str()) {
            c.errors.push(format!(
                "{rel}: plugin {} does not match plugin.json name {}",
                py_repr(plugin_of),
                text::repr(&pname)
            ));
        }
        if file != format!("{skill}.triggers.json") {
            c.errors.push(format!("{rel}: file name must be {skill}.triggers.json"));
        }
        let known = skill_of.as_str().is_some_and(|s| skills.contains(s));
        if !known {
            c.errors.push(format!("{rel}: skill {skill} has no skills/{skill}/SKILL.md"));
        } else {
            let said = skill_invocation(plugin, &skill)?;
            if said != invocation_of.as_str() || said.is_none() && !invocation_of.is_null() {
                let said = said.map_or_else(|| "None".to_owned(), text::repr);
                c.errors.push(format!("{rel}: invocation {} but SKILL.md says {said}", py_repr(invocation_of)));
            }
        }
        let Some(invocation) = invocation_of.as_str().filter(|i| ["model", "manual"].contains(i)) else {
            c.errors.push(format!("{rel}: invocation must be model or manual"));
            continue;
        };
        let Some(cases) = cases.as_array().filter(|a| !a.is_empty()) else {
            c.errors.push(format!("{rel}: cases must be a non-empty list"));
            continue;
        };
        covered.insert(skill.clone());
        let mut count: [Count; 3] = [[0; 3]; 3];
        for (i, case) in cases.iter().enumerate() {
            c.case(&rel, i + 1, &skill, invocation, case, &mut count)?;
        }
        for lang in langs {
            let Some(&[t, n, o]) = ALL_LANGS.iter().position(|a| a == lang).and_then(|k| count.get(k)) else {
                continue;
            };
            let model = invocation == "model";
            let positive = if model { t } else { o };
            if positive < min_pos || n < min_neg {
                let what = if model { "should-trigger" } else { "on-topic" };
                c.errors.push(format!(
                    "{rel}: language {lang} needs at least {min_pos} {what} + {min_neg} should-not cases, has \
                     {positive} + {n}"
                ));
            }
        }
        let per: Vec<String> =
            ALL_LANGS.iter().zip(&count).map(|(l, [t, n, o])| format!("{l}={}/{n}", t + o)).collect();
        summary.push(format!("{pname}:{skill} {invocation} {}", per.join(" ")));
    }
    for skill in skills.difference(&covered) {
        c.errors.push(format!("skills/{skill}: no test file evals/{skill}.triggers.json"));
    }
    Ok((c.errors, summary))
}

struct Row {
    plugin: String,
    skill: Value,
    id: Value,
    lang: Value,
    should: Value,
    query: String,
}

fn select_cases(plugin: &str, a: &args::Args) -> Result<Vec<Row>, Fail> {
    let pname = plugin_name(plugin)?;
    let (skills, langs, part) = (a.values("skill"), a.values("lang"), a.value("part"));
    let mut rows = Vec::new();
    for file in eval_files(plugin) {
        let data = read_json(&Path::new(plugin).join("evals").join(&file)).map_err(Fail::Value)?;
        let missing = |k: &str| Fail::Internal(QErr::failed(format!("evals/{file}: KeyError: {}", text::repr(k))));
        let skill = data.get("skill").ok_or_else(|| missing("skill"))?;
        if !skills.is_empty() && !skill.as_str().is_some_and(|s| skills.iter().any(|x| x == s)) {
            continue;
        }
        for case in data.get("cases").and_then(Value::as_array).ok_or_else(|| missing("cases"))? {
            let get = |k: &str| case.get(k).cloned().ok_or_else(|| missing(k));
            let lang = get("lang")?;
            if !langs.is_empty() && !lang.as_str().is_some_and(|l| langs.iter().any(|x| x == l)) {
                continue;
            }
            let id = get("id")?;
            if part.is_some_and(|p| !in_part(&py_str(&id), p)) {
                continue;
            }
            data.get("invocation").ok_or_else(|| missing("invocation"))?;
            let (plugin, skill, should) = (pname.clone(), skill.clone(), get("should_trigger")?);
            rows.push(Row { plugin, skill, id, lang, should, query: py_str(&get("query")?) });
        }
    }
    Ok(rows)
}

fn claude_args<'a>(query: &'a str, plugin: &'a str) -> [&'a str; 9] {
    ["-p", query, "--output-format", "stream-json", "--verbose", "--max-turns", "1", "--plugin-dir", plugin]
}

fn events(stream: &str) -> impl Iterator<Item = Value> + '_ {
    text::splitlines(stream, false)
        .into_iter()
        .map(text::strip)
        .filter(|l| l.starts_with('{'))
        .filter_map(|l| pyjson::loads(l).ok())
        .filter(Value::is_object)
}

fn skills_called(stream: &str) -> Vec<String> {
    let mut called = Vec::new();
    for event in events(stream) {
        let content = event.get("message").and_then(|m| m.get("content")).and_then(Value::as_array);
        for item in content.into_iter().flatten() {
            if item.get("type").and_then(Value::as_str) != Some("tool_use")
                || item.get("name").and_then(Value::as_str) != Some("Skill")
            {
                continue;
            }
            let input = item.get("input");
            let name = ["skill", "command", "name"]
                .iter()
                .filter_map(|k| input.and_then(|i| i.get(*k)))
                .find(|v| pyjson::truthy(v));
            if let Some(Value::String(s)) = name {
                called.push(s.trim_start_matches('/').to_owned());
            }
        }
    }
    called
}

fn run_valid(stream: &str) -> bool {
    events(stream).find(|e| e.get("type").and_then(Value::as_str) == Some("result")).is_some_and(|e| {
        !e.get("is_error").is_some_and(pyjson::truthy)
            || e.get("subtype").and_then(Value::as_str) == Some("error_max_turns")
    })
}

/// `_quote` of `plan`: quoted only when a character needs it.
fn quote(arg: &str) -> Result<String, QErr> {
    Ok(if re(&PLAIN_ARG)?.match_start(arg).is_some() {
        arg.to_owned()
    } else {
        format!("\"{}\"", arg.replace('"', "\\\""))
    })
}

/// `"{:,}".format(n)`.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut s = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            s.push(',');
        }
        s.push(c);
    }
    if n < 0 { format!("-{s}") } else { s }
}

fn cmd_plan(plugin: &str, a: &args::Args) -> Result<i32, Fail> {
    let rows = select_cases(plugin, a)?;
    let runs = a.int("runs").unwrap_or(3);
    let per = a.int("tokens-per-run").unwrap_or(DEFAULT_TOKENS_PER_RUN);
    for row in &rows {
        let mut argv = vec![quote("claude")?];
        for arg in claude_args(&row.query, plugin) {
            argv.push(quote(arg)?);
        }
        out::line(&format!("{}\t{}", py_str(&row.id), argv.join(" ")));
    }
    let n = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let total = n.saturating_mul(runs);
    out::line(&format!(
        "plan: {n} case(s) x {runs} run(s) = {total} claude run(s); about {} input tokens at {per} per run \
         (estimate; measure one run first)",
        grouped(total.saturating_mul(per))
    ));
    Ok(0)
}

fn valid(run: &Value) -> bool {
    run.get("valid").map_or_else(|| run.get("error").is_none(), pyjson::truthy)
}

fn runs_of(case: &Value) -> &[Value] {
    case.get("runs").and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Case rows of a results file, one per id in first-seen order (a later row replaces an earlier one).
fn read_results(path: &Path) -> Result<Vec<Value>, String> {
    let shown = path.to_string_lossy();
    let raw = std::fs::read(path).map_err(|e| os_error_text(&e, &shown))?;
    let body = fs::universal_newlines(&String::from_utf8(raw).map_err(|e| e.to_string())?);
    let (mut cases, mut broken): (Vec<Value>, usize) = (Vec::new(), 0);
    let mut at: HashMap<String, usize> = HashMap::new();
    for line in text::splitlines(&body, false) {
        if text::strip(line).is_empty() {
            continue;
        }
        let Ok(row) = pyjson::loads(line) else {
            broken += 1; // a line cut short: its case runs again on --resume
            continue;
        };
        if row.get("tool").is_some() {
            continue;
        }
        let Some(id) = row.get("id").map(py_repr) else { continue };
        match at.get(&id).and_then(|&i| cases.get_mut(i)) {
            Some(slot) => *slot = row,
            None => {
                at.insert(id, cases.len());
                cases.push(row);
            }
        }
    }
    if broken > 0 {
        out::err_line(&format!(
            "trigger_eval: warning: {broken} unreadable line(s) skipped; --resume runs those cases again"
        ));
    }
    Ok(cases)
}

fn refuse(message: &str) -> i32 {
    out::err_line(&format!("trigger_eval: {message}"));
    2
}

fn one_run(claude: &Path, row: &Row, plugin: &str, timeout: u64) -> Result<Value, QErr> {
    let work = fs::temp_dir("trig-")?;
    let options = proc::Opts {
        cwd: Some(work.clone()),
        timeout: Some(Duration::from_secs(timeout)),
        ..proc::Opts::default()
    };
    let result = proc::run(claude, &claude_args(&row.query, plugin), &options);
    let _ = std::fs::remove_dir_all(&work);
    let result = result?;
    if result.timed_out {
        return Ok(obj! {
            "exit" => Value::Null, "skills" => Value::Array(Vec::new()), "triggered" => false, "valid" => false,
            "error" => "timeout"
        });
    }
    let stream = String::from_utf8_lossy(&result.stdout);
    let called = skills_called(&stream);
    let wanted = format!("{}:{}", row.plugin, py_str(&row.skill));
    let triggered = called.contains(&wanted);
    let ok = run_valid(&stream);
    let mut run = obj! {
        "exit" => result.code.map_or(Value::Null, Value::from), "skills" => called, "valid" => ok,
        "triggered" => triggered
    };
    if let Some(o) = run.as_object_mut().filter(|_| !ok) {
        let why = if stream.contains("\"result\"") { "error result" } else { "no result event" };
        o.insert("error".into(), Value::from(why));
    }
    Ok(run)
}

fn cmd_run(plugin: &str, a: &args::Args, min_pass: f64) -> Result<i32, Fail> {
    if !a.flag("yes") {
        return Ok(refuse("run spends tokens; run 'plan' first, then add --yes"));
    }
    let Some(given) = a.value("out").filter(|v| !v.is_empty()) else {
        return Ok(refuse("--out RESULTS.jsonl is required"));
    };
    let path = fs::abspath(Path::new(given));
    let shown = path.to_string_lossy().into_owned();
    let top = fs::realpath(Path::new(plugin)).to_string_lossy().into_owned();
    let inner = fs::normcase(&fs::realpath(&path).to_string_lossy());
    if inner.starts_with(&(fs::normcase(&top) + std::path::MAIN_SEPARATOR_STR)) {
        return Ok(refuse("--out must be outside the plugin folder"));
    }
    if path.exists() && !a.flag("resume") {
        return Ok(refuse(&format!("{shown} exists; add --resume to continue it (never overwritten)")));
    }
    let claude = a.value("claude").filter(|v| !v.is_empty()).map(Into::into).or_else(|| proc::which("claude"));
    let Some(claude): Option<std::path::PathBuf> = claude else {
        return Ok(refuse("claude not found on PATH; give --claude PATH"));
    };
    let rows = select_cases(plugin, a)?;
    let runs = usize::try_from(a.int("runs").unwrap_or(3)).unwrap_or(0);
    let timeout = u64::try_from(a.int("timeout").unwrap_or(180)).unwrap_or(0);
    let write = |e: std::io::Error| Fail::Internal(QErr::failed(os_error_text(&e, &shown)));
    let mut done: BTreeSet<String> = BTreeSet::new();
    if path.exists() {
        let Ok(cases) = read_results(&path) else {
            return Ok(refuse(&format!("cannot read {shown} to resume")));
        };
        let complete = |c: &&Value| runs_of(c).len() >= runs && runs_of(c).iter().all(valid);
        done = cases.iter().filter(complete).filter_map(|c| c.get("id").map(py_repr)).collect();
        let data = std::fs::read(&path).map_err(write)?;
        if data.last().is_some_and(|&b| b != b'\n') {
            fs::append_bytes(&path, b"\n")?;
        }
    } else {
        let at = Clock::system().now_utc().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let header = obj! {
            "tool" => "trigger_eval", "version" => VERSION, "runs" => a.int("runs").unwrap_or(3), "at" => at
        };
        std::fs::write(&path, pyjson::dumps(&header, Opts::default()) + "\n").map_err(write)?;
    }
    if !done.is_empty() {
        let complete = rows.iter().filter(|r| done.contains(&py_repr(&r.id))).count();
        out::line(&format!(
            "trigger_eval: resume: {complete} case(s) already complete, {} to run",
            rows.len() - complete
        ));
    }
    for (n, row) in rows.iter().enumerate() {
        if done.contains(&py_repr(&row.id)) {
            continue;
        }
        let mut results = Vec::new();
        for _ in 0..runs {
            results.push(one_run(&claude, row, plugin, timeout)?);
        }
        let marks: String = results
            .iter()
            .map(|r| match (valid(r), r.get("triggered").is_some_and(pyjson::truthy)) {
                (false, _) => '!',
                (true, true) => 'x',
                (true, false) => '.',
            })
            .collect();
        let item = obj! {
            "plugin" => row.plugin.as_str(), "skill" => row.skill.clone(), "id" => row.id.clone(),
            "lang" => row.lang.clone(), "should_trigger" => row.should.clone(), "runs" => Value::Array(results)
        };
        fs::append_text_lf(&path, &(pyjson::dumps(&item, Opts::utf8()) + "\n"))?;
        out::line(&format!("[{}/{}] {} {marks}", n + 1, rows.len(), py_str(&row.id)));
        out::flush();
    }
    let wanted: BTreeSet<String> = rows.iter().map(|r| py_repr(&r.id)).collect();
    let mut cases = read_results(&path).map_err(Fail::Value)?;
    cases.retain(|c| c.get("id").is_some_and(|id| wanted.contains(&py_repr(id))));
    score(&cases, min_pass).map_err(|k| Fail::Internal(QErr::failed(format!("KeyError: {}", text::repr(k)))))
}

/// Pass rate per skill and language. `Err` = the key a row lacks.
fn score(cases: &[Value], min_pass: f64) -> Result<i32, &'static str> {
    let mut groups: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut wrong: BTreeMap<String, u32> = BTreeMap::new();
    let (mut passed, mut total, mut invalid) = (0u32, 0u32, 0usize);
    let mut lines = Vec::new();
    for case in cases {
        let field = |k: &'static str| case.get(k).ok_or(k);
        let all = field("runs")?.as_array().ok_or("runs")?;
        let runs: Vec<&Value> = all.iter().filter(|r| valid(r)).collect();
        invalid += all.len() - runs.len();
        let mut hits = 0u32;
        for r in &runs {
            hits += u32::from(pyjson::truthy(r.get("triggered").ok_or("triggered")?));
        }
        let rate = if runs.is_empty() { 0.0 } else { f64::from(hits) / runs.len() as f64 };
        let should = field("should_trigger")?;
        let ok = !runs.is_empty() && if pyjson::truthy(should) { rate >= 0.5 } else { rate < 0.5 };
        let own = format!("{}:{}", py_str(field("plugin")?), py_str(field("skill")?));
        let group = groups.entry(format!("{own} {}", py_str(field("lang")?))).or_default();
        group.0 += u32::from(ok);
        group.1 += 1;
        passed += u32::from(ok);
        total += 1;
        for r in &runs {
            for name in r.get("skills").and_then(Value::as_array).ok_or("skills")? {
                let name = py_str(name);
                if name != own {
                    *wrong.entry(name).or_insert(0) += 1;
                }
            }
        }
        if !ok {
            let said = py_str(should).to_lowercase();
            lines.push(format!("FAIL {} should_trigger={said} rate={rate:.2}", py_str(field("id")?)));
        }
    }
    for line in lines {
        out::line(&line);
    }
    for (key, (ok, of)) in &groups {
        out::line(&format!("{key:<32} {ok}/{of}"));
    }
    if !wrong.is_empty() {
        let list: Vec<String> = wrong.iter().map(|(k, n)| format!("{k} x{n}")).collect();
        out::line(&format!("other skills called: {}", list.join(", ")));
    }
    if invalid > 0 {
        out::line(&format!(
            "invalid runs: {invalid} (timeout, login, rate limit or crash; not counted; rerun with --resume)"
        ));
    }
    let rate = if total > 0 { f64::from(passed) / f64::from(total) } else { 0.0 };
    let verdict = if total > 0 && rate >= min_pass && invalid == 0 { "PASS" } else { "FAIL" };
    out::line(&format!(
        "score: {verdict} {passed}/{total} case(s) pass ({:.0}%, minimum {:.0}%)",
        rate * 100.0,
        min_pass * 100.0
    ));
    Ok(i32::from(verdict != "PASS"))
}

fn run(a: &args::Args, command: &str, min_pass: f64) -> Result<i32, Fail> {
    let plugin = fs::abspath(Path::new(a.pos("target").unwrap_or(""))).to_string_lossy().into_owned();
    match command {
        "validate" => {
            let langs: Vec<&str> =
                a.value("langs").unwrap_or("vi,en,ja").split(',').filter(|x| !x.is_empty()).collect();
            if langs.is_empty() || langs.iter().any(|l| !ALL_LANGS.contains(l)) {
                return Ok(refuse("--langs takes vi, en, ja separated by commas"));
            }
            let min_pos = a.int("min-pos").unwrap_or(5);
            let min_neg = a.int("min-neg").unwrap_or(3);
            let (errors, summary) = validate(&plugin, &langs, min_pos, min_neg)?;
            for line in &summary {
                out::line(line);
            }
            for line in &errors {
                out::line(&format!("ERROR {line}"));
            }
            out::line(&format!(
                "validate: {} ({} file(s), {} error(s))",
                if errors.is_empty() { "OK" } else { "FAIL" },
                summary.len(),
                errors.len()
            ));
            Ok(i32::from(!errors.is_empty()))
        }
        "plan" => cmd_plan(&plugin, a),
        _ => cmd_run(&plugin, a, min_pass),
    }
}

/// `q lab trigger-eval validate|plan|run|score …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let command = a.pos("command").unwrap_or("");
    if !["validate", "plan", "run", "score"].contains(&command) {
        return Err(QErr::usage(format!(
            "q lab trigger-eval: argument command: invalid choice: {} (choose from 'validate', 'plan', 'run', 'score')",
            text::repr(command)
        )));
    }
    let min_pass = match a.value("min-pass") {
        None => 0.8,
        Some(v) => text::py_float(v).ok_or_else(|| {
            QErr::usage(format!("q lab trigger-eval: argument --min-pass: invalid float value: {}", text::repr(v)))
        })?,
    };
    if command == "score" {
        let target = a.pos("target").unwrap_or("");
        let scored = read_results(Path::new(target)).ok().and_then(|cases| score(&cases, min_pass).ok());
        return Ok(scored.unwrap_or_else(|| refuse(&format!("cannot read {target}"))));
    }
    match run(&a, command, min_pass) {
        Ok(code) => Ok(code),
        Err(Fail::Value(message)) => Ok(refuse(&message)),
        Err(Fail::Internal(e)) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn stream_parts_and_split() {
        let s = "x\n{\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Skill\",\"input\":{\"command\":\"/p:a\"}}]}}\n{\"type\":\"result\",\"is_error\":true,\"subtype\":\"error_max_turns\"}\n";
        assert_eq!(skills_called(s), ["p:a"]);
        assert!(run_valid(s));
        // Python: int(sha256(b"a-en-t01"), 16) % 10 decides the part; the two parts are complementary.
        assert_ne!(in_part("a-en-t01", "train"), in_part("a-en-t01", "test"));
        assert_eq!(grouped(-1_234_567), "-1,234,567");
    }
}
