//! Port of plugins/q-flow/scripts/cardflow/tasks.py @2ae219f595d4.
//!
//! The task protocol of mode multi: several sessions, no fixed roles. `q flow task <command> [args]`.
//!
//! One folder per task: <tasks.dir>/<ID>/ (default .workflow/tasks/<ID>/). Each file has ONE writer:
//!   TASK.json       the session that runs "task new" (once; "task edit" replaces it and keeps the old one in history/)
//!   CLAIM.json      the session holding the task: worker, claim_token, lease_until, notes[] …
//!   SUBMIT.json     the holder, at "submit": files[] (path + sha256), report; history/ after "resume" or "release"
//!   RESULT.json     the holder, at "done", or the coordinating session, at "close" (closed_by): files[] (path +
//!                   sha256), check, choices[] (CHOICE-n), report
//!   STOP.json       any session (usually the coordinating one): kind stop | cancel, reason, by, at
//!   DECISIONS.json  the coordinating session through "task decide" (`decisions`)
//!   history/        the command: an old CLAIM.json (takeover, release), a handled STOP.json (release) or a copy of the
//!                   TASK.json before an edit
//! "task archive" moves the whole folder of an old finished task, unchanged, to <tasks.dir>-archive/<ID>/.
//! Generated (never edited by hand): STATUS.md and status.json next to the tasks folder. Every command writes one line
//! to <paths.process_log>/tasks.log; claim and done add one line to models.jsonl there.
//!
//! State, read from the files only: OPEN (TASK only) -> CLAIMED (CLAIM, lease not over) -> SUBMITTED (SUBMIT: handed in,
//! waits for a check; no lease) -> EXPIRED (lease over) -> DONE (RESULT); STOPPED (STOP kind stop, until the holder
//! releases the task) and CANCELLED (STOP kind cancel, final).
//! The holder of a cancelled task can still write a note and release it; until then, or until the lease is over, its
//! write set counts as held.
//!
//! Atomic claim: every command that writes takes ONE lock file <tasks.dir>/.lock, created exclusively; inside the lock
//! it reads the state, checks the write-set overlap with every held task and the limits, then writes through a
//! temporary file. A lock older than 60 seconds is an abandoned one: it is removed and logged. On different branches
//! (cloud), commit CLAIM.json at once; when the push is refused, pull and claim again: the task then shows as held.
//! Fencing: renew, note, submit, resume, done and release need the claim_token printed by claim / takeover. Times are
//! UTC.
//!
//! Exit codes: 0 done, 1 refused (one line "REFUSED: ..."), 4 a STOP is pending for the task.

use crate::core::{self, CFG_REL, Project, out, refuse, s, sv};
use crate::{cards, cli, decisions, tiers};
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::exit::FLOW_STOP_PENDING;
use qlib::lock::ExclFile;
use qlib::pyjson::{self, Map, Value, repr};
use qlib::re::{StaticRe, flags};
use qlib::time::{self, Clock};
use qlib::{obj, re_static, text};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CHECK_LEVELS: &[&str] = &["none", "light", "full"];
const RECEIPT_OK: &[&str] = &["PASS", "OK"];
const RECEIPT_FAIL: &[&str] = &["FAIL"];
// T-2: `$` is the plain end; every subject is one word of the command line or one JSON value.
re_static!(ID_RE, r"^[A-Za-z0-9][A-Za-z0-9._\-]{0,63}$");
re_static!(WORKER_RE, r"^[A-Za-z0-9][A-Za-z0-9._ /\-]{0,63}$");
re_static!(CHOICE_RE, r"^CHOICE-(\d{1,3})$", flags::I);
re_static!(CHOICE_LINE, r"^(CHOICE-\d{1,3})\s*:\s*(.*)$", flags::I);
re_static!(WILDCARD, r"[*?\[\]]");
re_static!(DRIVE, r"^[A-Za-z]:");
re_static!(HEX64, r"^[0-9a-fA-F]{64}$");
re_static!(TOKENS, r"^[0-9]{1,9}$");
const LOCK_STALE: Duration = Duration::from_secs(60);
const LOCK_WAIT: Duration = Duration::from_secs(20);
const DEFAULT_DIR: &str = ".workflow/tasks";
const MAX_LEASE_MINUTES: i64 = 5_256_000; // ten years: a later end cannot be written as YYYY
const WARN_TOKENS: f64 = 200_000.0;
const MAX_WAITING: f64 = 3.0;
const OLD_DAYS: i64 = 7;
const DAY: i64 = 86_400;
const ARCHIVE_DAYS: i64 = 14;
const START_FILE_KB: f64 = 10.0;
pub const HELP: &str = include_str!("data/help/task.txt");

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&ID_RE, &WORKER_RE, &CHOICE_RE, &CHOICE_LINE, &WILDCARD, &DRIVE, &HEX64, &TOKENS]
}

pub(crate) fn is(re: &'static StaticRe, t: &str) -> bool {
    re.get().is_some_and(|r| r.match_start(t).is_some())
}

/// CHOICE-n, any case.
pub fn is_choice(t: &str) -> bool {
    is(&CHOICE_RE, t)
}

// ---------------------------------------------------------------- time: whole seconds since 1970, UTC

pub fn fmt(at: i64) -> String {
    stamp(at, "%Y-%m-%dT%H:%M:%SZ")
}

fn stamp(at: i64, format: &str) -> String {
    Clock::fixed(time::from_timestamp(at as f64)).now_utc().format(format).to_string()
}

/// 'YYYY-MM-DDTHH:MM:SSZ' (Z optional).
pub fn parse(t: &str) -> Option<i64> {
    let t = text::strip(t);
    let at = time::strptime(t.strip_suffix('Z').unwrap_or(t), "%Y-%m-%dT%H:%M:%S")?;
    Some(at.naive.and_utc().timestamp())
}

pub fn utc_now() -> i64 {
    Clock::system().time().floor() as i64
}

// ---------------------------------------------------------------- config

/// The project, the task settings and the clock of one command.
pub struct Ctx {
    pub p: Project,
    pub now: i64,
    /// tasks.dir, relative with '/'.
    pub rel: String,
    pub dir: PathBuf,
    lease: i64,
    per_worker: i64,
    total: i64,
    warn_tokens: f64,
    /// context.require_tokens: 'unknown' at claim only with --reason.
    need_tokens: bool,
    max_waiting: usize,
    start_file_kb: f64,
    pub log_dir: PathBuf,
}

/// `cfg[group][key]`: a whole number, 0 only when `zero`.
fn whole(p: &Project, key: &str, default: i64, zero: bool) -> Result<i64, QErr> {
    let Some(v) = p.cfg.get("tasks").and_then(|t| t.get(key)).filter(|v| !v.is_null()) else {
        return Ok(default);
    };
    let n = v.as_f64().filter(|n| n.fract() == 0.0 && n.abs() < 1e15).map(|n| n as i64);
    match n.filter(|n| *n > 0 || (zero && *n == 0)) {
        Some(n) => Ok(n),
        None => refuse(format!(
            "{CFG_REL}: tasks.{key} must be a {} whole number (got {}).",
            if zero { "zero or positive" } else { "positive" },
            repr(v)
        )),
    }
}

fn positive(v: Option<&Value>, default: f64, name: &str) -> Result<f64, QErr> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(default);
    };
    match v.as_f64().filter(|n| *n > 0.0) {
        Some(n) => Ok(n),
        None => refuse(format!("{CFG_REL}: {name} must be a positive number (got {}).", repr(v))),
    }
}

/// A true / false key; false when it is missing.
fn switch(v: Option<&Value>, name: &str) -> Result<bool, QErr> {
    match v.filter(|v| !v.is_null()) {
        None => Ok(false),
        Some(v) => match v.as_bool() {
            Some(on) => Ok(on),
            None => refuse(format!("{CFG_REL}: {name} must be true or false (got {}).", repr(v))),
        },
    }
}

impl Ctx {
    /// `now`: the value of the hidden option --now ('' = the clock).
    pub fn new(root: &Path, now: &str) -> Result<Ctx, QErr> {
        let now = match parse(now) {
            _ if now.is_empty() => utc_now(),
            Some(at) => at,
            None => return refuse(format!("--now '{now}' is not YYYY-MM-DDTHH:MM:SSZ.")),
        };
        let p = Project::new(root)?;
        let dir = s(p.cfg.get("tasks").and_then(|t| t.get("dir"))).replace('\\', "/");
        let rel = if dir.is_empty() { DEFAULT_DIR } else { text::strip(&dir).trim_matches('/') }.to_owned();
        if rel.contains(':') || rel.split('/').any(|x| matches!(x, "" | "..")) {
            return refuse(format!("{CFG_REL}: tasks.dir '{rel}' must be a plain relative path."));
        }
        let lease = whole(&p, "lease_minutes", 120, false)?;
        if lease > MAX_LEASE_MINUTES {
            return refuse(format!("{CFG_REL}: tasks.lease_minutes must be at most {MAX_LEASE_MINUTES}."));
        }
        let warn = p.cfg.get("context").and_then(|c| c.get("warn_tokens"));
        Ok(Ctx {
            now,
            dir: core::join(&p.root, &rel),
            rel,
            lease,
            per_worker: whole(&p, "max_active_per_worker", 1, false)?,
            total: whole(&p, "max_active_total", 0, true)?,
            warn_tokens: positive(warn, WARN_TOKENS, "context.warn_tokens")?,
            need_tokens: switch(
                p.cfg.get("context").and_then(|c| c.get("require_tokens")),
                "context.require_tokens",
            )?,
            max_waiting: positive(
                core::prop(p.get("report"), "max_waiting_items"),
                MAX_WAITING,
                "report.max_waiting_items",
            )? as usize,
            start_file_kb: positive(
                p.cfg.get("limits").and_then(|l| l.get("start_file_kb")),
                START_FILE_KB,
                "limits.start_file_kb",
            )?,
            log_dir: p.path("process_log")?,
            p,
        })
    }

    fn lease_until(&self) -> String {
        fmt(self.now + self.lease * 60)
    }

    /// The folder of an archived task ('' = the archive itself): full path and the relative path shown.
    fn archived(&self, id: &str) -> (PathBuf, String) {
        let rel = format!("{}-archive/{id}", self.rel).trim_end_matches('/').to_owned();
        (core::join(&self.p.root, &rel), rel)
    }

