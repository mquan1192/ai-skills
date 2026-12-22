//! Port of tools/evals/trigger_eval.py: trigger tests of the skills (does Claude call the right skill?).
//! Only `run --yes` starts `claude`.

use super::preload_measure::{self as preload, field, list, load_configs, path_str, py_str, str_field, str_list, Run};
use crate::repo_lib::{self, Scalar};
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::{flags, Re};
use qlib::{obj, out, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

const VERSION: &str = "1.1.0";
const LANGS: [&str; 3] = ["vi", "en", "ja"];
const MIN_POSITIVE: usize = 5;
const MIN_NEGATIVE: usize = 3;
const MAX_QUERY_CHARS: usize = 600;
const TOP_KEYS: [&str; 4] = ["cases", "invocation", "plugin", "skill"];
const CASE_KEYS: [&str; 4] = ["id", "lang", "query", "should_trigger"];
const OPTIONAL_CASE: [&str; 3] = ["near", "note", "on_topic"];
const VI_MARKS: &str = "[ăâđêôơưĂÂĐÊÔƠƯàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]";
const JA_CHARS: &str = "[\u{3040}-\u{30ff}\u{4e00}-\u{9fff}]";
const DEFAULT_TOKENS_PER_RUN: i64 = 25000;

static OPTS: &[Opt] = &[
    Opt::value("root"),
    Opt::value("config"),
    Opt::append("plugin"),
    Opt::append("skill"),
    Opt::append("lang").choices(&LANGS),
    Opt::value("runs").int(),
    Opt::value("tokens-per-run").int(),
    Opt::value("timeout").int(),
    Opt::value("min-pass"),
    Opt::value("out"),
    Opt::flag("yes"),
    Opt::flag("resume"),
];
static POS: &[Pos] = &[Pos::one("command"), Pos::optional("results").help("score: results file")];
static SPEC: Spec = Spec::new("qdev evals trigger", OPTS, POS);

struct Options<'a> {
    a: &'a Args,
    root: PathBuf,
    config: &'a str,
    runs: i64,
    min_pass: f64,
}

/// `"manual"` / `"model"` from SKILL.md, `None` when unreadable.
fn skill_invocation(folder: &Path) -> Option<&'static str> {
    let source = repo_lib::read_text(&folder.join("SKILL.md")).ok()?;
    let (data, _) = repo_lib::split_frontmatter(&source).ok()?;
    let manual = data.iter().any(|(k, v)| k == "disable-model-invocation" && *v == Scalar::Bool(true));
    Some(if manual { "manual" } else { "model" })
}

/// `true` when the frontmatter of `SKILL.md` says `metadata: status: beta`.
fn is_beta(folder: &Path) -> Result<bool, QErr> {
    let Ok(source) = repo_lib::read_text(&folder.join("SKILL.md")) else { return Ok(false) };
    let head = source.split("\n---").next().unwrap_or_default();
    let re = Re::new(r"^metadata:\n(?:[ \t]+.*\n)*?[ \t]+status: beta[ \t]*$", flags::M)?;
    Ok(re.search(head).is_some())
}

/// `(plugin, path)` of `plugins/*/evals/*.triggers.json`, sorted.
fn eval_files(root: &Path) -> Vec<(String, PathBuf)> {
    let base = root.join("plugins");
    let mut found = Vec::new();
    for plugin in repo_lib::list_dir(&base) {
        let folder = base.join(&plugin).join("evals");
        for name in repo_lib::list_dir(&folder).into_iter().filter(|n| n.ends_with(".triggers.json")) {
            found.push((plugin.clone(), folder.join(name)));
        }
    }
    found
}

/// The JSON of a test file, or the name of the Python exception.
fn read_case_file(path: &Path) -> Result<Value, &'static str> {
    let data = std::fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError",
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        _ if path.is_dir() => "IsADirectoryError",
        _ => "OSError",
    })?;
    let source = String::from_utf8(data).map_err(|_| "UnicodeDecodeError")?;
    pyjson::loads(source.strip_prefix('\u{feff}').unwrap_or(&source)).map_err(|_| "JSONDecodeError")
}

fn keys_of(map: &pyjson::Map<String, Value>) -> Vec<&str> {
    let mut keys: Vec<&str> = map.keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}

