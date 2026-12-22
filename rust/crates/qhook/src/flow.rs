//! Port of plugins/q-flow/hooks/ (RS-05): flow_clearguard.py @068a19a9756e, flow_context.py, flow_donewatch.py,
//! flow_turnlog.py and their flow_common.py.
//!
//! `flow-clearguard` (PreToolUse): the desktop app's clear tool may clear only the session that calls it; off by default,
//! fail closed once the config file is there. `flow-context` (UserPromptSubmit): one line when the context grows large.
//! `flow-donewatch` (Stop, multi mode): a [DONE] / [BLOCKED] report for LEAD must be sent with a tool. `flow-turnlog`:
//! turn times for the process log, prints nothing. Writes only `.workflow/local/hook-state.json` and the turn log, never
//! through a link; never prints or stores the prompt. Any error = no output, exit 0.

use crate::kb::{clip, first_time};
use crate::router::{self, jget, py_str};
use qlib::err::QErr;
use qlib::i18n::{Folder, Strings};
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::re::{Re, StaticRe};
use qlib::time::Clock;
use qlib::{config, fs as qfs, kbcfg, lock, obj, out, re_static, text};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type Obj = Map<String, Value>;

const I18N: &[(&str, &str)] = &[
    ("vi", include_str!("data/flow-i18n/vi.json")),
    ("en", include_str!("data/flow-i18n/en.json")),
    ("ja", include_str!("data/flow-i18n/ja.json")),
];
const CONFIG_FILE: &str = ".workflow/workflow.config.json";
const LIMIT_NOTE: usize = 160;
const LIMIT_BLOCK: usize = 300;
const WARN_TOKENS: i64 = 200_000;
const STRONG_TOKENS: i64 = 500_000;
const CONTEXT_TAIL: u64 = 262_144;
/// The turn must start inside the tail, else silent.
const DONE_TAIL: u64 = 4 * 1024 * 1024;
const DEADLINE: Duration = Duration::from_secs(2);
const LEAD_ROLE: &str = "LEAD";
const LOG_EVENTS: [&str; 4] = ["SessionStart", "UserPromptSubmit", "Stop", "SubagentStop"];
const PROCESS_LOG: &str = ".workflow/log";
/// A day file larger than this is not appended to.
const MAX_FILE: u64 = 16 * 1024 * 1024;
const DENY_FALLBACK: &str =
    r#"Clear only works on this session (session_id "self"); clearing another session is blocked (clearguard)."#;

re_static!(REPORT, r"\[(DONE|BLOCKED)(\]|\s|·)");

/// Static patterns of this module, for the `force_all` test (R-3).
pub fn statics() -> [&'static StaticRe; 1] {
    [&REPORT]
}

// ---------------------------------------------------------------- flow_common.py

fn is_true(v: &Value) -> bool {
    v.as_bool() == Some(true)
}

/// `--root <dir>` (tests) > `$CLAUDE_PROJECT_DIR` > the hook's cwd > the current folder, the last three looked up
/// upwards: the first folder that holds the config file.
fn project_root(argv: &[String], data: Option<&Obj>) -> Option<PathBuf> {
    let has_config = |d: &Path| d.join(CONFIG_FILE).is_file();
    if let Some(root) = argv.iter().position(|a| a == "--root").and_then(|i| argv.get(i + 1)) {
        return Some(qfs::abspath(Path::new(root))).filter(|r| has_config(r));
    }
    let cwd = data.and_then(|d| d.get("cwd")).and_then(Value::as_str).filter(|c| !c.is_empty()).map(PathBuf::from);
    let starts = [router::env("CLAUDE_PROJECT_DIR").map(PathBuf::from), cwd, std::env::current_dir().ok()];
    starts.into_iter().flatten().filter(|s| s.is_dir()).find_map(|s| {
        let start = qfs::abspath(&s);
        start.ancestors().find(|d| has_config(d)).map(Path::to_path_buf)
    })
}

struct Project {
    root: PathBuf,
    cfg: Obj,
}

impl Project {
    fn open(argv: &[String], data: &Obj) -> Option<Project> {
        let root = project_root(argv, Some(data))?;
        Some(Project { cfg: load(&root), root })
    }

