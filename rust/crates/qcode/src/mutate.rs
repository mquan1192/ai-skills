//! `q code mutate`: does a test notice when the code is wrong? One spot of a file is changed at a time (`<` to `<=`,
//! a number by one, a call left out), the test command runs, and the changes that no test noticed are listed.
//! The project itself is never written: every change is made in a copy in the temporary folder.
//! It works on tokens, not on a syntax tree: a change that does not compile makes the tests fail and counts as noticed.

use crate::go_check::{float_opt, spawn_error_text, usage_error, wait_child};
use crate::shortcuts::{head, os_error_text};
use crate::{mask, pack, patch};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::{Match, StaticRe, flags};
use qlib::{fs, obj, out, re_static, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const PROG: &str = "q code mutate";
/// Languages whose code reads like `a < b`, `true`, `f(x)`.
const LANGS: [&str; 12] =
    ["python", "typescript", "javascript", "csharp", "java", "kotlin", "swift", "php", "zig", "rust", "go", "cpp"];
const MAX_TRIES: i64 = 60;
const MAX_SHOWN: usize = 30;
const MAX_JSON: usize = 500;
/// A project larger than this is not copied without a word.
const MAX_COPY: u64 = 500 * 1024 * 1024;
/// Folders that no copy needs.
const LEAVE: [&str; 9] =
    [".git", "__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".tox", ".hg", ".svn", ".qkb"];
/// Folders of installed packages: the copy points to the ones of the project.
const LINKED: [&str; 3] = ["node_modules", ".venv", "venv"];
/// No parser of any language takes this: a test run that still passes did not read the file.
const BROKEN: &str = "<<< ((( q code mutate: broken on purpose\n";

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

// the spots; `at` = what is replaced. The text has comments and strings blanked.
re_static!(ORDER, r"(?<=\s)(?P<at><=|>=|<|>)(?=\s)");
re_static!(EQUAL, r"(?P<at>===|!==|(?<![=!<>])==(?!=)|(?<![=!<>])!=(?!=))");
re_static!(LOGIC, r"(?<=\s)(?P<at>&&|\|\|)(?=\s)");
re_static!(LOGIC_PY, r"(?<=\s)(?P<at>and|or)(?=\s)");
re_static!(NOT, r"(?<=[\s(&|])(?P<at>!)(?=[\w(])");
re_static!(NOT_PY, r"\b(?P<at>is not|is|not in|not)(?=[\s(])");
re_static!(BOOL, r"\b(?P<at>true|false|True|False)\b");
re_static!(SUM, r"(?<=[\w)\]] )(?P<at>\+|-|\*|//|/|%)(?= )|(?<=\s)(?P<at2>\+=|-=)(?=\s)");
re_static!(NUMBER, r"(?<![\w.$])(?P<at>\d{1,9})(?![\w.])");
re_static!(NEXT, r"(?<=\s)(?P<at>continue)\b(?=\s*;?\s*$)", flags::M);
re_static!(LIMIT, r"\b(?P<at>min|max)(?=\()");
// a statement of its own on one line: a call, or a field that gets a value.
re_static!(CALL, r"^(?P<at>(?:await )?[A-Za-z_$][\w$.]*(?:\[[^\[\]]*\][\w$.]*)*\(.*\);?)$");
re_static!(FIELD, r"^(?P<at>(?:self|this)\.[\w$.]+(?:\[[^\[\]]*\])? [-+]?= .*[\w)\]}\x22'];?)$");
re_static!(RETURN, r"^return (?P<at>[^;]*[^;\s]);?$");
re_static!(LOOP, r"^for\b");
re_static!(
    OTHER_LINE,
    r"^(?:import|from|using|package|namespace|use|pub use|mod|pub mod|assert|debug_assert|static_assert|@|#|\[)(?![\w(])|^(?:assert|static_assert)\b|^if (?:TYPE_CHECKING|__name__)\b"
);
re_static!(
    WORDS,
    r"^(?:await )?(?:if|for|foreach|while|switch|match|catch|return|super|function|fn|func|def|class|new|throw|raise|print|println|console|log|logger|logging|slog|self\.log\w*|self\._log\w*|this\.log\w*|_log\w*|LOG\w*)\b"
);
// the first statement of a block comes after one of these; any other open end carries the statement on.
re_static!(BLOCK, r"\{$");
re_static!(
    BLOCK_PY,
    r"^\s*(?:async )?(?:if|elif|else|for|while|try|except|finally|with|def|class|match|case)\b.*:$|^\s*\).*:$"
);
re_static!(OPEN_END, r"[,(\[{=+\-*/|&\\:?.]$");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &ORDER, &EQUAL, &LOGIC, &LOGIC_PY, &NOT, &NOT_PY, &BOOL, &SUM, &NUMBER, &NEXT, &LIMIT, &CALL, &FIELD, &RETURN,
        &LOOP, &OTHER_LINE, &WORDS, &BLOCK, &BLOCK_PY, &OPEN_END,
    ]
}

