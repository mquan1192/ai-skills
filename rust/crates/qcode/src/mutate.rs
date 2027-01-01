//! `q code mutate`: does a test notice when the code is wrong? One spot of a file is changed at a time (`<` to `<=`,
//! a number by one, a call left out), the test command runs, and the changes that no test noticed are listed.
//! The project itself is never written: every change is made in a copy in the temporary folder.
//! A failing test counts only as long as the unchanged code passes in the same copy.

mod compile;
mod copies;
mod runner;
mod spots;

use crate::go_check::{float_opt, usage_error};
use crate::shortcuts::{head, os_error_text};
use crate::{mask, patch};
use copies::{Copier, Fate, PREFIX};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::StaticRe;
use qlib::{fs, obj, out, text};
use runner::{End, Keeper, Runner};
use spots::{Source, Spot, choose, language, spots};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const PROG: &str = "q code mutate";
const MAX_TRIES: i64 = 60;
const MAX_SHOWN: usize = 30;
const MAX_JSON: usize = 500;
/// A project larger than this is not copied without a word.
const MAX_COPY: u64 = 500 * 1024 * 1024;
/// After so many failing runs the unchanged code runs again.
const CHECK_EVERY: usize = 8;
/// No parser of any language takes this: a test run that still passes did not read the file.
const BROKEN: &str = "<<< ((( q code mutate: broken on purpose\n";
/// Runs of the unchanged code in a row that tell flaky tests from tests that leave something behind.
const SURE: usize = 5;
/// Runs of the unchanged code before the first change, and the seconds after which there is no further one.
const STEADY: usize = 20;
const STEADY_SECONDS: f64 = 10.0;

/// Every pattern of this command, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    let mut all = spots::statics();
    all.extend(compile::statics());
    all
}

const SPEC: Spec = Spec::new(
    PROG,
    &[
        Opt::append("files").help("file to change, below --root; may be given again"),
        Opt::value("patch").help("unified diff: only the lines it adds are changed"),
        Opt::value("root").help("project folder (default: the current one)"),
        Opt::value("max").int().help("how many changes to try (default 60, spread over the lines; 0 = all)"),
        Opt::value("jobs").int().help("test runs at the same time (default: half of the processors, at most 4)"),
        Opt::value("timeout").help("seconds for one test run (default: five times the first run, at least 5)"),
        Opt::append("skip").help("name of a folder to leave out of the copies; may be given again"),
        Opt::flag("json"),
        Opt::flag("apply").help("run it; without it only the plan is printed"),
    ],
    &[Pos::many("file").help("more files (after --files); then: -- <test command>")],
);

/// Why nothing can be said, and what to do. Always exit code 2: 1 means that the list shows a gap.
struct Stop {
    what: String,
    fix: String,
}

fn stop(what: impl Into<String>, fix: impl Into<String>) -> Stop {
    Stop { what: what.into(), fix: fix.into() }
}

impl From<std::io::Error> for Stop {
    fn from(e: std::io::Error) -> Self {
        stop(
            format!("a test run broke off: {e}"),
            "check that path, the rights and the free space of the temporary folder; nothing in the project was changed",
        )
    }
}

impl From<QErr> for Stop {
    fn from(e: QErr) -> Self {
        std::io::Error::other(e.to_string()).into()
    }
}

/// The names that a path of a patch can have below `root`: as it is, without the letter of `diff.mnemonicPrefix`, and
/// both counted from the folder of the repository.
fn in_patch(root: &Path, base: &Path, name: &str) -> Option<String> {
    let bare = ["i/", "w/", "c/", "o/", "a/"].iter().find_map(|p| name.strip_prefix(p));
    let top = fs::realpath(root).ancestors().find(|d| d.join(".git").exists()).map(Path::to_path_buf);
    let at = |dir: &Path| [Some(name), bare].into_iter().flatten().find_map(|n| copies::below(base, &dir.join(n)));
    at(root).or_else(|| at(&top?))
}

/// The files to change.
fn sources(
    root: &Path,
    names: &[String],
    patched: Option<&str>,
    skip: &[String],
    notes: &mut Vec<String>,
) -> Result<Vec<Source>, Stop> {
    let base = fs::realpath(root);
    let away = |rel: &str| {
        copies::not_copied(&base, rel, skip).map(|(dir, fate)| match fate {
            Fate::Linked => format!("{dir} holds installed packages, the copies share it with the project"),
            Fate::Built => format!("{dir} is a build folder, it is not copied"),
            _ => format!("{dir} is not copied"),
        })
    };
    let mut wanted: BTreeMap<String, Option<BTreeSet<usize>>> = BTreeMap::new();
    if let Some(file) = patched {
        let body =
            std::fs::read(file).map_err(|e| stop(os_error_text(&e, file), "pass the patch file with --patch"))?;
        let parts = patch::parse(&crate::lang_scan::readable(body));
        let (all, mut found) = (parts.len(), 0);
        for (name, added) in parts {
            // a deleted file, and a path that leads out of the project
            let Some(rel) = in_patch(root, &base, &name) else {
                notes.push(format!("{name}: left out, not a file of the project"));
                continue;
            };
            found += 1;
            match away(&rel) {
                Some(why) => notes.push(format!("{rel}: left out, {why}")),
                None => drop(wanted.insert(rel, Some(added.into_keys().collect()))),
            }
        }
        if found == 0 && names.is_empty() {
            return Err(stop(
                format!("none of the {all} file(s) of the patch is in the project folder"),
                "pass a unified diff of this project, and the folder that its paths start from with --root",
            ));
        }
    }
    for name in names {
        let path = if root.join(name).is_file() { root.join(name) } else { PathBuf::from(name) };
        let Some(rel) = copies::below(&base, &path) else {
            return Err(stop(
                format!("no file {name} in the project"),
                "pass files below --root, for example --files src/price.py",
            ));
        };
        if let Some(why) = away(&rel) {
            return Err(stop(
                format!("{rel} cannot be changed: {why}"),
                "name a file of the project's own code; with --skip, leave out another folder",
            ));
        }
        wanted.insert(rel, None);
    }
    let mut out = Vec::new();
    for (rel, lines) in wanted {
        let Some(lang) = language(&rel) else {
            notes.push(format!("{rel}: left out, not code that this command reads"));
            continue;
        };
        if mask::test_file(lang, &rel) {
            notes.push(format!("{rel}: left out, a test file"));
            continue;
        }
        match std::fs::read(root.join(&rel)).map(String::from_utf8) {
            Ok(Ok(body)) => out.push(Source { rel, lang, body, lines }),
            Ok(Err(_)) => notes.push(format!("{rel}: left out, not UTF-8")),
            Err(e) => notes.push(format!("{rel}: left out, {}", os_error_text(&e, &rel))),
        }
    }
    Ok(out)
}