    /// One settings group; a missing or odd one is empty (each reader knows its defaults).
    fn group(&self, key: &str) -> &Value {
        self.cfg.get(key).unwrap_or(&Value::Null)
    }

    /// Several sessions: mode multi (schema 3) or the old value team (schema 1 / 2; drop at the next MAJOR).
    fn is_multi(&self) -> bool {
        self.cfg.get("mode").and_then(Value::as_str).is_some_and(|m| ["multi", "team"].contains(&m))
    }
}

/// Merged flow configuration; the common keys come from the file, then `.qkit.json`, then the defaults.
fn load(root: &Path) -> Obj {
    let cfg = config::load(root, Some(CONFIG_FILE), &Map::new(), &[], config::COMMON_FILE);
    let old = cfg.source("mode") == Some("default") && cfg.get("schema").is_some_and(|v| py_str(Some(v)) == "1");
    let mut values = cfg.values;
    if old {
        values.insert("mode".into(), Value::from("multi")); // a schema 1 file without mode was a team project
    }
    values
}

/// A whole number above 0, else None.
fn number(v: &Value) -> Option<i64> {
    v.as_i64().filter(|n| *n > 0)
}

fn strings(cfg: &Obj, prompt: Option<&str>) -> Strings {
    let language = cfg.get("language").and_then(Value::as_str);
    Strings::new(vec![Folder::Embedded(I18N)], &config::resolve_language(language, prompt))
}

/// `^[A-Za-z0-9_-]{1,80}$`; Python's `$` also accepts one newline at the end.
fn session_id(data: &Obj) -> Option<&str> {
    let sid = data.get("session_id").and_then(Value::as_str)?;
    let body = sid.strip_suffix('\n').unwrap_or(sid);
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    ((1..=80).contains(&body.len()) && body.chars().all(plain)).then_some(sid)
}

fn transcript(data: &Obj) -> Option<&str> {
    let path = data.get("transcript_path").and_then(Value::as_str)?;
    (path.to_lowercase().ends_with(".jsonl") && Path::new(path).is_file()).then_some(path)
}

fn print(payload: &Value) {
    out::text(&pyjson::dumps(payload, Opts::utf8()));
}

// ---------------------------------------------------------------- flow-clearguard

/// clearguard.enabled is true, or the config file is there but is no readable JSON object (fail closed).
fn guard_enabled(root: &Path) -> bool {
    match pyjson::load_file_sig(&root.join(CONFIG_FILE)) {
        Ok(cfg @ Value::Object(_)) => is_true(jget(&cfg, &["clearguard", "enabled"])),
        _ => true,
    }
}

/// True = pass. Another tool passes; the clear tool only with the exact session id "self".
fn clear_allowed(data: Option<&Obj>) -> bool {
    let tool = data.and_then(|d| d.get("tool_name")).and_then(Value::as_str).unwrap_or("");
    let target = data.and_then(|d| d.get("tool_input")).map_or(&Value::Null, |i| jget(i, &["session_id"]));
    !tool.is_empty() && !tool.ends_with("clear_session") || !tool.is_empty() && target.as_str() == Some("self")
}

fn clearguard(argv: &[String]) -> Option<()> {
    let data = router::read_input();
    let root = project_root(argv, data.as_ref())?;
    if !guard_enabled(&root) || clear_allowed(data.as_ref()) {
        return None;
    }
    let line = clip(&strings(&load(&root), None).t("flow.clearguard.deny", &[]), LIMIT_NOTE);
    let line = if line.is_empty() { DENY_FALLBACK } else { line.as_str() };
    let inner = obj! {"hookEventName" => "PreToolUse", "permissionDecision" => "deny", "permissionDecisionReason" => line};
    print(&obj! {"hookSpecificOutput" => inner});
    Some(())
}

// ---------------------------------------------------------------- flow-context