    /// A file next to the tasks folder: full path and the relative path shown.
    fn beside(&self, name: &str) -> (PathBuf, String) {
        let parent = self.rel.rsplit_once('/').map_or("", |(p, _)| p);
        let rel = crate::cards::join_rel(parent, name);
        let rel = rel.trim_start_matches('/').to_owned();
        (core::join(&self.p.root, &rel), rel)
    }
}

pub fn check_id(id: &str) -> Result<&str, QErr> {
    if id.is_empty() {
        return refuse("the task ID is missing (letters, digits, . _ -; at most 64).");
    }
    if !is(&ID_RE, id) {
        return refuse(format!("task ID '{id}' must be letters, digits, . _ - (at most 64, no space)."));
    }
    if id.ends_with('.') {
        // Windows drops it: "T1." would open the folder of T1
        return refuse(format!("task ID '{id}': no '.' at the end."));
    }
    Ok(id)
}

fn check_worker<'a>(worker: &'a str, what: &str) -> Result<&'a str, QErr> {
    if worker.is_empty() {
        return refuse(format!("{what} is missing (a label you choose, e.g. the session name)."));
    }
    if !is_worker(worker) {
        return refuse(format!("{what} '{worker}' must be letters, digits, space . _ - / (at most 64)."));
    }
    core::assert_clean_text(&[worker])?;
    Ok(worker)
}

pub fn is_worker(t: &str) -> bool {
    is(&WORKER_RE, t)
}

/// --by: '' when it is left out.
fn check_by(a: &Args) -> Result<&str, QErr> {
    match val(a, "by") {
        "" => Ok(""),
        by => check_worker(by, "--by"),
    }
}

/// --context: a whole number of tokens, or 'unknown'. Above context.warn_tokens only with --reason; 'unknown' only
/// with --reason when context.require_tokens is on.
fn parse_context(ctx: &Ctx, a: &Args) -> Result<Value, QErr> {
    let raw = val(a, "context");
    let t = text::strip(raw).to_lowercase();
    if t.is_empty() {
        return refuse("--context is missing: give the context size in tokens, or 'unknown'.");
    }
    if t == "unknown" {
        if ctx.need_tokens && text::strip(val(a, "reason")).is_empty() {
            return refuse(
                "--context unknown: context.require_tokens is on; measure the context and give the number, or give \
                 --reason.",
            );
        }
        return Ok(t.into());
    }
    let Some(n) = t.parse::<u32>().ok().filter(|_| is(&TOKENS, &t)) else {
        return refuse(format!("--context '{raw}' must be a whole number of tokens or 'unknown'."));
    };
    if f64::from(n) > ctx.warn_tokens && text::strip(val(a, "reason")).is_empty() {
        return refuse(format!(
            "--context {n} is above context.warn_tokens ({}): clear or compact first, or give --reason.",
            ctx.warn_tokens as i64
        ));
    }
    Ok(n.into())
}

// ---------------------------------------------------------------- write sets

/// A path as written: '/' for '\', no blanks around it, no '/' at the end.
fn tidy(t: &str) -> String {
    text::strip(t).replace('\\', "/").trim_end_matches('/').to_owned()
}

/// A write-set or result path as compared: '/', no '.' parts, no trailing '/', lower case where the disk ignores case.
pub fn norm_path(t: &str) -> Result<String, QErr> {
    let raw = tidy(t);
    let mut parts: Vec<&str> = raw.split('/').collect();
    if parts.len() > 1 || raw == "." {
        parts.retain(|x| *x != ".");
    }
    if raw.is_empty() || parts.is_empty() {
        return refuse("an empty path in --write-set / --file.");
    }
    if WILDCARD.get().is_some_and(|r| r.is_match(&raw)) {
        return refuse(format!("'{t}': no wildcards in a write set; list the paths or folders."));
    }
    if is(&DRIVE, &raw) || parts.iter().any(|x| matches!(*x, ".." | "")) {
        return refuse(format!("'{t}' must be a plain path relative to the project root."));
    }
    if parts.iter().any(|x| x.ends_with(['.', ' '])) {
        // Windows drops both: "src." and "src" are one folder there
        return refuse(format!("'{t}': no part of a path may end with '.' or a blank."));
    }
    let path = parts.join("/");
    Ok(if cfg!(any(windows, target_os = "macos")) { path.to_lowercase() } else { path })
}

/// `path` is `folder` or lies in it (both normalised).
fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The first pair where one path is the other or a folder that holds it.
fn set_overlap<'a>(a: &'a [String], b: &'a [String]) -> Option<(&'a str, &'a str)> {
    a.iter().flat_map(|x| b.iter().map(move |y| (x.as_str(), y.as_str()))).find(|(x, y)| within(x, y) || within(y, x))
}

pub fn inside_set(path: &str, write_set: &[String]) -> bool {
    write_set.iter().any(|w| within(path, w))
}

// ---------------------------------------------------------------- files

type Object = Map<String, Value>;

/// The JSON object of a file; `None` when there is no file.
fn read_obj(path: &Path) -> Result<Option<Object>, QErr> {
    if !path.is_file() {
        return Ok(None);
    }
    match core::read_json(path)? {
        Value::Object(m) => Ok(Some(m)),
        _ => refuse(format!("'{}' must hold a JSON object.", path.display())),
    }
}

pub fn write_obj(path: &Path, data: &Value, new: bool) -> Result<(), QErr> {
    core::write_text(path, &(core::to_json(data) + "\n"), new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open,
    Claimed,
    /// Handed in with `submit`: the write set is held, the lease does not run, the worker's place is free.
    Submitted,
    Expired,
    Done,
    Stopped,
    Cancelled,
}

/// Every state in the order of the summary lines.
const STATES: &[State] = &[
    State::Open,
    State::Claimed,
    State::Submitted,
    State::Expired,
    State::Done,
    State::Stopped,
    State::Cancelled,
];

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Open => "OPEN",
            State::Claimed => "CLAIMED",
            State::Submitted => "SUBMITTED",
            State::Expired => "EXPIRED",
            State::Done => "DONE",
            State::Stopped => "STOPPED",
            State::Cancelled => "CANCELLED",
        }
    }
}

/// The files of one task folder and the state they give.
pub struct Task {
    pub id: String,
    pub dir: PathBuf,
    pub meta: Object,
    pub claim: Option<Object>,
    pub result: Option<Object>,
    /// SUBMIT.json: the holder handed the work in and waits for a check.
    pub submit: Option<Object>,
    pub stop: Option<Object>,
    pub decisions: Option<Object>,
    now: i64,
}

fn get(m: Option<&Object>, key: &str) -> String {
    s(m.and_then(|m| m.get(key)))
}

impl Task {
    /// `None` when the folder has no TASK.json.
    fn read(ctx: &Ctx, id: &str) -> Result<Option<Task>, QErr> {
        let dir = ctx.dir.join(id);
        let file = |name: &str| read_obj(&dir.join(name));
        let Some(meta) = file("TASK.json")? else {
            return Ok(None);
        };
        Ok(Some(Task {
            id: id.to_owned(),
            meta,
            claim: file("CLAIM.json")?,
            result: file("RESULT.json")?,
            submit: file("SUBMIT.json")?,
            stop: file("STOP.json")?,
            decisions: file("DECISIONS.json")?,
            now: ctx.now,
            dir,
        }))
    }

    pub fn load(ctx: &Ctx, id: &str) -> Result<Task, QErr> {
        match Task::read(ctx, check_id(id)?)? {
            Some(t) => Ok(t),
            None if core::lexists(&ctx.archived(id).0) => {
                refuse(format!("task {id} is archived ({}); it is not changed any more.", ctx.archived(id).1))
            }
            None => refuse(format!("task {id} not found ({}/{id}/TASK.json); see q flow task list.", ctx.rel)),
        }
    }

    pub fn f(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn lease_end(&self) -> Option<i64> {
        parse(&self.claimed("lease_until"))
    }

    fn lease_over(&self) -> bool {
        self.lease_end().is_none_or(|end| end <= self.now)
    }

    pub fn state(&self) -> State {
        if get(self.stop.as_ref(), "kind") == "cancel" {
            State::Cancelled
        } else if self.result.is_some() {
            State::Done
        } else if self.stop.is_some() {
            State::Stopped
        } else if self.claim.is_none() {
            State::Open
        } else if self.submit.is_some() {
            State::Submitted
        } else if self.lease_over() {
            State::Expired
        } else {
            State::Claimed
        }
    }

    /// The write set counts against other claims: held (not released, not done).
    fn holds(&self) -> bool {
        matches!(self.state(), State::Claimed | State::Submitted | State::Expired | State::Stopped) || self.winds_down()
    }

    /// Cancelled, but the holder has not released it yet and may still be writing.
    fn winds_down(&self) -> bool {
        self.state() == State::Cancelled && self.claim.is_some() && !self.lease_over()
    }

    pub fn write_set(&self) -> Result<Vec<String>, QErr> {
        core::as_values(self.meta.get("write_set")).into_iter().map(|w| norm_path(&sv(w))).collect()
    }

    /// A field of TASK.json as text.
    fn field(&self, key: &str) -> String {
        get(Some(&self.meta), key)
    }

    fn claimed(&self, key: &str) -> String {
        get(self.claim.as_ref(), key)
    }

    fn worker(&self) -> String {
        self.claimed("worker")
    }

    fn stopped(&self, key: &str) -> String {
        get(self.stop.as_ref(), key)
    }

    /// `STOP <ID>: <reason> (<kind> by <who> at <time>)`.
    fn stop_line(&self) -> String {
        format!(
            "STOP {}: {} ({} by {} at {})",
            self.id,
            core::one_line(&self.stopped("reason")),
            self.stopped("kind"),
            or_dash(&self.stopped("by")),
            self.stopped("at")
        )
    }

    fn check_token(&self, token: &str) -> Result<(), QErr> {
        if self.claim.is_none() {
            return refuse(format!("task {} is not held (state {}); claim it first.", self.id, self.state().name()));
        }
        if token.is_empty() {
            return refuse("--token is missing (the claim_token that claim / takeover printed).");
        }
        if self.claimed("claim_token") != token {
            return refuse(format!(
                "task {}: wrong token - the task was taken over or released; stop writing to it and run q flow task \
                 list.",
                self.id
            ));
        }
        Ok(())
    }

    /// Move one file of the task into history/ under a name with the time (never overwrites); its new name.
    fn history(&self, name: &str) -> Result<String, QErr> {
        let hist = self.f("history");
        core::ensure_dir(&hist)?;
        let base = format!("{}-{}", name.trim_end_matches(".json"), stamp(self.now, "%Y%m%dT%H%M%SZ"));
        let (mut new, mut n) = (format!("{base}.json"), 1);
        while core::lexists(&hist.join(&new)) {
            n += 1;
            new = format!("{base}-{n}.json");
        }
        let src = self.f(name);
        std::fs::rename(&src, hist.join(&new)).map_err(|e| core::os_error(&e, &src))?;
        Ok(new)
    }

    /// Keeps a copy of one file of the task in history/ under a name with the time (never overwrites); its new name.
    fn history_copy(&self, name: &str) -> Result<String, QErr> {
        let hist = self.f("history");
        core::ensure_dir(&hist)?;
        let base = format!("{}-{}", name.trim_end_matches(".json"), stamp(self.now, "%Y%m%dT%H%M%SZ"));
        let (mut new, mut n) = (format!("{base}.json"), 1);
        while core::lexists(&hist.join(&new)) {
            n += 1;
            new = format!("{base}-{n}.json");
        }
        core::write_text(&hist.join(&new), &core::read_text(&self.f(name))?, true)?;
        Ok(new)
    }
}

fn or_dash(t: &str) -> &str {
    if t.is_empty() { "-" } else { t }
}

fn all_tasks(ctx: &Ctx) -> Result<Vec<Task>, QErr> {
    let mut found = Vec::new();
    for name in core::path_list_in(&ctx.dir, true, "*")?.iter().filter(|n| is(&ID_RE, n)) {
        found.extend(Task::read(ctx, name)?);
    }
    Ok(found)
}

// ---------------------------------------------------------------- lock

/// The one lock of the tasks folder; dropped = removed, unless another process has taken it over.
pub struct Lock {
    file: Option<ExclFile>,
    path: PathBuf,
    /// What this process wrote into the lock file.
    mark: String,
    hold: Duration,
}

fn age(path: &Path) -> Option<Duration> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().map(|t| t.elapsed().unwrap_or_default())
}