/// The change on one line of the output.
fn shown(s: &Source, x: &Spot) -> String {
    let line = s.body.lines().nth(x.line - 1).unwrap_or("").trim();
    let new = if x.new.is_empty() { "(nothing)" } else { &x.new };
    let (old, at) = (x.old.trim(), format!("{}:{}:{}", s.rel, x.line, x.column));
    // a whole statement stands in the line already
    if old.len() > 12 {
        return format!("{at}: left out, `{new}` instead: {}", head(line, 120));
    }
    format!("{at}: `{old}` -> `{new}` in: {}", head(line, 120))
}

/// `{path, line, column, old, new, text}` for `--json`.
fn row(s: &Source, x: &Spot) -> Value {
    let line = s.body.lines().nth(x.line - 1).unwrap_or("").trim();
    obj! {
        "path" => s.rel.as_str(), "line" => x.line, "column" => x.column, "old" => head(&x.old, 200),
        "new" => x.new.as_str(), "text" => head(line, 200)
    }
}

/// JSON with as many of the changes as fit.
fn json(files: &[Source], list: &[&Spot], report: impl Fn(Vec<Value>) -> Value) {
    let mut items: Vec<Value> = list.iter().take(MAX_JSON).filter_map(|x| Some(row(files.get(x.file)?, x))).collect();
    let mut body = pyjson::dumps(&report(items.clone()), pyjson::Opts::utf8());
    while text::len(&body) > 30_000 && !items.is_empty() {
        items.truncate(items.len() * 3 / 4);
        body = pyjson::dumps(&report(items.clone()), pyjson::Opts::utf8());
    }
    out::line(&body);
}

/// `q code mutate --files F… [--patch D] [--apply] -- <test command>`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    if argv.first().is_some_and(|w| w == runner::CLEAN_UP) {
        return Ok(runner::clean_up(std::io::stdin().lock(), &std::env::current_dir()?));
    }
    if let Some((_, command)) = argv.split_first().filter(|(w, _)| *w == runner::GATE) {
        return Ok(runner::gate(command));
    }
    let (opts, command) = match argv.iter().position(|w| w == "--") {
        Some(i) => (argv.get(..i).unwrap_or_default(), argv.get(i + 1..).unwrap_or_default().to_vec()),
        None => (argv, Vec::new()),
    };
    let Some(a) = args::parse(&SPEC, opts)? else {
        return Ok(0);
    };
    let limit = float_opt(&a, PROG, "timeout", 0.0)?;
    Ok(start(&a, command, limit).unwrap_or_else(|s| usage_error(&s.what, &s.fix)))
}

fn start(a: &args::Args, command: Vec<String>, limit: f64) -> Result<i32, Stop> {
    let root = Path::new(a.value("root").unwrap_or("."));
    if !root.is_dir() {
        return Err(stop(format!("no folder {}", root.display()), "pass the project folder with --root"));
    }
    let names: Vec<String> = a.values("files").iter().chain(a.pos_all("file")).cloned().collect();
    if names.is_empty() && a.value("patch").is_none() {
        return Err(stop(
            "no file to change",
            "give --files src/price.py, or --patch change.diff for the lines of a change",
        ));
    }
    if command.is_empty() {
        return Err(stop(
            "no test command",
            "end with the command that runs the tests: -- python3 -m pytest -q -x tests/test_price.py",
        ));
    }
    let max = a.int("max").unwrap_or(MAX_TRIES);
    let half = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    let jobs = a.int("jobs").map_or(Some(half), |n| usize::try_from(n).ok().filter(|n| (1..=32).contains(n)));
    let (Ok(max), Some(jobs)) = (usize::try_from(max), jobs) else {
        return Err(stop("--max must be 0 or more, --jobs 1 to 32", "for example --max 200 --jobs 2"));
    };
    if copies::built(root) {
        return Err(stop(
            "the project folder is its own build folder: a build in a copy would write to it",
            "build in a folder of its own (cmake -S . -B build), remove CMakeCache.txt from the project folder and run again",
        ));
    }
    let skip = a.values("skip");
    let mut notes = Vec::new();
    let files = sources(root, &names, a.value("patch"), skip, &mut notes)?;
    let all: Vec<Spot> = files.iter().enumerate().flat_map(|(i, s)| spots(i, s)).collect();
    let total = all.len();
    let list = choose(all, max);
    if list.is_empty() {
        notes.iter().for_each(|n| out::err_line(&format!("mutate: note: {n}")));
        return Err(stop(
            "nothing to change in these files",
            "name a file with conditions, numbers or calls; test files do not count",
        ));
    }
    let s = Setup { root, files, list, total, command, jobs, limit, skip, json: a.flag("json") };
    if a.flag("apply") { run(&s, notes) } else { Ok(plan(&s, &notes)) }
}

