//! Port of plugins/q-flow/hooks/: flow_clearguard.py @068a19a9756e, flow_context.py, flow_donewatch.py,
//! flow_turnlog.py and their flow_common.py.
//!
//! `flow-clearguard` (PreToolUse): the desktop app's clear tool may clear only the session that calls it; off by default,
//! fail closed once the config file is there. `flow-context` (UserPromptSubmit): one line when the context grows large.
//! `flow-donewatch` (Stop, multi mode): a [DONE] / [BLOCKED] report for LEAD must be sent with a tool. `flow-turnlog`:
//! turn times for the process log, prints nothing. `flow-agentlog` (SubagentStop, new in 4.0.0): one line per finished
//! sub-agent for `q flow ticket done`, prints nothing. Writes only `.workflow/local/` and the turn log, never through a
//! link; never prints or stores the prompt. Any error = no output, exit 0.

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
pub fn statics() -> [&'static StaticRe; 3] {
    [&REPORT, &SAID, &SKILL_NAME]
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

/// clearguard.enabled is true, or the config file is there but is no readable JSON object and q-flow is on (fail closed).
/// The hook sits in q-core, so it also runs in a project without q-flow: a broken file there blocks nothing.
fn guard_enabled(root: &Path) -> bool {
    match pyjson::load_file_sig(&root.join(CONFIG_FILE)) {
        Ok(cfg @ Value::Object(_)) => is_true(jget(&cfg, &["clearguard", "enabled"])),
        _ => router::enabled_plugins(root).contains("q-flow"),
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
    let prompt = data.get("prompt").and_then(Value::as_str);
    if prompt.is_some_and(|t| router::typed_text(t).is_none()) {
        return None; // the user did not start this turn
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

fn donewatch(argv: &[String], data: &Obj) -> Option<Value> {
    let start = Instant::now();
    let in_time = || (start.elapsed() <= DEADLINE).then_some(());
    if data.get("hook_event_name")? != "Stop" || data.get("stop_hook_active").is_some_and(is_true) {
        return None; // never holds the turn twice
    }
    let p = Project::open(argv, data)?;
    if !p.is_multi() || !is_true(jget(p.group("donewatch"), &["enabled"])) {
        return None;
    }
    let path = transcript(data)?;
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
    // feedback that lets the turn go on, not an error
    let inner = obj! {"hookEventName" => "Stop", "additionalContext" => clip(&line, LIMIT_BLOCK)};
    Some(obj! {"hookSpecificOutput" => inner})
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

/// `paths.process_log` as a folder of the project. An absolute path of either system (`/var/log`, `C:/log`, a share) is
/// refused on both, so that one config means the same place everywhere.
fn log_folder(value: &str) -> Option<String> {
    let folder = value.replace('\\', "/");
    let folder = text::strip(&folder);
    let drive = folder.as_bytes().get(1) == Some(&b':');
    (!folder.starts_with('/') && !drive).then(|| folder.trim_end_matches('/').to_owned())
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
    let folder = log_folder(folder.unwrap_or(PROCESS_LOG))?;
    let path = kbcfg::inside(&p.root, &format!("{folder}/turns/{}.jsonl", clock.today_iso()))?;
    let at = qlib::time::strftime_local(&clock, "%Y-%m-%dT%H:%M:%S").ok()?;
    let line = obj! {"at" => at, "event" => event, "session_id" => session_id(&data)};
    append(&path, &(pyjson::dumps(&line, Opts::default().compact()) + "\n"))
}

// ---------------------------------------------------------------- flow-agentlog

/// Lines kept in the log of finished sub-agents.
const KEEP_RUNS: usize = 200;

/// At most this much of a sub-agent's transcript is read, from the end.
const RUN_TAIL: u64 = 16 * 1024 * 1024;
const MAX_SKILLS: usize = 20;

re_static!(SAID, r"(?im)^[\s>*_-]*(?:skills opened|skill đã mở|開いたスキル)[*_]*\s*[:：](.*)$");
re_static!(SKILL_NAME, r"(?<![\w:-])[A-Za-z0-9_-]{1,40}:[A-Za-z0-9_-]{1,40}(?![\w:-])");

/// `plugin:skill` of a path to a `SKILL.md`; a skill outside a plugin has its own name only.
/// `…/q-code/skills/port/SKILL.md`, in the plugin cache with a version between: `…/q-code/4.1.0/skills/port/SKILL.md`.
fn skill_of_path(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let mut parts = path.strip_suffix("/SKILL.md")?.rsplit('/');
    let (skill, folder) = (parts.next()?, parts.next()?);
    if folder != "skills" {
        return None;
    }
    let version = |s: &&str| s.starts_with(|c: char| c.is_ascii_digit());
    let plugin = parts.find(|s| !version(s)).filter(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()));
    Some(plugin.map_or_else(|| skill.to_owned(), |p| format!("{p}:{skill}")))
}

/// The skill that one call of a tool opens: the Skill tool, or its file read whole (Read, `cat`).
fn skill_of_call(call: &Value) -> Option<String> {
    let input = |key: &str| jget(call, &["input", key]).as_str().unwrap_or("");
    match jget(call, &["name"]).as_str()? {
        "Skill" => Some(input("skill").trim_start_matches('/').to_owned()),
        "Read" => skill_of_path(input("file_path")),
        "Bash" | "PowerShell" => {
            let mut words = input("command").split([' ', '\n', ';', '|', '&']).map(|w| w.trim_matches(['"', '\'']));
            words.find(|w| ["cat", "Get-Content"].contains(w)).and_then(|_| words.find_map(skill_of_path))
        }
        _ => None,
    }
}

/// The skills a sub-agent opened, each once: from its transcript and the router's own record (`brought`), or, when the
/// transcript cannot be read, from the line `Skills opened: …` of its report (`report`: its own word, no proof). A call
/// that was refused opened nothing: Claude Code refuses the Skill tool for a skill that only the user may type.
fn skills_opened(data: &Obj, brought: Vec<String>) -> (Vec<String>, &'static str) {
    let mut found: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_');
        if (1..=80).contains(&name.len()) && name.chars().all(plain) && found.len() < MAX_SKILLS && !found.iter().any(|f| f == name)
        {
            found.push(name.to_owned());
        }
    };
    let path = data.get("agent_transcript_path").and_then(Value::as_str);
    let path = path.filter(|p| p.to_lowercase().ends_with(".jsonl") && Path::new(p).is_file());
    if let Some((buf, _)) = path.and_then(|p| router::read_tail(p, RUN_TAIL)) {
        // most lines are long tool results: only a line that names a skill or a failed call is parsed
        let has = |l: &[u8], what: &[u8]| l.windows(what.len()).any(|w| w == what);
        let named = |l: &&[u8]| has(l, b"\"Skill\"") || has(l, b"SKILL.md") || has(l, b"\"is_error\":true");
        let (mut calls, mut failed) = (Vec::new(), Vec::new());
        for line in buf.split(|b| *b == b'\n').filter(named) {
            let Ok(entry) = pyjson::loads(text::strip(&String::from_utf8_lossy(line))) else { continue };
            for block in blocks(&entry) {
                let id = |key: &str| jget(&block, &[key]).as_str().map(str::to_owned);
                if has_type(&entry, "assistant") && has_type(&block, "tool_use") {
                    calls.extend(skill_of_call(&block).map(|name| (id("id"), name)));
                } else if has_type(&block, "tool_result") && is_true(jget(&block, &["is_error"])) {
                    failed.extend(id("tool_use_id"));
                }
            }
        }
        calls.retain(|(id, _)| id.as_ref().is_none_or(|id| !failed.contains(id)));
        calls.iter().map(|(_, name)| name).chain(&brought).for_each(|name| add(name));
        return (found, "transcript");
    }
    let said = data.get("last_assistant_message").and_then(Value::as_str).unwrap_or("");
    if let (Some(line), Some(name)) = (SAID.get().and_then(|r| r.find_iter(said).pop()), SKILL_NAME.get()) {
        name.findall(line.group_str(1)).into_iter().for_each(&mut add);
    }
    (found, "report")
}

/// SubagentStop: note that a sub-agent really ran. `q flow ticket done` reads the file as the machine
/// evidence behind a `subagent:` label. One JSON line per stop, the last `KEEP_RUNS`; of the agent's text only the names
/// of the skills it opened are kept (`q flow skills --runs`).
fn agentlog(argv: &[String], data: &Obj) -> Option<()> {
    if data.get("hook_event_name")? != "SubagentStop" {
        return None;
    }
    let field = |k: &str| data.get(k).and_then(Value::as_str).filter(|s| !s.is_empty() && text::len(s) <= 1000);
    let agent = field("agent_id")?;
    let root = project_root(argv, Some(data))?;
    let path = kbcfg::inside(&root, ".workflow/local/agent-runs.jsonl")?;
    let at = Clock::system().now_utc().format("%Y-%m-%dT%H:%M:%S+00:00").to_string();
    let (skills, from) = skills_opened(data, router::brought(data));
    let line = obj! {
        "schema" => 1, "at" => at, "session_id" => session_id(data), "agent_id" => agent,
        "agent_type" => field("agent_type"), "transcript" => field("agent_transcript_path"),
        "skills" => skills, "skills_from" => from,
    };
    let folder = path.parent()?;
    std::fs::create_dir_all(folder).ok()?;
    if qfs::is_link(&path) || qfs::is_link(folder) {
        return None;
    }
    // two agents may stop at the same moment: read, add and write under one lock
    let guard = path.with_extension("lock");
    let end = Instant::now() + DEADLINE;
    let _held = loop {
        match lock::ExclFile::create(&guard, Some(Duration::from_secs(5))).ok()? {
            Some(l) => break l,
            None if Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
            None => return None,
        }
    };
    let old = std::fs::read(&path).unwrap_or_default();
    let old = String::from_utf8_lossy(&old);
    let old: Vec<&str> = old.lines().filter(|l| !l.is_empty()).collect();
    let mut body: String = old.iter().skip(old.len().saturating_sub(KEEP_RUNS - 1)).flat_map(|l| [*l, "\n"]).collect();
    body.push_str(&pyjson::dumps(&line, Opts::utf8().compact()));
    body.push('\n');
    qfs::atomic_write_with(&path, body.as_bytes(), ".runs-").ok()
}

/// `cmd` = the command words after `q`. A hook prints one complete output or nothing and exits 0.
pub fn run(cmd: &str, argv: &[String]) -> Result<i32, QErr> {
    let _silent = match cmd {
        "hook flow-clearguard" => clearguard(argv),
        "hook flow-agentlog" => router::read_input().and_then(|d| agentlog(argv, &d)),
        "hook flow-context" => context(argv),
        "hook flow-donewatch" => router::read_input().and_then(|d| donewatch(argv, &d)).map(|p| print(&p)),
        _ => turnlog(argv),
    };
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Tmp {
        fn new(config: &str) -> Tmp {
            let t = Tmp(qfs::temp_dir("qhook-flow-").unwrap());
            t.write(CONFIG_FILE, config);
            t
        }

        fn write(&self, rel: &str, s: &str) -> String {
            let path = self.0.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, s).unwrap();
            path.to_string_lossy().into_owned()
        }

        fn argv(&self) -> Vec<String> {
            vec!["--root".into(), self.0.to_string_lossy().into_owned()]
        }
    }

    fn input(fields: &[(&str, &str)]) -> Obj {
        fields.iter().map(|(k, v)| ((*k).to_owned(), Value::from(*v))).collect()
    }

    #[test]
    fn donewatch_gives_feedback_once_and_no_error() {
        let on = r#"{"schema": 3, "mode": "multi", "language": "en", "donewatch": {"enabled": true}}"#;
        let t = Tmp::new(on);
        let log = t.write(
            "log.jsonl",
            "{\"type\":\"custom-title\",\"customTitle\":\"DEV1\"}\n\
             {\"type\":\"user\",\"message\":{\"content\":\"go\"}}\n\
             {\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"[DONE] → LEAD\"}]}}\n",
        );
        let mut data = input(&[("hook_event_name", "Stop"), ("session_id", "s1"), ("transcript_path", &log)]);
        let said = donewatch(&t.argv(), &data).unwrap();
        assert!(said.get("decision").is_none(), "{said}");
        assert_eq!(jget(&said, &["hookSpecificOutput", "hookEventName"]).as_str(), Some("Stop"));
        let line = jget(&said, &["hookSpecificOutput", "additionalContext"]).as_str().unwrap();
        assert!(line.contains("LEAD") && text::len(line) <= LIMIT_BLOCK, "{line}");
        data.insert("stop_hook_active".into(), Value::from(true));
        assert!(donewatch(&t.argv(), &data).is_none(), "the turn is held once");
        data.shift_remove("stop_hook_active");
        t.write(CONFIG_FILE, r#"{"schema": 3, "mode": "multi"}"#);
        assert!(donewatch(&t.argv(), &data).is_none(), "off by default");
    }

    #[test]
    fn the_turn_log_stays_in_the_project() {
        assert_eq!(log_folder(" docs/log/ ").as_deref(), Some("docs/log"));
        assert_eq!(log_folder(&"docs/log".replace('/', "\\")).as_deref(), Some("docs/log"));
        for absolute in ["/var/log", "//host/share", "C:/log"] {
            assert_eq!(log_folder(absolute), None, "{absolute}");
            assert_eq!(log_folder(&absolute.replace('/', "\\")), None, "{absolute}");
        }
    }

    #[test]
    fn agentlog_keeps_the_last_runs() {
        let t = Tmp::new("{}");
        let stop = |id: &str| {
            input(&[
                ("hook_event_name", "SubagentStop"),
                ("session_id", "s1"),
                ("agent_id", id),
                ("agent_type", "reviewer"),
                ("agent_transcript_path", "/x/agent-a1.jsonl"),
                ("last_assistant_message", "PASS secret words"),
            ])
        };
        assert!(agentlog(&t.argv(), &stop("a1")).is_some());
        let file = t.0.join(".workflow/local/agent-runs.jsonl");
        let body = std::fs::read_to_string(&file).unwrap();
        let run = pyjson::loads(text::strip(&body)).unwrap();
        for (k, v) in [("session_id", "s1"), ("agent_id", "a1"), ("agent_type", "reviewer"), ("transcript", "/x/agent-a1.jsonl")] {
            assert_eq!(jget(&run, &[k]).as_str(), Some(v));
        }
        assert!(qlib::time::parse_at(jget(&run, &["at"]).as_str().unwrap()).is_some());
        assert!(!body.contains("secret"), "no text of the agent");
        assert_eq!(jget(&run, &["skills"]).as_array().map(Vec::len), Some(0));
        std::fs::write(&file, "{}\n".repeat(KEEP_RUNS + 5)).unwrap();
        assert!(agentlog(&t.argv(), &stop("a2")).is_some());
        let body = std::fs::read_to_string(&file).unwrap();
        assert!(body.lines().count() == KEEP_RUNS && body.lines().next_back().unwrap().contains("a2"));
        // another event, no id, no q-flow project: nothing is written
        std::fs::remove_file(&file).unwrap();
        assert!(agentlog(&t.argv(), &input(&[("hook_event_name", "Stop"), ("agent_id", "a")])).is_none());
        assert!(agentlog(&t.argv(), &input(&[("hook_event_name", "SubagentStop")])).is_none());
        std::fs::remove_file(t.0.join(CONFIG_FILE)).unwrap();
        assert!(agentlog(&t.argv(), &stop("a3")).is_none() && !file.exists());
    }

    #[test]
    fn agentlog_names_the_skills_that_were_opened() {
        let t = Tmp::new("{}");
        let entry = |kind: &str, block: &str| format!(r#"{{"type":"{kind}","message":{{"content":[{block}]}}}}"#);
        let use_ = |id: &str, name: &str, input: &str| {
            entry("assistant", &format!(r#"{{"type":"tool_use","id":"{id}","name":"{name}","input":{input}}}"#))
        };
        let refused = |id: &str| entry("user", &format!(r#"{{"type":"tool_result","tool_use_id":"{id}","is_error":true}}"#));
        let lines = [
            r#"{"type":"user","message":{"content":"open the \"Skill\" q-lang:go"}}"#.to_owned(),
            use_("1", "Skill", r#"{"skill":"q-code:rust","args":"private words"}"#),
            use_("2", "Skill", r#"{"skill":"q-code:rust"}"#),
            use_("3", "Skill", r#"{"skill":"/deploy"}"#),
            use_("4", "Skill", r#"{"skill":"not a name"}"#),
            // only the user may type it: refused, then its file is read
            use_("5", "Skill", r#"{"skill":"q-flow:require"}"#),
            refused("5"),
            use_("6", "Read", r#"{"file_path":"/c/qkit/q-code/4.1.0/skills/port/SKILL.md"}"#),
            use_("7", "Read", r#"{"file_path":"/c/q-code/skills/script/SKILL.md"}"#),
            refused("7"),
            use_("8", "Read", r#"{"file_path":"/c/q-code/skills/port/references/SKILL.md"}"#),
            use_("9", "Bash", r#"{"command":"cat '/c/q-review/skills/spec-mine/SKILL.md' | head -90"}"#),
            use_("10", "Bash", r#"{"command":"ls /c/q-lab/skills/eval/SKILL.md"}"#),
            "{ broken \"Skill\"".to_owned(),
        ];
        let log = t.write("agent-a1.jsonl", &lines.join("\n"));
        let said = "Done.\n\n**Skill đã mở:** `q-code:go`, q-write:edit; private words\n";
        let mut data = input(&[("agent_transcript_path", &log), ("last_assistant_message", said)]);
        let brought = || vec!["q-lang:python".to_owned(), "q-code:rust".to_owned()];
        let (names, from) = skills_opened(&data, brought());
        assert_eq!(names, ["q-code:rust", "deploy", "q-code:port", "q-review:spec-mine", "q-lang:python"]);
        assert_eq!(from, "transcript");
        // no transcript: the agent's own line, names only
        data.shift_remove("agent_transcript_path");
        assert_eq!(skills_opened(&data, vec![]), (vec!["q-code:go".to_owned(), "q-write:edit".to_owned()], "report"));
        for (text, count) in [("Skills opened: none", 0), ("- 開いたスキル:q-code:go", 1), ("I say Skills opened: a:b", 0)] {
            data.insert("last_assistant_message".into(), Value::from(text));
            assert_eq!(skills_opened(&data, vec![]).0.len(), count, "{text}");
        }
        data.extend(input(&[("hook_event_name", "SubagentStop"), ("agent_id", "a1"), ("agent_transcript_path", &log)]));
        assert!(agentlog(&t.argv(), &data).is_some());
        let body = std::fs::read_to_string(t.0.join(".workflow/local/agent-runs.jsonl")).unwrap();
        assert!(body.contains("q-code:rust") && !body.contains("private"), "{body}");
    }

    #[test]
    fn the_skill_of_a_path() {
        for (path, name) in [
            (r"cache\qkit\q-code\4.1.0\skills\port\SKILL.md", Some("q-code:port")),
            ("/w/plugins/q-code/skills/port/SKILL.md", Some("q-code:port")),
            ("/w/.claude/skills/deploy/SKILL.md", Some("deploy")),
            ("skills/deploy/SKILL.md", Some("deploy")),
            ("/w/skills/deploy/README.md", None),
            ("/w/docs/SKILL.md", None),
        ] {
            assert_eq!(skill_of_path(path).as_deref(), name, "{path}");
        }
    }

    #[test]
    fn clearguard_and_a_broken_config() {
        let t = Tmp::new(r#"{"clearguard": {"enabled": true}}"#);
        assert!(guard_enabled(&t.0), "on without q-flow in the settings");
        t.write(CONFIG_FILE, "{ broken");
        assert!(!guard_enabled(&t.0), "q-flow is not on here");
        t.write(".claude/settings.json", r#"{"enabledPlugins": {"q-flow@qkit": true}}"#);
        assert!(guard_enabled(&t.0));
        t.write(CONFIG_FILE, "{}");
        assert!(!guard_enabled(&t.0), "off by default");
    }

    #[test]
    fn statics_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }
}
