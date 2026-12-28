//! Port of plugins/q-kb/hooks/: kb_session.py @731ab8e79c40, kb_route.py, kb_guard.py and the hook half of
//! kb_common.py (the other half is `qlib::kbcfg`).
//!
//! `q hook kb-session`: one status line at SessionStart, only when there is something to do. `q hook kb-route`: "is this
//! a project question?" on a prompt, at most once per session. `q hook kb-guard pre|post`: optional reminders on tool
//! use. Budget: SessionStart 200 characters, everything else 160. Writes only below `.qkb/local/` (note state, broken-link
//! baseline, observe log); never prompt text, tool input or output, or KB content. Any error = no output, exit 0.

use crate::router::{self, IndexState, py_str};
use qlib::err::QErr;
use qlib::i18n::{Folder, Strings};
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::re::{StaticRe, flags};
use qlib::time::Clock;
use qlib::{config, fs as qfs, kbcfg, obj, out, re_static, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type Obj = Map<String, Value>;

const I18N: &[(&str, &str)] = &[
    ("vi", include_str!("data/kb-i18n/vi.json")),
    ("en", include_str!("data/kb-i18n/en.json")),
    ("ja", include_str!("data/kb-i18n/ja.json")),
];
const SKIP_SEGMENTS: [&str; 3] = ["shared", "rules", "common"];
const MAX_PARTS: usize = 3;
/// A long part name is cut, so the counts and the action stay on the line.
const PART_CHARS: usize = 30;
const LOG_LIMIT: u64 = 1024 * 1024;

re_static!(STALE, r#""source_status"\s*:\s*"(STALE|BROKEN)"|"state"\s*:\s*"STALE"|\bSource is (STALE|BROKEN)\b"#);
re_static!(BROKEN, r#""broken"\s*:\s*(\d+)"#);
// 4.0.0: the engine is `q kb …`; a project may still call the Python script
re_static!(ENGINE_CALL, r#"qkb\.py|(?<![\w.-])q(?:\.exe)?["']?\s+kb(?![\w-])"#);
re_static!(PATH_CELL, r"`([^`]+)`");
re_static!(RULE_LINE, r"^\|\s*-");
re_static!(STATUS, r"^- Status:\s*([\w-]+)", flags::M);

/// Static patterns of this module, for the `force_all` test (R-3).
pub fn statics() -> [&'static StaticRe; 6] {
    [&STALE, &BROKEN, &ENGINE_CALL, &PATH_CELL, &RULE_LINE, &STATUS]
}

// ---------------------------------------------------------------- shared with flow.rs

/// `str(cfg.get(key) or default)`.
fn cfg_str(cfg: &Obj, key: &str, default: &str) -> String {
    cfg.get(key).filter(|v| pyjson::truthy(v)).map_or_else(|| default.to_owned(), |v| py_str(Some(v)))
}

/// `int(value)`; None = Python's TypeError / ValueError.
fn py_int(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(qlib::num::trunc)),
        Value::String(s) => text::py_int(s),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    }
}

/// White space folded, cut to `limit` characters with an ellipsis.
pub fn clip(s: &str, limit: usize) -> String {
    let s = text::split_ws(s).join(" ");
    if text::len(&s) <= limit {
        return s;
    }
    format!("{}…", text::rstrip(text::slice(&s, 0, Some(limit.saturating_sub(1) as isize))))
}

/// True the first time `kind` comes up in the session; the state file keeps the last 50 sessions. No safe place for the
/// state, or not saved -> false (a note is never repeated every turn).
pub fn first_time(path: Option<PathBuf>, sid: &str, kind: &str, objects_only: bool) -> bool {
    let Some(path) = path else { return false };
    let state = kbcfg::read_json(Some(&path));
    let mut sessions = state.get("sessions").and_then(Value::as_array).cloned().unwrap_or_default();
    if objects_only {
        sessions.retain(Value::is_object);
    }
    let is_ours = |s: &Value| s.get("id").and_then(Value::as_str) == Some(sid);
    if !sessions.iter().any(is_ours) {
        sessions.push(obj! {"id" => sid, "kinds" => Vec::<Value>::new()});
    }
    if let Some(Value::Object(entry)) = sessions.iter_mut().find(|s| is_ours(s)) {
        let mut kinds = entry.get("kinds").and_then(Value::as_array).cloned().unwrap_or_default();
        if kinds.iter().any(|k| k.as_str() == Some(kind)) {
            return false;
        }
        kinds.push(Value::from(kind));
        entry.insert("kinds".into(), Value::Array(kinds));
    }
    let skip = sessions.len().saturating_sub(kbcfg::KEEP_SESSIONS);
    let keep: Vec<Value> = sessions.into_iter().skip(skip).collect();
    kbcfg::write_json(Some(&path), &obj! {"sessions" => keep})
}

// ---------------------------------------------------------------- one hook run

struct Hook {
    root: PathBuf,
    cfg: Obj,
    hcfg: Obj,
    data: Obj,
}

impl Hook {
    /// None = no `.qkb/` or no kb.config.json in the project, or hooks.mode is off.
    fn open(argv: &[String]) -> Option<Hook> {
        Hook::with(kbcfg::project_root(argv), router::read_input().unwrap_or_default())
    }

    fn with(root: PathBuf, data: Obj) -> Option<Hook> {
        let cfg = kbcfg::load(&root)?;
        let hcfg = kbcfg::hooks_cfg(Some(&cfg));
        (hcfg.get("mode").and_then(Value::as_str) != Some("off")).then_some(Hook { root, cfg, hcfg, data })
    }

    fn strings(&self, prompt: Option<&str>) -> Strings {
        let language = self.cfg.get("language").and_then(Value::as_str);
        Strings::new(vec![Folder::Embedded(I18N)], &config::resolve_language(language, prompt))
    }

    /// No session id -> true (cannot tell; the caller's own limits still apply).
    fn first_time(&self, kind: &str) -> bool {
        let sid = self.data.get("session_id").filter(|v| pyjson::truthy(v)).map_or_else(String::new, |v| py_str(Some(v)));
        let sid = text::slice(&sid, 0, Some(80));
        sid.is_empty() || first_time(kbcfg::state_path(&self.root, "hook-state.json"), sid, kind, false)
    }

    /// The line to show, cut to its limit; None when there is none, or in mode observe, which logs what would be shown.
    fn line(&self, event: &str, hook: &str, line: &str, for_user: bool, codes: &[&str]) -> Option<String> {
        if line.is_empty() {
            return None;
        }
        let limit = if event == "SessionStart" { kbcfg::LIMIT_SESSION } else { kbcfg::LIMIT_NOTE };
        let line = clip(line, limit);
        let user = if for_user { line.as_str() } else { "" };
        if self.hcfg.get("mode").and_then(Value::as_str) == Some("observe") {
            let codes: Vec<Value> = codes.iter().map(|c| Value::from(*c)).collect();
            self.log(obj! {
                "at" => "", "hook" => hook, "event" => event, "codes" => codes, "would_show" => user,
                "would_tell_model" => line.as_str(),
            });
            return None;
        }
        Some(line)
    }

    /// Print the hook JSON.
    fn emit(&self, event: &str, hook: &str, line: &str, for_user: bool, codes: &[&str]) {
        let Some(line) = self.line(event, hook, line, for_user, codes) else { return };
        let mut payload = Map::new();
        if for_user {
            payload.insert("systemMessage".into(), Value::from(line.as_str()));
        }
        let inner = obj! {"hookEventName" => event, "additionalContext" => line.as_str()};
        payload.insert("hookSpecificOutput".into(), inner);
        out::text(&pyjson::dumps(&Value::Object(payload), Opts::utf8()));
    }

    /// Append one line to `.qkb/local/hook-observe/<date>.jsonl` (rewritten through a temporary file, never through a
    /// link).
    fn log(&self, mut entry: Value) {
        let clock = Clock::system();
        let Some(path) = kbcfg::state_path(&self.root, &format!("hook-observe/{}.jsonl", clock.today_iso())) else { return };
        let Ok(at) = qlib::time::strftime_local(&clock, "%Y-%m-%dT%H:%M:%S") else { return };
        if let Some(e) = entry.as_object_mut() {
            e.insert("at".into(), Value::from(at));
        }
        let mut body = String::new();
        if std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() < LOG_LIMIT) {
            let Ok(old) = qfs::read_text(&path) else { return };
            body = old;
        }
        body.push_str(&pyjson::dumps(&entry, Opts::utf8()));
        body.push('\n');
        kbcfg::write_text(Some(&path), &body);
    }
}

// ---------------------------------------------------------------- kb-guard

/// Every string inside the tool response (the stdout of a shell tool may hold the JSON as text).
fn texts<'a>(value: &'a Value, depth: usize, found: &mut Vec<&'a str>) {
    if depth > 6 {
        return;
    }
    match value {
        Value::String(s) => found.push(s),
        Value::Object(m) => m.values().for_each(|v| texts(v, depth + 1, found)),
        Value::Array(a) => a.iter().for_each(|v| texts(v, depth + 1, found)),
        _ => {}
    }
}