struct Setup<'a> {
    root: &'a Path,
    files: Vec<Source>,
    list: Vec<Spot>,
    total: usize,
    command: Vec<String>,
    jobs: usize,
    limit: f64,
    skip: &'a [String],
    json: bool,
}

fn plan(s: &Setup<'_>, notes: &[String]) -> i32 {
    let (n, files) = (s.list.len(), s.files.len());
    let of = if n < s.total { format!("{n} of {}", s.total) } else { n.to_string() };
    let summary = format!(
        "mutate: plan, nothing was run: {of} change(s) in {files} file(s), one at a time, each in a copy of the project"
    );
    // the unchanged code before, in between and after, and each file broken once
    let runs = n + n / CHECK_EVERY + files + STEADY;
    if s.json {
        json(&s.files, &s.list.iter().collect::<Vec<_>>(), |items| {
            obj! {
                "summary" => summary.as_str(), "applied" => false, "possible" => s.total, "planned" => n, "runs" => runs,
                "truncated" => items.len() < n, "items" => Value::Array(items), "notes" => notes.to_vec()
            }
        });
        return 0;
    }
    out::line(&summary);
    s.list
        .iter()
        .take(5)
        .filter_map(|x| Some(shown(s.files.get(x.file)?, x)))
        .for_each(|l| out::line(&format!("  {l}")));
    out::line(&format!("command, about {runs} times: {}", s.command.join(" ")));
    notes.iter().for_each(|n| out::line(&format!("note: {n}")));
    out::line(
        "Next: add --apply before `--` to run it (trusted code only). Name only the tests of these files: every change runs them again.",
    );
    0
}

/// What the tests said about a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    Noticed,
    Missed,
    /// It did not compile: no test had a say.
    NotCompiled,
}

/// One copy of the project and the runs in it.
struct Bench<'a> {
    s: &'a Setup<'a>,
    r: &'a Runner<'a>,
    at: Place,
    log: PathBuf,
    writes: u64,
    /// A run spoiled the next one: from now on the unchanged code runs after each.
    careful: bool,
}

/// A copy of the project.
struct Place {
    /// Without links.
    dir: PathBuf,
    /// The files that came from the project; what else is there comes from a run.
    own: BTreeSet<PathBuf>,
    /// Build folders that stayed out.
    built: Vec<String>,
}

fn new_copy(s: &Setup<'_>, keeper: &Keeper) -> Result<Place, Stop> {
    let dir = fs::realpath(&keeper.folder(PREFIX)?);
    let mut copier = Copier::new(s.root, s.skip, MAX_COPY);
    if copier.copy(&dir)? {
        return Ok(Place { own: copies::files(&dir), dir, built: copier.built });
    }
    Err(stop(
        "the project is larger than 500 MB",
        "leave out folders that the tests do not need: --skip data --skip dist, or name a smaller folder with --root",
    ))
}

const FLAKY: &str = "the tests are flaky: the same unchanged code passed and failed";
const FLAKY_FIX: &str =
    "make them stable first, or name only the stable ones; with --jobs 1 no two runs go at the same time";

impl<'a> Bench<'a> {
    fn new(s: &'a Setup<'a>, r: &'a Runner<'a>, logs: &Path, k: usize, at: Place) -> Self {
        Bench { s, r, at, log: logs.join(format!("{k}.log")), writes: 0, careful: false }
    }

    fn write(&mut self, f: &Source, body: &str) -> Result<(), Stop> {
        self.writes += 1;
        // Python takes an old compiled file for the new source when size and second are the same
        let later = (f.lang == "python").then_some(self.writes);
        Ok(copies::write_in(&self.at.dir, &f.rel, body, later)?)
    }

    /// Run the tests with `body` in place of the file, then put the file back.
    fn with(&mut self, f: &Source, body: &str) -> Result<End, Stop> {
        self.write(f, body)?;
        let end = self.r.run(&self.at.dir, &self.log);
        self.write(f, &f.body)?;
        Ok(end?)
    }

    fn passes(&self) -> Result<bool, Stop> {
        Ok(self.r.run(&self.at.dir, &self.log)? == End::Code(0))
    }

    fn attempt(&mut self, x: &Spot) -> Result<Seen, Stop> {
        let s = self.s;
        let Some(f) = s.files.get(x.file) else { return Ok(Seen::Missed) };
        let parts = [f.body.get(..x.from), Some(x.new.as_str()), f.body.get(x.to..)];
        let body: String = parts.into_iter().flatten().collect();
        let mut end = self.with(f, &body)?;
        // a test that looks for a file finds the one of an earlier run: ask again without it
        if end == End::Code(0) && copies::tidy(&self.at.dir, &self.at.own) {
            end = self.with(f, &body)?;
        }
        Ok(match end {
            End::Code(0) => Seen::Missed,
            End::Code(_) if compile::failed(f.lang, &f.rel, &self.log) => Seen::NotCompiled,
            _ => Seen::Noticed,
        })
    }