/// One change to try.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Spot {
    /// Index into the list of files.
    file: usize,
    line: usize,
    from: usize,
    to: usize,
    old: String,
    new: String,
}

struct Source {
    rel: String,
    lang: &'static str,
    body: String,
    /// Added lines of the patch; `None` = the whole file.
    lines: Option<BTreeSet<usize>>,
}

/// What stands in place of an operator or a word.
fn other(old: &str) -> Option<String> {
    let new = match old {
        "<" => "<=",
        "<=" => "<",
        ">" => ">=",
        ">=" => ">",
        "===" => "!==",
        "!==" => "===",
        "==" => "!=",
        "!=" => "==",
        "&&" => "||",
        "||" => "&&",
        "and" => "or",
        "or" => "and",
        "!" | "not" => "",
        "is" => "is not",
        "is not" => "is",
        "not in" => "in",
        "true" => "false",
        "false" => "true",
        "True" => "False",
        "False" => "True",
        "+" => "-",
        "-" => "+",
        "*" => "/",
        "/" | "//" | "%" => "*",
        "+=" => "-=",
        "-=" => "+=",
        "continue" => "break",
        "min" => "max",
        "max" => "min",
        n => return n.parse::<u64>().ok().map(|n| (n + 1).to_string()),
    };
    Some(new.to_owned())
}

/// Brackets of a line that all close again.
fn balanced(line: &str) -> bool {
    let mut open = Vec::new();
    for c in line.chars() {
        match c {
            '(' | '[' | '{' => open.push(c),
            ')' | ']' | '}' => {
                let want = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if open.pop() != Some(want) {
                    return false;
                }
            }
            _ => {}
        }
    }
    open.is_empty()
}

/// What a statement becomes when it is left out.
fn nothing(lang: &str) -> &'static str {
    match lang {
        "python" => "pass",
        "kotlin" => "Unit",
        "swift" => "_ = 0",
        _ => ";",
    }
}

/// The value that a `return` gives instead; `None` = the language would not compile it.
fn no_value(lang: &str) -> Option<&'static str> {
    match lang {
        "python" => Some("None"),
        "javascript" | "typescript" => Some("undefined"),
        _ => None,
    }
}

/// The changes that one file offers, line by line.
fn spots(file: usize, s: &Source) -> Vec<Spot> {
    let lang = s.lang;
    let mut code = mask::code_only(lang, &s.body);
    if lang == "rust" {
        code = mask::without_tests(&code);
    } else {
        code = crate::mask_lang::without_tests(lang, &code);
    }
    let python = lang == "python";
    let tokens: Vec<&StaticRe> = if python {
        vec![&ORDER, &EQUAL, &LOGIC_PY, &NOT_PY, &BOOL, &SUM, &NUMBER, &NEXT, &LIMIT]
    } else {
        vec![&ORDER, &EQUAL, &LOGIC, &NOT, &BOOL, &SUM, &NUMBER, &NEXT, &LIMIT]
    };
    let first = if python { &BLOCK_PY } else { &BLOCK };
    let hit = |re: &'static StaticRe, t: &str| re.get().is_some_and(|r| r.is_match(t));
    let mut found = Vec::new();
    let (mut at, mut before) = (0, "");
    for (n, whole) in code.split_inclusive('\n').enumerate() {
        let (start, line) = (at, whole.trim_end());
        at += whole.len();
        let plain = line.trim_start();
        let indent = line.len() - plain.len();
        let previous = before;
        if !plain.is_empty() {
            before = line;
        }
        let wanted = s.lines.as_ref().is_none_or(|l| l.contains(&(n + 1)));
        if plain.is_empty() || !wanted || hit(&OTHER_LINE, plain) {
            continue;
        }
        let mut add = |from: usize, to: usize, new: String| {
            let old = s.body.get(start + from..start + to).unwrap_or("").to_owned();
            // the blanked text and the source differ in strings only: an operator is the same in both
            if !old.is_empty() && old != new {
                found.push(Spot { file, line: n + 1, from: start + from, to: start + to, old, new });
            }
        };
        let place = |m: &Match<'_>| {
            m.name("at").or_else(|| m.name("at2")).map(|w| w.as_ptr() as usize - line.as_ptr() as usize)
        };
        let in_loop = !python && hit(&LOOP, plain);
        for re in &tokens {
            for m in re.get().map(|r| r.find_iter(line)).unwrap_or_default() {
                let word = m.name("at").or_else(|| m.name("at2")).unwrap_or("");
                // the end of a counting loop: the change is an error of its own or makes no difference
                if in_loop && matches!(word, "<" | ">" | "<=" | ">=") {
                    continue;
                }
                if let (Some(from), Some(new)) = (place(&m), other(word)) {
                    // `not x` and `!x` go with the blank behind them
                    let gap = usize::from(word == "not" && line.get(from + 3..).is_some_and(|r| r.starts_with(' ')));
                    add(from, from + word.len() + gap, new);
                }
            }
        }
        let alone = indent > 0 && balanced(plain) && (hit(first, previous) || !hit(&OPEN_END, previous));
        if !alone {
            continue;
        }
        let needs_end = matches!(lang, "java" | "csharp" | "php" | "cpp" | "rust" | "zig");
        if (hit(&CALL, plain) || hit(&FIELD, plain)) && !hit(&WORDS, plain) && (!needs_end || plain.ends_with(';')) {
            add(indent, line.len(), nothing(lang).to_owned());
        }
        if let (Some(none), Some(m)) = (no_value(lang), RETURN.get().and_then(|r| r.search(plain))) {
            let value = m.name("at").unwrap_or("");
            // a missing value that becomes another one says little
            let empty = ["None", "False", "null", "undefined", "false"].contains(&value) || value.starts_with("not ");
            if !empty {
                let from = indent + "return ".len();
                add(from, from + value.len(), none.to_owned());
            }
        }
    }
    found.sort_by_key(|x| (x.from, x.to));
    found.dedup();
    found
}