struct Patterns {
    vi: Re,
    ja: Re,
}

impl Patterns {
    fn new() -> Result<Patterns, QErr> {
        Ok(Patterns { vi: Re::new(VI_MARKS, flags::I)?, ja: Re::new(JA_CHARS, 0)? })
    }
    fn language_ok(&self, lang: &str, query: &str) -> bool {
        match lang {
            "vi" => self.vi.is_match(query) && !self.ja.is_match(query),
            "ja" => self.ja.is_match(query),
            _ => !self.vi.is_match(query) && !self.ja.is_match(query),
        }
    }
}

#[derive(Default)]
struct Validation {
    errors: Vec<String>,
    summary: Vec<String>,
    /// (plugin, skill) -> invocation
    known: BTreeMap<(String, String), Option<&'static str>>,
    covered: BTreeSet<(String, String)>,
    seen_ids: BTreeMap<(String, String), String>,
    seen_queries: BTreeMap<String, String>,
}

impl Validation {
    fn file(&mut self, root: &Path, plugin: &str, path: &Path, rx: &Patterns) -> Result<(), QErr> {
        let rel = qlib::fs::relpath(path, root)?.replace('\\', "/");
        let data = match read_case_file(path) {
            Ok(d) => d,
            Err(class) => {
                self.errors.push(format!("{rel}: not valid JSON ({class})"));
                return Ok(());
            }
        };
        let Some(map) = data.as_object() else {
            self.errors.push(format!("{rel}: top level must be an object"));
            return Ok(());
        };
        let keys = keys_of(map);
        if !TOP_KEYS.iter().all(|k| keys.contains(k)) || keys.iter().any(|k| !TOP_KEYS.contains(k) && *k != "note") {
            self.errors.push(format!("{rel}: keys must be {} (got {})", str_list(&TOP_KEYS), str_list(&keys)));
            return Ok(());
        }
        let null = Value::Null;
        let value = |k: &str| map.get(k).unwrap_or(&null);
        let skill = py_str(value("skill"));
        let invocation = value("invocation").as_str().unwrap_or_default();
        if value("plugin").as_str() != Some(plugin) {
            self.errors.push(format!(
                "{rel}: plugin {} does not match its folder {}",
                pyjson::repr(value("plugin")),
                text::repr(plugin)
            ));
        }
        if repo_lib::base_name(path) != format!("{skill}.triggers.json") {
            self.errors.push(format!("{rel}: file name must be {skill}.triggers.json"));
        }
        let pair = (plugin.to_owned(), skill.clone());
        match self.known.get(&pair) {
            None => self
                .errors
                .push(format!("{rel}: skill {plugin}:{skill} not found (plugins/{plugin}/skills/{skill}/SKILL.md)")),
            Some(known) => {
                let known = known.map_or(Value::Null, Value::from);
                if known != *value("invocation") {
                    self.errors.push(format!(
                        "{rel}: invocation {} but SKILL.md says {}",
                        pyjson::repr(value("invocation")),
                        pyjson::repr(&known)
                    ));
                }
            }
        }
        if invocation != "model" && invocation != "manual" {
            self.errors.push(format!("{rel}: invocation must be model or manual"));
            return Ok(());
        }
        let Some(cases) = value("cases").as_array().filter(|c| !c.is_empty()) else {
            self.errors.push(format!("{rel}: cases must be a non-empty list"));
            return Ok(());
        };
        self.covered.insert(pair);
        // [t, n, o] per language
        let mut count = [[0usize; 3]; 3];
        let id_rx = Re::new(&format!(r"^{}-(vi|en|ja)-([tno])(\d\d)$", qlib::re::escape(&skill)), flags::PY_DOLLAR)?;
        for (i, case) in cases.iter().enumerate() {
            self.case(&rel, plugin, &skill, invocation, (i, case), &id_rx, rx, &mut count);
        }
        for (lang, [t, n, o]) in LANGS.iter().zip(count) {
            let (ok, need, have) = if invocation == "model" {
                let need = format!("{MIN_POSITIVE} should-trigger + {MIN_NEGATIVE} should-not");
                (t >= MIN_POSITIVE && n >= MIN_NEGATIVE, need, format!("{t} + {n}"))
            } else {
                let need = format!("{MIN_POSITIVE} on-topic + {MIN_NEGATIVE} other (all should_trigger false)");
                (o >= MIN_POSITIVE && n >= MIN_NEGATIVE, need, format!("{o} + {n}"))
            };
            if !ok {
                self.errors.push(format!("{rel}: language {lang} needs at least {need}, has {have}"));
            }
        }
        let counts: Vec<String> =
            LANGS.iter().zip(count).map(|(lang, [t, n, o])| format!("{lang}={}/{n}", t + o)).collect();
        self.summary.push(format!("{plugin}:{skill} {invocation} {}", counts.join(" ")));
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn case(
        &mut self,
        rel: &str,
        plugin: &str,
        skill: &str,
        invocation: &str,
        (i, case): (usize, &Value),
        id_rx: &Re,
        rx: &Patterns,
        count: &mut [[usize; 3]; 3],
    ) {
        let place = format!("{rel} case {}", i + 1);
        let Some(map) = case.as_object() else {
            self.errors.push(format!("{place}: must be an object"));
            return;
        };
        let keys = keys_of(map);
        if !CASE_KEYS.iter().all(|k| keys.contains(k))
            || keys.iter().any(|k| !CASE_KEYS.contains(k) && !OPTIONAL_CASE.contains(k))
        {
            self.errors.push(format!(
                "{place}: keys must be {} + optional {}",
                str_list(&CASE_KEYS),
                str_list(&OPTIONAL_CASE)
            ));
            return;
        }
        let null = Value::Null;
        let value = |k: &str| map.get(k).unwrap_or(&null);
        let cid = py_str(value("id"));
        let place = format!("{rel} {cid}");
        let Some((at, lang)) = value("lang").as_str().and_then(|l| LANGS.iter().position(|x| *x == l).map(|p| (p, l)))
        else {
            self.errors.push(format!("{place}: lang must be vi, en or ja"));
            return;
        };
        let Some(should) = value("should_trigger").as_bool() else {
            self.errors.push(format!("{place}: should_trigger must be true or false"));
            return;
        };
        let Some(query) = value("query").as_str().filter(|q| !text::strip(q).is_empty()) else {
            self.errors.push(format!("{place}: empty query"));
            return;
        };
        let Some(m) = id_rx.match_start(&cid).filter(|m| m.group_str(1) == lang) else {
            self.errors.push(format!("{place}: id must be {skill}-<lang>-<t|n|o><two digits> with lang {lang}"));
            return;
        };
        let kind = m.group_str(2);
        let on_topic = *value("on_topic") == Value::Bool(true);
        if (kind == "t") != should || (kind == "o") != on_topic {
            self.errors.push(format!("{place}: id letter {kind} does not match should_trigger / on_topic"));
        }
        if should && invocation == "manual" {
            self.errors.push(format!(
                "{place}: a manual-only skill is never called by the model (should_trigger must be false)"
            ));
        }
        let near_known = value("near").as_str().is_some_and(|n| n == "none" || self.known.keys().any(|(_, s)| s == n));
        if !should && kind == "n" && !near_known {
            self.errors.push(format!("{place}: near must name a skill of the repository or 'none'"));
        }
        // ids are unique per plugin (/<plugin>:<skill> keeps them apart)
        let id_key = (plugin.to_owned(), cid.clone());
        if let Some(first) = self.seen_ids.get(&id_key) {
            self.errors.push(format!("{place}: id also in {first}"));
        }
        self.seen_ids.insert(id_key, rel.to_owned());
        let lowered = query.to_lowercase();
        let norm = text::split_ws(&lowered).join(" ");
        if let Some(first) = self.seen_queries.get(&norm) {
            self.errors.push(format!("{place}: same query as {first}"));
        }
        self.seen_queries.insert(norm, place.clone());
        if text::len(query) > MAX_QUERY_CHARS {
            self.errors.push(format!("{place}: query longer than {MAX_QUERY_CHARS} characters"));
        }
        if text::lstrip(&lowered).starts_with('/') || lowered.contains(&format!("{plugin}:{skill}")) {
            self.errors.push(format!("{place}: the query must not call the skill by name (slash command or plugin:skill)"));
        }
        if !rx.language_ok(lang, query) {
            let name = match lang {
                "vi" => "Vietnamese (no diacritics found)",
                "ja" => "Japanese",
                _ => "English",
            };
            self.errors.push(format!("{place}: query does not look like {name}"));
        }
        let column = match kind {
            "t" => 0,
            "n" => 1,
            _ => 2,
        };
        if let Some(c) = count.get_mut(at).and_then(|row| row.get_mut(column)) {
            *c += 1;
        }
    }
}

fn validate(root: &Path) -> Result<(Vec<String>, Vec<String>), QErr> {
    let mut v = Validation::default();
    for (plugin, folder) in repo_lib::plugin_dirs(root) {
        for (skill, sfolder) in repo_lib::skill_dirs(&folder) {
            v.known.insert((plugin.clone(), skill), skill_invocation(&sfolder));
        }
    }
    let rx = Patterns::new()?;
    for (plugin, path) in eval_files(root) {
        v.file(root, &plugin, &path, &rx)?;
    }
    for ((plugin, skill), invocation) in &v.known {
        if !v.covered.contains(&(plugin.clone(), skill.clone())) {
            let folder = root.join("plugins").join(plugin).join("skills").join(skill);
            if *invocation == Some("manual") && is_beta(&folder)? {
                v.summary.push(format!("{plugin}:{skill} manual, beta: no trigger cases yet"));
                continue;
            }
            v.errors.push(format!(
                "plugins/{plugin}/skills/{skill}: no test file plugins/{plugin}/evals/{skill}.triggers.json"
            ));
        }
    }
    Ok((v.errors, v.summary))
}

fn select_cases(o: &Options<'_>) -> Result<Vec<Value>, QErr> {
    let (plugins, skills, langs) = (o.a.values("plugin"), o.a.values("skill"), o.a.values("lang"));
    let mut rows = Vec::new();
    for (plugin, path) in eval_files(&o.root) {
        let data = repo_lib::read_json(&path)?;
        if !plugins.is_empty() && !plugins.contains(&plugin) {
            continue;
        }
        let skill = str_field(&data, "skill")?;
        if !skills.is_empty() && !skills.iter().any(|s| s == skill) {
            continue;
        }
        for case in list(&data, "cases") {
            let lang = str_field(case, "lang")?;
            if !langs.is_empty() && !langs.iter().any(|l| l == lang) {
                continue;
            }
            let mut row = case.as_object().cloned().unwrap_or_default();
            row.insert("plugin".to_owned(), Value::from(plugin.clone()));
            row.insert("skill".to_owned(), Value::from(skill));
            row.insert("invocation".to_owned(), field(&data, "invocation")?.clone());
            let row = Value::Object(row);
            for key in ["id", "query", "should_trigger"] {
                field(&row, key)?;
            }
            rows.push(row);
        }
    }
    Ok(rows)
}

fn plugin_folders(root: &Path, config: &str) -> Result<Vec<PathBuf>, QErr> {
    let configs = load_configs(root)?;
    match configs.iter().find(|(n, _)| n == config) {
        Some((_, names)) => Ok(names.iter().map(|n| root.join("plugins").join(n)).collect()),
        None => {
            let mut known: Vec<&str> = configs.iter().map(|(n, _)| n.as_str()).collect();
            known.sort_unstable();
            let msg = format!("unknown --config {} (known: {})", text::repr(config), known.join(", "));
            Err(QErr::code(1, msg))
        }
    }
}

/// The arguments after the program name.
fn claude_args(query: &str, folders: &[PathBuf]) -> Vec<String> {
    let mut argv: Vec<String> =
        ["-p", query, "--output-format", "stream-json", "--verbose", "--max-turns", "1"].map(str::to_owned).to_vec();
    for folder in folders {
        argv.push("--plugin-dir".to_owned());
        argv.push(path_str(folder));
    }
    argv
}

/// The JSON objects among the lines of a `--output-format stream-json` transcript.
fn events(stream: &str) -> impl Iterator<Item = Value> + '_ {
    text::splitlines(stream, false)
        .into_iter()
        .map(text::strip)
        .filter(|l| l.starts_with('{'))
        .filter_map(|l| pyjson::loads(l).ok())
}