    /// Does the unchanged code still pass here? `false`: it did not, and now it does again, if need be in a new copy.
    fn settle(&mut self) -> Result<bool, Stop> {
        if self.passes()? {
            return Ok(true);
        }
        let again = if std::mem::replace(&mut self.careful, true) { 1 } else { SURE };
        if !self.passes()? {
            // a lock, a data file, a half built program: it stays in the copy
            let old = std::mem::replace(&mut self.at, new_copy(self.s, self.r.keeper)?);
            self.r.keeper.drop_folder(&old.dir);
            if !self.passes()? {
                return Err(stop(
                    format!(
                        "after a run that failed, the unchanged code fails too, also in a new copy: {}",
                        tail(&self.log, 1).concat().trim()
                    ),
                    "the tests leave something outside the project folder (a server, a port, a database, a file in the temporary folder) or are flaky: let them clean up also when they fail, and try --jobs 1",
                ));
            }
        }
        // directly after a run that passed there is no excuse
        for _ in 0..again {
            if !self.passes()? {
                return Err(stop(FLAKY, FLAKY_FIX));
            }
        }
        Ok(false)
    }

    /// Take changes from the list until there are none. A failure counts when the unchanged code passes after it.
    fn work(&mut self, next: &AtomicUsize, done: &Mutex<Vec<(usize, Seen)>>) -> Result<(), Stop> {
        let s = self.s;
        let tell = |i: usize, seen: Seen| {
            if let Ok(mut all) = done.lock() {
                all.push((i, seen));
            }
        };
        let (mut open, mut failed): (Vec<(usize, &Spot)>, usize) = (Vec::new(), 0);
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let last = i >= s.list.len();
            if let Some(x) = s.list.get(i) {
                let seen = self.attempt(x)?;
                tell(i, seen);
                if self.careful {
                    self.settle()?;
                    continue;
                }
                if seen == Seen::Missed {
                    continue;
                }
                open.push((i, x));
                failed += 1;
            }
            // at the end in any case: a run after all others that must pass
            let check =
                if last { !self.careful } else { failed.is_power_of_two() || failed.is_multiple_of(CHECK_EVERY) };
            if check && !self.settle()? {
                for (i, x) in std::mem::take(&mut open) {
                    tell(i, self.attempt(x)?);
                    self.settle()?;
                }
            } else if check {
                open.clear();
            }
            if last {
                return Ok(());
            }
        }
    }
}

/// The last lines of a log.
fn tail(log: &Path, n: usize) -> Vec<String> {
    let body = compile::ends(log).unwrap_or_default();
    let lines: Vec<&str> = body.lines().filter(|l| !l.trim().is_empty()).collect();
    lines.iter().skip(lines.len().saturating_sub(n)).map(|l| format!("  {}", head(l, 200))).collect()
}

/// The first run, before any change. It must pass.
fn baseline(b: &Bench<'_>) -> Result<(), Stop> {
    let end = b.r.run(&b.at.dir, &b.log)?;
    if end == End::Code(0) {
        return Ok(());
    }
    if let Some(why) = tail(&b.log, 1).first().and_then(|l| l.trim().strip_prefix(runner::NO_START)) {
        return Err(stop(
            format!("cannot start the test command: {why}"),
            "give the program and its arguments after `--`, without a shell: no quotes around the whole, no && and no VAR=value",
        ));
    }
    let built = &b.at.built;
    tail(&b.log, 12).iter().for_each(|l| out::err_line(l));
    let what = format!("the tests do not pass before any change, in a copy of the project: {}", end.text());
    if built.is_empty() {
        return Err(stop(
            what,
            "make them pass first; a path outside the project or a folder left out (--skip) can be the reason",
        ));
    }
    let build = built.first().map_or("build", String::as_str);
    Err(stop(
        format!("{what}. Not copied, because its files name the real project: {}", built.join(", ")),
        format!(
            "let the test command configure it anew: -- sh -c 'cmake -S . -B {build} && cmake --build {build} && ctest --test-dir {build}'"
        ),
    ))
}

/// Break each file once: a file that no test reads would come back with every change "not noticed".
fn read_by_the_tests(b: &mut Bench<'_>, used: &BTreeSet<usize>, notes: &mut Vec<String>) -> Result<(), Stop> {
    let s = b.s;
    let (mut unread, mut silent) = (Vec::new(), BTreeSet::new());
    for f in used.iter().filter_map(|i| s.files.get(*i)) {
        // outside its tag everything is plain text for PHP
        let broken = if f.lang == "php" { format!("<?php {BROKEN}") } else { BROKEN.to_owned() };
        if b.with(f, &broken)? == End::Code(0) {
            unread.push(f.rel.clone());
        } else if !compile::failed(f.lang, &f.rel, &b.log) {
            silent.insert(f.lang);
        }
    }
    if !unread.is_empty() {
        return Err(stop(
            format!("these tests do not read {}: they pass even when the file is broken", unread.join(", ")),
            "name the tests of this file. If they are the right ones, they load the code from the real project: use paths relative to the project folder in the command, and put the source before an installed package (-- env PYTHONPATH=src python3 -m pytest …). Never break the files of the project by hand",
        ));
    }
    for lang in silent {
        notes.push(format!(
            "{lang}: the output does not show when code does not compile, so such a change counts as noticed; let the command print its errors"
        ));
    }
    Ok(())
}