/// Context size of the last main-chain assistant turn; None when unknown or compacted after it.
fn context_tokens(path: &str) -> Option<i64> {
    let (buf, cut) = router::read_tail(path, CONTEXT_TAIL)?;
    let lines: Vec<&[u8]> = buf.split(|b| *b == b'\n').skip(usize::from(cut)).collect();
    for line in lines.iter().rev() {
        let boundary = router::contains(line, b"compact_boundary");
        if !boundary && !(router::contains(line, b"\"usage\"") && router::contains(line, b"\"assistant\"")) {
            continue;
        }
        let Ok(entry) = pyjson::loads(&String::from_utf8_lossy(line)) else { continue };
        let is = |k: &str, want: &str| jget(&entry, &[k]).as_str() == Some(want);
        if boundary && is("type", "system") && is("subtype", "compact_boundary") {
            return None;
        }
        if !is("type", "assistant") || is_true(jget(&entry, &["isSidechain"])) {
            continue;
        }
        let usage = jget(&entry, &["message", "usage"]);
        let keys = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"];
        let total: i64 = keys.iter().filter_map(|k| number(jget(usage, &[k]))).fold(0, i64::saturating_add);
        if total > 0 {
            return Some(total); // a synthetic entry carries zeros: keep looking
        }
    }
    None
}

/// (warn, strong) in tokens: window_tokens * percent / 100 when both are set, else the *_tokens values.
fn limits(ctx: &Value) -> (i64, i64) {
    let window = number(jget(ctx, &["window_tokens"]));
    let level = |name: &str, default: i64| {
        let percent = number(jget(ctx, &[&format!("{name}_percent")])).filter(|p| *p <= 100);
        match (window, percent) {
            (Some(w), Some(p)) => w.saturating_mul(p) / 100,
            _ => number(jget(ctx, &[&format!("{name}_tokens")])).unwrap_or(default),
        }
    };
    let warn = level("warn", WARN_TOKENS);
    (warn, level("strong", STRONG_TOKENS).max(warn))
}

fn context(argv: &[String]) -> Option<()> {
    const EVENT: &str = "UserPromptSubmit";
    let data = router::read_input().unwrap_or_default();
    if !matches!(data.get("hook_event_name"), None | Some(Value::Null)) && data.get("hook_event_name")? != EVENT {
        return None;
    }
    let p = Project::open(argv, &data)?;
    let ctx = p.group("context");
    if jget(ctx, &["enabled"]).as_bool() == Some(false) {
        return None;
    }
    let (warn, strong) = limits(ctx);
    let total = context_tokens(transcript(&data)?).filter(|t| *t >= warn)?;
    let (level, limit) = if total >= strong { ("strong", strong) } else { ("warn", warn) };
    let state = kbcfg::inside(&p.root, ".workflow/local/hook-state.json");
    if !first_time(state, session_id(&data)?, &format!("context.{level}"), true) {
        return None;
    }
    let key = format!("flow.context.{level}{}", if p.is_multi() { "_team" } else { "" });
    let (tokens, limit) = ((total / 1000).to_string(), (limit / 1000).to_string());
    let prompt = data.get("prompt").and_then(Value::as_str);
    let line = clip(&strings(&p.cfg, prompt).t(&key, &[("tokens", &tokens), ("limit", &limit)]), LIMIT_NOTE);
    if !line.is_empty() {
        print(&obj! {"hookSpecificOutput" => obj! {"hookEventName" => EVENT, "additionalContext" => line}});
    }
    Some(())
}

// ---------------------------------------------------------------- flow-donewatch

/// The LEAD session of team.roles.LEAD (schema 2). Schema 3 has no such key: only the role name counts.
struct Lead {
    id: String,
    title: String,
}

impl Lead {
    fn of(cfg: &Obj) -> Lead {
        let lead = cfg.get("team").map_or(&Value::Null, |t| jget(t, &["roles", LEAD_ROLE]));
        let field = |k: &str| text::strip(jget(lead, &[k]).as_str().unwrap_or("")).to_owned();
        Lead { id: field("session_id"), title: field("session_title") }
    }

    /// True when a recipient names LEAD: its id, its title or the role name.
    fn is_named_by(&self, value: &Value) -> bool {
        let value = text::strip(value.as_str().unwrap_or(""));
        let starts = |n: &str| !n.is_empty() && value.strip_prefix(n).is_some_and(|r| r.is_empty() || r.starts_with(' '));
        !self.id.is_empty() && value.contains(&self.id) || starts(&self.title) || starts(LEAD_ROLE)
    }

    fn is_session(&self, title: &str) -> bool {
        title == LEAD_ROLE || !self.title.is_empty() && title.to_lowercase() == self.title.to_lowercase()
    }