/// Skill names called in the transcript, in order.
fn skills_called(stream: &str) -> Vec<String> {
    let mut called = Vec::new();
    for event in events(stream) {
        for item in event.get("message").map_or(&[][..], |m| list(m, "content")) {
            let kind = item.get("type").and_then(Value::as_str);
            if kind != Some("tool_use") || item.get("name").and_then(Value::as_str) != Some("Skill") {
                continue;
            }
            let input = item.get("input");
            let name = ["skill", "command", "name"]
                .iter()
                .find_map(|k| input.and_then(|i| i.get(k)).filter(|v| pyjson::truthy(v)));
            if let Some(name) = name.and_then(Value::as_str) {
                called.push(name.trim_start_matches('/').to_owned());
            }
        }
    }
    called
}

/// True when the stream has a final "result" event that is not an error (max-turns stop allowed).
fn run_valid(stream: &str) -> bool {
    events(stream)
        .find(|e| e.get("type").and_then(Value::as_str) == Some("result"))
        .is_some_and(|e| {
            !e.get("is_error").is_some_and(pyjson::truthy)
                || e.get("subtype").and_then(Value::as_str) == Some("error_max_turns")
        })
}

/// Only the plugin-qualified name counts: a personal skill with the same bare name is another skill.
fn is_skill(name: &str, plugin: &str, skill: &str) -> bool {
    name.split_once(':') == Some((plugin, skill))
}

