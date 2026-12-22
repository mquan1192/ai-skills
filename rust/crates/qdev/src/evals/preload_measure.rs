//! Port of tools/evals/preload_measure.py: what a set of plugins puts into every session, measured offline
//! (no Claude, no network). Also holds the small helpers the other eval commands share.

use crate::repo_lib::{self, Scalar};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{obj, out, text};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const EVENTS: [&str; 2] = ["SessionStart", "UserPromptSubmit"];

static OPTS: &[Opt] = &[
    Opt::value("root"),
    Opt::value("config"),
    Opt::append("plugin-dir"),
    Opt::value("project"),
    Opt::value("budget"),
    Opt::value("json"),
];
static SPEC: Spec = Spec::new("qdev evals preload-measure", OPTS, &[]);

// ---------------------------------------------------------------- shared by the eval commands

/// One child run: `subprocess.run(argv, cwd=…, timeout=…)` with both pipes read.
pub(crate) struct Run<'a> {
    pub cwd: &'a Path,
    pub env: &'a [(&'a str, String)],
    /// `input=`; `None` = no stdin.
    pub stdin: Option<Vec<u8>>,
    pub timeout: Duration,
    /// `stderr=STDOUT`; otherwise stderr is read and dropped.
    pub merge: bool,
}

/// `Ok(Some((exit code, stdout)))`, or `Ok(None)` when the time limit passed (`TimeoutExpired`).
///
/// Not `qlib::proc::run`: that one joins the pipe readers after it kills the child, so a grandchild that keeps a
/// pipe open would hold the command past its time limit. Here the readers are left behind.
pub(crate) fn run_child<S: AsRef<std::ffi::OsStr>>(
    program: &Path,
    argv: &[S],
    r: Run<'_>,
) -> Result<Option<(i32, Vec<u8>)>, QErr> {
    let mut c = Command::new(program);
    c.args(argv).current_dir(r.cwd).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.stdin(if r.stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    for (k, v) in r.env {
        c.env(k, v);
    }
    let deadline = Instant::now().checked_add(r.timeout);
    let mut child = c.spawn().map_err(|e| QErr::failed(format!("cannot start {}: {e}", program.display())))?;
    if let (Some(data), Some(mut sin)) = (r.stdin, child.stdin.take()) {
        std::thread::spawn(move || {
            let _ = sin.write_all(&data); // a child that exits early closes the pipe: not an error
        });
    }
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let pipes: [(Option<Box<dyn Read + Send>>, bool); 2] = [
        (child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), true),
        (child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>), r.merge),
    ];
    for (pipe, keep) in pipes {
        let Some(mut pipe) = pipe else { continue };
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut block = [0u8; 8192];
            while let Ok(n) = pipe.read(&mut block) {
                if n == 0 || (keep && tx.send(block.get(..n).unwrap_or_default().to_vec()).is_err()) {
                    break;
                }
            }
        });
    }
    drop(tx);
    let mut got = Vec::new();
    let mut open = true;
    let mut status = None;
    loop {
        if open {
            match rx.recv_timeout(Duration::from_millis(5)) {
                Ok(block) => got.extend_from_slice(&block),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => open = false,
            }
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
        if status.is_none() {
            status = child.try_wait()?;
        }
        if let (false, Some(st)) = (open, status) {
            return Ok(Some((exit_code(st), got)));
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
    }
}

/// `proc.returncode`: the exit code, or minus the signal number.
fn exit_code(st: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(sig) = std::os::unix::process::ExitStatusExt::signal(&st) {
        return -sig;
    }
    st.code().unwrap_or(-1)
}

/// `"%s" % value`.
pub(crate) fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => pyjson::repr(other),
    }
}

/// `repr` of a list of strings.
pub(crate) fn str_list<S: AsRef<str>>(items: &[S]) -> String {
    format!("[{}]", items.iter().map(|s| text::repr(s.as_ref())).collect::<Vec<_>>().join(", "))
}

