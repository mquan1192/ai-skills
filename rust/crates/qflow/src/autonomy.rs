//! Port of plugins/q-flow/scripts/cardflow/autonomy.py @02777712dcef.
//!
//! `q flow autonomy`: may the session go on alone, or must it ask the project owner first? Read only.
//!
//! Levels (autonomy.level):
//!   standard (default)  work inside the write set of the task goes on without asking; the four stops ask; a pull
//!                       request is merged by itself only when repo-check finds a required status check on the branch
//!                       (required_checks OK); UNKNOWN or WARN never allows it.
//!   cautious            ask before every command that writes, every file change and every merge.
//! An unknown level is read as cautious, with a WARN line (the safer reading).
//!
//! `CLASSES` below is THE list of reading and writing q-flow commands; the texts of the plugin follow it. A command that
//! is not in it counts as a write, and a test goes red until a new command is in it.
//!
//! Exit code: 0 GO (env: set), 1 ASK (env: the question is open), 2 wrong input. Nothing is written; merge starts the
//! gh program through repo-check (GET requests only).

use crate::core::{self, Project, out, prop, s};
use crate::repocheck::{self, Answer, Found, State};
use crate::tasks;
use qlib::args::{self, Args, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::Value;
use qlib::text;

const GO: i32 = 0;
const ASK: i32 = 1;
const WRONG: i32 = 2;
const HELP: &str = include_str!("data/help/autonomy.txt");
/// The four cases that always ask, at both levels: option, reason.
const STOPS: [(&str, &str); 4] = [
    ("irreversible", "cannot be undone"),
    ("sensitive", "touches sensitive data"),
    ("outside", "acts outside the work zone"),
    ("plan-broken", "the plan no longer holds"),
];
const ENV_QUESTION: &str = "QUESTION env: does this project run on this machine (local) or in a cloud session (cloud)? \
                            The installer records the answer once: q setup apply ... --env local|cloud";

// ---------------------------------------------------------------- reading and writing commands

/// When a q-flow command writes a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Read,
    Write,
    /// Writes only with one of these options.
    WriteWith(&'static [&'static str]),
    /// Writes, except with --dry-run.
    DryRun,
    /// Writes when it gets at least this many words.
    WriteFrom(usize),
}
use Class::{DryRun, Read, Write, WriteFrom, WriteWith};

/// Command, or command and action -> when it writes.
pub const CLASSES: &[(&str, Class)] = &[
    ("autonomy", Read),
    ("board", Write), // makes PROGRESS.md again, also without an action
    ("checkpoint", Write),
    ("ci-check", Read),
    ("daily", WriteWith(&["--apply"])),
    ("gate", Write),
    ("intake", Read),
    ("ma-run", Write), // plan and estimate write their file; run also uses the network
    ("manifest", WriteWith(&["--baseline", "--keep-copy"])),
    ("outscan", WriteWith(&["--out"])),
    ("plan-check", Read),
    ("preload", Read),
    ("raid-check", Read),
    ("release", DryRun),
    ("repo-check", Read),
    ("review", Write),
    ("scope-check", WriteWith(&["--out"])),
    ("skills", Read),
    ("stale", Read),
    ("steplog end", Write),
    ("steplog purge", DryRun),
    ("steplog report", WriteWith(&["--csv"])),
    ("steplog resume", Write),
    ("steplog start", Write),
    ("steplog wait", Write),
    ("task archive", WriteWith(&["--apply"])),
    ("task cancel", Write),
    ("task claim", Write),
    ("task close", Write),
    ("task decide", WriteFrom(4)), // with the ID alone it lists the choices
    ("task done", Write),
    ("task edit", Write),
    ("task list", Read),
    ("task new", Write),
    ("task note", Write),
    ("task release", Write),
    ("task renew", Write),
    ("task resume", Write),
    ("task status", WriteWith(&["--write"])),
    ("task stop", Write),
    ("task submit", Write),
    ("task takeover", Write),
    ("task tier", Read),
    ("task token", Read),
    ("ticket", Write),
    ("trash list", Read),
    ("trash move", DryRun),
    ("trash purge", DryRun),
    ("trash restore", DryRun),
    ("trash scan", WriteWith(&["--out"])),
];

