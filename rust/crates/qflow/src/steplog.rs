//! Port of plugins/q-flow/scripts/cardflow/steplog.py @71251b8d5ba1 (RS-07).
//!
//! Process time log: named steps per task. One JSON line per event, append-only, to
//! `<process_log>/steps/<yyyy-MM>.jsonl`: `{at, event, task, step, type, session, model, result, note}`. Time comes
//! from the local clock only. Never prompt text or file contents.
//!
//! Several sessions write at the same moment, so the month file itself is the lock: an append and the rewrite of
//! `purge` hold it exclusively and read back what they wrote before they let go; a reader shares it.

use crate::core::{self, Project, ieq, os_error, out, refuse, strftime};
use qlib::err::QErr;
use qlib::lock::FileLock;
use qlib::num::round_n;
use qlib::pyjson;
use qlib::re::{StaticRe, flags};
use qlib::time::{self, PyDt};
use qlib::{fs as qfs, re_static, text};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const STEPS: &[&str] = &[
    "INTAKE",
    "POLICY",
    "READ",
    "PLAN",
    "CONFIRM",
    "BUILD",
    "SELFCHECK",
    "QA",
    "FIX",
    "KB",
    "DELIVER",
    "CLEANUP",
    "OTHER",
];
const RESULTS: &[&str] = &["OK", "NG", "PARTIAL"];
const EVENTS: &[&str] = &["start", "end", "wait", "resume"];
const AT_FORMAT: &str = "%Y-%m-%dT%H:%M:%S";
const ARROW: &str = " > ";
const DAY: Duration = Duration::from_secs(86_400);

// Why an event has no partner. The first four are complete (nothing can pair them any more): purge moves them.
const END_ALONE: &str = "end without start";
const RESUME_ALONE: &str = "resume without wait";
const START_AGAIN: &str = "start again while open";
const WAIT_AGAIN: &str = "wait while waiting";
const START_OPEN: &str = "start without end";
const WAIT_OPEN: &str = "wait without resume";
const ORPHANS: &[&str] = &[END_ALONE, RESUME_ALONE, START_AGAIN, WAIT_AGAIN];

// T-2: `$` is the plain end; Python also took a final newline.
re_static!(TASK, r"^(T-\d{8}-\d{2,3}|\d{3}-[A-Za-z0-9][A-Za-z0-9-]*|\d{2}_\d{2}-[A-Za-z0-9][A-Za-z0-9-]*)$", flags::I);
re_static!(TYPE, r"^[a-z0-9][a-z0-9-]{0,39}$");
re_static!(CARD_DIR, r"^\d{3}-[A-Za-z0-9][A-Za-z0-9-]*$");
re_static!(TASK_DIR, r"\d{4}-\d{2}/(\d{2}_\d{2}-[A-Za-z0-9][A-Za-z0-9-]*)/");
re_static!(FRONT_TASK, r"^task:\s*([Tt]-\d{8}-\d{2,3})\b", flags::I | flags::M);
re_static!(BOARD_ROW, r"^\|\s*([Tt]-\d{8}-\d{2,3})\s*\|");
re_static!(BOARD_CARD, r"card\s+`(\d{3}-[a-z0-9][a-z0-9-]*)`", flags::I);

/// Static patterns of this module, for the `force_all` test (R-3).
pub fn statics() -> [&'static StaticRe; 7] {
    [&TASK, &TYPE, &CARD_DIR, &TASK_DIR, &FRONT_TASK, &BOARD_ROW, &BOARD_CARD]
}

fn matches(rx: &StaticRe, t: &str) -> bool {
    rx.get().is_some_and(|r| r.match_start(t).is_some())
}

/// Group 1 of every match.
fn found(rx: &'static StaticRe, t: &str) -> Vec<String> {
    let all = rx.get().map(|r| r.find_iter(t)).unwrap_or_default();
    all.iter().map(|m| m.group_str(1).to_owned()).collect()
}

/// The words of `q flow steplog`.
#[derive(Debug, Clone, Default)]
pub struct Opts<'a> {
    pub action: &'a str,
    pub task: &'a str,
    pub step: &'a str,
    pub as_: &'a str,
    pub type_: &'a str,
    pub model: &'a str,
    pub note: &'a str,
    pub result: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub csv: &'a str,
    pub days: Option<i64>,
    pub dry_run: bool,
}

// ---------------------------------------------------------------- input checks

fn clean_text(name: &str, value: &str, limit: usize) -> Result<String, QErr> {
    let v = core::one_line(value);
    if text::len(&v) > limit {
        return refuse(format!(
            "--{name} is longer than {limit} characters (the step log keeps short notes, never prompt text or file \
             contents)."
        ));
    }
    if let Some((_, rule)) = core::find_secrets_in_text(&v).first() {
        return refuse(format!(
            "--{name} looks like a secret or session ID (rule {rule}); the step log never carries them."
        ));
    }
    Ok(v)
}

/// One spelling per id: T-IDs upper case (T-20260105-01), card / task-folder names lower case.
fn task_key(t: &str) -> String {
    let tid = t.strip_prefix(['T', 't']).and_then(|r| r.strip_prefix('-'));
    if tid.is_some_and(|r| r.starts_with(char::is_numeric)) { t.to_uppercase() } else { t.to_lowercase() }
}

fn task_id(t: &str) -> Result<String, QErr> {
    if t.is_empty() {
        return refuse("<task> is required (T-ID, card NNN-slug or task folder DD_NN-slug).");
    }
    if !matches(&TASK, t) {
        return refuse(format!(
            "task '{t}' is not a T-ID (T-YYYYMMDD-NN), card (NNN-slug) or task folder (DD_NN-slug)."
        ));
    }
    Ok(task_key(t))
}

pub type AliasMap = HashMap<String, String>;