/// Run the unchanged code again and again: a test that fails now and then would "notice" changes that it never saw. All
/// copies at the same time, since tests that share a port, a database or a file disturb each other.
fn steady(benches: &mut Vec<Bench<'_>>, notes: &mut Vec<String>) -> Result<(), Stop> {
    let (began, mut runs) = (Instant::now(), 0);
    while runs == 0 || runs < STEADY && began.elapsed().as_secs_f64() < STEADY_SECONDS {
        let passed: Vec<Result<bool, Stop>> = std::thread::scope(|scope| {
            let all: Vec<_> = benches.iter().map(|b| scope.spawn(|| b.passes())).collect();
            all.into_iter().map(|h| h.join().unwrap_or(Ok(false))).collect()
        });
        runs += benches.len();
        if passed.into_iter().collect::<Result<Vec<_>, _>>()?.into_iter().all(|p| p) {
            continue;
        }
        if benches.len() == 1 {
            return Err(stop(FLAKY, FLAKY_FIX));
        }
        benches.truncate(1);
        benches.iter_mut().try_for_each(|b| b.settle().map(drop))?;
        notes.push(
            "the tests fail when two runs go at the same time (a shared port, file or database): one run at a time"
                .to_owned(),
        );
        runs = 0;
    }
    Ok(())
}