/// Removes an abandoned lock. The age is read again under a second lock file: of two processes that saw the same old
/// lock, the later one must not remove the new lock of the first.
fn remove_abandoned(ctx: &Ctx, path: &Path) {
    let guard = path.with_file_name(".lock-clean");
    let Ok(Some(_guard)) = ExclFile::create(&guard, Some(LOCK_STALE)) else {
        return;
    };
    if let Some(old) = age(path).filter(|a| *a > LOCK_STALE)
        && std::fs::remove_file(path).is_ok()
    {
        log(ctx, "lock", "-", "-", &format!("removed an abandoned lock ({} s old)", old.as_secs()));
    }
}

impl Lock {
    /// Waits up to 20 seconds. `hold_ms` (the hidden option --hold-ms): see `confirm`.
    pub fn take(ctx: &Ctx, a: &Args) -> Result<Lock, QErr> {
        core::ensure_dir(&ctx.dir)?;
        let path = ctx.dir.join(".lock");
        let start = Instant::now();
        loop {
            // on Windows a lock file that is just being removed gives an error instead of "held": wait for that too
            let tried = ExclFile::create(&path, None);
            if let Ok(Some(file)) = tried {
                let mark = format!("{} {} {}\n", std::process::id(), fmt(utc_now()), qlib::rand::token_hex(8)?);
                std::fs::write(&path, &mark).map_err(|e| core::os_error(&e, &path))?;
                let hold = Duration::from_millis(a.int("hold-ms").unwrap_or(0).try_into().unwrap_or(0));
                return Ok(Lock { file: Some(file), path, mark, hold });
            }
            let held = age(&path);
            if held.is_some_and(|a| a > LOCK_STALE) {
                remove_abandoned(ctx, &path);
            }
            if start.elapsed() > LOCK_WAIT {
                tried?;
                return refuse(format!(
                    "the tasks folder is busy ({} held for {} s); try again.",
                    path.display(),
                    held.unwrap_or_default().as_secs()
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn is_mine(&self) -> bool {
        std::fs::read_to_string(&self.path).is_ok_and(|t| t == self.mark)
    }

    /// Right before the first write of a command: a process that slept for over 60 seconds has lost its lock, and what
    /// it read is old. (--hold-ms, tests only, waits here: the window a second process would use.)
    pub fn confirm(&self) -> Result<(), QErr> {
        std::thread::sleep(self.hold);
        if self.is_mine() {
            return Ok(());
        }
        refuse("lost the lock of the tasks folder (this command was held up for too long); nothing written, try again.")
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if std::fs::read_to_string(&self.path).is_ok_and(|t| t != self.mark) {
            std::mem::forget(self.file.take()); // the lock file of another process stays
        }
    }
}

// ---------------------------------------------------------------- logs

pub fn log(ctx: &Ctx, command: &str, id: &str, worker: &str, result: &str) {
    let line = format!(
        "{} {command} {} {} {}",
        fmt(ctx.now),
        or_dash(id),
        or_dash(worker).replace(' ', "_"),
        core::one_line(result)
    );
    if let Err(e) = core::ensure_dir(&ctx.log_dir).and_then(|()| core::add_line(&ctx.log_dir.join("tasks.log"), &line))
    {
        core::warn(format!("tasks.log not written ({})", e.msg));
    }
}

/// Never fails: the claim is written already, and its token must still be printed.
fn model_log(ctx: &Ctx, event: &str, id: &str, claim: Option<&Object>) {
    let row = obj! {
        "at" => fmt(ctx.now), "event" => event, "task" => id, "tier_wanted" => get(claim, "tier_wanted"),
        "tier_used" => get(claim, "tier_used"), "model" => get(claim, "model"),
    };
    let line = pyjson::dumps(&row, pyjson::Opts::default());
    let file = ctx.log_dir.join("models.jsonl");
    if let Err(e) = core::ensure_dir(&ctx.log_dir).and_then(|()| core::add_line(&file, &line)) {
        core::warn(format!("models.jsonl not written ({})", e.msg));
    }
}

// ---------------------------------------------------------------- tiers

/// The model table (tiers.table, default .workflow/models.json), or why there is none.
fn model_table(ctx: &Ctx) -> Result<tiers::Table, String> {
    let rel = s(ctx.p.cfg.get("tiers").and_then(|t| t.get("table")));
    let rel = if rel.is_empty() { ".workflow/models.json" } else { &rel };
    let full = core::join(&ctx.p.root, rel);
    if !full.is_file() {
        return Err(format!("no model table ({rel})"));
    }
    tiers::load_table(&full)
}

// ---------------------------------------------------------------- commands

fn val<'a>(a: &'a Args, name: &str) -> &'a str {
    a.value(name).unwrap_or("")
}

fn id(a: &Args) -> &str {
    a.pos("id").unwrap_or("")
}

/// `--input <path>@<sha256|version>` as an entry of TASK.json inputs.
fn input(ctx: &Ctx, item: &str) -> Result<Value, QErr> {
    let (path, ver) = item.rsplit_once('@').map_or(("", ""), |(p, v)| (text::strip(p), text::strip(v)));
    if path.is_empty() || ver.is_empty() {
        return refuse(format!("--input '{item}' must be <path>@<sha256 or version>."));
    }
    let rel = path.replace('\\', "/");
    norm_path(&rel)?;
    if !is(&HEX64, ver) {
        return Ok(obj! {"path" => rel, "version" => ver});
    }
    let full = core::join(&ctx.p.root, &rel);
    if !full.is_file() {
        return refuse(format!("--input {rel}: file not found."));
    }
    let (got, want) = (core::sha256_file(&full)?, ver.to_lowercase());
    if got != want {
        return refuse(format!(
            "--input {rel}: SHA-256 differs (file {}, given {}).",
            core::short(&got),
            core::short(ver)
        ));
    }
    Ok(obj! {"path" => rel, "sha256" => want})
}

/// The write set of new and edit as written into TASK.json: tidy paths, each compared path once.
fn tidy_set(given: &[String]) -> Result<Vec<String>, QErr> {
    let (mut write_set, mut seen) = (Vec::new(), Vec::new());
    for w in given {
        let n = norm_path(w)?;
        if !seen.contains(&n) {
            seen.push(n);
            write_set.push(tidy(w));
        }
    }
    Ok(write_set)
}

fn new(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let id = check_id(id(a))?;
    let given = a.values("write-set");
    let missing: Vec<&str> = [
        ("--title", val(a, "title").is_empty()),
        ("--write-set", given.is_empty()),
        ("--done-when", val(a, "done-when").is_empty()),
    ]
    .iter()
    .filter(|(_, gone)| *gone)
    .map(|(name, _)| *name)
    .collect();
    if !missing.is_empty() {
        return refuse(format!("task new {id}: missing {}.", missing.join(", ")));
    }
    let write_set = tidy_set(given)?;
    let inputs = a.values("input").iter().map(|i| input(ctx, i)).collect::<Result<Vec<Value>, QErr>>()?;
    let level = text::strip(a.value("check-level").filter(|l| !l.is_empty()).unwrap_or("none")).to_lowercase();
    if !CHECK_LEVELS.contains(&level.as_str()) {
        return refuse(format!("--check-level '{}' must be none, light or full.", val(a, "check-level")));
    }
    let rounds = a.int("failed-rounds").unwrap_or(0);
    if rounds < 0 {
        return refuse("--failed-rounds must be 0 or more.");
    }
    let card = val(a, "card");
    if !card.is_empty() && !core::is_card_name(card) {
        return refuse(format!("--card '{card}' is not a card name (NNN-slug)."));
    }
    let (known, mut skills) = (crate::skills::known(), Vec::new());
    for name in a.values("skill").iter().map(|n| text::strip(n).trim_start_matches('/')) {
        if !crate::skills::is_name(name) {
            return refuse(format!("--skill '{name}' is not a skill name (plugin:skill, or skill for one of the project)."));
        }
        if let Err(why) = crate::skills::judge(name, &known) {
            return refuse(format!("--skill: {why}."));
        }
        if !skills.contains(&name) {
            skills.push(name);
        }
    }
    let by = check_by(a)?;
    let mut texts = vec![val(a, "title"), val(a, "part"), val(a, "done-when"), val(a, "label")];
    texts.extend(given.iter().map(String::as_str));
    core::assert_clean_text(&texts)?;
    let line = |name: &str| core::one_line(val(a, name));
    let paths = write_set.len();
    let meta = obj! {
        "id" => id, "title" => line("title"), "part" => line("part"), "write_set" => write_set, "inputs" => inputs,
        "done_when" => line("done-when"), "label" => line("label"), "check_level" => level.as_str(),
        "tier_inputs" => obj! {
            "spec_complete" => a.flag("spec-complete"), "auto_check" => a.flag("auto-check"),
            "reversible" => !a.flag("irreversible"), "design_open" => a.flag("design-open"),
            "failed_rounds" => rounds,
        },
        "card" => card, "skills" => skills.clone(), "created_at" => fmt(ctx.now), "created_by" => by,
    };
    {
        let lock = Lock::take(ctx, a)?;
        let dir = ctx.dir.join(id);
        if core::lexists(&dir) {
            return refuse(format!("task {id} exists already ({}/{id}); choose another ID.", ctx.rel));
        }
        let (old, shown) = ctx.archived(id);
        if core::lexists(&old) {
            return refuse(format!("task {id} is archived ({shown}); choose another ID."));
        }
        lock.confirm()?;
        core::ensure_dir(&dir)?;
        write_obj(&dir.join("TASK.json"), &meta, true)?;
    }
    log(ctx, "new", id, by, "OPEN");
    out(format!("OK: task {id} created (OPEN, {paths} path(s) in the write set, check {level})."));
    for note in skills.iter().filter_map(|n| crate::skills::judge(n, &known).ok().flatten()) {
        out(format!("NOTE: {note}."));
    }
    Ok(0)
}

/// `OPEN 1, CLAIMED 3` ('none' without a task).
fn counts(states: impl Iterator<Item = State> + Clone) -> String {
    let count = |x: &State| states.clone().filter(|y| y == x).count();
    let shown: Vec<String> = STATES
        .iter()
        .map(|x| (x, count(x)))
        .filter(|(_, n)| *n > 0)
        .map(|(x, n)| format!("{} {n}", x.name()))
        .collect();
    if shown.is_empty() { "none".into() } else { shown.join(", ") }
}

fn list(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let rows = all_tasks(ctx)?;
    let mut shown = 0;
    for t in &rows {
        let state = t.state();
        if a.flag("open") && !matches!(state, State::Open | State::Expired) {
            continue;
        }
        shown += 1;
        let left = match t.lease_end() {
            Some(end) if state == State::Claimed => {
                format!(" lease {} min", (end - ctx.now).div_euclid(60))
            }
            _ => String::new(),
        };
        let worker = t.worker();
        out(format!("{:<24} {:<9} {:<16}{left}  {}", t.id, state.name(), or_dash(&worker), t.field("title")));
    }
    out(format!("tasks: {shown} shown, {} in all ({})", rows.len(), counts(rows.iter().map(Task::state))));
    Ok(0)
}

/// Refuses a write set that overlaps the one of another held task. Returns the held tasks, for the limits of claim.
fn guard_overlap(ctx: &Ctx, id: &str, mine: &[String]) -> Result<Vec<Task>, QErr> {
    let mut others = all_tasks(ctx)?;
    others.retain(|o| o.id != id && o.holds());
    for o in &others {
        if let Some((a, b)) = set_overlap(mine, &o.write_set()?) {
            return refuse(format!(
                "task {id}: write set '{a}' overlaps '{b}' of task {} ({} by {}); wait, or pick another task.",
                o.id,
                o.state().name(),
                or_dash(&o.worker())
            ));
        }
    }
    Ok(others)
}

/// Refusals shared by claim and takeover: write-set overlap, tasks per worker, total limit.
fn guard_claim(ctx: &Ctx, t: &Task, worker: &str) -> Result<(), QErr> {
    let others = guard_overlap(ctx, &t.id, &t.write_set()?)?;
    let active: Vec<&Task> = others.iter().filter(|o| matches!(o.state(), State::Claimed | State::Stopped)).collect();
    let same: Vec<&str> = active.iter().filter(|o| core::ieq(&o.worker(), worker)).map(|o| o.id.as_str()).collect();
    if same.len() as i64 >= ctx.per_worker {
        return refuse(format!(
            "worker {worker} already holds {} (tasks.max_active_per_worker {}); finish or release it first.",
            same.join(", "),
            ctx.per_worker
        ));
    }
    if ctx.total > 0 && active.len() as i64 >= ctx.total {
        return refuse(format!(
            "{} task(s) are held (tasks.max_active_total {}); wait for one to finish.",
            active.len(),
            ctx.total
        ));
    }
    Ok(())
}

fn new_claim(ctx: &Ctx, t: &Task, a: &Args, context: Value, checked: &str) -> Result<Object, QErr> {
    let want = tiers::pick(t.meta.get("tier_inputs"), t.meta.get("label"), Some(&ctx.p.cfg))
        .map_err(|why| QErr::refused(format!("task {}: TASK.json {why}.", t.id)))?;
    let model = text::strip(val(a, "model"));
    let tier = val(a, "tier");
    let used = if text::strip(tier).is_empty() {
        model_table(ctx).map(|table| table.alias_of(model)).unwrap_or_default()
    } else {
        match tiers::known(tier) {
            Some(t) => t,
            None => {
                return refuse(format!("--tier '{tier}' must be one of {}.", tiers::TIERS.join(", ")));
            }
        }
    };
    core::assert_clean_text(&[val(a, "reason"), model, checked])?;
    let claim = obj! {
        "worker" => val(a, "worker"), "claim_token" => qlib::rand::token_hex(16)?, "claimed_at" => fmt(ctx.now),
        "lease_until" => ctx.lease_until(), "context_tokens" => context, "reason" => core::one_line(val(a, "reason")),
        "tier_wanted" => want.tier, "effort_wanted" => want.effort, "tier_used" => used, "model" => model,
        "checked" => core::one_line(checked), "notes" => Vec::<Value>::new(),
    };
    Ok(claim.as_object().cloned().unwrap_or_default())
}

/// The skills of `new --skill`, for the worker who starts on the task.
fn show_skills(t: &Task) {
    let names: Vec<String> = t.meta.get("skills").and_then(Value::as_array).into_iter().flatten().map(|v| s(Some(v))).collect();
    if !names.is_empty() {
        out(format!("skills for this task: {}", names.join(", ")));
    }
}

fn claim(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let worker = check_worker(val(a, "worker"), "--worker")?;
    let context = parse_context(ctx, a)?;
    let (t, claim) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        if t.stop.is_some() {
            return refuse(format!(
                "task {} has a {} order ({}); it cannot be claimed.",
                t.id,
                t.stopped("kind"),
                core::one_line(&t.stopped("reason"))
            ));
        }
        match t.state() {
            State::Open => {}
            State::Expired => {
                return refuse(format!(
                    "task {} is EXPIRED (held by {} until {}): use q flow task takeover after checking the holder's \
                     branch, PR and result files.",
                    t.id,
                    t.worker(),
                    t.claimed("lease_until")
                ));
            }
            state => {
                let holder = t.worker();
                return refuse(format!(
                    "task {} is {} (worker {}); pick another task.",
                    t.id,
                    state.name(),
                    or_dash(&holder)
                ));
            }
        }
        guard_claim(ctx, &t, worker)?;
        let claim = new_claim(ctx, &t, a, context, "")?;
        lock.confirm()?;
        write_obj(&t.f("CLAIM.json"), &Value::Object(claim.clone()), true)?;
        (t, claim)
    };
    let field = |key: &str| get(Some(&claim), key);
    model_log(ctx, "claim", &t.id, Some(&claim));
    log(ctx, "claim", &t.id, worker, &format!("CLAIMED until {}", field("lease_until")));
    out(format!(
        "OK: task {} claimed by {worker} until {} (tier {} / {}). TOKEN {}",
        t.id,
        field("lease_until"),
        field("tier_wanted"),
        field("effort_wanted"),
        field("claim_token")
    ));
    show_skills(&t);
    Ok(0)
}

/// `renew`, and `note` with its text. A note on a cancelled task is still written, but holds the task no longer.
fn renew_with(ctx: &Ctx, a: &Args, note: Option<&str>) -> Result<i32, QErr> {
    let (t, lease, logged) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        t.check_token(val(a, "token"))?;
        let state = t.state();
        let cancelled = state == State::Cancelled;
        if state == State::Done {
            return refuse(format!("task {} is DONE; nothing to renew.", t.id));
        }
        if cancelled && note.is_none() {
            return refuse(format!(
                "task {} is CANCELLED; nothing to renew: write the partial result with note, then release it.",
                t.id
            ));
        }
        let submitted = state == State::Submitted;
        if submitted && note.is_none() {
            return refuse(format!(
                "task {} is SUBMITTED; nothing to renew: run resume to go on, or done with the receipt.",
                t.id
            ));
        }
        let mut claim = t.claim.clone().unwrap_or_default();
        if !cancelled && !submitted {
            claim.insert("lease_until".into(), ctx.lease_until().into());
        }
        if let Some(note) = note {
            core::assert_clean_text(&[note])?;
            let mut notes = claim.get("notes").and_then(Value::as_array).cloned().unwrap_or_default();
            notes.push(obj! {"at" => fmt(ctx.now), "text" => core::one_line(note)});
            claim.insert("notes".into(), notes.into());
        }
        // the lease_until of a submitted task is the old one: it is not in force
        let (lease, logged) = if submitted {
            ("the task is SUBMITTED, no lease runs".to_owned(), "SUBMITTED, no lease".to_owned())
        } else {
            let lease = format!("lease until {}", get(Some(&claim), "lease_until"));
            (lease.clone(), lease)
        };
        lock.confirm()?;
        write_obj(&t.f("CLAIM.json"), &Value::Object(claim), false)?;
        (t, lease, logged)
    };
    let (what, did) = if note.is_some() { ("note", "note written") } else { ("renew", "renewed") };
    log(ctx, what, &t.id, &t.worker(), &logged);
    out(format!("OK: task {} {did}, {lease}.", t.id));
    Ok(pending(&t))
}

/// The STOP line and exit code 4 when an order waits for the holder.
fn pending(t: &Task) -> i32 {
    if t.stop.is_none() {
        return 0;
    }
    out(t.stop_line());
    FLOW_STOP_PENDING
}

fn renew(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    renew_with(ctx, a, None)
}

fn note(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    match val(a, "text") {
        t if text::strip(t).is_empty() => refuse("--text is missing (one line of progress)."),
        t => renew_with(ctx, a, Some(t)),
    }
}

/// The files a receipt was made for: normalised path and SHA-256. Two layouts: `manifest` of receipts/gate.json (lines
/// `<sha256>  <live path>`), or `files` (`path`, `sha256`) with `command` of any other check.
fn receipt_files(rel: &str, data: &Value) -> Result<Vec<(String, String)>, QErr> {
    let pair = |path: &str, sum: &str| Some((norm_path(path).ok()?, text::strip(sum).to_lowercase()));
    let list = |key: &str| data.get(key).and_then(Value::as_array).filter(|l| !l.is_empty());
    if data.get("manifest_digest").is_some() || data.get("manifest").is_some() {
        if let Some(lines) = list("manifest") {
            return Ok(lines
                .iter()
                .filter_map(|l| l.as_str()?.split_once("  "))
                .filter_map(|(h, p)| pair(p, h))
                .collect());
        }
    } else if let Some(files) = list("files") {
        if text::strip(&s(data.get("command"))).is_empty() {
            return refuse(format!("--check {rel}: 'command' is missing (what was run on the files)."));
        }
        return Ok(files.iter().filter_map(|f| pair(&s(f.get("path")), &s(f.get("sha256")))).collect());
    }
    refuse(format!(
        "--check {rel}: the receipt names no files with their SHA-256, so it cannot be compared with --file; run the \
         check again on these files (q flow gate writes \"manifest\"; another check gives \"command\" and \"files\": \
         [{{\"path\", \"sha256\"}}])."
    ))
}

/// The live path of a file in a zone of the card of the task: the gate names it by that path.
fn live_path(ctx: &Ctx, t: &Task, path: &str) -> Result<Option<String>, QErr> {
    let card = t.field("card");
    if card.is_empty() {
        return Ok(None);
    }
    for z in cards::zone_map(&ctx.p, &cards::get_card(&ctx.p, &card)?)? {
        if let Some(rest) = path.strip_prefix(&norm_path(&z.zone)?).filter(|r| r.is_empty() || r.starts_with('/')) {
            return Ok(Some(norm_path(&z.target)? + rest));
        }
    }
    Ok(None)
}

/// --check: a JSON receipt with "result" PASS or OK (FAIL when `fail`: a check task that ends with --verdict fail),
/// made for `files` (path, SHA-256) as they are now.
fn check_receipt(ctx: &Ctx, t: &Task, rel: &str, files: &[(String, String)], fail: bool) -> Result<(), QErr> {
    let full = core::join(&ctx.p.root, rel);
    if !full.is_file() {
        return refuse(format!("--check {rel}: receipt not found."));
    }
    let Ok(data) = pyjson::loads(&core::read_text(&full)?) else {
        return refuse(format!("--check {rel}: not a JSON receipt."));
    };
    let result = text::strip(&s(data.get("result"))).to_uppercase();
    if fail && !RECEIPT_FAIL.contains(&result.as_str()) {
        return refuse(format!(
            "--check {rel}: result is '{}', not FAIL; leave out --verdict fail when the check passed.",
            or_dash(&result)
        ));
    }
    if !fail && !RECEIPT_OK.contains(&result.as_str()) {
        return refuse(format!(
            "--check {rel}: result is '{}', not PASS / OK; fix and check again (a check task that found faults ends \
             with task done --verdict fail).",
            or_dash(&result)
        ));
    }
    let checked = receipt_files(rel, &data)?;
    let find = |path: &str| checked.iter().find(|(p, _)| p == path).map(|(_, sum)| sum);
    for (file, now) in files {
        let path = norm_path(file)?;
        let sum = match find(&path) {
            Some(sum) => Some(sum),
            None => live_path(ctx, t, &path)?.and_then(|live| find(&live)),
        };
        match sum {
            None => {
                return refuse(format!("--check {rel}: {file} is not in the receipt; check this file too."));
            }
            Some(sum) if sum != now => {
                return refuse(format!(
                    "--check {rel}: {file} is not the file that was checked (SHA-256 now {}, in the receipt {}); \
                     check again.",
                    core::short(now),
                    core::short(sum)
                ));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// `--choice "[CHOICE-n:] <what> | <why> | <undo>"` as the choices of RESULT.json.
fn choices(raw: &[String]) -> Result<Vec<Value>, QErr> {
    let mut found: Vec<(String, Value)> = Vec::new();
    for (n, given) in raw.iter().enumerate() {
        let (mut cid, mut body) = (format!("CHOICE-{}", n + 1), text::strip(given));
        if let Some(m) = CHOICE_LINE.get().and_then(|r| r.match_start(body)) {
            (cid, body) = (m.group_str(1).to_uppercase(), m.group_str(2));
        }
        let parts: Vec<&str> = body.split('|').map(text::strip).collect();
        let [what, why, undo] = [0, 1, 2].map(|i| parts.get(i).copied().unwrap_or(""));
        let mut missing: Vec<&str> =
            [("what", what), ("why", why), ("undo", undo)].iter().filter(|p| p.1.is_empty()).map(|p| p.0).collect();
        if missing.is_empty() && parts.len() > 3 {
            missing.push("one '|' too many");
        }
        if !missing.is_empty() {
            return refuse(format!(
                "--choice '{given}' must be \"<what> | <why> | <undo>\" (missing: {}).",
                missing.join(", ")
            ));
        }
        if found.iter().any(|(id, _)| *id == cid) {
            return refuse(format!("--choice: {cid} given twice."));
        }
        let choice = obj! {"id" => cid.as_str(), "what" => what, "why" => why, "undo" => undo};
        found.push((cid, choice));
    }
    Ok(found.into_iter().map(|(_, c)| c).collect())
}

/// The result files of done and close: each inside the write set and on disk; the path as written and its SHA-256.
fn result_files(ctx: &Ctx, t: &Task, given: &[String]) -> Result<Vec<(String, String)>, QErr> {
    let ws = t.write_set()?;
    let mut files = Vec::new();
    for f in given {
        if !inside_set(&norm_path(f)?, &ws) {
            return refuse(format!("--file {f} is outside the write set of task {} ({}).", t.id, ws.join(", ")));
        }
        let rel = text::strip(f).replace('\\', "/");
        let full = core::join(&ctx.p.root, &rel);
        if !full.is_file() {
            return refuse(format!("--file {rel}: not found."));
        }
        files.push((rel, core::sha256_file(&full)?));
    }
    Ok(files)
}

fn done(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let report = text::strip(val(a, "report"));
    if report.is_empty() {
        return refuse("--report is missing (at most 2 lines).");
    }
    if report.replace("\r\n", "\n").split('\n').count() > 2 {
        return refuse("--report has more than 2 lines; put detail in a result file.");
    }
    if a.values("file").is_empty() {
        return refuse("--file is missing (each result file, inside the write set).");
    }
    let verdict = text::strip(val(a, "verdict")).to_lowercase();
    if !matches!(verdict.as_str(), "" | "pass" | "fail") {
        return refuse(format!("--verdict '{}' must be pass or fail.", val(a, "verdict")));
    }
    let fail = verdict == "fail";
    let choices = choices(a.values("choice"))?;
    let mut texts = vec![report];
    texts.extend(a.values("choice").iter().map(String::as_str));
    core::assert_clean_text(&texts)?;
    let (n_files, n_choices) = (a.values("file").len(), choices.len());
    let receipt = tidy(val(a, "check"));
    let (t, check) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        t.check_token(val(a, "token"))?;
        if t.stop.is_some() {
            out(t.stop_line());
            out(format!(
                "REFUSED: task {} has a {} order; release it (or write the partial result with note).",
                t.id,
                t.stopped("kind")
            ));
            return Ok(FLOW_STOP_PENDING);
        }
        if t.state() == State::Done {
            return refuse(format!("task {} is DONE already.", t.id));
        }
        let files = result_files(ctx, &t, a.values("file"))?;
        let level = t.field("check_level");
        let check = if !receipt.is_empty() {
            norm_path(&receipt)?;
            check_receipt(ctx, &t, &receipt, &files, fail)?;
            receipt.as_str()
        } else if matches!(level.as_str(), "" | "none") {
            "none"
        } else {
            let want = if fail { "FAIL" } else { "PASS" };
            return refuse(format!(
                "task {} has check_level {level}: give --check <receipt.json> (result {want}).",
                t.id
            ));
        };
        let files: Vec<Value> =
            files.into_iter().map(|(path, sha256)| obj! {"path" => path, "sha256" => sha256}).collect();
        let mut result = obj! {
            "worker" => t.worker(), "done_at" => fmt(ctx.now), "files" => files, "check" => check,
            "choices" => choices, "report" => report,
        };
        if fail && let Some(result) = result.as_object_mut() {
            result.insert("verdict".into(), "fail".into());
        }
        lock.confirm()?;
        write_obj(&t.f("RESULT.json"), &result, true)?;
        (t, check)
    };
    model_log(ctx, "done", &t.id, t.claim.as_ref());
    let ended = if fail { ", verdict fail" } else { "" };
    log(ctx, "done", &t.id, &t.worker(), &format!("DONE {n_files} file(s), {n_choices} choice(s){ended}"));
    out(format!("OK: task {} DONE ({n_files} file(s), check {check}, {n_choices} choice(s){ended}).", t.id));
    Ok(0)
}

/// `submit`: the holder hands the work in and waits for a check. The write set stays held, the lease stops running
/// and the task no longer counts against tasks.max_active_per_worker. Ends with done (receipt), close, or resume.
fn submit(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let report = text::strip(val(a, "report"));
    if report.is_empty() {
        return refuse("--report is missing (at most 2 lines).");
    }
    if report.replace("\r\n", "\n").split('\n').count() > 2 {
        return refuse("--report has more than 2 lines; put detail in a result file.");
    }
    if a.values("file").is_empty() {
        return refuse("--file is missing (each result file, inside the write set).");
    }
    core::assert_clean_text(&[report])?;
    let (t, n_files) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        t.check_token(val(a, "token"))?;
        if t.stop.is_some() {
            out(t.stop_line());
            out(format!(
                "REFUSED: task {} has a {} order; release it (or write the partial result with note).",
                t.id,
                t.stopped("kind")
            ));
            return Ok(FLOW_STOP_PENDING);
        }
        match t.state() {
            State::Claimed | State::Expired => {}
            state => {
                return refuse(format!("task {} is {}; only a held task is handed in.", t.id, state.name()));
            }
        }
        let files = result_files(ctx, &t, a.values("file"))?;
        let n_files = files.len();
        let files: Vec<Value> =
            files.into_iter().map(|(path, sha256)| obj! {"path" => path, "sha256" => sha256}).collect();
        let data = obj! {
            "worker" => t.worker(), "submitted_at" => fmt(ctx.now), "files" => files, "report" => report,
        };
        lock.confirm()?;
        write_obj(&t.f("SUBMIT.json"), &data, true)?;
        (t, n_files)
    };
    log(ctx, "submit", &t.id, &t.worker(), &format!("SUBMITTED {n_files} file(s)"));
    out(format!(
        "OK: task {} SUBMITTED ({n_files} file(s)); the write set stays held. Next: done --check <receipt>, or resume.",
        t.id
    ));
    Ok(0)
}

/// `resume`: the holder goes on with a task it handed in (the check found something). SUBMIT.json moves to history/,
/// the lease starts again, and the limits of claim count the task again.
fn resume(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let (t, until) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        t.check_token(val(a, "token"))?;
        if t.submit.is_none() || t.state() == State::Done {
            return refuse(format!("task {} is {}; only a SUBMITTED task is resumed.", t.id, t.state().name()));
        }
        if t.state() == State::Cancelled {
            return refuse(format!("task {} is CANCELLED; write a note, then release it.", t.id));
        }
        guard_claim(ctx, &t, &t.worker())?;
        let mut claim = t.claim.clone().unwrap_or_default();
        claim.insert("lease_until".into(), ctx.lease_until().into());
        let until = get(Some(&claim), "lease_until");
        lock.confirm()?;
        t.history("SUBMIT.json")?;
        write_obj(&t.f("CLAIM.json"), &Value::Object(claim), false)?;
        (t, until)
    };
    log(ctx, "resume", &t.id, &t.worker(), &format!("CLAIMED until {until}"));
    out(format!("OK: task {} resumed, lease until {until}.", t.id));
    Ok(pending(&t))
}

fn release(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let (t, old_claim, old_stop) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        t.check_token(val(a, "token"))?;
        if t.state() == State::Done {
            return refuse(format!("task {} is DONE; it cannot be released.", t.id));
        }
        lock.confirm()?;
        // before STOP.json: when a move fails here, the stop order is still in force
        if t.submit.is_some() {
            t.history("SUBMIT.json")?;
        }
        // a cancel order stays: the task must not become OPEN again
        let handled = t.stop.as_ref().filter(|_| t.state() != State::Cancelled);
        let old_stop = handled.map(|_| t.history("STOP.json")).transpose()?;
        // the claim last: when this move fails, the holder can release again
        let old_claim = t.history("CLAIM.json")?;
        (t, old_claim, old_stop)
    };
    let (state, logged, shown) = match old_stop {
        _ if t.state() == State::Cancelled => ("CANCELLED", String::new(), "it stays CANCELLED"),
        Some(name) => ("OPEN", format!(", stop handled: {name}"), "OPEN again; the stop order is handled"),
        None => ("OPEN", String::new(), "OPEN again"),
    };
    log(ctx, "release", &t.id, &t.worker(), &format!("{state} ({old_claim}{logged})"));
    out(format!("OK: task {} released ({shown}).", t.id));
    Ok(0)
}

/// `edit`: a new write set for a task that is not finished. A copy of the old TASK.json goes to history/, the new one
/// names the edit. An OPEN task needs no token; a held one needs the token of its holder.
fn edit(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let given = a.values("write-set");
    let reason = text::strip(val(a, "reason"));
    let missing: Vec<&str> = [("--write-set", given.is_empty()), ("--reason", reason.is_empty())]
        .iter()
        .filter(|(_, gone)| *gone)
        .map(|(name, _)| *name)
        .collect();
    if !missing.is_empty() {
        return refuse(format!("task edit: missing {}.", missing.join(", ")));
    }
    let by = check_by(a)?;
    let write_set = tidy_set(given)?;
    let mine = write_set.iter().map(|w| norm_path(w)).collect::<Result<Vec<String>, QErr>>()?;
    let mut texts = vec![reason];
    texts.extend(given.iter().map(String::as_str));
    core::assert_clean_text(&texts)?;
    let paths = write_set.len();
    let (t, old) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        match t.state() {
            state @ (State::Done | State::Cancelled) => {
                return refuse(format!(
                    "task {} is {}; its write set is not changed any more.",
                    t.id,
                    state.name()
                ));
            }
            State::Open => {}
            _ => t.check_token(val(a, "token"))?,
        }
        guard_overlap(ctx, &t.id, &mine)?;
        let mut meta = t.meta.clone();
        let mut edits = meta.get("edits").and_then(Value::as_array).cloned().unwrap_or_default();
        edits.push(obj! {
            "at" => fmt(ctx.now), "by" => by, "reason" => core::one_line(reason),
            "write_set_before" => meta.get("write_set").cloned().unwrap_or(Value::Null),
        });
        meta.insert("write_set".into(), write_set.into());
        meta.insert("edits".into(), edits.into());
        lock.confirm()?;
        let old = t.history_copy("TASK.json")?;
        write_obj(&t.f("TASK.json"), &Value::Object(meta), false)?;
        (t, old)
    };
    log(ctx, "edit", &t.id, by, &format!("write set changed, {paths} path(s) ({old})"));
    out(format!("OK: task {} write set changed ({paths} path(s)); the old TASK.json is history/{old}.", t.id));
    Ok(pending(&t))
}