/// PreToolUse Grep | Glob: a search into kb_root or projects_root -> look it up first; over the whole KB or one whole
/// project -> too broad.
fn guard_pre(h: &Hook) -> Option<()> {
    let tool = h.data.get("tool_name").and_then(Value::as_str)?;
    if !["Grep", "Glob"].contains(&tool) {
        return None;
    }
    let input = h.data.get("tool_input")?;
    let set = |k: &str| input.get(k).filter(|v| pyjson::truthy(v));
    let mut path = match set("path") {
        Some(v) => v.as_str()?.to_owned(),
        None => String::new(),
    };
    if path.is_empty() && tool == "Glob" {
        let pattern = set("pattern").map_or_else(String::new, |v| py_str(Some(v)));
        path = pattern.split('*').next().unwrap_or("").to_owned();
    }
    let target = kbcfg::rel(&h.root, &path)?;
    let folder = |key: &str, default: &str| cfg_str(&h.cfg, key, default).replace('\\', "/").trim_matches('/').to_owned();
    let (kb, projects) = (folder("kb_root", "kb"), folder("projects_root", "projects"));
    let in_kb = kbcfg::under(Some(&target), &kb);
    if !in_kb && !kbcfg::under(Some(&target), &projects) {
        return None;
    }
    let s = h.strings(None);
    let depth = target.get(kb.len()..).unwrap_or("").split('/').filter(|p| !p.is_empty()).count();
    let (kind, line) = if in_kb && depth < 2 {
        ("SEARCH_TOO_BROAD", s.t("kb.guard.broad", &[("path", &target), ("kb", &kb)]))
    } else {
        ("SEARCH_WITHOUT_INDEX", s.t("kb.guard.search", &[]))
    };
    if h.first_time(kind) {
        h.emit("PreToolUse", "kb_guard", &line, false, &[kind]);
    }
    Some(())
}