/// `word` is the option, `--option=value`, or a beginning of it (some commands take a shortened option).
fn is_option(word: &str, option: &str) -> bool {
    let name = word.split_once('=').map_or(word, |(name, _)| name);
    name.len() > 2 && option.starts_with(name)
}

/// Whether the words after `q flow` write anything, and the command as shown.
pub fn writes(argv: &[String]) -> Result<(bool, String), String> {
    let words: Vec<&str> = argv.iter().map(String::as_str).filter(|w| !w.starts_with('-')).collect();
    let Some(&command) = words.first() else {
        return Err("give the q flow command after '--' (q flow autonomy command -- task claim T1 ...).".into());
    };
    // the action is the word right after the command: a later one can be the value of an option
    let mut start = argv.iter().map(String::as_str);
    let at_start = start.next() == Some(command);
    let action = start.next().filter(|w| at_start && !w.starts_with('-')).unwrap_or("");
    let grouped = CLASSES.iter().any(|(n, _)| n.split_once(' ').is_some_and(|(group, _)| group == command));
    let what = if grouped { format!("{command} {action}").trim_end().to_owned() } else { command.to_owned() };
    let has = |word: &str| argv.iter().any(|a| a == word);
    if has("-h") || has("--help") {
        return Ok((false, what + " --help"));
    }
    let class = CLASSES.iter().find(|(n, _)| at_start && *n == what).map_or(Write, |(_, c)| *c);
    Ok(match class {
        Read => (false, what),
        Write => (true, what),
        DryRun if has("--dry-run") => (false, what + " --dry-run"),
        DryRun => (true, what),
        WriteWith(options) => match options.iter().find(|o| argv.iter().any(|a| is_option(a, o))) {
            Some(o) => (true, format!("{what} {o}")),
            None => (false, what),
        },
        WriteFrom(n) if words.len() < n && !argv.iter().any(|a| is_option(a, "--all")) => (false, what + " (list)"),
        WriteFrom(_) => (true, what),
    })
}

// ---------------------------------------------------------------- level and verdicts

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Standard,
    Cautious,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Level::Standard => "standard",
            Level::Cautious => "cautious",
        }
    }

    fn meaning(self) -> &'static str {
        match self {
            Level::Standard => {
                "work inside the task's write set goes on; the four stops ask; merge alone only when repo-check finds a \
                 required check"
            }
            Level::Cautious => "ask before every command that writes, every file change and every merge",
        }
    }
}

/// `cfg[group][key]` as a lower-case word.
fn setting(cfg: &Value, group: &str, key: &str) -> String {
    text::strip(&s(prop(prop(Some(cfg), group), key))).to_lowercase()
}

/// autonomy.level and a warning; an unknown value is read as cautious.
pub fn level_of(cfg: &Value) -> (Level, Option<String>) {
    match setting(cfg, "autonomy", "level").as_str() {
        "" | "standard" => (Level::Standard, None),
        "cautious" => (Level::Cautious, None),
        raw => (Level::Cautious, Some(format!("autonomy.level '{raw}' is not standard or cautious; read as cautious"))),
    }
}

/// Exit code (GO or ASK) and the reason.
type Verdict = (i32, String);

/// ASK when one of the four stops is given.
fn stop_case(stops: &[&str]) -> Option<Verdict> {
    if stops.is_empty() { None } else { Some((ASK, format!("stop case: {}", stops.join("; ")))) }
}