/// `"{:,}"` of an integer.
pub(crate) fn commas(n: i128) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if n < 0 { format!("-{grouped}") } else { grouped }
}

fn cmd_plan(o: &Options<'_>) -> Result<i32, QErr> {
    let rows = select_cases(o)?;
    let folders = plugin_folders(&o.root, o.config)?;
    let plain = Re::new(r"^[\w@%+=:,./\\-]+$", flags::PY_DOLLAR)?;
    let quote = |arg: &str| {
        if plain.is_match(arg) { arg.to_owned() } else { format!("\"{}\"", arg.replace('"', "\\\"")) }
    };
    for row in &rows {
        let mut argv = vec!["claude".to_owned()];
        argv.extend(claude_args(str_field(row, "query")?, &folders));
        let shown: Vec<String> = argv.iter().map(|a| quote(a)).collect();
        out::line(&format!("{}\t{}", py_str(field(row, "id")?), shown.join(" ")));
    }
    let per_run = o.a.int("tokens-per-run").unwrap_or(DEFAULT_TOKENS_PER_RUN);
    let total = rows.len() as i128 * i128::from(o.runs);
    out::line(&format!(
        "plan: {} case(s) x {} run(s) = {total} claude run(s); config {} ({} plugin(s)); about {} input tokens at \
         {per_run} per run (estimate, measure one run first)",
        rows.len(),
        o.runs,
        o.config,
        folders.len(),
        commas(total.saturating_mul(i128::from(per_run)))
    ));
    Ok(0)
}