/// PostToolUse Bash: an engine command whose output shows stale sources, or more broken links than the last value seen on
/// this machine. One note per call.
fn guard_post(h: &Hook) -> Option<()> {
    if h.data.get("tool_name").and_then(Value::as_str) != Some("Bash") {
        return None;
    }
    if !ENGINE_CALL.get()?.is_match(router::command_text(&h.data)) {
        return None;
    }
    let mut found = Vec::new();
    texts(h.data.get("tool_response").unwrap_or(&Value::Null), 0, &mut found);
    let body = found.join("\n");
    let s = h.strings(None);
    let mut notes = Vec::new();
    if STALE.get()?.is_match(&body) {
        notes.push(("STALE_RESULT", s.t("kb.guard.stale", &[])));
    }
    if let Some(count) = BROKEN.get()?.search(&body).and_then(|m| text::py_int(m.group_str(1))) {
        let path = kbcfg::state_path(&h.root, "kb-links-baseline.json");
        let last = kbcfg::read_json(path.as_deref()).get("broken").and_then(Value::as_i64);
        kbcfg::write_json(path.as_deref(), &obj! {"broken" => count}); // a drop lowers the baseline too
        if let Some(last) = last.filter(|l| count > *l) {
            let fields = [("before", &*last.to_string()), ("after", &*count.to_string())];
            notes.push(("BROKEN_LINKS_ROSE", s.t("kb.guard.broken", &fields)));
        }
    }
    let (kind, line) = notes.into_iter().find(|(kind, _)| h.first_time(kind))?;
    h.emit("PostToolUse", "kb_guard", &line, false, &[kind]);
    Some(())
}