/// The value of `data[key]`; `Err` when the key is missing.
pub(crate) fn field<'a>(data: &'a Value, key: &str) -> Result<&'a Value, QErr> {
    data.get(key).ok_or_else(|| QErr::failed(format!("KeyError: {}", text::repr(key))))
}

pub(crate) fn str_field<'a>(data: &'a Value, key: &str) -> Result<&'a str, QErr> {
    field(data, key)?.as_str().ok_or_else(|| QErr::failed(format!("TypeError: {key} must be a string")))
}

pub(crate) fn list<'a>(data: &'a Value, key: &str) -> &'a [Value] {
    data.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// `[(name, plugins)]` of tools/evals/smoke-configs.json, in file order (a later name wins).
pub(crate) fn load_configs(root: &Path) -> Result<Vec<(String, Vec<String>)>, QErr> {
    let data = repo_lib::read_json(&root.join("tools").join("evals").join("smoke-configs.json"))?;
    let all = field(&data, "configs")?.as_array().ok_or_else(|| QErr::failed("TypeError: configs must be a list"))?;
    let mut configs: Vec<(String, Vec<String>)> = Vec::new();
    for c in all {
        let name = str_field(c, "name")?.to_owned();
        let plugins = field(c, "plugins")?
            .as_array()
            .ok_or_else(|| QErr::failed("TypeError: plugins must be a list"))?
            .iter()
            .map(py_str)
            .collect();
        match configs.iter_mut().find(|(n, _)| *n == name) {
            Some(old) => old.1 = plugins,
            None => configs.push((name, plugins)),
        }
    }
    Ok(configs)
}

/// `plugins/<p>/tests/smoke/smoke.json`, or an empty object.
pub(crate) fn load_spec(folder: &Path) -> Result<Value, QErr> {
    let path = folder.join("tests").join("smoke").join("smoke.json");
    if path.is_file() { repo_lib::read_json(&path) } else { Ok(obj!()) }
}

pub(crate) fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

// ---------------------------------------------------------------- the measure

fn find_bash() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("AI_SKILLS_BASH").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(v));
    }
    if !cfg!(windows) {
        return qlib::proc::which("bash");
    }
    // Git Bash, never the WSL launcher in System32
    let mut found = Vec::new();
    if let Some(git) = qlib::proc::which("git")
        && let Some(base) = qlib::fs::realpath(&git).parent().and_then(Path::parent)
    {
        found.push(base.join("bin").join("bash.exe"));
        found.push(base.join("usr").join("bin").join("bash.exe"));
    }
    for var in ["ProgramFiles", "ProgramW6432"] {
        if let Some(folder) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            found.push(PathBuf::from(folder).join("Git").join("bin").join("bash.exe"));
        }
    }
    found.into_iter().find(|p| p.is_file())
}

struct Plugin {
    name: String,
    folder: PathBuf,
}

/// Rows of the static part, and the sums (descriptions, manual-only, rules).
fn static_part(plugins: &[Plugin], budget: &Value) -> Result<(Vec<Value>, [usize; 3]), QErr> {
    let patterns: Vec<String> = field(field(budget, "rules")?, "files")?
        .as_array()
        .map_or_else(Vec::new, |a| a.iter().map(py_str).collect());
    let mut rows = Vec::new();
    let mut total = [0usize; 3];
    for p in plugins {
        let (mut model, mut manual) = (0, 0);
        let mut skills = Vec::new();
        for (skill, folder) in repo_lib::skill_dirs(&p.folder) {
            let source = repo_lib::read_text(&folder.join("SKILL.md"))?;
            let data = repo_lib::split_frontmatter(&source).map(|(d, _)| d).unwrap_or_default();
            let get = |key: &str| data.iter().find(|(k, _)| k == key).map(|(_, v)| v);
            let desc = match get("description") {
                Some(Scalar::Str(s)) => text::len(s),
                Some(Scalar::Bool(true)) => 4, // str(True)
                _ => 0,
            };
            let is_manual = get("disable-model-invocation") == Some(&Scalar::Bool(true));
            if is_manual {
                manual += desc;
            } else {
                model += desc;
            }
            skills.push(obj! {"skill" => skill, "chars" => desc, "manual" => is_manual});
        }
        let mut rules = 0;
        for rel in repo_lib::walk_files(&p.folder) {
            if patterns.iter().any(|pat| qlib::glob::fnmatch(&rel, pat)) {
                rules += text::len(&repo_lib::read_text(&p.folder.join(&rel))?);
            }
        }
        total = [total[0] + model, total[1] + manual, total[2] + rules];
        rows.push(obj! {"plugin" => p.name.clone(), "description_chars" => model,
                        "manual_description_chars" => manual, "rule_chars" => rules, "skills" => skills});
    }
    Ok((rows, total))
}