/// card name / task-folder name -> T-ID, read from `<cards>/*/CARD.md` (front matter task: + zones) and
/// `<lead>/board.md` (rows starting with a T-ID). An alias that points at two different T-IDs is not used.
pub fn alias_map(p: &Project) -> Result<AliasMap, QErr> {
    let mut map: HashMap<String, Option<String>> = HashMap::new(); // None = two different T-IDs
    let mut add = |alias: String, tid: &str| {
        let known = map.entry(alias.to_lowercase()).or_insert_with(|| Some(tid.to_owned()));
        if known.as_deref() != Some(tid) {
            *known = None;
        }
    };
    let cards_dir = p.path("cards")?;
    for card in core::path_list_in(&cards_dir, true, "*")? {
        let f = cards_dir.join(&card).join("CARD.md");
        if !matches(&CARD_DIR, &card) || !f.is_file() {
            continue;
        }
        let t = core::read_text(&f)?;
        let body = t.char_indices().nth(3).map_or(t.len(), |(i, _)| i); // after the first ---
        let Some(front) = t.get(body..).and_then(|r| r.find("\n---")).and_then(|end| t.get(..body + end)) else {
            continue;
        };
        let Some(tid) = FRONT_TASK.get().and_then(|r| r.search(front)).map(|m| m.group_str(1).to_uppercase()) else {
            continue;
        };
        add(card, &tid);
        found(&TASK_DIR, front).into_iter().for_each(|x| add(x, &tid));
    }
    let board = p.path("lead")?.join("board.md");
    if board.is_file() {
        for line in core::read_text(&board)?.replace("\r\n", "\n").split('\n') {
            if let Some(m) = BOARD_ROW.get().and_then(|r| r.match_start(line)) {
                let tid = m.group_str(1).to_uppercase();
                let names = found(&TASK_DIR, line).into_iter().chain(found(&BOARD_CARD, line));
                names.for_each(|x| add(x, &tid));
            }
        }
    }
    Ok(map.into_iter().filter_map(|(alias, tid)| Some((alias, tid?))).collect())
}

fn resolve_task(t: &str, amap: &AliasMap) -> String {
    let k = task_key(t);
    amap.get(&k).cloned().unwrap_or(k)
}

fn step_code(value: &str) -> Result<&'static str, QErr> {
    if value.is_empty() {
        return refuse(format!("--step is required ({}).", STEPS.join(", ")));
    }
    let up = value.to_uppercase();
    match STEPS.iter().find(|s| **s == up) {
        Some(s) => Ok(s),
        None => refuse(format!("unknown step code '{value}' (allowed: {}).", STEPS.join(", "))),
    }
}

/// The text has the form of `form`, where a 0 stands for any digit.
pub fn has_form(t: &str, form: &str) -> bool {
    t.len() == form.len()
        && t.bytes().zip(form.bytes()).all(|(c, f)| if f == b'0' { c.is_ascii_digit() } else { c == f })
}

/// `yyyy-MM-dd` -> that day at 00:00.
pub fn parse_day(t: &str) -> Option<PyDt> {
    if has_form(t, "0000-00-00") { time::strptime(t, "%Y-%m-%d") } else { None }
}

/// An empty option is `None`.
fn to_day(value: &str, name: &str) -> Result<Option<PyDt>, QErr> {
    if value.is_empty() {
        return Ok(None);
    }
    match parse_day(value) {
        Some(d) => Ok(Some(d)),
        None => refuse(format!("--{name} '{value}' is not a date yyyy-MM-dd.")),
    }
}

/// 00:00 of the day of `when`.
pub fn midnight(when: &PyDt) -> PyDt {
    PyDt { naive: when.naive.date().and_hms_opt(0, 0, 0).unwrap_or(when.naive), offset: None }
}

pub fn next_day(day: &PyDt) -> PyDt {
    PyDt { naive: day.naive + DAY, offset: None }
}

/// The month `n` months after the one of `when`, as `yyyy-MM`: the name of its log file is all that is needed. The
/// years stay within 0000 and 9999, so that the names compare as text.
pub fn add_months(when: &PyDt, n: i64) -> String {
    let ym: i64 = strftime(when, "%Y%m").parse().unwrap_or(0);
    let month = (ym / 100 * 12 + ym % 100 - 1 + n).clamp(0, 9999 * 12 + 11);
    format!("{:04}-{:02}", month / 12, month % 12 + 1)
}

// ---------------------------------------------------------------- JSON line writer / reader

/// The fields of one new line; an empty one is written as null.
#[derive(Debug, Clone, Default)]
pub struct Line<'a> {
    pub event: &'a str,
    pub task: &'a str,
    pub step: &'a str,
    pub type_: &'a str,
    pub session: &'a str,
    pub model: &'a str,
    pub result: &'a str,
    pub note: &'a str,
}