fn run(s: &Setup<'_>, mut notes: Vec<String>) -> Result<i32, Stop> {
    let start = Instant::now();
    let keeper = Keeper::start();
    if !keeper.works() {
        notes.push(format!(
            "no helper could be started: if this command is stopped, remove {PREFIX}* from the temporary folder"
        ));
    }
    let logs = keeper.folder(&format!("{PREFIX}log-"))?;
    let at = new_copy(s, &keeper)?;
    let limit = if s.limit > 0.0 { s.limit } else { 600.0 };
    let began = Instant::now();
    let r = Runner { command: s.command.clone(), timeout: limit.into(), keeper: &keeper };
    let mut first = Bench::new(s, &r, &logs, 0, at);
    baseline(&first)?;
    if s.limit <= 0.0 {
        r.timeout.set((began.elapsed().as_secs_f64() * 5.0).max(5.0));
    }
    let used: BTreeSet<usize> = s.list.iter().map(|x| x.file).collect();
    read_by_the_tests(&mut first, &used, &mut notes)?;
    // a broken file is a failing run too
    first.settle()?;
    let mut benches = vec![first];
    while benches.len() < s.jobs.min(s.list.len()) {
        benches.push(Bench::new(s, &r, &logs, benches.len(), new_copy(s, &keeper)?));
    }
    steady(&mut benches, &mut notes)?;
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let work = |b: &mut Bench<'_>| {
        // when one stops, the others need not go on
        b.work(&next, &done).inspect_err(|_| next.store(s.list.len(), Ordering::Relaxed))
    };
    let work = &work;
    let ends: Vec<Result<(), Stop>> = std::thread::scope(|scope| {
        let all: Vec<_> = benches.iter_mut().map(|b| scope.spawn(move || work(b))).collect();
        all.into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err(stop("a test run broke off", "run the command again"))))
            .collect()
    });
    ends.into_iter().collect::<Result<Vec<()>, _>>()?;
    if benches.iter().any(|b| b.careful) {
        notes.push(
            "a run made the next one fail (something stays behind, or the tests are not stable): the unchanged code ran after each one, and the changes before it were tried again"
                .to_owned(),
        );
    }
    drop(benches);
    // a later result of the same change stands in place of the first one
    let seen: BTreeMap<usize, Seen> = done.into_inner().unwrap_or_default().into_iter().collect();
    let list_of = |want: Seen| -> Vec<&Spot> {
        s.list.iter().enumerate().filter(|(i, _)| seen.get(i) == Some(&want)).map(|(_, x)| x).collect()
    };
    let (missed, noticed, mute) =
        (list_of(Seen::Missed), list_of(Seen::Noticed).len(), list_of(Seen::NotCompiled).len());
    if noticed + missed.len() == 0 {
        return Err(stop(
            format!("none of the {} change(s) compiled, so nothing is known about the tests", s.list.len()),
            "try more changes with --max 0, or name another file",
        ));
    }
    let (tried, left) = (s.list.len(), missed.len());
    let compiled = if mute > 0 { format!(", {mute} did not compile (they say nothing)") } else { String::new() };
    let summary = format!(
        "mutate: {tried} change(s) tried in {} file(s), {noticed} noticed by the tests, {left} not{compiled}; {:.0} s",
        used.len(),
        start.elapsed().as_secs_f64()
    );
    if s.json {
        json(&s.files, &missed, |items| {
            obj! {
                "summary" => summary.as_str(), "applied" => true, "possible" => s.total, "tried" => tried,
                "noticed" => noticed, "not_noticed" => left, "not_compiled" => mute, "truncated" => items.len() < left,
                "items" => Value::Array(items), "notes" => notes.clone()
            }
        });
        return Ok(i32::from(left > 0));
    }
    out::line(&summary);
    let lines: Vec<String> = missed.iter().filter_map(|x| Some(shown(s.files.get(x.file)?, x))).collect();
    if left > 0 {
        out::line(
            "Not noticed. Read each one: a gap (add the case) or a change that makes no difference to a caller (leave it):",
        );
        lines.iter().take(MAX_SHOWN).for_each(|l| out::line(&format!("  {l}")));
        if left > MAX_SHOWN {
            let file = std::env::temp_dir().join(format!("{PREFIX}{}.txt", qlib::rand::token_hex(4)?));
            fs::write_text_lf(&file, &(lines.join("\n") + "\n"))?;
            out::line(&format!("... {} more. All of them: {}", left - MAX_SHOWN, file.display()));
        }
    }
    if tried < s.total {
        out::line(&format!("{} more change(s) are possible: --max 0 tries all of them.", s.total - tried));
    }
    notes.iter().for_each(|n| out::line(&format!("note: {n}")));
    Ok(i32::from(left > 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Lab, capture};

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    const PRICE: &str = "def price(a, vip):\n    if a > 10 and vip:\n        return a - 2\n    return a\n";

    /// The "test command" of the runs below: this test program, asked for this one test. In a normal run there is
    /// no `price.py` in the current folder and nothing happens.
    #[test]
    fn probe() {
        let Ok(body) = std::fs::read_to_string("price.py") else {
            return;
        };
        if Path::new("blind").exists() {
            return;
        }
        let count = |file: &str| {
            let n = std::fs::read_to_string(file).ok().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0) + 1;
            std::fs::write(file, n.to_string()).unwrap();
            n
        };
        // checks nothing but the file that right code writes
        if Path::new("writes").exists() && !body.starts_with("<<<") && !body.contains("a + 2") {
            if body.replace("a > 11", "a > 10") == PRICE {
                std::fs::write("out.txt", "").unwrap();
            }
            assert!(Path::new("out.txt").exists());
            return;
        }
        // passes and fails by turns, whatever the code says
        if let Ok(file) = std::fs::read_to_string("flaky") {
            assert!(count(&file) % 3 != 0, "flaky");
        }
        // what a run that fails leaves behind: a lock in the project folder, or one outside (its path is in the file)
        let lock = std::fs::read_to_string("lock").ok();
        assert!(lock.as_ref().is_none_or(|l| !Path::new(l).exists()), "locked");
        if let Some(l) = lock.filter(|_| body != PRICE) {
            std::fs::write(l, "").unwrap();
        }
        if body.contains("a + 2") {
            println!("  File \"/x/price.py\", line 3\n    a + 2\nSyntaxError: as if");
            panic!();
        }
        if Path::new("weak").exists() && !body.starts_with("<<<") {
            return;
        }
        // notices every change but the one of the limit
        assert_eq!(body.replace("a > 11", "a > 10"), PRICE);
        assert!(!Path::new("red").exists());
        // two at the same time: the second one finds the mark of the first
        if let Ok(mark) = std::fs::read_to_string("mark") {
            let taken = std::fs::OpenOptions::new().write(true).create_new(true).open(&mark).is_ok();
            std::thread::sleep(std::time::Duration::from_millis(600));
            assert!(taken);
            std::fs::remove_file(&mark).unwrap();
        }
    }

    fn go(lab: &Lab, extra: &[&str], command: &[&str]) -> (String, String, i32) {
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let mut words: Vec<String> = ["--root", &lab.text()].iter().map(|s| (*s).to_owned()).collect();
        words.extend(extra.iter().map(|s| (*s).to_owned()));
        words.push("--".to_owned());
        if command.is_empty() {
            words.extend([me, "--exact".to_owned(), "mutate::tests::probe".to_owned()]);
        } else {
            words.extend(command.iter().map(|s| (*s).to_owned()));
        }
        capture(|| main(&words).unwrap())
    }

    #[test]
    fn finds_the_change_that_no_test_notices() {
        let lab = Lab::new(&[("price.py", PRICE)]);
        let (o, e, code) = go(&lab, &["--files", "price.py", "--jobs", "2", "--apply"], &[]);
        assert_eq!((code, e.as_str()), (1, ""), "{o}");
        assert!(o.starts_with("mutate: 7 change(s) tried in 1 file(s), 5 noticed by the tests, 1 not, 1 did not compile (they say nothing); "), "{o}");
        assert!(o.contains("\n  price.py:2:12: `10` -> `11` in: if a > 10 and vip:\n"), "{o}");
        assert_eq!(std::fs::read_to_string(lab.path().join("price.py")).unwrap(), PRICE);
        assert_eq!(std::fs::read_dir(lab.path()).unwrap().count(), 1);

        let (o, _, code) = go(&lab, &["--files", "price.py", "--json", "--apply"], &[]);
        let v = pyjson::loads(&o).unwrap();
        assert_eq!(code, 1);
        assert_eq!(v.get("not_noticed").and_then(Value::as_i64), Some(1), "{o}");
        assert_eq!(v.get("tried").and_then(Value::as_i64), Some(7), "{o}");
        assert_eq!(v.get("not_compiled").and_then(Value::as_i64), Some(1), "{o}");
    }

    #[test]
    fn a_patch_limits_the_lines() {
        let lab = Lab::new(&[("price.py", PRICE), ("gone.txt", "")]);
        let diff = "--- a/price.py\n+++ b/price.py\n@@ -3 +3 @@\n-        return a\n+        return a - 2\n--- a/../out.py\n+++ b/../out.py\n@@ -1 +1 @@\n-a\n+b\n";
        let file = lab.path().join("change.diff");
        std::fs::write(&file, diff).unwrap();
        let (o, e, code) = go(&lab, &["--patch", &file.to_string_lossy(), "--apply"], &[]);
        assert_eq!((code, e.as_str()), (0, ""), "{o}");
        assert!(o.starts_with("mutate: 3 change(s) tried in 1 file(s), 2 noticed by the tests, 0 not, 1 did not compile (they say nothing); "), "{o}");
        assert!(o.contains("../out.py: left out, not a file of the project"), "{o}");
    }

    #[test]
    fn without_apply_only_the_plan() {
        let lab = Lab::new(&[("price.py", PRICE), ("red", "")]);
        let (o, _, code) = go(&lab, &["--files", "price.py"], &["no-such-program"]);
        assert_eq!(code, 0);
        assert!(o.starts_with("mutate: plan, nothing was run: 7 change(s) in 1 file(s)"), "{o}");
        assert!(o.contains("--apply"), "{o}");
    }

    #[test]
    fn runs_that_say_nothing_are_refused() {
        for (file, why) in
            [("red", "the tests do not pass before any change"), ("blind", "these tests do not read price.py")]
        {
            let lab = Lab::new(&[("price.py", PRICE), (file, "")]);
            let (o, e, code) = go(&lab, &["--files", "price.py", "--apply"], &[]);
            assert_eq!((code, o.as_str()), (2, ""));
            assert!(e.contains(why) && e.contains("Fix: "), "{e}");
        }
        let lab = Lab::new(&[("price.py", PRICE), ("test_price.py", "assert 1 < 2\n"), ("a.txt", "x")]);
        for (extra, command, why) in [
            (vec!["--files", "price.py", "--apply"], "no-such-program-here", "cannot start the test command"),
            (vec!["--files", "no.py"], "x", "no file no.py in the project"),
            (vec!["--files", "test_price.py"], "x", "nothing to change in these files"),
            (vec!["--files", "a.txt"], "x", "nothing to change in these files"),
            (vec!["--files", "price.py", "--jobs", "0"], "x", "--jobs 1 to 32"),
            (vec![], "x", "no file to change"),
        ] {
            let (_, e, code) = go(&lab, &extra, &[command]);
            assert_eq!(code, 2, "{e}");
            assert!(e.contains(why) && e.contains("Fix: "), "{e}");
        }
    }

    #[test]
    fn tests_that_share_something_run_one_by_one() {
        let lab = Lab::new(&[("price.py", PRICE)]);
        let other = Lab::new(&[]);
        lab.write("mark", &other.path().join("taken").to_string_lossy());
        let (o, _, code) = go(&lab, &["--files", "price.py", "--max", "2", "--jobs", "2", "--apply"], &[]);
        assert!(code < 2, "{o}");
        assert!(o.contains("one run at a time"), "{o}");
    }

    /// The number behind a word of the summary.
    fn noticed(o: &str) -> &str {
        o.split(" file(s), ").nth(1).and_then(|r| r.split(' ').next()).unwrap_or("")
    }

    /// The test looks for a file that the first run has written already.
    #[test]
    fn a_file_of_an_earlier_run_hides_nothing() {
        let lab = Lab::new(&[("price.py", PRICE), ("writes", "")]);
        let (o, e, code) = go(&lab, &["--files", "price.py", "--jobs", "1", "--apply"], &[]);
        assert_eq!((code, e.as_str(), noticed(&o)), (1, "", "5"), "{o}");
    }

    /// One failing run must not make the next ones fail: every change would count as noticed.
    #[test]
    fn what_a_failing_run_leaves_behind_does_not_count() {
        // "weak" tests notice the broken file and nothing else, and yet every run with a change leaves a lock
        let lab = Lab::new(&[("price.py", PRICE), ("lock", "job.lock"), ("weak", "")]);
        let (o, e, code) = go(&lab, &["--files", "price.py", "--max", "0", "--jobs", "1", "--apply"], &[]);
        assert_eq!((code, e.as_str(), noticed(&o)), (1, "", "0"), "{o}");
        assert!(o.contains("the unchanged code ran after each one"), "{o}");
        assert!(!lab.path().join("job.lock").exists());

        let away = Lab::new(&[]);
        let lab = Lab::new(&[("price.py", PRICE), ("lock", &away.path().join("job.lock").to_string_lossy())]);
        let (o, e, code) = go(&lab, &["--files", "price.py", "--jobs", "1", "--apply"], &[]);
        assert_eq!((code, o.as_str()), (2, ""));
        assert!(e.contains("the unchanged code fails too, also in a new copy"), "{e}");
    }

    #[test]
    fn flaky_tests_are_refused() {
        let away = Lab::new(&[]);
        let lab = Lab::new(&[("price.py", PRICE), ("flaky", &away.path().join("n").to_string_lossy())]);
        let (o, e, code) = go(&lab, &["--files", "price.py", "--jobs", "1", "--apply"], &[]);
        assert_eq!((code, o.as_str()), (2, ""));
        assert!(e.contains("flaky"), "{e}");
    }

    #[test]
    fn a_file_that_is_not_copied_is_refused() {
        let lab = Lab::new(&[
            ("price.py", PRICE),
            ("node_modules/dep/price.py", PRICE),
            (".venv/pyvenv.cfg", ""),
            (".venv/price.py", PRICE),
            (".tox/price.py", PRICE),
            ("lib/price.py", PRICE),
            ("build/CMakeCache.txt", ""),
            ("build/price.py", PRICE),
        ]);
        for dir in ["node_modules/dep", ".venv", ".tox", "lib", "build"] {
            let file = format!("{dir}/price.py");
            let (o, e, code) = go(&lab, &["--files", &file, "--skip", "lib", "--apply"], &[]);
            assert_eq!((code, o.as_str()), (2, ""), "{e}");
            assert!(e.contains(&format!("{file} cannot be changed")) && e.contains("Fix: "), "{e}");
            assert_eq!(std::fs::read_to_string(lab.path().join(&file)).unwrap(), PRICE);
        }
        let diff = "--- a/lib/price.py\n+++ b/lib/price.py\n@@ -3 +3 @@\n-a\n+        return a - 2\n";
        lab.write("change.diff", diff);
        let file = lab.path().join("change.diff").to_string_lossy().into_owned();
        let (_, e, code) = go(&lab, &["--patch", &file, "--skip", "lib"], &["x"]);
        assert_eq!(code, 2);
        assert!(e.contains("lib/price.py: left out, lib is not copied"), "{e}");
    }

    #[test]
    fn a_build_in_the_project_folder_is_refused() {
        let lab = Lab::new(&[("price.py", PRICE), ("CMakeCache.txt", "")]);
        let (_, e, code) = go(&lab, &["--files", "price.py"], &["x"]);
        assert!(code == 2 && e.contains("its own build folder"), "{e}");
        let lab = Lab::new(&[("price.py", PRICE), ("red", ""), ("out/CMakeCache.txt", "")]);
        let (_, e, code) = go(&lab, &["--files", "price.py", "--apply"], &[]);
        assert!(code == 2 && e.contains("name the real project: out\n") && e.contains("cmake -S . -B out"), "{e}");
    }

    /// `git diff` in a folder below the repository, and with `diff.mnemonicPrefix`.
    #[test]
    fn paths_of_a_patch() {
        let lab = Lab::new(&[(".git", "gitdir: x"), ("pkg/price.py", PRICE), ("w/price.py", PRICE)]);
        let part = |head: &str| format!("--- {head}\n+++ {head}\n@@ -3 +3 @@\n-a\n+        return a - 2\n");
        let root = lab.path().join("pkg");
        let base = fs::realpath(&root);
        for name in ["pkg/price.py", "w/pkg/price.py", "w/price.py", "price.py"] {
            assert_eq!(in_patch(&root, &base, name).as_deref(), Some("price.py"), "{name}");
        }
        assert_eq!(in_patch(lab.path(), &fs::realpath(lab.path()), "w/price.py").as_deref(), Some("w/price.py"));
        lab.write("change.diff", &part("b/away/price.py"));
        let file = lab.path().join("change.diff").to_string_lossy().into_owned();
        let (_, e, code) = go(&lab, &["--patch", &file], &["x"]);
        assert!(code == 2 && e.contains("none of the 1 file(s) of the patch"), "{e}");
    }

    #[test]
    fn a_plan_as_json() {
        let lab = Lab::new(&[("price.py", PRICE)]);
        let (o, _, code) = go(&lab, &["--files", "price.py", "--json"], &["x"]);
        let v = pyjson::loads(&o).unwrap();
        assert_eq!((code, v.get("planned").and_then(Value::as_i64)), (0, Some(7)), "{o}");
        assert_eq!(v.get("applied"), Some(&Value::Bool(false)));
    }

    /// An error of a file is no gap in the tests: exit code 2, with the path.
    #[test]
    fn a_file_error_is_no_result() {
        let s: Stop = std::io::Error::other("/x/a.py: denied").into();
        assert!(s.what.contains("/x/a.py: denied") && !s.fix.is_empty());
    }

    /// The run that the next test stops: this test program again, so that its own memory is not in the way.
    #[test]
    fn inner() {
        if let Some(root) = std::env::var_os("Q_MUTATE_INNER") {
            let words = ["--root", &root.to_string_lossy(), "--files", "price.py", "--jobs", "2", "--timeout", "60"];
            let mut words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
            let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
            words.extend(["--apply", "--", &me, "--exact", "mutate::tests::sleeper"].iter().map(|w| (*w).to_owned()));
            main(&words).unwrap();
        }
    }

    /// A test command that does not end by itself, except for the unchanged code. It writes its folder down.
    #[test]
    fn sleeper() {
        if let (Ok(body), Some(list)) = (std::fs::read_to_string("price.py"), std::env::var_os("Q_MUTATE_LIST")) {
            let here = std::env::current_dir().unwrap();
            std::fs::write(Path::new(&list).join(here.file_name().unwrap()), &*here.to_string_lossy()).unwrap();
            if body.starts_with("<<<") {
                panic!("SyntaxError");
            }
            if body != PRICE {
                std::fs::write(Path::new(&list).join("busy"), "").unwrap();
                std::thread::sleep(std::time::Duration::from_secs(4));
                std::fs::write(Path::new(&list).join("late"), "").unwrap();
            }
        }
    }

    #[test]
    fn a_stopped_run_leaves_nothing() {
        let (lab, list) = (Lab::new(&[("price.py", PRICE)]), Lab::new(&[]));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "mutate::tests::inner"])
            .env("Q_MUTATE_INNER", lab.path())
            .env("Q_MUTATE_LIST", list.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let wait = |what: &dyn Fn() -> bool| {
            (0..600).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(50));
                what()
            })
        };
        assert!(wait(&|| list.path().join("busy").exists()), "no run began");
        child.kill().unwrap();
        child.wait().unwrap();
        let copies: Vec<PathBuf> = std::fs::read_dir(list.path())
            .unwrap()
            .filter_map(|e| {
                std::fs::read_to_string(e.unwrap().path()).ok().filter(|p| !p.is_empty()).map(PathBuf::from)
            })
            .collect();
        assert!(!copies.is_empty());
        assert!(wait(&|| copies.iter().all(|c| !c.exists())), "{copies:?}");
        std::thread::sleep(std::time::Duration::from_secs(5));
        assert!(!list.path().join("late").exists(), "a test ran on");
    }
}