/// Changing the files `paths` in a task whose write set is `write_set`.
fn decide_write(level: Level, paths: &[String], write_set: &[String]) -> Result<Verdict, String> {
    if paths.is_empty() {
        return Err("give at least one --path.".into());
    }
    let norm = |p: &String| tasks::norm_path(p).map_err(|e| e.msg);
    let set = write_set.iter().map(norm).collect::<Result<Vec<String>, String>>()?;
    let mut outside = Vec::new();
    for p in paths {
        if !tasks::inside_set(&norm(p)?, &set) {
            outside.push(p.as_str());
        }
    }
    let n = paths.len();
    Ok(if !outside.is_empty() {
        let more = if outside.len() > 3 { " ..." } else { "" };
        outside.truncate(3);
        (ASK, format!("outside the write set: {}{more}", outside.join(", ")))
    } else if level == Level::Cautious {
        (ASK, format!("autonomy.level cautious: ask before every file change ({n} file(s) inside the write set)"))
    } else {
        (GO, format!("{n} file(s) inside the write set"))
    })
}

fn decide_command(level: Level, argv: &[String]) -> Result<Verdict, String> {
    Ok(match (writes(argv)?, level) {
        ((false, what), _) => (GO, format!("q flow {what} does not write")),
        ((true, what), Level::Cautious) => (ASK, format!("autonomy.level cautious: q flow {what} writes; ask first")),
        ((true, what), Level::Standard) => {
            (GO, format!("q flow {what} writes inside the protocol (autonomy.level standard)"))
        }
    })
}

/// Merging a pull request alone, from the repo-check items.
fn decide_merge(found: &Found) -> Verdict {
    let item = found.items.iter().find(|i| i.item == "required_checks");
    let (state, why) =
        item.map_or((State::Unknown, "repo-check gave no required_checks item"), |i| (i.state, i.reason.as_str()));
    if found.auto_merge_allowed() {
        (GO, format!("repo-check required_checks OK ({why})"))
    } else {
        (ASK, format!("repo-check required_checks {} ({why}): merge only with the owner", state.name()))
    }
}

// ---------------------------------------------------------------- command line

const fn stop(i: usize) -> Opt {
    #[allow(clippy::indexing_slicing)] // a constant index, checked at compile time
    Opt::flag(STOPS[i].0)
}
const S0: Opt = stop(0);
const S1: Opt = stop(1);
const S2: Opt = stop(2);
const S3: Opt = stop(3);
const PLAIN: Spec = Spec::new("q flow autonomy", &[], &[]).no_abbrev();
const WRITE: Spec = Spec::new(
    "q flow autonomy write",
    &[Opt::value("task"), Opt::append("write-set"), Opt::append("path"), S0, S1, S2, S3],
    &[],
)
.no_abbrev();
const COMMAND: Spec = Spec::new("q flow autonomy command", &[S0, S1, S2, S3], &[]).no_abbrev();
const MERGE: Spec = Spec::new(
    "q flow autonomy merge",
    &[Opt::value("repo"), Opt::value("branch"), Opt::value("gh"), S0, S1, S2, S3],
    &[],
)
.no_abbrev();

/// `--root` taken out of the words, from anywhere as in the other q-flow commands.
fn take_root(argv: &[String]) -> (Vec<String>, String) {
    let (mut rest, mut root) = (Vec::new(), String::new());
    let mut words = argv.iter().peekable();
    while let Some(w) = words.next() {
        if w == "--root" && words.peek().is_some() {
            root = words.next().cloned().unwrap_or_default();
        } else if let Some(r) = w.strip_prefix("--root=") {
            root = r.to_owned();
        } else {
            rest.push(w.clone());
        }
    }
    (rest, root)
}

fn stops_of(a: &Args) -> Vec<&'static str> {
    STOPS.iter().filter(|(option, _)| a.flag(option)).map(|(_, why)| *why).collect()
}

fn wrong(why: impl AsRef<str>) -> QErr {
    QErr::code(WRONG, format!("ERROR: {}", why.as_ref()))
}