fn jstr(value: &str) -> String {
    if value.is_empty() {
        return "null".into();
    }
    let mut o = String::with_capacity(value.len() + 2);
    o.push('"');
    for c in value.chars() {
        match c {
            '"' | '\\' => o.extend(['\\', c]),
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl Line<'_> {
    fn json(&self, when: &PyDt) -> String {
        let at = strftime(when, AT_FORMAT);
        let fields = [
            ("at", at.as_str()),
            ("event", self.event),
            ("task", self.task),
            ("step", self.step),
            ("type", self.type_),
            ("session", self.session),
            ("model", self.model),
            ("result", self.result),
            ("note", self.note),
        ];
        format!("{{{}}}", fields.map(|(k, v)| format!("\"{k}\":{}", jstr(v))).join(","))
    }
}

pub fn log_dir(p: &Project) -> Result<PathBuf, QErr> {
    Ok(p.path("process_log")?.join("steps"))
}

const TRIES: usize = 40;
const PAUSE: Duration = Duration::from_millis(25);

/// Tries for about a second; `Ok(None)` of `attempt` = another process holds the file.
fn locked<T>(file: &Path, mut attempt: impl FnMut() -> Result<Option<T>, QErr>) -> Result<T, QErr> {
    for _ in 0..TRIES {
        if let Some(held) = attempt()? {
            return Ok(held);
        }
        std::thread::sleep(PAUSE);
    }
    core::fail(format!(
        "could not lock '{}' (another writer holds it); nothing was changed - run it again.",
        file.display()
    ))
}

/// Appends one line and reads it back. The file name comes from `when`.
pub fn add_step_line(p: &Project, when: &PyDt, line: &Line) -> Result<PathBuf, QErr> {
    let folder = log_dir(p)?;
    core::ensure_dir(&folder)?;
    let file = folder.join(strftime(when, "%Y-%m") + ".jsonl");
    let mut lock = locked(&file, || {
        FileLock::try_acquire(&file)
            .map_err(|e| QErr::failed(format!("{}: {}", e.msg, text::repr(&file.to_string_lossy()))))
    })?;
    let written = append(lock.file(), &line.json(when)).map_err(|e| os_error(&e, &file))?;
    if !written {
        return core::fail(format!("re-read of '{}' does not contain the line just written.", file.display()));
    }
    Ok(file)
}

/// One `write` of the line (a missing final newline is added first); true when the same bytes come back.
fn append(f: &mut File, line: &str) -> std::io::Result<bool> {
    let end = f.seek(SeekFrom::End(0))?;
    let mut data = Vec::with_capacity(line.len() + 2);
    if end > 0 {
        let mut last = [0u8; 1];
        f.seek(SeekFrom::End(-1))?;
        f.read_exact(&mut last)?;
        if last != *b"\n" {
            data.push(b'\n');
        }
    }
    data.extend_from_slice(line.as_bytes());
    data.push(b'\n');
    f.write_all(&data)?;
    Ok(read_from(f, end)? == data)
}

fn read_from(f: &mut File, start: u64) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    f.seek(SeekFrom::Start(start))?;
    f.read_to_end(&mut data)?;
    Ok(data)
}

/// A month file as text. `purge` rewrites the file in place, so the reader waits for it; a file system without locks
/// must not stop a report, so any other answer than "held" reads on.
fn read_log(file: &Path) -> Result<String, QErr> {
    let mut f = File::open(file).map_err(|e| os_error(&e, file))?;
    for _ in 0..TRIES {
        match f.try_lock_shared() {
            Err(TryLockError::WouldBlock) => std::thread::sleep(PAUSE),
            _ => break,
        }
    }
    Ok(core::decode_text(&read_from(&mut f, 0).map_err(|e| os_error(&e, file))?))
}

/// One step-log event.
#[derive(Debug, Clone)]
pub struct Ev {
    pub at: PyDt,
    pub event: &'static str,
    /// The T-ID when the written id is an alias of one.
    pub task: String,
    /// `task` in lower case: what is compared.
    pub key: String,
    /// The id as written, in its one spelling.
    pub raw: String,
    pub step: String,
    pub type_: String,
    pub session: String,
    pub model: String,
    pub result: String,
    /// `file:line` for the reader, then the same for purge, with the text of the line.
    pub src: String,
    pub file: String,
    pub line: usize,
    pub text: String,
}

fn parse_event(line: &str, amap: &AliasMap) -> Option<Ev> {
    let o = pyjson::loads(line).ok()?;
    let get = |name: &str| core::s(o.get(name));
    let at = get("at");
    let at = if has_form(&at, "0000-00-00T00:00:00") { core::parse_at(&at)? } else { return None };
    let (event, id) = (get("event"), get("task"));
    let event = EVENTS.iter().find(|e| **e == event)?;
    if id.is_empty() {
        return None;
    }
    let task = resolve_task(&id, amap);
    Some(Ev {
        at,
        event,
        key: task.to_lowercase(),
        task,
        raw: task_key(&id),
        step: get("step"),
        type_: get("type"),
        session: get("session"),
        model: get("model"),
        result: get("result"),
        src: String::new(),
        file: String::new(),
        line: 0,
        text: line.to_owned(),
    })
}

/// Reads `<process_log>/steps/*.jsonl`, only the month files from `from` to `to` (`yyyy-MM`) when given. Returns the
/// events sorted by time (same second: the written order) and the unreadable `file:line` list.
pub fn read_events(
    p: &Project,
    from: Option<&str>,
    to: Option<&str>,
    amap: &AliasMap,
) -> Result<(Vec<Ev>, Vec<String>), QErr> {
    let (folder, lg) = (log_dir(p)?, p.rel("process_log")?);
    let (mut events, mut bad) = (Vec::new(), Vec::new());
    for name in core::path_list_in(&folder, false, "*.jsonl")? {
        let month = name.get(..7).unwrap_or("");
        let is_log = name.len() == "0000-00.jsonl".len() && has_form(month, "0000-00");
        if !is_log || from.is_some_and(|m| month < m) || to.is_some_and(|m| month > m) {
            continue;
        }
        for (i, line) in read_log(&folder.join(&name))?.replace("\r\n", "\n").split('\n').enumerate() {
            if text::strip(line).is_empty() {
                continue;
            }
            let src = format!("{lg}/steps/{name}:{}", i + 1);
            match parse_event(line, amap) {
                Some(e) => events.push(Ev { src, file: name.clone(), line: i + 1, ..e }),
                None => bad.push(src),
            }
        }
    }
    events.sort_by_key(|e| e.at.naive);
    Ok((events, bad))
}

/// The events a new line is checked against: this month and the one before.
fn recent(p: &Project, when: &PyDt, amap: &AliasMap) -> Result<Vec<Ev>, QErr> {
    Ok(read_events(p, Some(&add_months(when, -1)), Some(&add_months(when, 0)), amap)?.0)
}

pub struct Step<'a> {
    pub start: &'a Ev,
    pub end: &'a Ev,
}

/// `end` is the resume, or the moment at which a wait that is still open is counted.
pub struct Wait<'a> {
    pub ev: &'a Ev,
    pub resume: Option<&'a Ev>,
    pub end: PyDt,
}

#[derive(Default)]
pub struct Pairs<'a> {
    pub steps: Vec<Step<'a>>,
    pub waits: Vec<Wait<'a>>,
    /// `(why, event)`.
    pub unpaired: Vec<(&'static str, &'a Ev)>,
    pub open_starts: Vec<&'a Ev>,
    pub open_waits: Vec<&'a Ev>,
}