fn guard(argv: &[String]) -> Option<()> {
    let mode = argv.iter().find(|a| ["pre", "post"].contains(&a.as_str()));
    let h = Hook::open(argv)?;
    if mode? == "pre" { guard_pre(&h) } else { guard_post(&h) }
}

// ---------------------------------------------------------------- kb-route

/// `(?<![\w-])word(?![\w-])` in `s`, without compiling a pattern per word.
fn word_in(word: &str, s: &str) -> bool {
    let blocks = |c: char| c == '-' || router::is_word(c);
    let mut from = 0;
    while let Some(at) = s.get(from..).and_then(|t| t.find(word)).map(|i| i + from) {
        let before = s.get(..at).and_then(|t| t.chars().next_back());
        let after = s.get(at + word.len()..).and_then(|t| t.chars().next());
        if !before.is_some_and(blocks) && !after.is_some_and(blocks) {
            return true;
        }
        from = at + s.get(at..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
    }
    false
}

fn sorted_dir(path: &Path) -> Vec<String> {
    let mut names = router::list_dir(path);
    names.sort();
    names
}

/// scope -> lower-case words naming it: the `<project>/<part>` folders below kb_root, then the project_scopes keys of
/// kb.config.json and their KB path segments.
fn scope_words(root: &Path, cfg: &Obj) -> BTreeMap<String, BTreeSet<String>> {
    let kb_root = cfg_str(cfg, "kb_root", "kb").trim_matches('/').to_lowercase();
    let long = |w: &str| text::len(w) >= 3;
    let skip = |w: &str| SKIP_SEGMENTS.contains(&w);
    let mut found = BTreeMap::new();
    let kb_dir = root.join(&kb_root);
    for project in sorted_dir(&kb_dir) {
        let pdir = kb_dir.join(&project);
        if project.starts_with('.') || !pdir.is_dir() {
            continue;
        }
        for part in sorted_dir(&pdir) {
            if skip(&part.to_lowercase()) || !pdir.join(&part).is_dir() {
                continue;
            }
            let words: BTreeSet<String> =
                [project.to_lowercase(), part.to_lowercase()].into_iter().filter(|w| long(w)).collect();
            if !words.is_empty() {
                found.insert(format!("{project}/{part}"), words);
            }
        }
    }
    for (scope, prefixes) in kbcfg::project_scopes(Some(cfg)) {
        let low = scope.to_lowercase();
        let mut words: BTreeSet<String> = low.split(['/', '\\']).filter(|w| long(w)).map(str::to_owned).collect();
        for prefix in prefixes.as_array().into_iter().flatten() {
            let prefix = py_str(Some(prefix)).to_lowercase();
            let segments = prefix.trim_matches('/').split('/');
            words.extend(segments.filter(|x| *x != kb_root && long(x) && !skip(x)).map(str::to_owned));
        }
        found.insert(scope, words);
    }
    found
}

/// (codes, best scope).
fn route_match(prompt: &str, h: &Hook) -> (Vec<&'static str>, Option<String>) {
    let prompt = text::slice(prompt, 0, Some(kbcfg::MAX_MATCH_TEXT as isize));
    let low = prompt.to_lowercase();
    let mut codes = Vec::new();
    let mut best: Option<(usize, String)> = None;
    for (scope, words) in scope_words(&h.root, &h.cfg) {
        let hits = words.iter().filter(|w| word_in(w, &low)).count();
        if hits > best.as_ref().map_or(0, |b| b.0) {
            best = Some((hits, scope));
        }
    }
    if best.is_some() {
        codes.push("SCOPE_NAME");
    }
    let any = |patterns: Option<&Value>| kbcfg::compile_patterns(patterns).iter().any(|p| p.is_match(prompt));
    if any(h.cfg.get("issue_id_patterns")) {
        codes.push("ISSUE_ID");
    }
    if any(h.hcfg.get("route_id_patterns")) {
        codes.push("DOC_ID");
    }
    let words = kbcfg::str_list(h.hcfg.get("route_keywords"));
    if words.iter().any(|w| !text::strip(w).is_empty() && word_in(&w.to_lowercase(), &low)) {
        codes.push("KEYWORD");
    }
    (codes, best.map(|b| b.1))
}

fn route(argv: &[String]) -> Option<()> {
    let h = Hook::open(argv)?;
    if h.hcfg.get("route") == Some(&Value::Bool(false)) {
        return None;
    }
    let prompt = router::typed_text(h.data.get("prompt").and_then(Value::as_str).unwrap_or(""))?;
    let prompt = text::strip(&prompt);
    if (text::len(prompt) as i64) < py_int(h.hcfg.get("route_min_chars"))? || prompt.starts_with('/') {
        return None;
    }
    let (codes, guessed) = route_match(prompt, &h);
    if codes.is_empty() || !h.first_time("route") {
        return None;
    }
    let scope = kbcfg::saved_scope(&h.root).or(guessed).unwrap_or_else(|| cfg_str(&h.cfg, "default_scope", "all"));
    let line = h.strings(Some(prompt)).t("kb.route.hint", &[("scope", &scope)]);
    h.emit("UserPromptSubmit", "kb_route", &line, false, &codes);
    Some(())
}

// ---------------------------------------------------------------- kb-session

/// Paths in the first column of `_sources.md`, as repository-relative prefixes.
fn listed_sources(path: &Path, base: &str) -> BTreeSet<String> {
    let Ok(body) = qfs::read_text(path) else { return BTreeSet::new() };
    let top = format!("{}/", base.split('/').next().unwrap_or(""));
    let mut found = BTreeSet::new();
    for line in body.split('\n').filter(|l| l.starts_with('|')) {
        if RULE_LINE.get().is_some_and(|r| r.is_match(line)) {
            continue;
        }
        let cell = text::strip(line).trim_matches('|').split('|').next().map_or("", text::strip);
        let quoted = PATH_CELL.get().and_then(|r| r.search(cell)).map(|m| m.group_str(1));
        let value = quoted.unwrap_or(cell).replace('\\', "/");
        let value = text::strip(&value).trim_matches('/');
        if value.is_empty() || ["path", "source", "file"].contains(&value.to_lowercase().as_str()) {
            continue;
        }
        found.insert(if value.starts_with(&top) { value.to_owned() } else { format!("{base}/{value}") });
    }
    found
}

/// Files below `<part>/docs/`, then the trees directly below `<part>/src/`; `visit` returns false to stop.
fn source_units(part: &Path, visit: &mut dyn FnMut(&Path) -> bool) {
    let mut go = true;
    qfs::walk(&part.join("docs"), &mut |w| {
        if go {
            w.dirs.retain(|d| !d.starts_with('.'));
            w.dirs.sort();
            let mut names = w.files.to_vec();
            names.sort();
            go = names.iter().all(|n| visit(&w.dir.join(n)));
        }
        if !go {
            w.dirs.clear();
        }
    });
    let src = part.join("src");
    for tree in sorted_dir(&src) {
        let tree_dir = src.join(&tree);
        if go && !tree.starts_with('.') && tree_dir.is_dir() {
            go = visit(&tree_dir);
        }
    }
}

/// `<project>/<sub>` -> count of new source units, for every project part that has raw sources.
fn new_sources(root: &Path, cfg: &Obj, limit: i64, deadline: Instant) -> BTreeMap<String, usize> {
    let folder = |key: &str, default: &str| cfg_str(cfg, key, default).trim_matches('/').to_owned();
    let (projects, kb_root) = (folder("projects_root", "projects"), folder("kb_root", "kb"));
    let top = root.join(&projects);
    let mut result = BTreeMap::new();
    let mut seen = 0;
    let packs = router::list_dir(&root.join(kbcfg::STATE_DIR).join("packs"));
    let imported: Vec<&str> = packs.iter().filter_map(|n| n.split("__").next()).collect();
    for project in sorted_dir(&top) {
        let pdir = top.join(&project);
        if imported.contains(&project.as_str()) || !pdir.is_dir() {
            continue; // an imported data pack is read-only: no scan
        }
        for sub in sorted_dir(&pdir) {
            if Instant::now() > deadline || seen > limit {
                return result;
            }
            let sdir = pdir.join(&sub);
            if !sdir.is_dir() {
                continue;
            }
            let base = format!("{projects}/{project}/{sub}");
            let listed = listed_sources(&root.join(&kb_root).join(&project).join(&sub).join("_sources.md"), &base);
            let below = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|r| r.is_empty() || r.starts_with('/'));
            let (mut new, mut stop) = (0, false);
            source_units(&sdir, &mut |path| {
                seen += 1;
                stop = seen > limit || Instant::now() > deadline; // per entry: a huge tree stops here
                let rel = if stop { None } else { kbcfg::rel(root, &path.to_string_lossy()) };
                if let Some(p) = rel.filter(|p| !p.is_empty())
                    && !listed.iter().any(|x| below(&p, x) || below(x, &p))
                {
                    new += 1;
                }
                !stop
            });
            if new > 0 {
                result.insert(format!("{project}/{sub}"), new);
            }
            if stop {
                return result;
            }
        }
    }
    result
}