    /// True when the reply is a [DONE] / [BLOCKED] report addressed to LEAD.
    fn is_reported_in(&self, reply: &str) -> bool {
        let to = |name: &&str| {
            let pattern = format!(r"(→|->)\s*{}(?![\w-])", qlib::re::escape(name));
            !name.is_empty() && Re::new(&pattern, 0).is_ok_and(|r| r.is_match(reply))
        };
        REPORT.get().is_some_and(|r| r.is_match(reply)) && [self.title.as_str(), LEAD_ROLE, &self.id].iter().any(to)
    }
}

fn blocks(entry: &Value) -> Vec<Value> {
    match jget(entry, &["message", "content"]) {
        Value::String(s) => vec![obj! {"type" => "text", "text" => s.as_str()}],
        Value::Array(a) => a.iter().filter(|b| b.is_object()).cloned().collect(),
        _ => Vec::new(),
    }
}

fn has_type(v: &Value, want: &str) -> bool {
    jget(v, &["type"]).as_str() == Some(want)
}

/// A user entry that starts a turn: text, not a tool result, meta line, side chain or compact summary.
fn is_prompt(entry: &Value) -> bool {
    let items = blocks(entry);
    has_type(entry, "user")
        && !["isSidechain", "isMeta", "isCompactSummary"].iter().any(|k| is_true(jget(entry, &[k])))
        && !items.iter().any(|b| has_type(b, "tool_result"))
        && items.iter().any(|b| has_type(b, "text") && jget(b, &["text"]).is_string())
}

fn session_title(entries: &[Value]) -> &str {
    let title = |e: &'_ Value, kind: &str, key: &str| has_type(e, kind) && jget(e, &[key]).is_string();
    let found = entries.iter().rev().find_map(|e| {
        let key = [("custom-title", "customTitle"), ("agent-name", "agentName")].into_iter().find(|(t, k)| title(e, t, k))?.1;
        e.get(key).and_then(Value::as_str)
    });
    text::strip(found.unwrap_or(""))
}

fn is_send(name: &str) -> bool {
    name == "SendMessage" || name.starts_with("mcp__") && name.ends_with("send_message")
}

fn result_ok(block: &Value) -> bool {
    let body = match jget(block, &["content"]) {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|x| jget(x, &["text"]).as_str()).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    };
    let body = body.replace(' ', "");
    !is_true(jget(block, &["is_error"])) && !body.contains(r#""success":false"#) && !body.contains(r#"\"success\":false"#)
}

/// Index of the entry that starts the last turn of the main chain. Newer transcripts mark user entries with
/// turnPosition {turnIndex}: the first entry of the last turnIndex. Older ones: the last prompt entry.
fn turn_start(entries: &[Value]) -> Option<usize> {
    let turn = |e: &Value| {
        let main = has_type(e, "user") && !is_true(jget(e, &["isSidechain"]));
        jget(e, &["turnPosition", "turnIndex"]).as_i64().filter(|_| main)
    };
    match entries.iter().rev().find_map(turn) {
        Some(last) => entries.iter().position(|e| turn(e) == Some(last)),
        None => entries.iter().rposition(is_prompt),
    }
}

/// (sent to LEAD, final reply text) of the last turn; None when its start is not in the tail.
fn last_turn(entries: &[Value], lead: &Lead) -> Option<(bool, String)> {
    let start = turn_start(entries)?;
    let (mut sends, mut sent, mut last) = (Vec::new(), false, Vec::new());
    for entry in entries.iter().skip(start + 1).filter(|e| !is_true(jget(e, &["isSidechain"]))) {
        let (assistant, user) = (has_type(entry, "assistant"), has_type(entry, "user"));
        for block in blocks(entry) {
            if assistant && has_type(&block, "tool_use") {
                last.clear(); // the text after the last tool call is the final text
                let to_lead = ["to", "recipient", "session_id"].iter().any(|k| lead.is_named_by(jget(&block, &["input", k])));
                if to_lead && is_send(jget(&block, &["name"]).as_str().unwrap_or("")) {
                    sends.push(jget(&block, &["id"]).clone());
                }
            } else if assistant && has_type(&block, "text") {
                last.extend(jget(&block, &["text"]).as_str().map(str::to_owned));
            } else if user && has_type(&block, "tool_result") {
                sent |= sends.contains(jget(&block, &["tool_use_id"])) && result_ok(&block);
            }
        }
    }
    Some((sent, last.join("\n")))
}