/// start/end (by task and step, matched by session) and wait/resume (by task). Never guesses: leftovers are unpaired.
pub fn pairs(events: &[Ev]) -> Pairs<'_> {
    let mut r = Pairs::default();
    // The open starts, each with the number of its task and step in the order of their first start: the report lists
    // them in that order.
    let mut number: HashMap<(&str, String), usize> = HashMap::new();
    let mut open: Vec<(usize, &Ev)> = Vec::new();
    for e in events {
        let k = (e.key.as_str(), e.step.to_lowercase());
        let waiting = r.open_waits.iter().position(|w| w.key == e.key);
        match e.event {
            "start" => {
                let next = number.len();
                let n = *number.entry(k).or_insert(next);
                if open.iter().any(|(m, x)| *m == n && ieq(&x.session, &e.session)) {
                    r.unpaired.push((START_AGAIN, e));
                } else {
                    open.push((n, e));
                }
            }
            "end" => {
                let n = number.get(&k);
                let fits =
                    |(m, x): &(usize, &Ev)| Some(m) == n && (e.session.is_empty() || ieq(&x.session, &e.session));
                let hits: Vec<usize> = open.iter().enumerate().filter(|(_, o)| fits(o)).map(|(i, _)| i).collect();
                match hits.as_slice() {
                    [one] => r.steps.push(Step { start: open.remove(*one).1, end: e }),
                    _ => r.unpaired.push((END_ALONE, e)),
                }
            }
            "wait" if waiting.is_some() => r.unpaired.push((WAIT_AGAIN, e)),
            "wait" => r.open_waits.push(e),
            _ => match waiting {
                Some(i) => r.waits.push(Wait { ev: r.open_waits.remove(i), resume: Some(e), end: e.at }),
                None => r.unpaired.push((RESUME_ALONE, e)),
            },
        }
    }
    open.sort_by_key(|(n, _)| *n);
    r.open_starts = open.into_iter().map(|(_, e)| e).collect();
    r.unpaired.extend(r.open_starts.iter().map(|e| (START_OPEN, *e)));
    r.unpaired.extend(r.open_waits.iter().map(|e| (WAIT_OPEN, *e)));
    r
}

pub fn minutes(a: &PyDt, b: &PyDt) -> f64 {
    round_n(core::seconds_between(b, a) / 60.0, 1)
}

/// Waiting minutes of the task `key` (lower case) between `a` and `b`.
pub fn wait_in(waits: &[Wait], key: &str, a: &PyDt, b: &PyDt) -> f64 {
    let mut total = 0.0;
    for w in waits.iter().filter(|w| w.ev.key == key) {
        let st = if w.ev.at.naive > a.naive { &w.ev.at } else { a };
        let en = if w.end.naive < b.naive { &w.end } else { b };
        total += (core::seconds_between(en, st) / 60.0).max(0.0);
    }
    round_n(total, 1)
}

/// `sum()` of floats: Python 3.12 and newer carry the rounding error along, and an average on a tie shows it.
pub fn sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let (mut total, mut lost) = (0.0f64, 0.0f64);
    for x in values {
        let t = total + x;
        lost += if total.abs() >= x.abs() { (total - t) + x } else { (x - t) + total };
        total = t;
    }
    total + lost
}

fn fmt_min(m: f64) -> String {
    format!("{m:.1}")
}

fn fmt_at(when: &PyDt) -> String {
    strftime(when, "%Y-%m-%d %H:%M")
}

/// `text`, or `other` when it is empty.
fn or<'a>(t: &'a str, other: &'a str) -> &'a str {
    if t.is_empty() { other } else { t }
}

fn cell(t: &str) -> String {
    or(t, "-").replace('|', "\\|")
}

fn csv_field(t: &str) -> String {
    let formula = t.starts_with(['=', '+', '@', '\t', '\r', '-']);
    let t = if formula { format!("'{t}") } else { t.to_owned() }; // a cell Excel would read as a formula becomes text
    if t.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
}

// ---------------------------------------------------------------- commands

fn start(p: &Project, a: &Opts) -> Result<i32, QErr> {
    let t = task_id(a.task)?;
    let code = step_code(a.step)?;
    let who = clean_text("as", a.as_, 60)?;
    if who.is_empty() {
        return refuse("--as <session title> is required for start.");
    }
    if !a.type_.is_empty() && !matches(&TYPE, a.type_) {
        return refuse(format!("--type '{}' must be a short lowercase slug (a-z 0-9 -, max 40).", a.type_));
    }
    let model = clean_text("model", a.model, 40)?;
    let note = clean_text("note", a.note, 300)?;
    if code == "OTHER" && note.is_empty() {
        return refuse("step OTHER needs --note (what the step is).");
    }
    let when = core::now();
    let amap = alias_map(p)?;
    let task = resolve_task(&t, &amap);
    let events = recent(p, &when, &amap)?;
    let same = |x: &&Ev| ieq(&x.key, &task) && ieq(&x.step, code) && ieq(&x.session, &who);
    if let Some(x) = pairs(&events).open_starts.into_iter().find(same) {
        return refuse(format!(
            "{t} {code} already started at {} by {who}; end it first (end {t} --step {code} --result PARTIAL).",
            fmt_at(&x.at)
        ));
    }
    let line = Line {
        event: "start",
        task: &t,
        step: code,
        type_: a.type_,
        session: &who,
        model: &model,
        note: &note,
        ..Line::default()
    };
    let f = add_step_line(p, &when, &line)?;
    let alias = if task == t { String::new() } else { format!(" (= {task})") };
    out(format!(
        "OK: start {t}{alias} {code} {} ({who}) -> {}/steps/{}",
        fmt_at(&when),
        p.rel("process_log")?,
        core::file_name(&f)
    ));
    Ok(0)
}