/// `max` of the changes: first one per line, then a second one, …; the round that does not fit is thinned out evenly.
fn choose(all: Vec<Spot>, max: usize) -> Vec<Spot> {
    if max == 0 || all.len() <= max {
        return all;
    }
    let mut seen: HashMap<(usize, usize), usize> = HashMap::new();
    let mut rounds: BTreeMap<usize, Vec<Spot>> = BTreeMap::new();
    for s in all {
        let n = seen.entry((s.file, s.line)).or_default();
        rounds.entry(*n).or_default().push(s);
        *n += 1;
    }
    let mut out: Vec<Spot> = Vec::new();
    for list in rounds.into_values() {
        let (room, len) = (max - out.len(), list.len());
        out.extend(
            list.into_iter()
                .enumerate()
                .filter(|(i, _)| len <= room || i * room / len != (i + 1) * room / len)
                .map(|(_, s)| s),
        );
        if out.len() >= max {
            break;
        }
    }
    out.sort_by_key(|s| (s.file, s.from, s.to));
    out
}

// ---- copies ----

struct Copies(Vec<PathBuf>);

impl Drop for Copies {
    fn drop(&mut self) {
        for dir in &self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// A link to a folder or a file; without the right to make one (Windows) the caller copies.
fn link(to: &Path, at: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(to, at).is_ok()
    }
    #[cfg(windows)]
    {
        to.is_dir() && std::os::windows::fs::symlink_dir(to, at).is_ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (to, at);
        false
    }
}

/// Copy `src` into `dst`; `left` = bytes that may still be copied. `Ok(false)` = too large.
fn copy(src: &Path, dst: &Path, skip: &[String], left: &mut u64) -> std::io::Result<bool> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let (from, name) = (entry.path(), entry.file_name());
        let (to, name) = (dst.join(&name), name.to_string_lossy().into_owned());
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            // as it is, so that a link inside the project leads into the copy
            if std::fs::read_link(&from).is_ok_and(|t| link(&t, &to)) || !from.exists() {
                continue;
            }
        }
        if from.is_dir() {
            let build = name == "target" && src.join("Cargo.toml").is_file();
            if build || LEAVE.contains(&name.as_str()) || skip.contains(&name) {
                continue;
            }
            let linked = LINKED.contains(&name.as_str()) && link(&fs::abspath(&from), &to);
            if !linked && !copy(&from, &to, &[], left)? {
                return Ok(false);
            }
        } else if from.is_file() {
            let size = entry.metadata()?.len();
            if size > *left {
                return Ok(false);
            }
            *left -= size;
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(true)
}

// ---- the test command ----