fn open_requests(root: &Path, cfg: &Obj) -> usize {
    let folder = cfg_str(cfg, "requests_folder", ".qkb/work/requests");
    let folder = folder.split('/').filter(|p| !p.is_empty()).fold(root.to_path_buf(), |f, p| f.join(p));
    let prefixes: Vec<String> = match cfg.get("request_prefixes").filter(|v| pyjson::truthy(v)) {
        Some(Value::String(s)) => s.chars().map(String::from).collect(), // Python iterates over the characters
        Some(v) => router::strs(v).into_iter().filter(|p| !p.is_empty()).map(str::to_owned).collect(),
        None => vec!["REQ-".to_owned()],
    };
    let is_open = |name: &String| {
        name.ends_with(".md")
            && prefixes.iter().any(|p| name.starts_with(p.as_str()))
            && qfs::read_text(&folder.join(name)).is_ok_and(|body| {
                let found = STATUS.get().and_then(|r| r.search(text::slice(&body, 0, Some(4000))));
                found.is_some_and(|m| ["open", "in-progress"].contains(&m.group_str(1)))
            })
    };
    router::list_dir(&folder).iter().filter(|n| is_open(n)).count()
}

/// (state, files newer than the last index run); None when unsure.
fn index_state(root: &Path, cfg: &Obj) -> Option<(IndexState, usize)> {
    let Some(stamp) = router::index_stamp(root)? else { return Some((IndexState::Missing, 0)) };
    let end = Instant::now() + Duration::from_millis(800);
    let (mut newer, mut late) = (0, false);
    qfs::walk(&root.join(cfg_str(cfg, "kb_root", "kb")), &mut |w| {
        if !late {
            w.dirs.retain(|d| !d.starts_with('.'));
            let is_new = |n: &&String| router::mtime(&w.dir.join(n)).is_some_and(|t| t > stamp + 1.0);
            newer += w.files.iter().filter(is_new).count();
            late = Instant::now() > end;
        }
        if late {
            w.dirs.clear();
        }
    });
    (!late).then_some((if newer > 0 { IndexState::Stale } else { IndexState::Current }, newer))
}