fn end(p: &Project, a: &Opts) -> Result<i32, QErr> {
    let t = task_id(a.task)?;
    let code = step_code(a.step)?;
    let up = or(a.result, "OK").to_uppercase();
    let Some(result) = RESULTS.iter().find(|r| **r == up) else {
        return refuse(format!("--result '{}' (allowed: {}).", a.result, RESULTS.join(", ")));
    };
    let who = clean_text("as", a.as_, 60)?;
    let note = clean_text("note", a.note, 300)?;
    let when = core::now();
    let amap = alias_map(p)?;
    let key = resolve_task(&t, &amap).to_lowercase();
    let events = recent(p, &when, &amap)?;
    let mut pr = pairs(&events);
    let mine = |x: &&&Ev| x.key == key && ieq(&x.step, code) && (who.is_empty() || ieq(&x.session, &who));
    let cand: Vec<&Ev> = pr.open_starts.iter().filter(mine).copied().collect();
    let st = match cand.as_slice() {
        [one] => *one,
        [] => {
            let by = if who.is_empty() { String::new() } else { format!(" by {who}") };
            return refuse(format!("no open start for {t} {code}{by} (start it first; nothing is guessed)."));
        }
        many => {
            let names: Vec<&str> = many.iter().map(|x| x.session.as_str()).collect();
            return refuse(format!(
                "{} open starts for {t} {code} ({}); give --as <session title>.",
                many.len(),
                names.join(", ")
            ));
        }
    };
    let line = Line {
        event: "end",
        task: &t,
        step: code,
        type_: &st.type_,
        session: &st.session,
        model: &st.model,
        result,
        note: &note,
    };
    add_step_line(p, &when, &line)?;
    pr.waits.extend(pr.open_waits.iter().map(|w| Wait { ev: w, resume: None, end: when }));
    out(format!(
        "OK: end {t} {code} {result} {} - {} min (waiting {} min)",
        fmt_at(&when),
        fmt_min(minutes(&st.at, &when)),
        fmt_min(wait_in(&pr.waits, &key, &st.at, &when))
    ));
    Ok(0)
}

fn wait(p: &Project, a: &Opts, resume: bool) -> Result<i32, QErr> {
    let t = task_id(a.task)?;
    let who = clean_text("as", a.as_, 60)?;
    let note = clean_text("note", a.note, 300)?;
    if !resume && note.is_empty() {
        return refuse("wait needs --note (what the owner must answer).");
    }
    let when = core::now();
    let amap = alias_map(p)?;
    let key = resolve_task(&t, &amap).to_lowercase();
    let events = recent(p, &when, &amap)?;
    let open = pairs(&events).open_waits.into_iter().find(|x| x.key == key);
    let (event, said) = match (resume, open) {
        (false, Some(w)) => {
            return refuse(format!("{t} is already waiting since {}; resume it first.", fmt_at(&w.at)));
        }
        (true, None) => return refuse(format!("{t} is not waiting (no open wait).")),
        (false, None) => ("wait", String::new()),
        (true, Some(w)) => ("resume", format!(" - waited {} min", fmt_min(minutes(&w.at, &when)))),
    };
    add_step_line(p, &when, &Line { event, task: &t, session: &who, note: &note, ..Line::default() })?;
    out(format!("OK: {event} {t} {}{said}", fmt_at(&when)));
    Ok(0)
}

/// The steps of a report and what is asked about them.
struct Report<'a> {
    rows: Vec<Step<'a>>,
    waits: Vec<Wait<'a>>,
    /// task key -> the type of its first start that has one.
    types: HashMap<&'a str, &'a str>,
}