/// End the command with everything it started: `npm test` starts the runner, and the runner the tests.
fn end_all(id: u32) {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("taskkill");
        c.args(["/F", "/T", "/PID", &id.to_string()]);
        c
    } else {
        let mut c = Command::new("kill");
        c.args(["-KILL", "--", &format!("-{id}")]);
        c
    };
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

struct Runner {
    command: Vec<String>,
    timeout: f64,
}

impl Runner {
    fn start(&self, program: &str, dir: &Path, log: &Path) -> std::io::Result<std::process::Child> {
        let out = std::fs::File::create(log)?;
        let mut c = Command::new(program);
        c.args(self.command.iter().skip(1)).current_dir(dir).stdin(Stdio::null());
        // Python tells a compiled file by the time and the size of its source: both can be the same after a change
        c.env("PYTHONDONTWRITEBYTECODE", "1").env("CI", "1");
        // copies that share one build folder run each other's programs: Cargo compares times, not contents
        c.env("CARGO_TARGET_DIR", dir.join("target"));
        c.stderr(out.try_clone()?).stdout(out);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
        c.spawn()
    }

    /// Exit code (`None` = out of time) of one run in `dir`; the output goes to `log`.
    fn run(&self, dir: &Path, log: &Path) -> std::io::Result<Option<i64>> {
        let program = self.command.first().map_or("", String::as_str);
        let mut child = match self.start(program, dir, log) {
            // npm, npx and others are `.cmd` files on Windows
            Err(e) if cfg!(windows) && e.kind() == std::io::ErrorKind::NotFound => {
                self.start(&format!("{program}.cmd"), dir, log)?
            }
            r => r?,
        };
        let started = Instant::now();
        loop {
            // short waits: `wait_child` ends the first process only, and would leave the others behind
            if let Some(st) = child.try_wait()? {
                return Ok(Some(crate::go_check::return_code(st)));
            }
            if started.elapsed().as_secs_f64() > self.timeout {
                end_all(child.id());
                let _ = wait_child(&mut child, 5.0, || true)?;
                return Ok(None);
            }
            std::thread::sleep(
                (started.elapsed() / 100)
                    .clamp(std::time::Duration::from_micros(500), std::time::Duration::from_millis(20)),
            );
        }
    }
}

/// The last lines of a log.
fn tail(log: &Path, n: usize) -> Vec<String> {
    let body = std::fs::read(log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let lines: Vec<&str> = body.lines().filter(|l| !l.trim().is_empty()).collect();
    lines.iter().skip(lines.len().saturating_sub(n)).map(|l| format!("  {}", head(l, 200))).collect()
}

// ---- command ----

fn language(name: &str) -> Option<&'static str> {
    let ends = |e: &str| name.strip_suffix(e).is_some_and(|r| r.ends_with('.'));
    LANGS.into_iter().find(|l| pack::lang(l).is_some_and(|p| p.extensions.iter().any(|e| ends(e))))
}

/// The path of a file below `base`, without links: the same path in a copy is never a link back into the project.
fn below(base: &Path, path: &Path) -> Option<String> {
    let real = fs::realpath(path);
    real.is_file().then(|| real.strip_prefix(base).ok().map(fs::as_posix)).flatten()
}

/// The files to change. `Err` = the message and its fix.
fn sources(
    root: &Path,
    names: &[String],
    patched: Option<&str>,
    notes: &mut Vec<String>,
) -> Result<Vec<Source>, (String, String)> {
    let base = fs::realpath(root);
    let mut wanted: BTreeMap<String, Option<BTreeSet<usize>>> = BTreeMap::new();
    if let Some(file) = patched {
        let body = std::fs::read(file)
            .map_err(|e| (os_error_text(&e, file), "pass the patch file with --patch".to_owned()))?;
        for (name, added) in patch::parse(&crate::lang_scan::readable(body)) {
            // a deleted file, and a path that leads out of the project
            match below(&base, &root.join(&name)) {
                Some(rel) => drop(wanted.insert(rel, Some(added.into_keys().collect()))),
                None => notes.push(format!("{name}: left out, not a file of the project")),
            }
        }
    }
    for name in names {
        let path = if root.join(name).is_file() { root.join(name) } else { PathBuf::from(name) };
        let Some(rel) = below(&base, &path) else {
            return Err((
                format!("no file {name} in the project"),
                "pass files below --root, for example --files src/price.py".to_owned(),
            ));
        };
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
    let old = x.old.trim();
    // a whole statement stands in the line already
    if old.len() > 12 {
        return format!("{}:{}: left out, `{}` instead: {}", s.rel, x.line, new, head(line, 120));
    }
    format!("{}:{}: `{old}` -> `{new}` in: {}", s.rel, x.line, head(line, 120))
}

/// Try every spot; the result has one entry per spot: did the tests notice?
fn try_all(r: &Runner, dirs: &[PathBuf], logs: &Path, files: &[Source], list: &[Spot]) -> std::io::Result<Vec<bool>> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, std::io::Result<bool>)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for (k, dir) in dirs.iter().enumerate() {
            let (next, results) = (&next, &results);
            scope.spawn(move || {
                let log = logs.join(format!("{k}.log"));
                while let Some((i, x)) =
                    Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, list.get(i)?)))
                {
                    let Some(s) = files.get(x.file) else { break };
                    let path = dir.join(&s.rel);
                    let text = [s.body.get(..x.from), Some(&x.new), s.body.get(x.to..)]
                        .into_iter()
                        .flatten()
                        .collect::<String>();
                    let done = std::fs::write(&path, text).and_then(|()| r.run(dir, &log)).map(|c| c != Some(0));
                    let back = std::fs::write(&path, &s.body);
                    let failed = done.is_err() || back.is_err();
                    if let Ok(mut all) = results.lock() {
                        all.push((i, back.and(done)));
                    }
                    if failed {
                        break;
                    }
                }
            });
        }
    });
    let mut out = vec![true; list.len()];
    for (i, done) in results.into_inner().unwrap_or_default() {
        if let Some(o) = out.get_mut(i) {
            *o = done?;
        }
    }
    Ok(out)
}