fn personal_skills() -> usize {
    let base = match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
            PathBuf::from(home.unwrap_or_default()).join(".claude")
        }
    };
    repo_lib::list_dir(&base.join("skills")).len()
}

struct Report {
    header: Value,
    cases: Vec<Value>,
}

/// A JSON Lines results file (the last line of a case id wins); a results file of version 1.0.0 (one JSON
/// object) is read too.
fn read_results(path: &Path) -> Result<Report, QErr> {
    let source = qlib::fs::read_text(path)?;
    if let Ok(Value::Object(mut whole)) = pyjson::loads(&source)
        && let Some(cases) = whole.remove("cases")
    {
        let cases = cases.as_array().cloned().unwrap_or_default();
        return Ok(Report { header: Value::Object(whole), cases });
    }
    let (mut header, mut cases, mut broken) = (obj!(), Vec::<(Value, Value)>::new(), 0);
    for line in text::splitlines(&source, false).into_iter().map(text::strip).filter(|l| !l.is_empty()) {
        let row = match pyjson::loads(line) {
            Ok(row @ Value::Object(_)) => row,
            _ => {
                broken += 1; // a line cut short (run stopped while writing): its case runs again on --resume
                continue;
            }
        };
        if row.get("cases").is_some() || row.get("tool").is_some() {
            header = row;
        } else if let Some(id) = row.get("id").cloned() {
            match cases.iter_mut().find(|(k, _)| *k == id) {
                Some(old) => old.1 = row,
                None => cases.push((id, row)),
            }
        }
    }
    if broken > 0 {
        out::err_line(&format!(
            "trigger_eval: warning: {broken} unreadable line(s) in {} skipped; --resume runs those cases again",
            repo_lib::base_name(path)
        ));
    }
    Ok(Report { header, cases: cases.into_iter().map(|(_, c)| c).collect() })
}