impl<'a> Report<'a> {
    fn type_of(&self, key: &str) -> &'a str {
        self.types.get(key).copied().unwrap_or("")
    }

    fn waited(&self, x: &Step) -> f64 {
        wait_in(&self.waits, &x.start.key, &x.start.at, &x.end.at)
    }

    /// The nine common values of a row: task to result (the model is only in the CSV).
    fn cells(&self, x: &Step<'a>) -> [String; 9] {
        let st = x.start;
        [
            st.task.clone(),
            self.type_of(&st.key).to_owned(),
            st.step.clone(),
            st.session.clone(),
            fmt_at(&st.at),
            fmt_at(&x.end.at),
            fmt_min(minutes(&st.at, &x.end.at)),
            fmt_min(self.waited(x)),
            x.end.result.clone(),
        ]
    }

    fn csv(&self) -> String {
        let mut t = String::from("task,type,step,session,model,start,end,minutes,waiting_minutes,result\r\n");
        for x in &self.rows {
            let mut fields = self.cells(x).to_vec();
            fields.insert(4, x.start.model.clone());
            t += &(fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(",") + "\r\n");
        }
        t
    }

    /// The rows of each task, in the order of the first row.
    fn tasks(&self) -> Vec<Vec<&Step<'a>>> {
        let mut tasks: Vec<Vec<&Step<'a>>> = Vec::new();
        let mut at: HashMap<&str, usize> = HashMap::new();
        for x in &self.rows {
            let next = tasks.len();
            match tasks.get_mut(*at.entry(&x.start.key).or_insert(next)) {
                Some(rows) => rows.push(x),
                None => tasks.push(vec![x]),
            }
        }
        tasks
    }

    fn print(&self) {
        out("## Steps\n");
        out("| Task | Type | Step | Session | Start | End | Minutes | Waiting min | Result |");
        out("|---|---|---|---|---|---|---:|---:|---|");
        for x in &self.rows {
            let [task, ty, step, session, start, end, min, waited, result] = self.cells(x);
            out(format!(
                "| {} | {} | {step} | {} | {start} | {end} | {min} | {waited} | {} |",
                cell(&task),
                cell(&ty),
                cell(&session),
                cell(&result)
            ));
        }
        if self.rows.is_empty() {
            out("| - | - | - | - | - | - | - | - | - |");
        }
        let tasks = self.tasks();
        self.print_tasks(&tasks);
        self.print_types(&tasks);
    }

    fn print_tasks(&self, tasks: &[Vec<&Step>]) {
        out("\n## Per task\n");
        out(
            "| Task | Type | Steps | First start | Last end | Span min | Step min (sum) | Waiting min | Work min (span - \
             waiting) |",
        );
        out("|---|---|---:|---|---|---:|---:|---:|---:|");
        for rows in tasks {
            let first = rows.iter().map(|x| x.start).min_by_key(|e| e.at.naive);
            let last = rows.iter().map(|x| x.end).max_by_key(|e| e.at.naive);
            let (Some(first), Some(last)) = (first, last) else { continue };
            let task = rows.first().map_or("", |x| &x.start.task);
            let span = minutes(&first.at, &last.at);
            let waited = wait_in(&self.waits, &first.key, &first.at, &last.at);
            out(format!(
                "| {task} | {} | {} | {} | {} | {} | {} | {} | {} |",
                cell(self.type_of(&first.key)),
                rows.len(),
                fmt_at(&first.at),
                fmt_at(&last.at),
                fmt_min(span),
                fmt_min(sum(rows.iter().map(|x| minutes(&x.start.at, &x.end.at)))),
                fmt_min(waited),
                fmt_min(round_n(span - waited, 1))
            ));
        }
        if tasks.is_empty() {
            out("| - | - | - | - | - | - | - | - | - |");
        }
    }

    fn print_types(&self, tasks: &[Vec<&Step>]) {
        out("\n## Per type - step order\n");
        out("| Type | Tasks | Step order (start time, repeats folded) |");
        out("|---|---:|---|");
        let type_name = |x: &Step| or(self.type_of(&x.start.key), "(none)");
        let mut types: Vec<&str> = Vec::new();
        for ty in tasks.iter().filter_map(|rows| rows.first()).map(|x| type_name(x)) {
            if !types.contains(&ty) {
                types.push(ty);
            }
        }
        let mut averages = Vec::new();
        for ty in &types {
            let mut orders: Vec<(String, usize)> = Vec::new();
            for rows in tasks.iter().filter(|rows| rows.first().is_some_and(|x| type_name(x) == *ty)) {
                let mut rows = rows.clone();
                rows.sort_by_key(|x| x.start.at.naive);
                let mut codes: Vec<&str> = rows.iter().map(|x| x.start.step.as_str()).collect();
                codes.dedup();
                let order = codes.join(ARROW);
                match orders.iter_mut().find(|(o, _)| *o == order) {
                    Some((_, n)) => *n += 1,
                    None => orders.push((order, 1)),
                }
            }
            orders.sort_by_key(|(_, n)| Reverse(*n));
            for (i, (order, n)) in orders.iter().enumerate() {
                out(format!("| {ty} | {n} | {}{order} |", if i == 0 { "usual: " } else { "" }));
            }
            for code in STEPS {
                let rows: Vec<&Step> =
                    self.rows.iter().filter(|x| x.start.step == *code && type_name(x) == *ty).collect();
                if rows.is_empty() {
                    continue;
                }
                let average = |total: f64| fmt_min(round_n(total / rows.len() as f64, 1));
                averages.push(format!(
                    "| {ty} | {code} | {} | {} | {} |",
                    rows.len(),
                    average(sum(rows.iter().map(|x| minutes(&x.start.at, &x.end.at)))),
                    average(sum(rows.iter().map(|x| self.waited(x))))
                ));
            }
        }
        if types.is_empty() {
            out("| - | - | - |");
        }
        out("\n## Per type - average minutes per step\n");
        out("| Type | Step | Count | Avg min | Avg waiting min |");
        out("|---|---|---:|---:|---:|");
        averages.iter().for_each(out);
        if averages.is_empty() {
            out("| - | - | - | - | - |");
        }
    }
}

/// `report --csv`: a new file, never over an old one. The byte order mark makes Excel read it as UTF-8.
fn write_csv(path: &Path, t: &str) -> Result<(), QErr> {
    if path.exists() {
        return refuse(format!("'{}' exists; choose a new file name (report never overwrites).", path.display()));
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(format!("\u{feff}{t}").as_bytes()))
        .map_err(|e| os_error(&e, path))
}

fn report(p: &Project, a: &Opts) -> Result<i32, QErr> {
    let (from, to) = (to_day(a.from, "from")?, to_day(a.to, "to")?);
    if !a.type_.is_empty() && !matches(&TYPE, a.type_) {
        return refuse(format!("--type '{}' must be a short lowercase slug.", a.type_));
    }
    let amap = alias_map(p)?;
    let only = if a.task.is_empty() { None } else { Some(resolve_task(&task_id(a.task)?, &amap).to_lowercase()) };
    // read one month more on each side so pairs across a month edge stay whole; filter after pairing
    let (first, last) = (from.map(|d| add_months(&d, -1)), to.map(|d| add_months(&d, 1)));
    let (events, bad) = read_events(p, first.as_deref(), last.as_deref(), &amap)?;
    let Pairs { steps, waits, unpaired, .. } = pairs(&events);
    let mut types: HashMap<&str, &str> = HashMap::new();
    for e in events.iter().filter(|e| e.event == "start" && !e.type_.is_empty()) {
        types.entry(&e.key).or_insert(&e.type_);
    }
    let till = to.map(|d| next_day(&d));
    let keep = |e: &Ev| {
        only.as_ref().is_none_or(|k| *k == e.key)
            && (a.type_.is_empty() || types.get(e.key.as_str()).is_some_and(|t| *t == a.type_))
            && from.is_none_or(|d| e.at.naive >= d.naive)
            && till.is_none_or(|d| e.at.naive < d.naive)
    };
    let rows: Vec<Step> = steps.into_iter().filter(|x| keep(x.start)).collect();
    let unpaired: Vec<_> = unpaired.into_iter().filter(|(_, e)| keep(e)).collect();
    let mut merged: Vec<String> = Vec::new();
    for e in events.iter().filter(|e| e.raw != e.task && keep(e)) {
        let line = format!("- {} -> {}", e.raw, e.task);
        if !merged.contains(&line) {
            merged.push(line);
        }
    }
    let r = Report { rows, waits, types };
    if !a.csv.is_empty() {
        let path = qfs::abspath(Path::new(a.csv));
        write_csv(&path, &r.csv())?;
        out(format!("OK: CSV {} step row(s) -> {}", r.rows.len(), path.display()));
        if !unpaired.is_empty() || !bad.is_empty() {
            out(format!(
                "note: {} unpaired event(s), {} unreadable line(s) - not in the CSV; run report without --csv to list \
                 them.",
                unpaired.len(),
                bad.len()
            ));
        }
        return Ok(0);
    }
    let asked = [("task", a.task), ("type", a.type_), ("from", a.from), ("to", a.to)];
    let asked: Vec<String> = asked.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k} {v}")).collect();
    let asked = if asked.is_empty() { String::new() } else { format!(" ({})", asked.join(", ")) };
    out(format!("# Step log report{asked}\n"));
    r.print();
    if !merged.is_empty() {
        out("\n## Task ids merged (alias -> T-ID)\n");
        merged.iter().for_each(out);
    }
    out("\n## Unpaired events (not counted)\n");
    if unpaired.is_empty() && bad.is_empty() {
        out("- none");
    }
    let part = |word: &str, t: &str| if t.is_empty() { String::new() } else { format!("{word}{t}") };
    for (kind, e) in &unpaired {
        out(format!(
            "- {kind}: {} {}{} at {}{} ({})",
            e.event,
            e.task,
            part(" ", &e.step),
            fmt_at(&e.at),
            part(" by ", &e.session),
            e.src
        ));
    }
    bad.iter().for_each(|b| out(format!("- unreadable line: {b}")));
    Ok(0)
}