/// `q code mutate --files F… [--patch D] [--apply] -- <test command>`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let (opts, command) = match argv.iter().position(|w| w == "--") {
        Some(i) => (argv.get(..i).unwrap_or_default(), argv.get(i + 1..).unwrap_or_default().to_vec()),
        None => (argv, Vec::new()),
    };
    let Some(a) = args::parse(&SPEC, opts)? else {
        return Ok(0);
    };
    let root = Path::new(a.value("root").unwrap_or("."));
    if !root.is_dir() {
        return Ok(usage_error(&format!("no folder {}", root.display()), "pass the project folder with --root"));
    }
    let names: Vec<String> = a.values("files").iter().chain(a.pos_all("file")).cloned().collect();
    if names.is_empty() && a.value("patch").is_none() {
        return Ok(usage_error(
            "no file to change",
            "give --files src/price.py, or --patch change.diff for the lines of a change",
        ));
    }
    if command.is_empty() {
        return Ok(usage_error(
            "no test command",
            "end with the command that runs the tests: -- python3 -m pytest -q -x tests/test_price.py",
        ));
    }
    let max = a.int("max").unwrap_or(MAX_TRIES);
    let half = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    let jobs = a.int("jobs").map_or(Some(half), |n| usize::try_from(n).ok().filter(|n| (1..=32).contains(n)));
    let (Ok(max), Some(jobs)) = (usize::try_from(max), jobs) else {
        return Ok(usage_error("--max must be 0 or more, --jobs 1 to 32", "for example --max 200 --jobs 2"));
    };
    let limit = float_opt(&a, PROG, "timeout", 0.0)?;
    let mut notes = Vec::new();
    let files = match sources(root, &names, a.value("patch"), &mut notes) {
        Ok(f) => f,
        Err((what, fix)) => return Ok(usage_error(&what, &fix)),
    };
    let all: Vec<Spot> = files.iter().enumerate().flat_map(|(i, s)| spots(i, s)).collect();
    let total = all.len();
    let list = choose(all, max);
    if list.is_empty() {
        notes.iter().for_each(|n| out::err_line(&format!("mutate: note: {n}")));
        return Ok(usage_error(
            "nothing to change in these files",
            "name a file with conditions, numbers or calls; test files do not count",
        ));
    }
    let of = if list.len() < total { format!("{} of {total}", list.len()) } else { total.to_string() };
    if !a.flag("apply") {
        out::line(&format!(
            "mutate: plan, nothing was run: {of} change(s) in {} file(s), one at a time, each in a copy of the project",
            files.len()
        ));
        list.iter()
            .take(5)
            .filter_map(|x| Some(shown(files.get(x.file)?, x)))
            .for_each(|l| out::line(&format!("  {l}")));
        out::line(&format!("command, about {} times: {}", list.len() + 2 + jobs, command.join(" ")));
        notes.iter().for_each(|n| out::line(&format!("note: {n}")));
        out::line(
            "Next: add --apply before `--` to run it (trusted code only). Name only the tests of these files: every change runs them again.",
        );
        return Ok(0);
    }
    run(&Setup { root, files, list, total, command, jobs, limit, skip: a.values("skip"), json: a.flag("json") }, notes)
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