fn valid(run: &Value) -> bool {
    run.get("valid").map_or_else(|| run.get("error").is_none(), pyjson::truthy)
}

fn complete(case: &Value, runs: i64) -> bool {
    let done = list(case, "runs");
    done.len() as i128 >= i128::from(runs) && done.iter().all(valid)
}

fn one_run(o: &Options<'_>, claude: &Path, argv: &[String], plugin: &str, skill: &str) -> Result<Value, QErr> {
    let work = qlib::fs::temp_dir("trig-")?;
    let result = (|| {
        if let Some(git) = qlib::proc::which("git") {
            let env = crate::repo_lib::no_git_vars();
            let opts = qlib::proc::Opts { cwd: Some(work.clone()), env, ..qlib::proc::Opts::default() };
            qlib::proc::run(&git, &["init", "-q"], &opts)?;
        }
        let limit = u64::try_from(o.a.int("timeout").unwrap_or(180)).unwrap_or(0);
        let run = Run { cwd: &work, env: &[], stdin: None, timeout: Duration::from_secs(limit), merge: false };
        preload::run_child(claude, argv, run)
    })();
    let _ = std::fs::remove_dir_all(&work);
    let Some((code, stdout)) = result? else {
        return Ok(obj! {"exit" => Value::Null, "skills" => Vec::<Value>::new(), "triggered" => false,
                        "valid" => false, "error" => "timeout"});
    };
    let stream = String::from_utf8_lossy(&stdout);
    let called = skills_called(&stream);
    let triggered = called.iter().any(|c| is_skill(c, plugin, skill));
    let ok = run_valid(&stream);
    let mut run = obj! {"exit" => code, "skills" => called, "valid" => ok, "triggered" => triggered};
    if let (false, Some(map)) = (ok, run.as_object_mut()) {
        let why = if stream.contains("\"result\"") { "error result" } else { "no result event" };
        map.insert("error".to_owned(), Value::from(why));
    }
    Ok(run)
}

fn append_line(path: &Path, value: &Value) -> Result<(), QErr> {
    qlib::fs::append_text_lf(path, &(pyjson::dumps(value, pyjson::Opts::utf8()) + "\n"))
}

fn refuse(msg: &str) -> Result<i32, QErr> {
    out::err_line(&format!("trigger_eval: {msg}"));
    Ok(2)
}