/// `close`: the coordinating session ends a task that nobody holds as done - the work was handed in, the holder
/// released the task instead of running done. Without this the only way out was cancel, and the log said CANCELLED.
fn close(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let reason = text::strip(val(a, "reason"));
    if reason.is_empty() {
        return refuse("--reason is missing (why the task counts as done, one line).");
    }
    let by = check_by(a)?;
    let worker = match val(a, "worker") {
        "" => "",
        w => check_worker(w, "--worker")?,
    };
    core::assert_clean_text(&[reason])?;
    let receipt = tidy(val(a, "check"));
    let (t, n_files, check) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        let state = t.state();
        if !matches!(state, State::Open | State::Submitted) {
            return refuse(format!(
                "task {} is {}; close ends an OPEN or SUBMITTED task (a holder runs done; cancel withdraws a task).",
                t.id,
                state.name()
            ));
        }
        // a task that was handed in: its files as they are now, unless --file names others
        let handed: Vec<String> = core::as_values(t.submit.as_ref().and_then(|sub| sub.get("files")))
            .into_iter()
            .map(|f| s(f.get("path")))
            .collect();
        let given = if a.values("file").is_empty() { handed.as_slice() } else { a.values("file") };
        let files = result_files(ctx, &t, given)?;
        let level = t.field("check_level");
        let check = if !receipt.is_empty() {
            if files.is_empty() {
                return refuse("--check needs --file: a receipt is compared with the result files.");
            }
            norm_path(&receipt)?;
            check_receipt(ctx, &t, &receipt, &files, false)?;
            receipt.clone()
        } else if matches!(level.as_str(), "" | "none") {
            "none".to_owned()
        } else {
            format!("closed without receipt (check_level {level})")
        };
        let n_files = files.len();
        let files: Vec<Value> =
            files.into_iter().map(|(path, sha256)| obj! {"path" => path, "sha256" => sha256}).collect();
        let result = obj! {
            "worker" => if worker.is_empty() { t.worker() } else { worker.to_owned() },
            "done_at" => fmt(ctx.now), "files" => files, "check" => check.as_str(),
            "choices" => Vec::<Value>::new(), "report" => core::one_line(reason), "closed_by" => by,
        };
        lock.confirm()?;
        write_obj(&t.f("RESULT.json"), &result, true)?;
        (t, n_files, check)
    };
    log(ctx, "close", &t.id, by, &format!("DONE closed, {n_files} file(s), check {check}"));
    out(format!("OK: task {} DONE (closed by {}, {n_files} file(s), check {check}).", t.id, or_dash(by)));
    if check.starts_with("closed without") {
        out(format!("NOTE: task {} has check_level {}; no receipt was given.", t.id, t.field("check_level")));
    }
    Ok(0)
}