fn run(s: &Setup<'_>, mut notes: Vec<String>) -> Result<i32, QErr> {
    let start = Instant::now();
    let logs = fs::temp_dir("q-mutate-log-")?;
    let mut copies = Copies(vec![logs.clone()]);
    let mut dirs: Vec<PathBuf> = Vec::new();
    let add = |dirs: &mut Vec<PathBuf>, copies: &mut Copies| -> Result<bool, QErr> {
        let dir = fs::temp_dir("q-mutate-")?;
        copies.0.push(dir.clone());
        dirs.push(dir.clone());
        let mut left = MAX_COPY;
        Ok(copy(s.root, &dir, s.skip, &mut left)?)
    };
    if !add(&mut dirs, &mut copies)? {
        return Ok(usage_error(
            "the project is larger than 500 MB",
            "leave out folders that the tests do not need: --skip data --skip dist, or name a smaller folder with --root",
        ));
    }
    let Some(first) = dirs.first().cloned() else {
        return Ok(2);
    };
    let log = logs.join("0.log");
    let mut r = Runner { command: s.command.clone(), timeout: if s.limit > 0.0 { s.limit } else { 600.0 } };
    let began = Instant::now();
    match r.run(&first, &log) {
        Ok(Some(0)) => {}
        Ok(code) => {
            let why = code.map_or("no end within the time limit".to_owned(), |c| format!("exit code {c}"));
            tail(&log, 12).iter().for_each(|l| out::err_line(l));
            return Ok(usage_error(
                &format!("the tests do not pass before any change, in a copy of the project: {why}"),
                "make them pass first; a path outside the project or a folder left out (--skip) can be the reason",
            ));
        }
        Err(e) => {
            let program = s.command.first().map_or("", String::as_str);
            return Ok(usage_error(
                &format!("cannot start the test command: {}", spawn_error_text(&e, program)),
                "give the program and its arguments after `--`, without a shell: no quotes around the whole, no && and no VAR=value",
            ));
        }
    }
    let once = began.elapsed().as_secs_f64();
    if s.limit <= 0.0 {
        r.timeout = (once * 5.0).max(5.0);
    }
    // a file that no test reads would come back with every change "not noticed"
    let mut unread = Vec::new();
    let used: BTreeSet<usize> = s.list.iter().map(|x| x.file).collect();
    for f in used.iter().filter_map(|i| s.files.get(*i)) {
        let path = first.join(&f.rel);
        std::fs::write(&path, BROKEN)?;
        let code = r.run(&first, &log)?;
        std::fs::write(&path, &f.body)?;
        if code == Some(0) {
            unread.push(f.rel.clone());
        }
    }
    if !unread.is_empty() {
        return Ok(usage_error(
            &format!("these tests do not read {}: they pass even when the file is broken", unread.join(", ")),
            "name the tests of this file. If they are the right ones, they load the code from another place (an installed or linked package): run them against the project folder",
        ));
    }
    while dirs.len() < s.jobs.min(s.list.len()) && add(&mut dirs, &mut copies)? {}
    if dirs.len() > 1 {
        // tests that share a port, a database or a file disturb each other: every failure would count as noticed
        let same: Vec<bool> = std::thread::scope(|scope| {
            let run = |(k, d): (usize, &PathBuf)| {
                let (r, log, d) = (&r, logs.join(format!("{k}.log")), d.clone());
                scope.spawn(move || r.run(&d, &log).is_ok_and(|c| c == Some(0)))
            };
            let all: Vec<_> = dirs.iter().enumerate().map(run).collect();
            all.into_iter().map(|h| h.join().unwrap_or(false)).collect()
        });
        if same.contains(&false) {
            dirs.truncate(1);
            notes.push(
                "the tests fail when two runs go at the same time (a shared port, file or database): one run at a time"
                    .to_owned(),
            );
        }
    }
    let noticed = match try_all(&r, &dirs, &logs, &s.files, &s.list) {
        Ok(n) => n,
        Err(e) => {
            return Ok(usage_error(
                &format!("a test run broke off: {e}"),
                "run the command again; nothing in the project was changed",
            ));
        }
    };
    drop(copies);
    let missed: Vec<&Spot> = s.list.iter().zip(&noticed).filter(|(_, n)| !**n).map(|(x, _)| x).collect();
    let (tried, left) = (s.list.len(), missed.len());
    let summary = format!(
        "mutate: {tried} change(s) tried in {} file(s), {} noticed by the tests, {left} not; {:.0} s",
        used.len(),
        tried - left,
        start.elapsed().as_secs_f64()
    );
    if s.json {
        let row = |x: &&Spot| {
            let f = s.files.get(x.file)?;
            let line = f.body.lines().nth(x.line - 1).unwrap_or("").trim();
            Some(
                obj! {"path" => f.rel.as_str(), "line" => x.line, "old" => head(&x.old, 200), "new" => x.new.as_str(), "text" => head(line, 200)},
            )
        };
        let mut items: Vec<Value> = missed.iter().take(MAX_JSON).filter_map(row).collect();
        let report = |items: &[Value]| {
            let v = obj! {
                "summary" => summary.as_str(), "possible" => s.total, "tried" => tried, "noticed" => tried - left,
                "not_noticed" => left, "items" => Value::Array(items.to_vec()), "truncated" => items.len() < left,
                "notes" => notes.clone()
            };
            pyjson::dumps(&v, pyjson::Opts::utf8())
        };
        while text::len(&report(&items)) > 30_000 {
            items.truncate(items.len() * 3 / 4);
        }
        out::line(&report(&items));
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
            let file = std::env::temp_dir().join(format!("q-mutate-{}.txt", qlib::rand::token_hex(4)?));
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

    fn source(rel: &str, body: &str) -> Source {
        Source { rel: rel.to_owned(), lang: language(rel).unwrap(), body: body.to_owned(), lines: None }
    }

    /// `line: old -> new` of every change.
    fn list(rel: &str, body: &str) -> Vec<String> {
        spots(0, &source(rel, body)).iter().map(|x| format!("{}: {} -> {}", x.line, x.old, x.new)).collect()
    }

    #[test]
    fn python_line_by_line() {
        let body = "import os\nLIMIT = 10\n\n\ndef price(a, vip):\n    # a < 5 is not code\n    if a < LIMIT and not vip:\n        log('x < 1')\n        self.n += 1\n        notify(a)\n        return a * 2\n    return None\n";
        assert_eq!(
            list("shop/price.py", body),
            [
                "2: 10 -> 11",
                "7: < -> <=",
                "7: and -> or",
                "7: not  -> ",
                "9: self.n += 1 -> pass",
                "9: += -> -=",
                "9: 1 -> 2",
                "10: notify(a) -> pass",
                "11: a * 2 -> None",
                "11: * -> /",
                "11: 2 -> 3",
            ]
        );
    }

    #[test]
    fn braces_line_by_line() {
        let body = "export function f(a, b) {\n  for (let i = 0; i < a; i++) {\n    if (!b || a === 3) continue;\n    b.push(i);\n  }\n  return Math.max(a, b.length);\n}\n";
        assert_eq!(
            list("src/f.js", body),
            [
                "2: 0 -> 1",
                "3: ! -> ",
                "3: || -> &&",
                "3: === -> !==",
                "3: 3 -> 4",
                "3: continue -> break",
                "4: b.push(i); -> ;",
                "6: Math.max(a, b.length) -> undefined",
                "6: max -> min",
            ]
        );
        // Rust: generics are no comparison, a missing value would not compile, the test module does not count
        let body = "fn f(v: Vec<u8>) -> usize {\n    let n = v.len();\n    store(n);\n    if n >= 4 { 1 } else { n }\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert!(super::f(vec![]) < 9); }\n}\n";
        assert_eq!(list("src/lib.rs", body), ["3: store(n); -> ;", "4: >= -> >", "4: 4 -> 5", "4: 1 -> 2"]);
    }

    #[test]
    fn a_statement_over_several_lines_stays_whole() {
        let body = "def f(a):\n    call(\n        g(a),\n        b,\n    )\n    x = [\n        h(a)\n    ]\n";
        assert_eq!(list("a.py", body), Vec::<String>::new());
        assert!(balanced("f(a[1], {b})") && !balanced("f(a") && !balanced("f(a])"));
    }

    #[test]
    fn the_first_statement_of_a_block_counts() {
        let body = "def f(\n    a,\n):\n    save(a)\n    with lock:\n        send(a)\n    x = {\n        'k':\n        g(a)\n    }\n";
        assert_eq!(list("a.py", body), ["4: save(a) -> pass", "6: send(a) -> pass"]);
        assert_eq!(list("a.js", "if (a) {\n  send(a)\n}\ncall(\n  g(a)\n)\n"), ["2: send(a) -> ;"]);
    }

    #[test]
    fn a_limit_spreads_over_the_lines() {
        let body: String = (0..10).map(|i| format!("a{i} = b < 1 and c > 2\n")).collect();
        let all = spots(0, &source("a.py", &body));
        assert_eq!(all.len(), 50);
        let lines = |max| choose(all.clone(), max).iter().map(|s| s.line).collect::<Vec<_>>();
        assert_eq!(lines(10), (1..=10).collect::<Vec<_>>());
        assert_eq!((lines(4).len(), lines(13).len(), lines(0).len(), lines(99).len()), (4, 13, 50, 50));
        assert_eq!(lines(13).iter().collect::<BTreeSet<_>>().len(), 10);
        assert!(lines(4).windows(2).all(|w| w[1] - w[0] >= 2), "{:?}", lines(4));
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
        // notices every change but the one of the limit
        assert_eq!(body.replace("a > 11", "a > 10"), PRICE);
        assert!(!Path::new("red").exists());
        // two at the same time: the second one finds the mark of the first
        if let Ok(mark) = std::fs::read_to_string("mark") {
            let taken = std::fs::OpenOptions::new().write(true).create_new(true).open(&mark).is_ok();
            std::thread::sleep(std::time::Duration::from_millis(1000));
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
        assert!(o.starts_with("mutate: 7 change(s) tried in 1 file(s), 6 noticed by the tests, 1 not; "), "{o}");
        assert!(o.contains("\n  price.py:2: `10` -> `11` in: if a > 10 and vip:\n"), "{o}");
        assert_eq!(std::fs::read_to_string(lab.path().join("price.py")).unwrap(), PRICE);
        assert_eq!(std::fs::read_dir(lab.path()).unwrap().count(), 1);

        let (o, _, code) = go(&lab, &["--files", "price.py", "--json", "--apply"], &[]);
        let v = pyjson::loads(&o).unwrap();
        assert_eq!(code, 1);
        assert_eq!(v.get("not_noticed").and_then(Value::as_i64), Some(1), "{o}");
        assert_eq!(v.get("tried").and_then(Value::as_i64), Some(7), "{o}");
    }

    #[test]
    fn a_patch_limits_the_lines() {
        let lab = Lab::new(&[("price.py", PRICE), ("gone.txt", "")]);
        let diff = "--- a/price.py\n+++ b/price.py\n@@ -3 +3 @@\n-        return a\n+        return a - 2\n--- a/../out.py\n+++ b/../out.py\n@@ -1 +1 @@\n-a\n+b\n";
        let file = lab.path().join("change.diff");
        std::fs::write(&file, diff).unwrap();
        let (o, e, code) = go(&lab, &["--patch", &file.to_string_lossy(), "--apply"], &[]);
        assert_eq!((code, e.as_str()), (0, ""), "{o}");
        assert!(o.starts_with("mutate: 3 change(s) tried in 1 file(s), 3 noticed by the tests, 0 not; "), "{o}");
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

    #[test]
    fn copies_leave_out_what_no_test_needs() {
        let lab = Lab::new(&[
            ("a.py", "x"),
            (".git/HEAD", "x"),
            ("target/x", "x"),
            ("Cargo.toml", ""),
            ("data/big", "x"),
            ("s/target/y", "x"),
        ]);
        let to = Lab::new(&[]);
        let mut left = 100;
        assert!(copy(lab.path(), to.path(), &["data".to_owned()], &mut left).unwrap());
        let has = |p: &str| to.path().join(p).exists();
        assert!(has("a.py") && has("Cargo.toml") && has("s/target/y"));
        assert!(!has(".git") && !has("target") && !has("data"));
        assert_eq!(left, 98);
        let small = Lab::new(&[]);
        assert!(!copy(lab.path(), small.path(), &[], &mut 1).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_copy_is_never_written() {
        let lab = Lab::new(&[("real/price.py", PRICE)]);
        std::os::unix::fs::symlink(lab.path().join("real"), lab.path().join("alias")).unwrap();
        let base = fs::realpath(lab.path());
        assert_eq!(below(&base, &lab.path().join("alias/price.py")).as_deref(), Some("real/price.py"));
        assert_eq!(below(&base, &std::env::current_exe().unwrap()), None);
    }

    #[cfg(unix)]
    #[test]
    fn an_endless_run_is_ended_with_its_children() {
        let lab = Lab::new(&[]);
        let r = Runner {
            command: ["sh", "-c", "sh -c 'sleep 1; echo x > late' & wait"].map(str::to_owned).to_vec(),
            timeout: 0.2,
        };
        assert_eq!(r.run(lab.path(), &lab.path().join("log")).unwrap(), None);
        std::thread::sleep(std::time::Duration::from_millis(1300));
        assert!(!lab.path().join("late").exists());
    }
}