/// `(event, command)` of every command hook for SessionStart and UserPromptSubmit.
fn hook_commands(folder: &Path) -> Result<Vec<(&'static str, String)>, QErr> {
    let path = folder.join("hooks").join("hooks.json");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let data = repo_lib::read_json(&path)?;
    let mut found = Vec::new();
    for event in EVENTS {
        for group in data.get("hooks").map_or(&[][..], |h| list(h, event)) {
            for hook in list(group, "hooks") {
                let command = hook.get("command").and_then(Value::as_str).unwrap_or_default();
                if hook.get("type").and_then(Value::as_str) == Some("command") && !command.is_empty() {
                    found.push((event, command.to_owned()));
                }
            }
        }
    }
    Ok(found)
}

/// The last word of the command. A command for both shells (`<sh part> #> <PowerShell part>`, see the hooks.json of
/// q-core) is read up to its `#>`, without the closing `exit 0`.
fn hook_name(command: &str) -> String {
    let sh = command.split(" #> ").next().unwrap_or(command);
    let sh = sh.strip_suffix("; exit 0").unwrap_or(sh);
    sh.split_whitespace().next_back().unwrap_or_default().trim_matches('"').to_owned()
}

/// The text a hook adds: its stdout, or hookSpecificOutput.additionalContext when stdout is JSON.
fn context_text(stdout: &str) -> String {
    let trimmed = text::strip(stdout);
    if trimmed.starts_with('{')
        && let Ok(data @ Value::Object(_)) = pyjson::loads(trimmed)
    {
        let extra = data.get("hookSpecificOutput").and_then(|h| h.get("additionalContext"));
        return extra.filter(|v| pyjson::truthy(v)).map_or_else(String::new, |v| text::strip(&py_str(v)).to_owned());
    }
    trimmed.to_owned()
}

fn fake_transcript(project: &Path, tokens: Option<&Value>) -> Result<PathBuf, QErr> {
    let path = project.join(format!(".measure-transcript-{}.jsonl", qlib::rand::token_hex(4)?));
    let mut body = String::new();
    if let Some(t) = tokens.filter(|t| pyjson::truthy(t)) {
        let n = t.as_i64().or_else(|| t.as_f64().map(|f| f as i64)).or_else(|| t.as_str().and_then(text::py_int));
        let n = n.ok_or_else(|| QErr::failed("ValueError: transcript_tokens must be a number"))?;
        let usage = obj! {"input_tokens" => n, "cache_read_input_tokens" => 0,
                          "cache_creation_input_tokens" => 0, "output_tokens" => 1};
        let line = obj! {"type" => "assistant", "isSidechain" => false,
                         "message" => obj!{"role" => "assistant", "usage" => usage}};
        body = pyjson::dumps(&line, pyjson::Opts::default()) + "\n";
    }
    qlib::fs::write_text_lf(&path, &body)?;
    Ok(path)
}

struct HookRow {
    plugin: String,
    event: &'static str,
    hook: String,
    case: String,
    chars: usize,
    limit: usize,
    ok: bool,
    why: String,
}