/// `token`: the claim_token again, for the worker that holds the task. The token stands in CLAIM.json in plain text,
/// so this shows nothing new; it saves a takeover when a session lost the line that claim printed.
fn show_token(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let worker = check_worker(val(a, "worker"), "--worker")?;
    let t = Task::load(ctx, id(a))?;
    let state = t.state();
    if t.claim.is_none() || state == State::Done {
        return refuse(format!("task {} is {}; nobody holds a token for it.", t.id, state.name()));
    }
    let holder = t.worker();
    if !core::ieq(&holder, worker) {
        return refuse(format!("task {} is held by {}, not by {worker}; no token printed.", t.id, or_dash(&holder)));
    }
    let lease = if state == State::Submitted {
        ", no lease runs".to_owned()
    } else {
        format!(" until {}", t.claimed("lease_until"))
    };
    out(format!("task {} ({}) held by {holder}{lease}. TOKEN {}", t.id, state.name(), t.claimed("claim_token")));
    Ok(pending(&t))
}

fn order(ctx: &Ctx, a: &Args, kind: &str) -> Result<i32, QErr> {
    let reason = text::strip(val(a, "reason"));
    if reason.is_empty() {
        return refuse("--reason is missing.");
    }
    let by = check_by(a)?;
    core::assert_clean_text(&[reason])?;
    let t = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        let state = t.state();
        if matches!(state, State::Done | State::Cancelled) {
            return refuse(format!("task {} is {}; nothing to {kind}.", t.id, state.name()));
        }
        if kind == "stop" && state == State::Open {
            return refuse(format!("task {} is OPEN (nobody holds it); use cancel to withdraw it.", t.id));
        }
        if kind == "stop" && t.stop.is_some() {
            return refuse(format!("task {} has a {} order already.", t.id, t.stopped("kind")));
        }
        let data = obj! {"kind" => kind, "reason" => core::one_line(reason), "by" => by, "at" => fmt(ctx.now)};
        lock.confirm()?;
        write_obj(&t.f("STOP.json"), &data, false)?;
        t
    };
    log(ctx, kind, &t.id, by, reason);
    out(if t.claim.is_some() {
        format!("OK: task {}: {kind} order written; the holder sees it at the next renew / note / done.", t.id)
    } else {
        format!("OK: task {} cancelled.", t.id)
    });
    Ok(0)
}