fn cmd_run(o: &Options<'_>) -> Result<i32, QErr> {
    if !o.a.flag("yes") {
        return refuse("run spends tokens; add --yes to start (see 'plan' for the cost)");
    }
    let Some(given) = o.a.value("out").filter(|v| !v.is_empty()) else {
        return refuse("--out <results.json> is required");
    };
    let path = qlib::fs::abspath(Path::new(given));
    let real = |p: &Path| qlib::fs::normcase(&path_str(&qlib::fs::realpath(p)));
    if real(&path).starts_with(&format!("{}{}", real(&o.root), std::path::MAIN_SEPARATOR)) {
        return refuse("--out must be outside the repository");
    }
    let shown = path.display();
    if path.exists() && !o.a.flag("resume") {
        return refuse(&format!("{shown} exists; add --resume to continue it (never overwritten)"));
    }
    let Some(claude) = qlib::proc::which("claude") else {
        return refuse("claude not found on PATH");
    };
    let claude = qlib::fs::abspath(&claude);
    let extra = personal_skills();
    if extra > 0 {
        out::err_line(&format!(
            "trigger_eval: note: {extra} personal skill(s) in the Claude config folder can compete with the plugins"
        ));
    }
    let rows = select_cases(o)?;
    let folders = plugin_folders(&o.root, o.config)?;
    let mut done: Vec<Value> = Vec::new();
    if path.exists() {
        let Ok(old) = read_results(&path) else { return refuse(&format!("cannot read {shown} to resume")) };
        for case in old.cases.iter().filter(|c| complete(c, o.runs)) {
            done.push(field(case, "id")?.clone());
        }
        if let Some(config) = old.header.get("config").filter(|c| c.as_str() != Some(o.config)) {
            return refuse(&format!(
                "{shown} was run with --config {}, not {}; use another --out",
                py_str(config),
                o.config
            ));
        }
        if let Some(runs) = old.header.get("runs").filter(|r| r.as_i64() != Some(o.runs)) {
            out::err_line(&format!(
                "trigger_eval: note: {shown} was started with --runs {}; cases are complete at --runs {}",
                py_str(runs),
                o.runs
            ));
        }
        if qlib::fs::read_bytes(&path)?.last().is_some_and(|b| *b != b'\n') {
            qlib::fs::append_text_lf(&path, "\n")?; // a cut last line stays on its own line
        }
    } else {
        let at = qlib::time::Clock::system().now_utc().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let header = obj! {"tool" => "trigger_eval", "version" => VERSION, "config" => o.config,
                           "runs" => o.runs, "at" => at};
        qlib::fs::write_text_lf(&path, &(pyjson::dumps(&header, pyjson::Opts::utf8()) + "\n"))?;
    }
    let is_done = |row: &Value| row.get("id").is_some_and(|id| done.contains(id));
    if !done.is_empty() {
        let kept = rows.iter().filter(|r| is_done(r)).count();
        out::line(&format!("trigger_eval: resume: {kept} case(s) already complete, {} to run", rows.len() - kept));
    }
    out::flush();
    for (n, row) in rows.iter().enumerate().filter(|(_, r)| !is_done(r)) {
        let (plugin, skill) = (str_field(row, "plugin")?, str_field(row, "skill")?);
        let argv = claude_args(str_field(row, "query")?, &folders);
        let mut runs = Vec::new();
        for _ in 0..o.runs.max(0) {
            runs.push(one_run(o, &claude, &argv, plugin, skill)?);
        }
        let mut item = pyjson::Map::new();
        for key in ["plugin", "skill", "id", "lang", "should_trigger"] {
            item.insert(key.to_owned(), field(row, key)?.clone());
        }
        let marks: String = runs
            .iter()
            .map(|r| if !valid(r) { '!' } else if r.get("triggered").is_some_and(pyjson::truthy) { 'x' } else { '.' })
            .collect();
        item.insert("runs".to_owned(), Value::Array(runs));
        append_line(&path, &Value::Object(item))?; // saved per case: nothing paid is lost
        out::line(&format!("[{}/{}] {} {marks}", n + 1, rows.len(), py_str(field(row, "id")?)));
        out::flush();
    }
    let mut report = read_results(&path)?;
    report.cases.retain(|c| rows.iter().any(|r| r.get("id") == c.get("id")));
    score(&report, o.min_pass)
}