/// The key of the closing words of the session line. A skill named in `skip_skills` of kb.config.json is not
/// installed (the project has its own), so its command is not named.
fn action_key(root: &Path, write: bool) -> &'static str {
    let raw = config::read_json(&root.join("kb.config.json")).0;
    let skip = raw.as_ref().and_then(|r| r.get("skip_skills")).and_then(Value::as_array);
    let own = skip.is_some_and(|a| a.iter().any(|v| v.as_str() == Some(if write { "update" } else { "request" })));
    match (write, own) {
        (true, false) => "kb.action.update",
        (true, true) => "kb.action.update_own",
        (false, false) => "kb.action.request",
        (false, true) => "kb.action.request_own",
    }
}

/// The status line and its codes; None when there is nothing to report.
fn session_line(h: &Hook, start: Instant) -> Option<(String, Vec<&'static str>)> {
    let (root, cfg) = (&h.root, &h.cfg);
    let s = h.strings(None);
    let count = |key: &str, n: usize| s.t(key, &[("count", &n.to_string())]);
    let (mut items, mut codes) = (Vec::new(), Vec::new());
    match index_state(root, cfg) {
        Some((IndexState::Stale, n)) => {
            items.push(count("kb.session.index_stale", n));
            codes.push("INDEX_STALE");
        }
        Some((IndexState::Missing, _)) if root.join(cfg_str(cfg, "kb_root", "kb")).is_dir() => {
            items.push(s.t("kb.session.index_missing", &[]));
            codes.push("INDEX_MISSING");
        }
        _ => {}
    }
    let news = new_sources(root, cfg, py_int(h.hcfg.get("scan_limit"))?, start + Duration::from_millis(1500));
    if !news.is_empty() {
        let mut parts = news.keys().take(MAX_PARTS).map(|n| clip(n, PART_CHARS)).collect::<Vec<_>>().join(", ");
        if news.len() > MAX_PARTS {
            parts = format!("{parts} {}", count("kb.session.more", news.len() - MAX_PARTS));
        }
        let total = news.values().sum::<usize>().to_string();
        items.push(s.t("kb.session.new_sources", &[("count", &total), ("parts", &parts)]));
        codes.push("NEW_SOURCES");
    }
    let requests = open_requests(root, cfg);
    if requests > 0 {
        items.push(count("kb.session.requests", requests));
        codes.push("OPEN_REQUESTS");
    }
    if items.is_empty() {
        return None;
    }
    let cwd = h.data.get("cwd").and_then(Value::as_str);
    let action = action_key(root, kbcfg::can_write(root, Some(cfg), cwd));
    let (version, items, action) = (kbcfg::kb_version(root, cfg), items.join(" · "), s.t(action, &[]));
    Some((s.t("kb.session.line", &[("version", &version), ("items", &items), ("action", &action)]), codes))
}