fn donewatch(argv: &[String]) -> Option<()> {
    let start = Instant::now();
    let in_time = || (start.elapsed() <= DEADLINE).then_some(());
    let data = router::read_input()?;
    if data.get("hook_event_name")? != "Stop" || data.get("stop_hook_active").is_some_and(is_true) {
        return None; // never blocks twice
    }
    let p = Project::open(argv, &data)?;
    if !p.is_multi() || !is_true(jget(p.group("donewatch"), &["enabled"])) {
        return None;
    }
    let path = transcript(&data)?;
    let lead = Lead::of(&p.cfg);
    let (buf, cut) = router::read_tail(path, DONE_TAIL)?;
    let lines = buf.split(|b| *b == b'\n').skip(usize::from(cut));
    let parsed = lines.filter_map(|l| pyjson::loads(text::strip(&String::from_utf8_lossy(l))).ok());
    let entries: Vec<Value> = parsed.filter(Value::is_object).collect();
    in_time()?;
    let title = session_title(&entries);
    if title.is_empty() || lead.is_session(title) {
        return None; // no title (cannot tell the role) or LEAD itself
    }
    let (sent, mut reply) = last_turn(&entries, &lead)?;
    // newer Claude Code passes the final reply itself
    if let Some(last) = data.get("last_assistant_message").and_then(Value::as_str).filter(|l| !text::strip(l).is_empty()) {
        reply = last.to_owned();
    }
    if sent || !lead.is_reported_in(&reply) {
        return None;
    }
    in_time()?;
    let target = [lead.id.as_str(), &lead.title].into_iter().find(|s| !s.is_empty()).unwrap_or(LEAD_ROLE);
    let line = strings(&p.cfg, Some(&reply)).t("flow.donewatch.block", &[("lead", target)]);
    print(&obj! {"decision" => "block", "reason" => clip(&line, LIMIT_BLOCK)});
    Some(())
}

// ---------------------------------------------------------------- flow-turnlog

/// Append one line; a lock keeps parallel sessions from mixing lines (at most 50 tries of 10 ms, then without it).
fn append(path: &Path, line: &str) -> Option<()> {
    let folder = path.parent()?;
    std::fs::create_dir_all(folder).ok()?;
    if qfs::is_link(path) || qfs::is_link(folder) || std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_FILE) {
        return None;
    }
    for _ in 0..50 {
        if let Some(mut held) = lock::FileLock::try_acquire(path).ok()? {
            return std::io::Write::write_all(held.file(), line.as_bytes()).ok();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    qfs::append_text_lf(path, line).ok()
}

fn turnlog(argv: &[String]) -> Option<()> {
    let data = router::read_input()?;
    let event = data.get("hook_event_name").and_then(Value::as_str).filter(|e| LOG_EVENTS.contains(e))?;
    let p = Project::open(argv, &data)?;
    if !is_true(jget(p.group("turnlog"), &["enabled"])) {
        return None;
    }
    let clock = Clock::system();
    let folder = jget(p.group("paths"), &["process_log"]).as_str().filter(|s| !text::strip(s).is_empty());
    let folder = folder.unwrap_or(PROCESS_LOG).replace('\\', "/");
    let folder = text::strip(&folder).trim_matches('/');
    let path = kbcfg::inside(&p.root, &format!("{folder}/turns/{}.jsonl", clock.today_iso()))?;
    let at = qlib::time::strftime_local(&clock, "%Y-%m-%dT%H:%M:%S").ok()?;
    let line = obj! {"at" => at, "event" => event, "session_id" => session_id(&data)};
    append(&path, &(pyjson::dumps(&line, Opts::default().compact()) + "\n"))
}

/// `cmd` = the command words after `q`. A hook prints one complete output or nothing and exits 0 (C-EXIT-2).
pub fn run(cmd: &str, argv: &[String]) -> Result<i32, QErr> {
    let _silent = match cmd {
        "hook flow-clearguard" => clearguard(argv),
        "hook flow-context" => context(argv),
        "hook flow-donewatch" => donewatch(argv),
        _ => turnlog(argv),
    };
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statics_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }
}