fn takeover(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let worker = check_worker(val(a, "worker"), "--worker")?;
    let context = parse_context(ctx, a)?;
    let checked = text::strip(val(a, "checked"));
    if checked.is_empty() {
        return refuse("--checked is missing: say what you looked at (holder's branch, PR, result files).");
    }
    let (t, old, claim) = {
        let lock = Lock::take(ctx, a)?;
        let t = Task::load(ctx, id(a))?;
        let state = t.state();
        if state == State::Cancelled {
            return refuse(format!("task {} is CANCELLED.", t.id));
        }
        if t.submit.is_some() && state == State::Stopped {
            return refuse(format!(
                "task {0} was handed in by {1} and has a stop order: it is not taken over. Release it with the holder's \
                 token (q flow task token {0} --worker \"{1}\", then q flow task release {0} --token <T>), or withdraw \
                 it (q flow task cancel {0} --reason <t>).",
                t.id,
                t.worker()
            ));
        }
        if t.submit.is_some() && state != State::Done {
            return refuse(format!(
                "task {} was handed in by {} and waits for a check: close it, or stop it; it is not taken over.",
                t.id,
                t.worker()
            ));
        }
        let stopped_long_ago = state == State::Stopped && t.lease_end().is_some() && t.lease_over();
        if state != State::Expired && !stopped_long_ago {
            return refuse(format!("task {} is {}; only an EXPIRED task can be taken over.", t.id, state.name()));
        }
        guard_claim(ctx, &t, worker)?;
        // everything that can refuse comes before the old claim moves
        let claim = new_claim(ctx, &t, a, context, checked)?;
        lock.confirm()?;
        let old = t.history("CLAIM.json")?;
        write_obj(&t.f("CLAIM.json"), &Value::Object(claim.clone()), true)?;
        (t, old, claim)
    };
    model_log(ctx, "claim", &t.id, Some(&claim));
    let from = t.worker();
    log(ctx, "takeover", &t.id, worker, &format!("from {from} ({old})"));
    out(format!(
        "OK: task {} taken over by {worker} from {from} until {}. TOKEN {}",
        t.id,
        get(Some(&claim), "lease_until"),
        get(Some(&claim), "claim_token")
    ));
    show_skills(&t);
    Ok(pending(&t))
}