struct Case<'a> {
    label: String,
    session: String,
    fields: (&'static str, String),
    tokens: Option<&'a Value>,
    expect: String,
}

fn session_id() -> Result<String, QErr> {
    Ok(format!("measure-{}", qlib::rand::token_hex(6)?))
}

fn hook_part(plugins: &[Plugin], project: &Path, bash: &Path) -> Result<(Vec<HookRow>, Vec<String>), QErr> {
    let (mut rows, mut problems) = (Vec::new(), Vec::new());
    for p in plugins {
        let mut root = path_str(&qlib::fs::abspath(&p.folder));
        if cfg!(windows) {
            root = root.replace('\\', "/");
        }
        let env = [("CLAUDE_PLUGIN_ROOT", root), ("CLAUDE_PROJECT_DIR", path_str(project))];
        for (event, command) in hook_commands(&p.folder)? {
            let session = session_id()?;
            let neutral = if event == "SessionStart" {
                (("source", "startup".to_owned()), "any")
            } else {
                (("prompt", "ok".to_owned()), "silent")
            };
            let mut cases = vec![Case {
                label: "neutral".to_owned(),
                session,
                fields: neutral.0,
                tokens: None,
                expect: neutral.1.to_owned(),
            }];
            let spec = load_spec(&p.folder)?;
            let probes = list(&spec, "hook_probes").iter().filter(|x| x.get("event").and_then(Value::as_str) == Some(event));
            for (i, probe) in probes.enumerate() {
                let session = session_id()?;
                let fields = if event == "UserPromptSubmit" {
                    ("prompt", py_str(field(probe, "prompt")?))
                } else {
                    ("source", probe.get("source").map_or_else(|| "startup".to_owned(), py_str))
                };
                let tokens = probe.get("transcript_tokens");
                cases.push(Case {
                    label: format!("probe{}", i + 1),
                    session: session.clone(),
                    fields: fields.clone(),
                    tokens,
                    expect: probe.get("expect").map_or_else(|| "any".to_owned(), py_str),
                });
                if event == "UserPromptSubmit" {
                    cases.push(Case { label: format!("repeat{}", i + 1), session, fields, tokens, expect: "silent".to_owned() });
                }
            }
            let script = hook_name(&command);
            for case in cases {
                let transcript = fake_transcript(project, case.tokens)?;
                let payload = obj! {case.fields.0 => case.fields.1, "hook_event_name" => event,
                                    "session_id" => case.session, "cwd" => path_str(project),
                                    "transcript_path" => path_str(&transcript)};
                let run = Run {
                    cwd: project,
                    env: &env,
                    stdin: Some(pyjson::dumps(&payload, pyjson::Opts::default()).into_bytes()),
                    timeout: Duration::from_secs(60),
                    merge: false,
                };
                let result = run_child(bash, &["-c", &command], run);
                let _ = std::fs::remove_file(&transcript);
                let (code, stdout) = match result? {
                    Some((c, o)) => (Some(c), o),
                    None => (None, Vec::new()),
                };
                let added = context_text(&String::from_utf8_lossy(&stdout));
                let chars = text::len(&added);
                let limit = if event == "SessionStart" { 200 } else { 160 };
                let mut ok = code == Some(0) && chars <= limit;
                let mut why = Vec::new();
                if code != Some(0) {
                    let shown = code.map_or_else(|| "None".to_owned(), |c| c.to_string());
                    why.push(format!("exit {shown} (a hook must always exit 0)"));
                }
                if chars > limit {
                    why.push(format!("{chars} characters > {limit}"));
                }
                if event == "SessionStart" && added.contains('\n') {
                    ok = false;
                    why.push("more than one line".to_owned());
                }
                if case.expect == "silent" && !added.is_empty() {
                    ok = false;
                    why.push("must print nothing in this case".to_owned());
                }
                if case.expect == "line" && added.is_empty() {
                    ok = false;
                    why.push("expected one line, got nothing".to_owned());
                }
                let why = why.join("; ");
                if !ok {
                    problems.push(format!("{} {event} {script} {}: {why}", p.name, case.label));
                }
                rows.push(HookRow {
                    plugin: p.name.clone(),
                    event,
                    hook: script.clone(),
                    case: case.label,
                    chars,
                    limit,
                    ok,
                    why,
                });
            }
        }
    }
    Ok((rows, problems))
}