/// `ask`: tests only (repo-check without gh).
fn decide(argv: &[String], root: &str, ask: Option<&dyn Fn(&str) -> Answer>) -> Result<i32, QErr> {
    let Some((cmd, words)) = argv.split_first() else {
        return Err(wrong("give a command: level, write, command, merge or env (q flow autonomy --help)."));
    };
    // `command`: the options of autonomy stand before the q flow command
    let (spec, words, rest) = match cmd.as_str() {
        "level" | "env" => (&PLAIN, words, &[][..]),
        "write" => (&WRITE, words, &[][..]),
        "merge" => (&MERGE, words, &[][..]),
        "command" => {
            let at = words.iter().position(|w| w == "--" || !w.starts_with('-')).unwrap_or(words.len());
            let (own, rest) = words.split_at_checked(at).unwrap_or((words, &[]));
            (&COMMAND, own, rest.strip_prefix(&["--".to_owned()]).unwrap_or(rest))
        }
        _ => {
            let known = "level, write, command, merge or env (q flow autonomy --help)";
            return Err(wrong(format!("unknown command {}; give {known}.", text::repr(cmd))));
        }
    };
    let help = || {
        qlib::out::text(HELP);
        Ok(GO)
    };
    if words.iter().any(|w| w == "-h" || w == "--help") {
        return help();
    }
    let Some(a) = args::parse(spec, words)? else {
        return help();
    };
    let p = Project::new(&core::resolve_root(root)?)?;
    let (level, warning) = level_of(&p.cfg);
    let warn = || {
        if let Some(w) = &warning {
            out(format!("WARN autonomy: {w}"));
        }
    };
    let val = |name: &str| a.value(name).unwrap_or("");
    let stopped = stop_case(&stops_of(&a));
    let (code, reason) = match cmd.as_str() {
        "level" => {
            warn();
            out(format!("autonomy: level {} - {}", level.name(), level.meaning()));
            return Ok(GO);
        }
        "env" => {
            let kind = setting(&p.cfg, "environment", "kind");
            let known = matches!(kind.as_str(), "local" | "cloud");
            out(if known { format!("env: {kind} (environment.kind)") } else { ENV_QUESTION.into() });
            return Ok(if known { GO } else { ASK });
        }
        "write" => {
            let mut set = a.values("write-set").to_vec();
            if !val("task").is_empty() {
                set.extend(tasks::Task::load(&tasks::Ctx::new(&p.root, "")?, val("task"))?.write_set()?);
            }
            match stopped {
                Some(v) => v,
                None if set.is_empty() => {
                    return Err(wrong("give --task <ID> or --write-set <path>."));
                }
                None => decide_write(level, a.values("path"), &set).map_err(wrong)?,
            }
        }
        "command" => match stopped {
            Some(v) => v,
            None => decide_command(level, rest).map_err(wrong)?,
        },
        _ => match stopped {
            Some(v) => v,
            None if level == Level::Cautious => (ASK, "autonomy.level cautious: never merge alone".into()),
            None => {
                let (repo, branch) = (val("repo"), val("branch"));
                if !repo.is_empty() && !repocheck::is_repo(repo) {
                    return Err(wrong(format!("--repo '{repo}' must be OWNER/NAME.")));
                }
                if !branch.is_empty() && !repocheck::is_branch(branch) {
                    return Err(wrong(format!("--branch '{branch}' is not a branch name.")));
                }
                let gh = repocheck::gh_program(val("gh"));
                let real = |path: &str| repocheck::ask_gh(gh.as_deref(), &p.root, path);
                decide_merge(&repocheck::check(ask.unwrap_or(&real), repo, branch))
            }
        },
    };
    warn();
    out(format!("autonomy: {} - {reason}", if code == GO { "GO" } else { "ASK" }));
    Ok(code)
}

fn run(argv: &[String], ask: Option<&dyn Fn(&str) -> Answer>) -> Result<i32, QErr> {
    let (argv, root) = take_root(argv);
    if argv.first().is_some_and(|w| w == "-h" || w == "--help") {
        qlib::out::text(HELP);
        return Ok(GO);
    }
    // whatever is wrong (no project, a broken config) is exit code 2 here: 1 means ASK
    decide(&argv, &root, ask).or_else(|e| {
        out(core::message_of(&e));
        Ok(WRONG)
    })
}

/// `q flow autonomy …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    run(argv, None)
}

#[cfg(test)]
mod tests;