// ---------------------------------------------------------------- status

/// CHOICE-n -> verdict; the last entry of a choice is the one in force.
pub fn decision_map(t: &Task) -> BTreeMap<String, String> {
    let rows = core::as_values(t.decisions.as_ref().and_then(|d| d.get("decisions")));
    let entry = |d: &Value| (s(d.get("choice")).to_uppercase(), s(d.get("verdict")).to_lowercase());
    rows.into_iter().map(entry).filter(|(choice, _)| is_choice(choice)).collect()
}

/// The data of status.json.
fn build_status(ctx: &Ctx, tasks: &[Task]) -> Result<Value, QErr> {
    let (mut rows, mut stops, mut decisions, mut old) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut waiting: Vec<String> = Vec::new();
    for t in tasks {
        let (state, end) = (t.state(), t.lease_end());
        let left = end.filter(|_| state == State::Claimed).map(|end| (end - ctx.now).div_euclid(60));
        rows.push(obj! {
            "id" => t.id.as_str(), "title" => t.field("title"), "state" => state.name(), "worker" => t.worker(),
            "lease_until" => t.claimed("lease_until"), "lease_left_min" => left, "label" => t.field("label"),
            "check_level" => t.field("check_level"), "card" => t.field("card"),
            "task_sha256" => core::sha256_file(&t.f("TASK.json"))?,
        });
        if t.stop.is_some() && state != State::Cancelled {
            stops.push(obj! {
                "task" => t.id.as_str(), "kind" => t.stopped("kind"), "reason" => t.stopped("reason"),
                "by" => t.stopped("by"), "at" => t.stopped("at"),
            });
        }
        let verdicts = decision_map(t);
        for c in core::as_values(t.result.as_ref().and_then(|r| r.get("choices"))) {
            let field = |key: &str| s(c.get(key));
            let cid = field("id").to_uppercase();
            if !verdicts.contains_key(&cid) {
                waiting.push(format!("{} {cid}: accept or reject - {}", t.id, field("what")));
            }
            decisions.push(obj! {
                "task" => t.id.as_str(), "choice" => cid.as_str(), "what" => field("what"), "why" => field("why"),
                "undo" => field("undo"), "verdict" => verdicts.get(&cid).cloned().unwrap_or_default(),
            });
        }
        if state == State::Submitted {
            waiting.push(format!(
                "{}: handed in by {} at {} - check it, then done (holder) or close",
                t.id,
                t.worker(),
                get(t.submit.as_ref(), "submitted_at")
            ));
        }
        if state == State::Expired {
            waiting.push(format!(
                "{}: lease over since {} (worker {}) - take over, or cancel",
                t.id,
                t.claimed("lease_until"),
                t.worker()
            ));
        }
        let since = match state {
            State::Expired => end,
            State::Submitted => parse(&get(t.submit.as_ref(), "submitted_at")),
            State::Open => parse(&t.field("created_at")),
            _ => None,
        };
        if let Some(days) = since.map(|at| (ctx.now - at).div_euclid(DAY)).filter(|d| *d >= OLD_DAYS) {
            old.push(obj! {"task" => t.id.as_str(), "state" => state.name(), "days" => days});
        }
    }
    let shown: Vec<Value> = waiting
        .iter()
        .take(ctx.max_waiting)
        .enumerate()
        .map(|(i, w)| obj! {"n" => i + 1, "text" => w.as_str()})
        .collect();
    let more = waiting.len() - shown.len();
    Ok(obj! {
        "generated_at" => fmt(ctx.now), "tasks_dir" => ctx.rel.as_str(), "tasks" => rows, "stops" => stops,
        "decisions" => decisions, "waiting" => shown, "waiting_more" => more, "old" => old,
    })
}

/// The objects of a list of `build_status`.
fn items<'a>(data: &'a Value, key: &str) -> &'a [Value] {
    data.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

fn status_md(data: &Value) -> String {
    let f = |v: &Value, key: &str| s(v.get(key));
    let cell = |v: &Value, key: &str| f(v, key).replace('|', "/");
    let mut lines: Vec<String> = Vec::new();
    let mut part = |head: &[&str], body: Vec<String>, none: &str| {
        lines.extend(head.iter().map(|h| (*h).to_owned()));
        if body.is_empty() && !none.is_empty() {
            lines.push(none.to_owned());
        }
        lines.extend(body);
        lines.push(String::new());
    };
    let made = format!("<!-- generated by q flow task status --write at {}; do not edit -->", f(data, "generated_at"));
    part(&["# Tasks - status", "", &made], vec![], "");
    let row = |r: &Value| {
        let left = r.get("lease_left_min").and_then(Value::as_i64).map_or("-".into(), |n| format!("{n} min"));
        let (worker, sha) = (f(r, "worker"), f(r, "task_sha256"));
        format!(
            "| {} | {} | {} | {left} | {} | {} |",
            f(r, "id"),
            f(r, "state"),
            or_dash(&worker),
            cell(r, "title"),
            core::short(&sha)
        )
    };
    part(
        &[
            "## Tasks",
            "",
            "| ID | State | Worker | Lease left | Title | TASK.json SHA-256 |",
            "|---|---|---|---|---|---|",
        ],
        items(data, "tasks").iter().map(row).collect(),
        "",
    );
    let stop = |x: &Value| {
        let by = f(x, "by");
        format!("- {}: {} - {} (by {}, {})", f(x, "task"), f(x, "kind"), f(x, "reason"), or_dash(&by), f(x, "at"))
    };
    part(&["## Stop orders not handled", ""], items(data, "stops").iter().map(stop).collect(), "- none");
    let choice = |d: &Value| {
        let verdict = f(d, "verdict");
        format!(
            "| {} | {} | {} | {} | {} | {} |",
            f(d, "task"),
            f(d, "choice"),
            cell(d, "what"),
            cell(d, "why"),
            cell(d, "undo"),
            if verdict.is_empty() { "waiting" } else { &verdict }
        )
    };
    part(
        &[
            "## Choices made alone",
            "",
            "| Task | Choice | What | Why | Undo | Accepted / rejected |",
            "|---|---|---|---|---|---|",
        ],
        items(data, "decisions").iter().map(choice).collect(),
        "",
    );
    let mut owner: Vec<String> =
        items(data, "waiting").iter().map(|w| format!("- #{} {}", f(w, "n"), f(w, "text"))).collect();
    if data.get("waiting_more").and_then(Value::as_u64).is_some_and(|n| n > 0) {
        owner.push(format!("- and {} more (see status.json)", f(data, "waiting_more")));
    }
    part(&["## For the project owner", ""], owner, "- nothing");
    let late = |o: &Value| format!("- {} ({}, {} days)", f(o, "task"), f(o, "state"), f(o, "days"));
    let head = format!("## Waiting over {OLD_DAYS} days");
    part(&[&head, ""], items(data, "old").iter().map(late).collect(), "- none");
    lines.join("\n")
}

/// Writes STATUS.md and status.json (the caller holds the lock): the end of the summary line, and a note when STATUS.md
/// is longer than a file to read at the start should be.
fn write_status(ctx: &Ctx, data: &Value) -> Result<(String, Option<String>), QErr> {
    let (json, _) = ctx.beside("status.json");
    write_obj(&json, data, false)?;
    let (md, shown) = ctx.beside("STATUS.md");
    let text = status_md(data);
    core::write_text(&md, &text, false)?;
    let kb = text.len() as f64 / 1024.0;
    let note = (kb > ctx.start_file_kb).then(|| {
        format!(
            "NOTE: {shown} is {kb:.1} KB, over limits.start_file_kb ({}); q flow task archive moves old finished tasks \
             out.",
            ctx.start_file_kb
        )
    });
    Ok((format!("wrote {shown} and status.json"), note))
}