// ---------------------------------------------------------------- purge

const LOG_HEADER: &str = "# TRASH-LOG\n\nWritten by flow trash, one line per action. Size is in bytes.\n\n\
                          | Time | Action | Id | Original path | Trash path | Size | Reason | By |\n\
                          |---|---|---|---|---|---|---|---|\n";

/// Where a purge puts what it moves, and what it writes about it.
struct Purge<'a> {
    p: &'a Project,
    /// `<trash>/<yyyyMMdd>/<process_log>`, as a path and as shown.
    base: PathBuf,
    shown: String,
    lg: String,
    when: PyDt,
    who: String,
    why: String,
}

impl Purge<'_> {
    /// One line in `<trash>/TRASH-LOG.md`, in the table of the trash command (header made on first use). The id is
    /// '-': moved log lines and turn files are not trash items (trash restore does not take them back; copy by hand).
    fn log(&self, act: &str, src: &Path, dst: &Path, size: u64) -> Result<(), QErr> {
        let trash = self.p.path("trash")?;
        core::ensure_dir(&trash)?;
        let file = trash.join("TRASH-LOG.md");
        let rel = |full: &Path, from: &Path| Ok::<_, QErr>(qfs::as_posix(Path::new(&qfs::relpath(full, from)?)));
        let cells = [
            strftime(&self.when, "%Y-%m-%d %H:%M:%S"),
            act.to_owned(),
            "-".to_owned(),
            rel(src, &self.p.root)?,
            rel(dst, &trash)?,
            size.to_string(),
            self.why.clone(),
            self.who.clone(),
        ];
        let cells = cells.map(|c| {
            let plain = c.replace(|c: char| c.is_ascii_control(), " ").replace('|', "/");
            or(&text::split_ws(&plain).join(" "), "-").to_owned()
        });
        let header = if file.is_file() { "" } else { LOG_HEADER };
        core::add_line(&file, &format!("{header}| {} |", cells.join(" | ")))
    }

    /// Moves `lines` (number -> text) of the month file `name` to the trash.
    fn move_lines(&self, name: &str, lines: &BTreeMap<usize, &str>) -> Result<(), QErr> {
        let (src, dst) = (log_dir(self.p)?.join(name), self.base.join("steps").join(name));
        let io = |e: std::io::Error| os_error(&e, &src);
        // Not FileLock: a file opened for appending cannot be made shorter on Windows.
        let mut f = locked(&src, || {
            let f = OpenOptions::new().read(true).write(true).open(&src).map_err(io)?;
            match f.try_lock() {
                Ok(()) => Ok(Some(f)),
                Err(TryLockError::WouldBlock) => Ok(None),
                Err(TryLockError::Error(e)) => Err(io(e)),
            }
        })?;
        let now = core::decode_text(&read_from(&mut f, 0).map_err(io)?).replace("\r\n", "\n");
        let now: Vec<&str> = now.split('\n').collect();
        if let Some(no) = lines.iter().find(|(no, t)| now.get(**no - 1) != Some(*t)).map(|(no, _)| no) {
            return core::fail(format!(
                "{}/steps/{name} changed while purge ran (line {no}); nothing was moved from it - run purge again.",
                self.lg
            ));
        }
        // 1. copy the lines to the trash (append; restorable), re-read
        let moved = lines.values().copied().collect::<Vec<_>>().join("\n");
        core::ensure_dir(&self.base.join("steps"))?;
        core::add_line(&dst, &moved)?;
        if !core::read_text(&dst)?.contains(&format!("{moved}\n")) {
            return core::fail(format!(
                "re-read of '{}' does not contain the moved lines; {name} left unchanged.",
                dst.display()
            ));
        }
        // 2. rewrite the month file without them (under the lock). The kept text goes over the start of the old text
        // before the rest is cut off: a stop in between loses no line.
        let kept: String = now
            .iter()
            .enumerate()
            .filter(|(i, t)| !lines.contains_key(&(i + 1)) && !text::strip(t).is_empty())
            .map(|(_, t)| format!("{t}\n"))
            .collect();
        let rewrite = |f: &mut File| {
            f.seek(SeekFrom::Start(0))?;
            f.write_all(kept.as_bytes())?;
            f.set_len(kept.len() as u64)?;
            read_from(f, 0)
        };
        if rewrite(&mut f).map_err(io)? != kept.as_bytes() {
            return core::fail(format!(
                "re-read of '{}' differs after the rewrite (the moved lines are safe in '{}').",
                src.display(),
                dst.display()
            ));
        }
        drop(f);
        self.log("MoveLines", &src, &dst, moved.len() as u64 + 1)
    }

    /// Moves one turn file; false when another program holds it.
    fn move_file(&self, src: &Path, dst: &Path) -> Result<bool, QErr> {
        let size = std::fs::metadata(src).map_err(|e| os_error(&e, src))?.len();
        core::ensure_dir(&self.base.join("turns"))?;
        if std::fs::rename(src, dst).is_err() {
            return Ok(false);
        }
        self.log("Move", src, dst, size)?;
        Ok(true)
    }
}