fn score(report: &Report, min_pass: f64) -> Result<i32, QErr> {
    let mut groups: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut wrong: BTreeMap<String, usize> = BTreeMap::new();
    let (mut passed, mut total, mut invalid) = (0usize, 0usize, 0usize);
    for case in &report.cases {
        let all = field(case, "runs")?.as_array().ok_or_else(|| QErr::failed("TypeError: runs must be a list"))?;
        let runs: Vec<&Value> = all.iter().filter(|r| valid(r)).collect();
        invalid += all.len() - runs.len();
        let mut triggered = 0usize;
        for r in &runs {
            triggered += usize::from(pyjson::truthy(field(r, "triggered")?));
        }
        let rate = if runs.is_empty() { 0.0 } else { triggered as f64 / runs.len() as f64 };
        let should = field(case, "should_trigger")?;
        // no valid run: no result, never a pass
        let ok = !runs.is_empty() && if pyjson::truthy(should) { rate >= 0.5 } else { rate < 0.5 };
        let (plugin, skill) = (py_str(field(case, "plugin")?), py_str(field(case, "skill")?));
        let group = groups.entry(format!("{plugin}:{skill} {}", py_str(field(case, "lang")?))).or_default();
        group.0 += usize::from(ok);
        group.1 += 1;
        passed += usize::from(ok);
        total += 1;
        for r in &runs {
            for name in field(r, "skills")?.as_array().map_or(&[][..], Vec::as_slice) {
                let name = py_str(name);
                if !is_skill(&name, &plugin, &skill) {
                    *wrong.entry(name).or_default() += 1;
                }
            }
        }
        if !ok {
            out::line(&format!(
                "FAIL {} should_trigger={} rate={rate:.2}",
                py_str(field(case, "id")?),
                py_str(should).to_lowercase()
            ));
        }
    }
    for (key, (good, all)) in &groups {
        out::line(&format!("{key:<32} {good}/{all}"));
    }
    if !wrong.is_empty() {
        let names: Vec<String> = wrong.iter().map(|(k, n)| format!("{k} x{n}")).collect();
        out::line(&format!("other skills called: {}", names.join(", ")));
    }
    if invalid > 0 {
        out::line(&format!(
            "invalid runs: {invalid} (timeout, login, rate limit or crash; not counted; rerun with --resume)"
        ));
    }
    let rate = if total > 0 { passed as f64 / total as f64 } else { 0.0 };
    let pass = total > 0 && rate >= min_pass && invalid == 0;
    out::line(&format!(
        "score: {} {passed}/{total} case(s) pass ({:.0}%, minimum {:.0}%)",
        if pass { "PASS" } else { "FAIL" },
        rate * 100.0,
        min_pass * 100.0
    ));
    Ok(i32::from(!pass))
}

/// `qdev evals trigger …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let command = a.pos("command").unwrap_or_default();
    if !["validate", "plan", "run", "score"].contains(&command) {
        return Err(QErr::usage(format!(
            "qdev evals trigger: argument command: invalid choice: '{command}' (choose from 'validate', 'plan', \
             'run', 'score')"
        )));
    }
    let min_pass = match a.value("min-pass") {
        None => 0.8,
        Some(v) => text::py_float(v).ok_or_else(|| {
            QErr::usage(format!("qdev evals trigger: argument --min-pass: invalid float value: '{v}'"))
        })?,
    };
    let o = Options {
        a: &a,
        root: repo_lib::repo_root(a.value("root")),
        config: a.value("config").unwrap_or("all"),
        runs: a.int("runs").unwrap_or(3),
        min_pass,
    };
    match command {
        "validate" => {
            let (errors, summary) = validate(&o.root)?;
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
        "plan" => cmd_plan(&o),
        "run" => cmd_run(&o),
        _ => {
            let Some(results) = a.pos("results").filter(|r| !r.is_empty()) else {
                return refuse("score needs a results file");
            };
            match read_results(Path::new(results)) {
                Ok(report) => score(&report, o.min_pass),
                Err(_) => refuse(&format!("cannot read {results}")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_reading() {
        let hit = "{\"type\":\"system\"}\n{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\
                   \"name\":\"Skill\",\"input\":{\"skill\":\"q-design:web\"}}]}}\nnot json";
        assert_eq!(skills_called(hit), ["q-design:web"]);
        let other = "{\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Read\",\"input\":{}},\
                     {\"type\":\"tool_use\",\"name\":\"Skill\",\"input\":{\"command\":\"/q-kb:search\"}}]}}";
        assert_eq!(skills_called(other), ["q-kb:search"]);
        assert!(run_valid("{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false}"));
        assert!(run_valid("{\"type\":\"result\",\"subtype\":\"error_max_turns\",\"is_error\":true}"));
        assert!(!run_valid("{\"type\":\"result\",\"subtype\":\"error_during_execution\",\"is_error\":true}"));
        assert!(!run_valid(""));
        assert!(!run_valid("{\"type\":\"system\",\"subtype\":\"init\"}"));
        assert!(is_skill("q-design:web", "q-design", "web"));
        assert!(!is_skill("web", "q-design", "web"));
        assert!(!is_skill("q-design:print", "q-design", "web"));
        assert_eq!((commas(0), commas(-1234567), commas(144_000)), ("0".into(), "-1,234,567".into(), "144,000".into()));
    }
}