fn status(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    // the files are written from what is read inside the lock: a slower process cannot write an older state
    let lock = if a.flag("write") { Some(Lock::take(ctx, a)?) } else { None };
    let tasks = all_tasks(ctx)?;
    let data = build_status(ctx, &tasks)?;
    if let Some(lock) = &lock {
        lock.confirm()?;
    }
    let (written, long) = match lock {
        Some(_) => write_status(ctx, &data).map(|(w, long)| (format!(" - {w}"), long))?,
        None => (String::new(), None),
    };
    drop(lock);
    for x in items(&data, "stops") {
        out(format!("STOP {}: {} ({})", s(x.get("task")), s(x.get("reason")), s(x.get("kind"))));
    }
    for w in items(&data, "waiting") {
        out(format!("#{} {}", s(w.get("n")), s(w.get("text"))));
    }
    if a.flag("write") {
        log(ctx, "status", "-", "-", "written");
    }
    let more = data.get("waiting_more").and_then(Value::as_u64).unwrap_or(0) as usize;
    out(format!(
        "status: {} task(s) ({}), {} stop order(s), {} item(s) for the owner{written}",
        tasks.len(),
        counts(tasks.iter().map(Task::state)),
        items(&data, "stops").len(),
        items(&data, "waiting").len() + more
    ));
    long.into_iter().for_each(out);
    Ok(0)
}

// ---------------------------------------------------------------- archive

/// What `task archive` does with one task.
enum Fate {
    Move(String),
    /// Old enough, but something is still open.
    Keep(String),
    /// Not finished, or not old enough.
    Leave,
}

fn fate(t: &Task, now: i64, days: i64) -> Fate {
    let state = t.state();
    let at = match state {
        State::Done => get(t.result.as_ref(), "done_at"),
        State::Cancelled => t.stopped("at"),
        _ => return Fate::Leave,
    };
    let Some(age) = parse(&at).map(|at| now - at) else {
        return Fate::Keep(format!("no readable time of the end ('{at}')"));
    };
    if age < days.saturating_mul(DAY) {
        return Fate::Leave;
    }
    if t.winds_down() {
        return Fate::Keep(format!("held by {} until {}", t.worker(), t.claimed("lease_until")));
    }
    match decisions::undecided(t) {
        open if open.is_empty() => Fate::Move(format!("{}, {} days", state.name(), age.div_euclid(DAY))),
        open => Fate::Keep(format!("{} waits for accept / reject", open.join(", "))),
    }
}

/// Renames the folder of a task into the archive; it never replaces one that is there.
fn move_out(ctx: &Ctx, t: &Task) -> Result<(), QErr> {
    let (to, shown) = ctx.archived(&t.id);
    if core::lexists(&to) {
        return refuse(format!("{shown} exists already"));
    }
    if let Some(parent) = to.parent() {
        core::ensure_dir(parent)?;
    }
    std::fs::rename(&t.dir, &to).map_err(|e| core::os_error(&e, &t.dir))
}

/// `task archive [--days N] [--apply]`: finished tasks leave the tasks folder and STATUS.md, their files unchanged.
fn archive(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let days = a.int("days").unwrap_or(ARCHIVE_DAYS);
    if days < 0 {
        return refuse("--days must be 0 or more.");
    }
    let apply = a.flag("apply");
    let lock = if apply { Some(Lock::take(ctx, a)?) } else { None };
    let (store, shown) = ctx.archived("");
    if core::is_link(&store) {
        return refuse(format!("{shown} is a link; the archive must be a folder of the project."));
    }
    let (mut moved, mut kept, mut failed) = (0, 0, 0);
    if let Some(lock) = &lock {
        lock.confirm()?;
    }
    for t in all_tasks(ctx)? {
        match fate(&t, ctx.now, days) {
            Fate::Leave => {}
            Fate::Keep(why) => {
                kept += 1;
                out(format!("keep {}: {why}", t.id));
            }
            Fate::Move(what) if !apply => {
                moved += 1;
                out(format!("would move {} ({what})", t.id));
            }
            Fate::Move(what) => match move_out(ctx, &t) {
                Ok(()) => {
                    moved += 1;
                    log(ctx, "archive", &t.id, "-", &format!("moved ({what})"));
                    out(format!("moved {} ({what})", t.id));
                }
                Err(e) => {
                    failed += 1;
                    out(format!("FAILED {}: {}", t.id, e.msg));
                }
            },
        }
    }
    let (written, long) = match lock {
        Some(_) => write_status(ctx, &build_status(ctx, &all_tasks(ctx)?)?)?,
        None => ("dry run, nothing written: add --apply".into(), None),
    };
    drop(lock);
    out(format!(
        "archive: {moved} task(s) {} {}-archive, {kept} kept, {failed} failed; finished {days} day(s) ago or more - \
         {written}",
        if apply { "moved to" } else { "to move to" },
        ctx.rel
    ));
    long.into_iter().for_each(out);
    Ok(i32::from(failed > 0))
}

fn tier(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let t = Task::load(ctx, id(a))?;
    let table = model_table(ctx);
    let line = tiers::describe(&Value::Object(t.meta.clone()), Some(&ctx.p.cfg), table.as_ref().ok())
        .map_err(|why| QErr::refused(format!("task {}: {why}.", t.id)))?;
    let check = tiers::check_tier(&t.field("check_level"))
        .map_or(String::new(), |(tier, effort)| format!("; check: {tier} / {effort} in a fresh context"));
    let note = table.err().map_or(String::new(), |why| format!("; {why}"));
    out(format!("task {}: {line}{check}{note}", t.id));
    Ok(0)
}

// ---------------------------------------------------------------- command line

/// One sub-command.
struct Command {
    name: &'static str,
    spec: Spec,
    run: fn(&Ctx, &Args) -> Result<i32, QErr>,
}

/// The one-line refusal of a wrong word.
fn bad_use(why: &str) -> QErr {
    QErr::refused(format!("{why} (q flow task --help)"))
}

// tests only, not in --help
const NOW: Opt = Opt::value("now");
const HOLD: Opt = Opt::value("hold-ms").int();
const ID: &[Pos] = &[Pos::optional("id")];
const REASON: Opt = Opt::value("reason");
const BY: Opt = Opt::value("by");
const TOKEN: Opt = Opt::value("token");

const fn command(
    name: &'static str,
    opts: &'static [Opt],
    pos: &'static [Pos],
    run: fn(&Ctx, &Args) -> Result<i32, QErr>,
) -> Command {
    Command { name, spec: Spec::new("q flow task", opts, pos).no_abbrev().on_error(bad_use), run }
}

const COMMANDS: &[Command] = &[
    command(
        "new",
        &[
            NOW,
            HOLD,
            Opt::value("title"),
            Opt::value("part"),
            Opt::append("write-set"),
            Opt::append("input"),
            Opt::value("done-when"),
            Opt::value("check-level"),
            Opt::value("label"),
            Opt::value("card"),
            Opt::append("skill"),
            BY,
            Opt::flag("spec-complete"),
            Opt::flag("auto-check"),
            Opt::flag("irreversible"),
            Opt::flag("design-open"),
            Opt::value("failed-rounds").int(),
        ],
        ID,
        new,
    ),
    command("list", &[NOW, HOLD, Opt::flag("open")], &[], list),
    command("claim", CLAIM_OPTS, ID, claim),
    command("renew", &[NOW, HOLD, TOKEN], ID, renew),
    command("note", &[NOW, HOLD, TOKEN, Opt::value("text")], ID, note),
    command(
        "done",
        &[
            NOW,
            HOLD,
            TOKEN,
            Opt::append("file"),
            Opt::value("check"),
            Opt::value("verdict"),
            Opt::append("choice"),
            Opt::value("report"),
        ],
        ID,
        done,
    ),
    command("submit", &[NOW, HOLD, TOKEN, Opt::append("file"), Opt::value("report")], ID, submit),
    command("resume", &[NOW, HOLD, TOKEN], ID, resume),
    command("release", &[NOW, HOLD, TOKEN], ID, release),
    command("edit", &[NOW, HOLD, TOKEN, REASON, BY, Opt::append("write-set")], ID, edit),
    command(
        "close",
        &[NOW, HOLD, REASON, BY, Opt::value("worker"), Opt::append("file"), Opt::value("check")],
        ID,
        close,
    ),
    command("token", &[NOW, HOLD, Opt::value("worker")], ID, show_token),
    command("stop", &[NOW, HOLD, REASON, BY], ID, |ctx, a| order(ctx, a, "stop")),
    command("cancel", &[NOW, HOLD, REASON, BY], ID, |ctx, a| order(ctx, a, "cancel")),
    command(
        "takeover",
        &[
            NOW,
            HOLD,
            Opt::value("worker"),
            Opt::value("context"),
            REASON,
            Opt::value("model"),
            Opt::value("tier"),
            Opt::value("checked"),
        ],
        ID,
        takeover,
    ),
    command("status", &[NOW, HOLD, Opt::flag("write")], &[], status),
    command("tier", &[NOW, HOLD], ID, tier),
    command("archive", &[NOW, HOLD, Opt::value("days").int(), Opt::flag("apply")], &[], archive),
];
const CLAIM_OPTS: &[Opt] =
    &[NOW, HOLD, Opt::value("worker"), Opt::value("context"), REASON, Opt::value("model"), Opt::value("tier")];

/// Every sub-command, for `autonomy`.
pub fn names() -> impl Iterator<Item = &'static str> {
    COMMANDS.iter().map(|c| c.name).chain(["decide"])
}

fn run(argv: &[String], root: &Path) -> Result<i32, QErr> {
    let Some((name, rest)) = argv.split_first() else {
        qlib::out::text(HELP);
        return Ok(1);
    };
    if argv.iter().any(|w| w == "-h" || w == "--help") {
        qlib::out::text(HELP);
        return Ok(0);
    }
    if name == "decide" {
        return decisions::run(rest, root);
    }
    let Some(c) = COMMANDS.iter().find(|c| c.name == name) else {
        if name.starts_with('-') {
            return refuse("give a task command (q flow task --help).");
        }
        let known: Vec<String> = names().map(|n| format!("'{n}'")).collect();
        return Err(bad_use(&format!(
            "argument <command>: invalid choice: {} (choose from {})",
            text::repr(name),
            known.join(", ")
        )));
    };
    let Some(a) = args::parse(&c.spec, rest)? else {
        return Ok(0);
    };
    (c.run)(&Ctx::new(root, val(&a, "now"))?, &a)
}

/// `q flow task …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    cli::run_module(argv, run)
}

#[cfg(test)]
pub mod tests;