/// `qdev evals preload-measure …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let root = repo_lib::repo_root(a.value("root"));
    let mut plugins = Vec::new();
    if let Some(config) = a.value("config").filter(|c| !c.is_empty()) {
        let configs = load_configs(&root)?;
        let Some((_, names)) = configs.iter().find(|(n, _)| n == config) else {
            out::err_line(&format!("preload_measure: unknown --config {}", text::repr(config)));
            return Ok(2);
        };
        plugins.extend(names.iter().map(|n| Plugin { name: n.clone(), folder: root.join("plugins").join(n) }));
    }
    for d in a.values("plugin-dir") {
        let folder = qlib::fs::abspath(Path::new(d));
        plugins.push(Plugin { name: repo_lib::plugin_name(&folder), folder });
    }
    if plugins.is_empty() {
        out::err_line("preload_measure: give --config or --plugin-dir");
        return Ok(2);
    }
    if let Some(p) = plugins.iter().find(|p| !p.folder.is_dir()) {
        out::err_line(&format!("preload_measure: no plugin folder {}", p.folder.display()));
        return Ok(2);
    }
    let budget_path = match a.value("budget").filter(|b| !b.is_empty()) {
        Some(b) => PathBuf::from(b),
        None => root.join("tools").join("budget.json"),
    };
    let budget = repo_lib::read_json(&budget_path)?;
    let mut problems = Vec::new();
    let (rows, [desc, manual, rules]) = static_part(&plugins, &budget)?;
    for r in &rows {
        let n = |k: &str| r.get(k).and_then(Value::as_u64).unwrap_or(0);
        out::line(&format!(
            "static {:<14} descriptions {:>5}  manual-only {:>5} (not added)  rules {:>4}",
            r.get("plugin").map_or_else(String::new, py_str),
            n("description_chars"),
            n("manual_description_chars"),
            n("rule_chars")
        ));
    }
    let cap = |key: &str| budget.get("always_on_all").and_then(|c| c.get(key));
    let over = |value: usize, max: Option<&Value>| max.and_then(Value::as_f64).is_some_and(|m| value as f64 > m);
    let (max_desc, max_rules) = (cap("max_description_chars"), cap("max_rule_chars"));
    if over(desc, max_desc) {
        problems.push(format!("descriptions {desc} > {} characters", max_desc.map_or_else(String::new, py_str)));
    }
    if over(rules, max_rules) {
        problems.push(format!("rules {rules} > {} characters", max_rules.map_or_else(String::new, py_str)));
    }
    out::line(&format!(
        "static total: descriptions {desc} / {}, rules {rules} / {}, manual-only {manual}",
        max_desc.map_or_else(|| "-".to_owned(), py_str),
        max_rules.map_or_else(|| "-".to_owned(), py_str)
    ));
    let mut hooks = Vec::new();
    let mut skipped: Option<String> = None;
    let mut has_hooks = false;
    let mut idle = Vec::new();
    for p in &plugins {
        let commands = hook_commands(&p.folder)?;
        has_hooks |= !commands.is_empty();
        let probes = load_spec(&p.folder)?;
        let probe_events = list(&probes, "hook_probes").iter().map(|x| x.get("event").and_then(Value::as_str));
        let count = probe_events.filter(|e| !commands.iter().any(|(event, _)| Some(*event) == *e)).count();
        if count > 0 {
            idle.push(format!("{}: {count} probe(s) of smoke.json not run, the plugin has no hook for them", p.name));
        }
    }
    if has_hooks {
        match find_bash() {
            None => {
                let why = "bash not found (Git Bash on Windows; set AI_SKILLS_BASH)".to_owned();
                if std::env::var("AI_SKILLS_REQUIRE_BASH").is_ok_and(|v| v == "1") {
                    problems.push(format!("hooks: {why} and AI_SKILLS_REQUIRE_BASH=1"));
                }
                skipped = Some(why);
            }
            Some(bash) => {
                let given = a.value("project").filter(|p| !p.is_empty()).map(|p| qlib::fs::abspath(Path::new(p)));
                let made = match given {
                    Some(_) => None,
                    None => Some(qlib::fs::temp_dir("preload-")?),
                };
                let project = given.or_else(|| made.clone()).unwrap_or_default();
                out::flush();
                let result = hook_part(&plugins, &project, &bash);
                if let Some(made) = made {
                    let _ = std::fs::remove_dir_all(made);
                }
                let (found, hook_problems) = result?;
                hooks = found;
                problems.extend(hook_problems);
            }
        }
    }
    for h in &hooks {
        let verdict = if h.ok { "ok".to_owned() } else { format!("FAIL {}", h.why) };
        out::line(&format!(
            "hook   {:<14} {:<16} {:<18} {:<8} {:>4} / {} {verdict}",
            h.plugin, h.event, h.hook, h.case, h.chars, h.limit
        ));
    }
    if let Some(s) = &skipped {
        out::line(&format!("[SKIP] hooks: {s}"));
    }
    for line in &idle {
        out::line(&format!("[SKIP] hooks: {line}"));
    }
    let session_start: usize = rows
        .iter()
        .map(|r| {
            let name = r.get("plugin").and_then(Value::as_str).unwrap_or_default();
            let mine = hooks.iter().filter(|h| h.plugin == name && h.event == "SessionStart");
            mine.map(|h| h.chars).max().unwrap_or(0)
        })
        .sum();
    out::line(&format!(
        "always loaded: {} characters (descriptions {desc} + rules {rules} + largest SessionStart text {session_start})",
        desc + rules + session_start
    ));
    for line in &problems {
        out::line(&format!("ERROR {line}"));
    }
    let verdict = if problems.is_empty() { "OK" } else { "FAIL" };
    out::line(&format!("preload_measure: {verdict} ({} plugin(s), {} hook run(s))", plugins.len(), hooks.len()));
    if let Some(path) = a.value("json").filter(|p| !p.is_empty()) {
        let hook_rows: Vec<Value> = hooks
            .iter()
            .map(|h| {
                obj! {"plugin" => h.plugin.clone(), "event" => h.event, "hook" => h.hook.clone(), "case" => h.case.clone(),
                      "chars" => h.chars, "limit" => h.limit, "ok" => h.ok, "why" => h.why.clone()}
            })
            .collect();
        let report = obj! {"plugins" => rows, "hooks" => hook_rows, "skipped" => skipped.map_or(Value::Null, Value::from),
                           "descriptions" => desc, "rules" => rules, "manual_only" => manual,
                           "session_start" => session_start, "result" => verdict, "problems" => problems.clone()};
        let body = pyjson::dumps(&report, pyjson::Opts::utf8().indent(1)) + "\n";
        qlib::fs::write_text_lf(Path::new(path), &body)?;
    }
    Ok(i32::from(!problems.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_names() {
        assert_eq!(hook_name("sh \"${CLAUDE_PLUGIN_ROOT}/hooks/probe.sh\""), "${CLAUDE_PLUGIN_ROOT}/hooks/probe.sh");
        let both = "echo \\' ' <#' >/dev/null; exec \"$f\" hook flow-agentlog #> | Out-Null; & $f hook flow-agentlog; exit 0";
        assert_eq!(hook_name(both), "flow-agentlog");
        let start = "echo; sh \"q-boot.sh\" --hook --then hook --plugin q-core; exit 0 #> | Out-Null; exit 0";
        assert_eq!(hook_name(start), "q-core");
    }
}