fn purge(p: &Project, a: &Opts) -> Result<i32, QErr> {
    let (lg, tr) = (p.rel("process_log")?, p.rel("trash")?);
    if core::prop(p.get("steplog"), "purge_enabled").is_some_and(|on| !pyjson::truthy(on)) {
        return refuse(
            "purge is off (steplog.purge_enabled = false in .workflow/workflow.config.json); remove old log files with \
             the project's own cleanup route.",
        );
    }
    let days = match a.days {
        Some(n) => n,
        None => p.number("steplog", "purge_days", 90.0)? as i64,
    };
    if !(1..=3650).contains(&days) {
        return refuse(format!("--days must be between 1 and 3650 (got {days})."));
    }
    let who = if a.dry_run { String::new() } else { clean_text("as", a.as_, 60)? };
    if who.is_empty() && !a.dry_run {
        return refuse(format!(
            "--as <session title> is required for purge (it is the By column of {tr}/TRASH-LOG.md); --dry-run only \
             lists."
        ));
    }
    let when = core::now();
    let cut = midnight(&when).naive - DAY * days as u32; // older items move
    let target = format!("{}/{lg}", strftime(&when, "%Y%m%d"));
    let u = Purge {
        p,
        base: core::join(&p.path("trash")?, &target),
        shown: format!("{tr}/{target}"),
        why: format!("{lg} retention {days} days"),
        lg,
        when,
        who,
    };
    let lg = &u.lg;
    let tag = if a.dry_run { "would move" } else { "moved" };
    // step lines: whole pairs only whose newer event is before the cut-off, plus orphan end / resume / repeated start /
    // repeated wait before the cut-off. Open starts / waits stay.
    let events = read_events(p, None, None, &alias_map(p)?)?.0;
    let pr = pairs(&events);
    let old = |e: &Ev| e.at.naive < cut;
    let mut sel: Vec<&Ev> = pr.steps.iter().filter(|x| old(x.end)).flat_map(|x| [x.start, x.end]).collect();
    for w in &pr.waits {
        if let Some(resume) = w.resume.filter(|e| old(e)) {
            sel.extend([w.ev, resume]);
        }
    }
    let (orphans, open): (Vec<_>, Vec<_>) =
        pr.unpaired.iter().filter(|(_, e)| old(e)).partition(|(kind, _)| ORPHANS.contains(kind));
    sel.extend(orphans.iter().map(|(_, e)| *e));
    let mut by_file: BTreeMap<&str, BTreeMap<usize, &str>> = BTreeMap::new();
    for e in sel {
        by_file.entry(&e.file).or_default().insert(e.line, &e.text);
    }
    let n_lines: usize = by_file.values().map(BTreeMap::len).sum();
    for (name, lines) in &by_file {
        if !a.dry_run {
            u.move_lines(name, lines)?;
        }
        out(format!("  {tag} {} step line(s): {lg}/steps/{name} -> {}/steps/{name}", lines.len(), u.shown));
    }
    // turn day files dated before the cut-off: the whole file moves
    let mut n_turns = 0;
    let turn_dir = p.path("process_log")?.join("turns");
    for name in core::path_list_in(&turn_dir, false, "*.jsonl")? {
        let day = name.get(..10).filter(|_| name.len() == "0000-00-00.jsonl".len()).and_then(parse_day);
        let Some(day) = day.map(|d| strftime(&d, "%Y-%m-%d")).filter(|_| day.is_some_and(|d| d.naive < cut)) else {
            continue;
        };
        let (mut free, mut n) = (name.clone(), 2);
        while u.base.join("turns").join(&free).exists() {
            free = format!("{day}-{n}.jsonl");
            n += 1;
        }
        if !a.dry_run && !u.move_file(&turn_dir.join(&name), &u.base.join("turns").join(&free))? {
            out(format!("  skipped (in use, try again later): {lg}/turns/{name}"));
            continue;
        }
        out(format!("  {tag} turn file: {lg}/turns/{name} -> {}/turns/{free}", u.shown));
        n_turns += 1;
    }
    let head = if a.dry_run { "DRY RUN (nothing changed)" } else { "OK" };
    let tail = if !a.dry_run && n_lines + n_turns > 0 {
        format!(" -> {}/ (logged in {tr}/TRASH-LOG.md)", u.shown)
    } else {
        String::new()
    };
    out(format!(
        "{head}: purge --days {days} (cut-off {}, older items {tag}): {n_lines} step line(s) from {} month file(s), \
         {n_turns} turn file(s){tail}",
        strftime(&PyDt { naive: cut, offset: None }, "%Y-%m-%d"),
        by_file.len()
    ));
    if !open.is_empty() {
        out(format!(
            "note: {} open start / wait older than the cut-off kept (no half pairs); close them or they stay.",
            open.len()
        ));
    }
    Ok(0)
}

/// `q flow steplog …`
pub fn steplog(p: &Project, a: &Opts) -> Result<i32, QErr> {
    p.rel("process_log")?;
    p.rel("trash")?; // a wrong path is refused at once, by every action
    match a.action.to_lowercase().as_str() {
        "start" => start(p, a),
        "end" => end(p, a),
        "wait" => wait(p, a, false),
        "resume" => wait(p, a, true),
        "report" => report(p, a),
        "purge" => purge(p, a),
        _ => refuse(format!("action '{}' is not start, end, wait, resume, report or purge.", a.action)),
    }
}