fn session(argv: &[String]) -> Option<()> {
    let start = Instant::now();
    let h = Hook::open(argv)?;
    let (line, codes) = session_line(&h, start)?;
    h.emit("SessionStart", "kb_session", &line, true, &codes);
    Some(())
}

/// The line of `q hook kb-session` for the router, which says it at SessionStart while q-kb is on.
pub fn session_note(root: PathBuf, data: Obj) -> Option<String> {
    let start = Instant::now();
    let h = Hook::with(root, data)?;
    let (line, codes) = session_line(&h, start)?;
    h.line("SessionStart", "kb_session", &line, true, &codes)
}

/// `cmd` = the command words after `q`. A hook prints one complete output or nothing and exits 0.
pub fn run(cmd: &str, argv: &[String]) -> Result<i32, QErr> {
    let _silent = match cmd {
        "hook kb-session" => session(argv),
        "hook kb-route" => route(argv),
        _ => guard(argv),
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

    #[test]
    fn a_skipped_skill_is_not_named() {
        let root = qfs::temp_dir("qhook-kb-").unwrap();
        assert_eq!(action_key(&root, false), "kb.action.request");
        std::fs::write(root.join("kb.config.json"), "{\"skip_skills\": [\"request\"]}").unwrap();
        assert_eq!(action_key(&root, false), "kb.action.request_own");
        assert_eq!(action_key(&root, true), "kb.action.update");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
