//! test_trash.py and red_proof_trash.py: move to trash, list, restore, purge, every refusal, the read-only scan. Each
//! fault of the red proof has its negative test here (the name of the fault is in a comment). The second half are
//! cases of its own: races, stopped commands, hostile logs and names.
//!
//! Test data is recognisable (trash-test-*, TRASH-TEST DATA). Link tests make a junction (Windows) or a symbolic link.

use crate::core::{self, join};
use crate::testkit::{Ran, Temp, json, one_at_a_time, rf, solo_tree, wf};
use crate::trash::{self, Env, Project, is_link, protection, under};
use qlib::pyjson::{self, Value};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const NOW: &str = "2026-03-10T09:30:00";
const DAY: &str = "20260310";
const DATA: &str = "TRASH-TEST DATA - must never be printed";
const TRASH: &str = ".workflow/trash";
const LOG: &str = ".workflow/trash/TRASH-LOG.md";
const PENDING: &str = ".workflow/trash/TRASH-PENDING.md";
const A: &str = "notes/trash-test-a.txt";
const C: &str = "build/trash-test-c.txt";

fn at(text: &str) -> qlib::time::PyDt {
    qlib::time::parse_at(text).unwrap()
}

/// The fake project of one test, with a folder outside of it that nothing may touch.
struct Case {
    top: Temp,
    root: PathBuf,
}

fn config() -> Value {
    json(
        r#"{"schema": 2, "mode": "solo", "paths": {"trash": ".workflow/trash", "scripts": ".workflow/scripts"},
            "protected_paths": ["AGENTS.md", "docs/process/", "keep-*.lock"], "trash": {"keep_days": 7}}"#,
    )
}

fn case() -> Case {
    let top = Temp::new("trash");
    let c = Case { root: top.0.join("project"), top };
    c.config(&config());
    for rel in [
        A,
        "build/cache/trash-test-b.bin",
        C,
        "AGENTS.md",
        "docs/process/trash-test-rules.md",
        "docs/trash-test-d.md",
        ".git/trash-test-head",
        "vendor/lib/.git/trash-test-head",
        ".workflow/install-record.json",
        ".workflow/scripts/flow.py",
        ".workflow/backup/trash-test-old.json",
        "keep-trash-test.lock",
    ] {
        c.make(rel, DATA);
    }
    wf(&c.outside("trash-test-outside.txt"), DATA);
    c
}

impl Case {
    fn p(&self, rel: &str) -> PathBuf {
        join(&self.root, rel)
    }
    fn outside(&self, rel: &str) -> PathBuf {
        join(&self.top.0.join("outside"), rel)
    }
    fn make(&self, rel: &str, t: &str) {
        wf(&self.p(rel), t);
    }
    fn read(&self, rel: &str) -> String {
        rf(&self.p(rel))
    }
    /// The file or folder is there (a broken link counts).
    fn has(&self, rel: &str) -> bool {
        core::lexists(&self.p(rel))
    }
    fn config(&self, data: &Value) {
        self.make(".workflow/workflow.config.json", &pyjson::dumps(data, pyjson::Opts::default()));
    }
    fn set_cfg(&self, change: impl FnOnce(&mut Value)) {
        let mut c = json(&self.read(".workflow/workflow.config.json"));
        change(&mut c);
        self.config(&c);
    }
    fn log(&self) -> String {
        if self.has(LOG) { self.read(LOG) } else { String::new() }
    }
    fn log_of(&self, trash: &str) -> String {
        self.read(&format!("{trash}/TRASH-LOG.md"))
    }
    fn env(&self) -> Env<'static> {
        Env::real(at(NOW), self.root.clone())
    }
    fn on(&self, now: &str) -> Env<'static> {
        Env { now: at(now), ..self.env() }
    }
    /// One command, with the clock, folder and file steps of `env`.
    #[track_caller]
    fn with(&self, env: &Env, args: &[&str]) -> Ran {
        let _one = one_at_a_time();
        let argv: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let (o, e, exit) = qlib::out::capture(|| trash::command(&argv, &self.root, env));
        let ran = Ran { exit, out: o + &e };
        ran.lacks(DATA); // file contents are never printed
        ran
    }
    #[track_caller]
    fn run(&self, args: &[&str]) -> Ran {
        self.with(&self.env(), args)
    }
    #[track_caller]
    fn mv(&self, paths: &[&str]) -> Ran {
        self.mv_with(&self.env(), paths)
    }
    #[track_caller]
    fn mv_with(&self, env: &Env, paths: &[&str]) -> Ran {
        self.with(env, &[&["move"], paths, &["--reason", "trash test"]].concat())
    }
    /// The process ends in the middle of a file step (`kill`): nothing after it runs, no file of the command is
    /// cleaned up; the system drops the lock.
    fn stopped(&self, env: &Env, args: &[&str]) {
        let _one = one_at_a_time();
        let argv: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let run = || trash::command(&argv, &self.root, env);
        let (_, _, code) =
            qlib::out::capture(|| std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or(-1));
        assert_eq!(code, -1, "the command was not stopped");
    }
    #[track_caller]
    fn refused(&self, arg: &str, why: &str) {
        let r = self.mv(&[arg]);
        assert_eq!(r.exit, 1, "{}", r.out);
        r.has(&format!("REFUSED: {arg}: {why}")).lacks("Moved");
    }
    /// Every path below the project with its size and time.
    fn snapshot(&self) -> BTreeMap<String, (u64, SystemTime)> {
        let (mut all, mut stack) = (BTreeMap::new(), vec![self.root.clone()]);
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(d).unwrap() {
                let e = e.unwrap();
                // by path: Windows keeps an old folder time in the listing of the parent folder
                let md = fs::symlink_metadata(e.path()).unwrap();
                let rel = under(&e.path(), &self.root).unwrap();
                // the lock of Windows is a file here that ends with the command: only the time of the folder tells
                let locked = cfg!(windows) && rel == ".workflow";
                let time = if locked { SystemTime::UNIX_EPOCH } else { md.modified().unwrap() };
                all.insert(rel, (if md.is_dir() { 0 } else { md.len() }, time));
                if md.is_dir() {
                    stack.push(e.path());
                }
            }
        }
        all
    }
}

fn id_of(r: &Ran) -> String {
    let line = r.out.lines().find(|l| l.starts_with("Moved")).unwrap_or_else(|| panic!("no Moved line in: {}", r.out));
    line.rsplit_once(" id ").unwrap().1.to_owned()
}

/// A folder link: a junction on Windows, else a symbolic link. False when it cannot be made.
fn dir_link(link: &Path, target: &Path) -> bool {
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("cmd");
        c.args(["/c", "mklink", "/J"]).arg(link).arg(target).output().is_ok_and(|o| o.status.success())
    }
    #[cfg(not(windows))]
    std::os::unix::fs::symlink(target, link).is_ok()
}

fn file_link(link: &Path, target: &Path) -> bool {
    #[cfg(windows)]
    return std::os::windows::fs::symlink_file(target, link).is_ok();
    #[cfg(not(windows))]
    std::os::unix::fs::symlink(target, link).is_ok()
}

macro_rules! need_link {
    ($made:expr) => {
        if !$made {
            eprintln!("[SKIP] cannot create a link here");
            return;
        }
    };
}

/// The modification time of a file or folder.
fn set_time(path: &Path, t: SystemTime) {
    let mut o = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.access_mode(0x100).custom_flags(0x0200_0000); // write attributes, folders too
    }
    #[cfg(not(windows))]
    o.read(true);
    o.open(path).unwrap().set_modified(t).unwrap();
}

/// `<days>` before NOW.
fn ago(days: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(at(NOW).timestamp() as u64 - days * 86400)
}

/// The time of a file, or of a folder and everything below it.
fn age(path: &Path, days: u64) {
    if path.is_dir() {
        for e in fs::read_dir(path).unwrap() {
            age(&e.unwrap().path(), days);
        }
    }
    set_time(path, ago(days));
}

// ---------------------------------------------------------------- move

#[test]
fn move_file_keeps_relative_path_and_logs() {
    let c = case();
    let r = c.with(&c.env(), &["move", A, "--reason", "trash test", "--by", "tester"]);
    r.ok();
    assert!(!c.has(A));
    assert_eq!(c.read(&format!("{TRASH}/{DAY}/{A}")), DATA);
    assert_eq!(id_of(&r), "20260310-093000-01");
    let want = format!(
        "| 2026-03-10 09:30:00 | Move | 20260310-093000-01 | {A} | {DAY}/{A} | {} | trash test | tester |",
        DATA.len()
    );
    assert_eq!(c.log().lines().last(), Some(want.as_str()));
    assert!(
        c.log().starts_with("# TRASH-LOG\n\nWritten by flow trash, one line per action. Size is in bytes.\n\n| Time |")
    );
    assert!(!c.has(PENDING));
}

#[test]
fn move_folder_and_several_items() {
    let c = case();
    let r = c.mv(&["build/cache", A]);
    assert_eq!(r.ok().out.matches("Moved").count(), 2);
    assert!(c.has(&format!("{TRASH}/{DAY}/build/cache/trash-test-b.bin")) && !c.has("build/cache") && c.has(C));
}

#[test]
fn paths_start_at_the_current_folder_or_are_absolute() {
    let c = case();
    c.mv_with(&Env { cwd: c.p("notes"), ..c.env() }, &["trash-test-a.txt"]).ok();
    assert!(c.has(&format!("{TRASH}/{DAY}/{A}")));
    c.mv(&[&c.p(C).to_string_lossy()]).ok();
    assert!(c.has(&format!("{TRASH}/{DAY}/{C}")));
}

#[test]
fn name_clash_gets_suffix() {
    let c = case();
    for (rel, second) in [
        (A, "notes/trash-test-a (2).txt"),
        ("x.tar.gz", "x.tar (2).gz"),
        (".hidden", ".hidden (2)"),
        ("d.1", "d.1 (2)"),
    ] {
        let folder = rel == "d.1";
        let make = |t: &str| c.make(if folder { "d.1/f" } else { rel }, t);
        make("first");
        c.mv(&[rel]).ok();
        make("second");
        c.mv(&[rel]).ok();
        let in_day = |r: &str| c.read(&format!("{TRASH}/{DAY}/{r}{}", if folder { "/f" } else { "" }));
        assert_eq!((in_day(rel), in_day(second)), ("first".into(), "second".into()));
    }
}

#[test]
fn move_dry_run_changes_nothing() {
    let c = case();
    let before = c.snapshot();
    c.mv(&[A, "--dry-run"]).ok().has(&format!("Would move  {A} -> {TRASH}/{DAY}/{A}")).has("Dry run: nothing moved.");
    assert_eq!(c.snapshot(), before);
}

#[test]
fn reason_and_by_cannot_break_the_log_line() {
    let c = case();
    c.run(&["move", A, "--reason", "a | b\nc", "--by", "x|y"]).ok();
    let log = c.log();
    let lines: Vec<&str> = log.lines().filter(|l| l.contains("| Move |")).collect();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].ends_with("| a / b c | x/y |"));
    assert_eq!(lines[0].matches('|').count(), 9);
    c.run(&["move", C, "--reason", &"r".repeat(300), "--by", &"b".repeat(90)]).ok();
    assert!(c.log().ends_with(&format!("| {}~ | {}~ |\n", "r".repeat(199), "b".repeat(63))));
}

#[test]
fn wrong_options_exit_2_and_move_nothing() {
    let c = case();
    for args in [
        &["move", A][..],
        &["move", A, "--reason", "   "],
        &["move", "--reason", "x"],
        &["restore"],
        &["list", "--days", "x"],
        &["list", "--days", "-1"],
        &["purge", "--days", "0"],
        &["purge", "x"],
        &["scan", "--limit", "0"],
        &["scan", "--offset", "-1"],
        &["empty"],
        &[],
    ] {
        assert_eq!(c.run(args).exit, 2, "{args:?}");
    }
    assert!(c.has(A) && !c.has(TRASH));
}

#[test]
fn command_line_of_q_flow() {
    let t = solo_tree("trash-cli");
    t.write("a b.txt", DATA);
    t.run(&["trash", "move", "a b.txt", "--reason", "x"]).refused("outside the project root"); // relative to the cwd
    let full = t.p("a b.txt").to_string_lossy().into_owned();
    t.run(&["trash", "move", &full, "--reason", "script test"]).ok().has("Moved       a b.txt -> ").lacks(DATA);
    t.run(&["trash", "list"]).ok().has("a b.txt").has("1 item(s) in the trash; keep window 7 day(s).");
    for help in [&["trash", "--help"][..], &["trash", "scan", "-h"]] {
        t.run(help).ok().has("usage: q flow trash move");
    }
    let r = t.run(&["trash", "move", &full]);
    assert_eq!(r.exit, 2);
    r.has("q flow trash move: the following arguments are required: --reason");
}

// ---------------------------------------------------------------- refusals

/// Faults outside-root-allowed, root-itself-allowed.
#[test]
fn outside_the_project_is_refused() {
    let c = case();
    let file = c.outside("trash-test-outside.txt");
    let sibling = c.top.0.join("project-other/trash-test-sibling.txt"); // the same start of the name
    wf(&sibling, DATA);
    for arg in [
        "../outside/trash-test-outside.txt",
        "notes/../../outside",
        &file.to_string_lossy(),
        &sibling.to_string_lossy(),
    ] {
        c.refused(arg, "outside the project root");
    }
    c.refused("..", "outside the project root");
    c.refused(".", "the project root itself");
    c.refused("notes/..", "the project root itself");
    c.refused(&c.root.to_string_lossy(), "the project root itself");
    assert!(file.exists() && sibling.exists() && !c.has(TRASH));
}

/// Faults git-allowed, trash-folder-allowed, flow-files-unprotected.
#[test]
fn git_trash_and_flow_files_are_refused() {
    let c = case();
    let git = ".git (version control data)";
    for arg in [".git", ".git/trash-test-head", "vendor/lib/.git", ".GIT/trash-test-head"] {
        c.refused(arg, git);
    }
    c.refused("vendor", &format!("holds {git}"));
    c.mv(&[A]).ok();
    for arg in [TRASH, &format!("{TRASH}/{DAY}/{A}"), LOG, ".workflow"] {
        c.refused(arg, "the trash folder or a folder that holds it");
    }
    for (arg, entry) in [
        (".workflow/workflow.config.json", ".workflow/workflow.config.json"),
        (".workflow/install-record.json", ".workflow/install-record.json"),
        (".workflow/scripts/flow.py", ".workflow/scripts/"),
        (".workflow/scripts", ".workflow/scripts/"),
        (".workflow/backup", ".workflow/backup/"),
    ] {
        c.refused(arg, &format!("flow file: {entry}"));
    }
    c.set_cfg(|cfg| cfg["paths"]["scripts"] = "tools/flow".into());
    c.make("tools/flow/trash-test-run.py", DATA);
    c.refused("tools/flow/trash-test-run.py", "flow file: tools/flow/");
    c.refused("tools", "flow file: tools/flow/");
    assert!(c.has(".git/trash-test-head") && c.has("vendor/lib/.git/trash-test-head"));
}

/// Faults protected-paths-ignored, protected-holder-allowed.
#[test]
fn protected_paths() {
    let c = case();
    c.refused("AGENTS.md", "protected path: AGENTS.md");
    c.refused("docs/process/trash-test-rules.md", "protected path: docs/process/");
    c.refused("docs/process", "protected path: docs/process/");
    c.refused("docs", "protected path: docs/process/");
    c.refused("keep-trash-test.lock", "protected path: keep-*.lock");
    assert!(c.has("docs/trash-test-d.md"));
    c.set_cfg(|cfg| {
        cfg["protected_paths"] = json(r#"["Trash-Test-Notes.MD", "./x\\y/", "deep/*/keep", "notes/[1] plan/"]"#);
    });
    for (rel, entry) in [
        ("trash-test-notes.md", "Trash-Test-Notes.MD"),
        ("x/y/z.txt", "x/y/"),
        ("deep/a/keep/f.txt", "deep/*/keep"),
        ("notes/[1] plan/f.txt", "notes/[1] plan/"), // the name itself, not only the pattern [1]
        ("notes/1 plan/f.txt", "notes/[1] plan/"),
    ] {
        c.make(rel, DATA);
        c.refused(rel, &format!("protected path: {entry}"));
    }
    c.refused("deep", "holds protected path: deep/*/keep");
    c.refused("notes", "holds protected path: notes/[1] plan/");
}

/// Two spellings of one name (accents composed or not, Greek sigma): the config protects both.
#[test]
fn protected_names_in_another_spelling() {
    let c = case();
    let entry = "t\u{e0}i-li\u{1ec7}u.md";
    c.set_cfg(|cfg| cfg["protected_paths"] = json(&format!(r#"["{entry}", "\u03b1\u03c3.md"]"#)));
    let p = Project::new(&c.root).unwrap();
    for rel in [
        "t\u{e0}i-li\u{1ec7}u.md",
        "ta\u{300}i-lie\u{323}\u{302}u.md",
        "T\u{c0}I-LI\u{1ec6}U.MD",
        "\u{391}\u{3a3}.md",
        "\u{3b1}\u{3c2}.MD",
    ] {
        assert!(protection(&p, rel).is_some(), "{rel}");
    }
    assert_eq!(protection(&p, "tai-lieu.md"), None);
    if cfg!(windows) {
        // the file system drops these endings, and a stream belongs to its file
        for rel in [".git./x", ".git /x", ".git::$INDEX_ALLOCATION/x", "\u{391}\u{3a3}.md::$DATA"] {
            assert!(protection(&p, rel).is_some(), "{rel}");
        }
    }
}

#[test]
fn not_found_wildcards_and_bad_names() {
    let c = case();
    c.refused("notes/trash-test-missing.txt", "not found");
    c.refused(&format!("{A}/x"), "not found");
    c.refused("notes/*.txt", "wildcards are not accepted");
    c.refused("notes/?", "wildcards are not accepted");
    c.refused(" ", "empty path");
    if cfg!(not(windows)) {
        c.refused("a|b", "unsupported character in the path");
        c.refused("a:b", "unsupported character in the path");
    }
    let r = c.mv(&["a\u{1b}[2J\nb"]);
    r.has("REFUSED: a?[2J?b: unsupported character in the path"); // no control character on the screen
}

/// Fault not-all-or-nothing.
#[test]
fn all_or_nothing() {
    let c = case();
    let before = c.snapshot();
    let r = c.mv(&[A, "AGENTS.md", C]);
    assert_eq!(r.exit, 1);
    assert_eq!(r.out.matches("REFUSED:").count(), 1);
    r.has("REFUSED: AGENTS.md: protected path: AGENTS.md").has("Nothing moved: 1 of 3 path(s) refused.");
    let r = c.mv(&["notes", A]);
    assert_eq!(r.exit, 1);
    r.has(&format!("REFUSED: {A}: overlaps another path of this call: notes"));
    assert_eq!(c.snapshot(), before);
}

/// Fault follows-links.
#[test]
fn links_are_refused_on_the_way_and_inside() {
    let c = case();
    let out = c.outside("trash-test-outside.txt");
    need_link!(dir_link(&c.p("notes/trash-test-link"), out.parent().unwrap()));
    let why = "link (symlink / junction): notes/trash-test-link";
    c.refused("notes/trash-test-link", why);
    c.refused("notes/trash-test-link/trash-test-outside.txt", why);
    c.refused("notes", &format!("holds a {why}"));
    need_link!(file_link(&c.p("build/cache/to-file.txt"), &out));
    c.refused("build/cache/to-file.txt", "link (symlink / junction): build/cache/to-file.txt");
    c.refused("build", "holds a link (symlink / junction): build/cache/to-file.txt");
    fs::remove_file(&out).unwrap(); // a broken link is a link
    c.refused("build/cache/to-file.txt", "link (symlink / junction): build/cache/to-file.txt");
    assert!(is_link(&c.p("notes/trash-test-link")) && is_link(&c.p("build/cache/to-file.txt")) && c.has(A));
}

#[test]
fn the_project_itself_may_be_reached_through_a_link() {
    let c = case();
    let link = c.top.0.join("by-link");
    need_link!(dir_link(&link, &c.root));
    let other = Case { root: link.clone(), top: Temp::new("trash-other") };
    let env = Env { cwd: link.clone(), ..c.env() };
    other.mv_with(&env, &[A]).ok();
    let real = qlib::fs::realpath(&c.p(C));
    other.mv_with(&env, &[&real.to_string_lossy()]).ok(); // and by its real path
    let (a, b) = (format!("{TRASH}/{DAY}/{A}"), format!("{TRASH}/{DAY}/{C}"));
    assert!(c.has(&a) && c.has(&b));
    // an item is found by its place in the trash, seen through the link and by its real path
    let real = qlib::fs::realpath(&c.p(&b));
    other.with(&env, &["restore", &a, &real.to_string_lossy()]).ok();
    assert!(c.has(A) && c.has(C));
}

// ---------------------------------------------------------------- config

#[test]
fn a_setup_that_cannot_be_read_stops_every_command() {
    let c = case();
    let stops = |why: &str| {
        for args in [&["move", A, "--reason", "x"][..], &["purge"], &["restore", A], &["list"], &["scan"]] {
            let r = c.run(args);
            assert_eq!(r.exit, 1, "{args:?} {}", r.out);
            r.has("ERROR: ").has(why);
        }
        assert!(c.has(A));
    };
    c.make(".workflow/workflow.config.json", "{ not json");
    stops("cannot read workflow.config.json: JSONDecodeError");
    c.make(".workflow/workflow.config.json", "[]");
    stops("workflow.config.json is not a JSON object");
    for (key, value, why) in [
        ("paths", r#"{"trash": "../trash-test-elsewhere"}"#, "paths.trash is not a path below the project root"),
        ("paths", r#"{"trash": "/x"}"#, "paths.trash is not a relative path"),
        ("paths", r#"{"trash": "C:x"}"#, "paths.trash is not a relative path"),
        ("paths", r#"{"trash": 5}"#, "paths.trash is empty or not text"),
        ("paths", r#"{"trash": "x/.GIT/t"}"#, "paths.trash is inside .git"),
        ("paths", r#"{"trash": "AGENTS.md"}"#, "paths.trash is not a folder"),
        ("paths", r#"{"scripts": "../x"}"#, "paths.scripts is not a path below the project root"),
        ("protected_paths", r#""AGENTS.md""#, "protected_paths is not a list"),
        ("protected_paths", "[1]", "protected_paths holds a value that is not text"),
    ] {
        c.config(&config());
        c.set_cfg(|cfg| cfg[key] = json(value));
        stops(why);
    }
    fs::remove_file(c.p(".workflow/workflow.config.json")).unwrap();
    stops("no .workflow/workflow.config.json in the project root");
}

#[test]
fn trash_or_config_behind_a_link_is_refused() {
    let c = case();
    let out = c.outside("trash-test-outside.txt");
    need_link!(dir_link(&c.p(TRASH), out.parent().unwrap()));
    for args in [&["move", A, "--reason", "x"][..], &["purge", "--days", "1"], &["list"]] {
        c.run(args).has("ERROR: paths.trash goes through a link (symlink / junction)");
    }
    need_link!(file_link(&c.top.0.join("cfg-link"), &c.p(".workflow/workflow.config.json")));
    fs::rename(c.p(".workflow/workflow.config.json"), c.outside("cfg.json")).unwrap();
    need_link!(file_link(&c.p(".workflow/workflow.config.json"), &c.outside("cfg.json")));
    c.mv(&[A]).has("ERROR: .workflow/workflow.config.json is a link");
    assert!(c.has(A) && out.exists());
}

#[test]
fn schema_1_file_keeps_old_default_folders() {
    let c = case();
    c.config(&json(r#"{"schema": 1, "protected_paths": []}"#));
    c.make("scripts/process/trash-test-old.ps1", DATA);
    c.mv(&[A]).ok();
    assert!(c.has(&format!("_trash/{DAY}/{A}")));
    c.refused("scripts/process/trash-test-old.ps1", "flow file: scripts/process/");
    c.refused("_trash", "the trash folder or a folder that holds it");
}

// ---------------------------------------------------------------- another volume

/// The rename of an item says "other volume"; the copy (`.trash-part-…`) gets its name in the usual way.
fn far(a: &Path, b: &Path) -> io::Result<()> {
    if core::file_name(a).starts_with(".trash-part-") {
        fs::rename(a, b)
    } else {
        Err(ErrorKind::CrossesDevices.into())
    }
}

fn no_links(_: &Path, _: &Path) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

fn far_env(c: &Case) -> Env<'static> {
    Env { rename: &far, link: &no_links, ..c.env() }
}

#[test]
fn copy_verify_remove_for_file_and_folder_and_back() {
    let c = case();
    c.make("build/cache/sub/deep.txt", "deep");
    fs::create_dir(c.p("build/cache/empty")).unwrap();
    set_time(&c.p(A), ago(40));
    let r = c.mv_with(&far_env(&c), &[A, "build/cache"]);
    r.ok();
    assert!(!c.has(A) && !c.has("build/cache"));
    let day = format!("{TRASH}/{DAY}");
    assert_eq!(
        (c.read(&format!("{day}/{A}")), c.read(&format!("{day}/build/cache/sub/deep.txt"))),
        (DATA.into(), "deep".into())
    );
    assert!(c.has(&format!("{day}/build/cache/empty")));
    assert_eq!(fs::metadata(c.p(&format!("{day}/{A}"))).unwrap().modified().unwrap(), ago(40));
    assert_eq!(c.log().matches("| Move |").count(), 2);
    c.with(&far_env(&c), &["restore", A, "build/cache"]).ok();
    assert_eq!((c.read(A), c.read("build/cache/sub/deep.txt")), (DATA.into(), "deep".into()));
    assert!(!c.has(&day), "empty folders of the trash are removed");
}

/// Fault copy-not-verified.
#[test]
fn failed_copy_check_moves_nothing() {
    let c = case();
    let env = Env { same_file: &|_, _| false, ..far_env(&c) };
    for item in ["build/cache", A] {
        let r = c.mv_with(&env, &[item]);
        assert_eq!(r.exit, 1);
        r.has(&format!("FAILED: {item}: nothing moved (copy check failed)"));
        assert!(!c.has(&format!("{TRASH}/{DAY}/{item}")) && !c.log().contains("| Move |"));
    }
    assert_eq!((c.read("build/cache/trash-test-b.bin"), c.read(A)), (DATA.into(), DATA.into()));
    assert!(!c.snapshot().keys().any(|k| k.contains(".trash-part-")), "no half copy stays");
}

#[test]
fn a_real_copy_check_sees_one_changed_byte() {
    let c = case();
    let spoil = |a: &Path, b: &Path| {
        let mut data = fs::read(b).unwrap();
        data[3] ^= 1; // the same size
        fs::write(b, data).unwrap();
        (c.env().same_file)(a, b)
    };
    c.mv_with(&Env { same_file: &spoil, ..far_env(&c) }, &[A]).has("nothing moved (copy check failed)");
    assert_eq!(c.read(A), DATA);
}

#[test]
fn other_rename_error_moves_nothing() {
    let c = case();
    let env = Env { rename: &|_, _| Err(ErrorKind::PermissionDenied.into()), ..c.env() };
    let r = c.mv_with(&env, &[A]);
    assert_eq!(r.exit, 1);
    r.has(&format!("FAILED: {A}: nothing moved ("));
    assert!(c.has(A) && !c.log().contains("| Move |") && !c.has(PENDING));
}

/// A file that is written after it was copied is not the file in the trash: it stays, and the user is told.
#[test]
fn a_source_changed_after_the_copy_is_not_deleted() {
    let c = case();
    let changed = |a: &Path, b: &Path| {
        let same = (c.env().same_file)(a, b);
        if a.ends_with("trash-test-b.bin") {
            fs::write(a, "a new version").unwrap();
        }
        same
    };
    c.make("build/cache/other.txt", "other");
    let r = c.mv_with(&Env { same_file: &changed, ..far_env(&c) }, &["build/cache"]);
    assert_eq!(r.exit, 1);
    r.has("PARTIAL: build/cache: a verified copy is in the trash; 2 item(s) could not be removed"); // the file, its folder
    assert_eq!(c.read("build/cache/trash-test-b.bin"), "a new version");
    assert_eq!(c.read(&format!("{TRASH}/{DAY}/build/cache/trash-test-b.bin")), DATA);
    assert!(c.log().contains("| Move-Partial |"));
}

#[cfg(unix)]
#[test]
fn a_copy_keeps_rights_and_refuses_special_files() {
    use std::os::unix::fs::PermissionsExt;
    let c = case();
    let mode = |rel: &str| fs::metadata(c.p(rel)).unwrap().permissions().mode() & 0o777;
    fs::set_permissions(c.p("build/cache"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(c.p(A), fs::Permissions::from_mode(0o400)).unwrap();
    c.mv_with(&far_env(&c), &["build/cache", A]).ok();
    let day = format!("{TRASH}/{DAY}");
    assert_eq!((mode(&format!("{day}/build/cache")), mode(&format!("{day}/{A}"))), (0o700, 0o400));
    fs::create_dir(c.p("s")).unwrap();
    let _socket = std::os::unix::net::UnixListener::bind(c.p("s/x")).unwrap();
    c.mv_with(&far_env(&c), &["s"]).has("nothing moved (a link or special file cannot be copied)");
    assert!(c.has("s/x"));
    c.mv(&["s"]).ok(); // a rename does not open it
}

// ---------------------------------------------------------------- list

#[test]
fn list_shows_id_path_age_and_until() {
    let c = case();
    c.run(&["list"]).ok().has("Trash is empty.");
    c.mv_with(&c.on("2026-03-01T09:30:00"), &[C]).ok();
    let id = id_of(&c.mv_with(&c.on("2026-03-08T09:30:00"), &[A]));
    let line = format!("{id:<20} 2026-03-08   2d  2026-03-15       restorable {A}");
    c.run(&["list"]).ok().has(&line).has("2 item(s) in the trash; keep window 7 day(s).");
    c.run(&["list", "--days", "3"]).has(A).lacks(C);
    c.run(&["list"]).matches(&format!("expired +{C}"));
    c.run(&["list", "--days", "0"]).has("Trash is empty for the last 0 day(s).");
    fs::remove_file(c.p(&format!("{TRASH}/20260308/{A}"))).unwrap();
    c.run(&["list"]).matches(&format!("missing +{A}"));
}

#[test]
fn restored_items_are_not_listed() {
    let c = case();
    let id = id_of(&c.mv(&[A]));
    c.run(&["restore", &id]).ok();
    c.run(&["list"]).ok().has("Trash is empty.");
}

// ---------------------------------------------------------------- restore

#[test]
fn restore_by_id_original_path_and_trash_path() {
    let c = case();
    let id = id_of(&c.mv(&["build/cache"]));
    c.run(&["restore", &id]).ok().has("Restored    ");
    assert_eq!(c.read("build/cache/trash-test-b.bin"), DATA);
    assert!(!c.has(&format!("{TRASH}/{DAY}/build")) && c.log().contains(&format!("| Restore | {id} |")));
    c.mv(&[A, C]).ok();
    c.run(&["restore", A, &format!("{TRASH}/{DAY}/{C}")]).ok();
    assert!(c.has(A) && c.has(C));
}

#[test]
fn restore_ambiguous_path_needs_id() {
    let c = case();
    c.mv(&[A]).ok();
    c.make(A, "second");
    let second = id_of(&c.mv(&[A]));
    let r = c.run(&["restore", A]);
    assert_eq!(r.exit, 1);
    r.has("2 items match; use one of the ids: 20260310-093000-01, 20260310-093000-02");
    c.run(&["restore", &second]).ok();
    assert_eq!(c.read(A), "second");
}

/// Fault restore-overwrites.
#[test]
fn restore_never_overwrites() {
    let c = case();
    let id = id_of(&c.mv(&[A]));
    c.make(A, "new version");
    let r = c.run(&["restore", &id]);
    assert_eq!(r.exit, 1);
    r.has(&format!("REFUSED: {id}: the original path exists again (no overwrite)"));
    assert_eq!(c.read(A), "new version");
    assert!(c.has(&format!("{TRASH}/{DAY}/{A}")));
    fs::remove_file(c.p(A)).unwrap();
    need_link!(file_link(&c.p(A), &c.outside("gone"))); // a broken link holds the name too
    c.run(&["restore", &id]).has("link (symlink / junction)");
    assert!(is_link(&c.p(A)) && !c.outside("gone").exists());
}

/// Fault restore-ignores-keep-window.
#[test]
fn restore_keep_window() {
    let c = case();
    let id = id_of(&c.mv(&[A]));
    let r = c.with(&c.on("2026-03-18T00:00:00"), &["restore", &id]);
    assert_eq!(r.exit, 1);
    r.has(&format!("REFUSED: {id}: older than the keep window (7 days)"));
    assert!(!c.has(A));
    c.with(&c.on("2026-03-17T23:59:59"), &["restore", &id]).ok();
}

#[test]
fn restore_dry_run_and_all_or_nothing() {
    let c = case();
    let id = id_of(&c.mv(&[A]));
    let before = c.snapshot();
    c.run(&["restore", &id, "--dry-run"]).ok().has("Would restore ").has("Dry run: nothing restored.");
    for (other, why) in [
        ("20990101-000000-01", "no item with this id in the trash"),
        ("notes/none.txt", "no item for this path in the trash"),
        ("../x", "outside the project root"),
        (" ", "empty id or path"),
        (A, "named twice in this call"),
    ] {
        let r = c.run(&["restore", &id, other]);
        assert_eq!(r.exit, 1);
        r.has(&format!("REFUSED: {other}: {why}")).has("Nothing restored: 1 of 2 item(s) refused.");
    }
    assert_eq!(c.snapshot(), before);
}

/// Fault restore-trusts-log.
#[test]
fn restore_checks_edited_log_entries() {
    let c = case();
    let id = id_of(&c.mv(&[A]));
    let log = c.log();
    let day_a = format!("| {A} | {DAY}/{A} |");
    for (entry, why) in [
        (format!("| ../outside/trash-test-a.txt | {DAY}/{A} |"), "is not a path below the project root"),
        (format!("| /x | {DAY}/{A} |"), "is not a relative path"),
        (format!("| build/trash-test-a.txt | {DAY}/{A} |"), "the log entry does not match its trash path"),
        (format!("| {A} | {DAY}/../../../{A} |"), "is not a path below the project root"),
        (format!("| {A} | {DAY}/notes/trash-test-a (3).md |"), "the log entry does not match its trash path"),
        (format!("| {A} | 20261399/{A} |"), "the log entry has no valid day folder"),
        (format!("| {A} | {DAY}/notes/trash-test-a (9).txt |"), "not in the trash any more"),
    ] {
        c.make(LOG, &log.replace(&day_a, &entry));
        let r = c.run(&["restore", &id]);
        assert_eq!(r.exit, 1);
        r.has(why);
        assert!(!c.has(A) && c.has(&format!("{TRASH}/{DAY}/{A}")));
    }
    // a protected place is protected on the way back too
    for (rel, why) in [("AGENTS.md", "protected path: AGENTS.md"), (".git/hooks", ".git (version control data)")] {
        if rel == "AGENTS.md" {
            fs::remove_file(c.p(rel)).unwrap();
        }
        c.make(&format!("{TRASH}/{DAY}/{rel}"), DATA);
        c.make(LOG, &log.replace(&day_a, &format!("| {rel} | {DAY}/{rel} |")));
        c.run(&["restore", &id]).has(&format!("REFUSED: {id}: {why}"));
        assert!(!c.has(rel));
    }
}

#[test]
fn restore_refuses_a_link_in_the_trash_or_at_the_target() {
    let c = case();
    let id = id_of(&c.mv(&["build/cache"]));
    let out = c.outside("trash-test-outside.txt");
    let link = c.p(&format!("{TRASH}/{DAY}/build/cache/trash-test-link"));
    need_link!(dir_link(&link, out.parent().unwrap()));
    c.run(&["restore", &id]).has("holds a link (symlink / junction)");
    assert!(!c.has("build/cache") && out.exists());
    let id = id_of(&c.mv(&[A]));
    fs::remove_dir_all(c.p("notes")).unwrap();
    need_link!(dir_link(&c.p("notes"), out.parent().unwrap()));
    c.run(&["restore", &id]).has(&format!("REFUSED: {id}: link (symlink / junction): notes"));
    assert!(!c.outside("trash-test-a.txt").exists());
}

// ---------------------------------------------------------------- purge

/// Day folders 20260228 (10 days old) and 20260307 (3 days old).
fn purge_case() -> Case {
    let c = case();
    c.mv_with(&c.on("2026-02-28T09:30:00"), &[A]).ok();
    c.mv_with(&c.on("2026-03-07T09:30:00"), &[C]).ok();
    c
}

const OLD: &str = ".workflow/trash/20260228";
const NEW: &str = ".workflow/trash/20260307";

/// Fault purge-ignores-days.
#[test]
fn purge_default_keep_days() {
    let c = purge_case();
    c.run(&["purge"]).ok().has(&format!("Purged      {OLD} (1 file(s), {} B)", DATA.len()));
    assert!(!c.has(OLD) && c.has(NEW) && c.has(LOG));
    assert!(c.log().contains("| Purge | - | - | 20260228 | 39 | older than 7 days | - |"));
    c.run(&["list"]).lacks(A).has(C);
    assert!(!c.snapshot().keys().any(|k| k.contains(".purge-")) && !c.has(PENDING));
}

#[test]
fn purge_days_option_and_its_edge() {
    let c = purge_case();
    for days in ["12", "10"] {
        c.run(&["purge", "--days", days])
            .ok()
            .has(&format!("Nothing to purge: no day folder older than {days} day(s)."));
    }
    assert!(c.has(OLD));
    c.run(&["purge", "--days", "9"]).ok();
    assert!(!c.has(OLD) && c.has(NEW));
    c.run(&["purge", "--days", "2"]).ok();
    assert!(!c.has(NEW));
}

/// A keep window that cannot be read is not a short one: purge deletes nothing until it is fixed.
#[test]
fn purge_keep_days_from_config() {
    let c = purge_case();
    for wrong in ["0", "-3", "\"30\"", "30.5", "true", "null", "[]"] {
        c.set_cfg(|cfg| cfg["trash"]["keep_days"] = json(wrong));
        let r = c.run(&["purge"]);
        assert_eq!(r.exit, 2, "{wrong} {}", r.out);
        r.has("trash.keep_days must be a whole number, 1 or more");
    }
    c.set_cfg(|cfg| cfg["trash"]["keep_days"] = json("99999999999999999999")); // for ever
    c.run(&["purge"]).ok().has("Nothing to purge");
    c.run(&["list"]).ok().has("9999-12-31");
    assert!(c.has(OLD) && c.has(NEW));
    c.set_cfg(|cfg| cfg["trash"]["keep_days"] = json("2"));
    c.run(&["purge"]).ok();
    assert!(!c.has(NEW));
}

/// Fault purge-dry-run-deletes.
#[test]
fn purge_dry_run_deletes_nothing() {
    let c = purge_case();
    let before = c.snapshot();
    let r = c.run(&["purge", "--days", "2", "--dry-run"]);
    assert_eq!(r.ok().out.matches("Would purge").count(), 2);
    assert_eq!(c.snapshot(), before);
}

#[test]
fn purge_skips_what_is_no_day_folder_of_the_log() {
    let c = purge_case();
    for rel in ["trash-test-keep", "20261399", "2026022", "00000101", "20260228-old", "20990101"] {
        c.make(&format!("{TRASH}/{rel}/f.txt"), DATA);
    }
    c.make(&format!("{TRASH}/20250101/my-backup.txt"), DATA); // looks like a day folder, but trash never wrote it
    c.make(&format!("{TRASH}/20250102"), DATA); // a file with such a name
    let r = c.run(&["purge", "--days", "1"]);
    assert_eq!(r.exit, 1);
    r.has("Skipped     trash-test-keep: not a day folder").has("Skipped     20261399: not a day folder");
    r.has("Skipped     20250101: TRASH-LOG.md has no item in it, not deleted");
    r.has("REFUSED: 20250102: a link or not a folder, not deleted");
    assert!(!c.has(OLD) && !c.has(NEW));
    for rel in ["trash-test-keep/f.txt", "20261399/f.txt", "2026022/f.txt", "00000101/f.txt", "20260228-old/f.txt"] {
        assert!(c.has(&format!("{TRASH}/{rel}")), "{rel}");
    }
    assert!(c.has(&format!("{TRASH}/20990101/f.txt")) && c.has(&format!("{TRASH}/20250101/my-backup.txt")));
    // without the log nothing is known, so nothing is deleted
    let c = purge_case();
    fs::remove_file(c.p(LOG)).unwrap();
    c.run(&["purge", "--days", "1"]).ok();
    assert!(c.has(OLD) && c.has(NEW));
}

#[test]
fn purge_refuses_links() {
    let c = purge_case();
    let out = c.outside("trash-test-outside.txt");
    need_link!(dir_link(&c.p(OLD).join("trash-test-link"), out.parent().unwrap()));
    need_link!(dir_link(&c.p(&format!("{TRASH}/20260101")), out.parent().unwrap()));
    let r = c.run(&["purge"]);
    assert_eq!(r.exit, 1);
    r.has("REFUSED: 20260228: holds a link (symlink / junction): 20260228/trash-test-link, not deleted");
    r.has("REFUSED: 20260101: a link or not a folder, not deleted");
    assert!(out.exists() && c.has(&format!("{OLD}/{A}")));
}

#[test]
fn read_only_files_move_come_back_and_purge() {
    let c = case();
    let lock = |rel: &str| {
        let mut rights = fs::metadata(c.p(rel)).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(c.p(rel), rights).unwrap();
    };
    lock(A);
    lock("build/cache/trash-test-b.bin");
    c.mv(&[A, "build/cache"]).ok();
    c.run(&["restore", A, "build/cache"]).ok();
    assert!(fs::metadata(c.p(A)).unwrap().permissions().readonly());
    c.mv(&[A, "build/cache"]).ok();
    c.with(&c.on("2026-04-10T09:30:00"), &["purge"]).ok();
    assert!(!c.has(&format!("{TRASH}/{DAY}")));
}

// ---------------------------------------------------------------- scan

const EMPTY: [&str; 2] = ["work/2026-01/01_01-demo-empty", "work/2026-01/01_02-demo-nested"];
const TEMP: [&str; 3] = ["notes/_tmp-demo.bin", "notes/demo-a.tmp", "notes/~$demo.docx"];
const UNPACKED: &str = "work/2026-01/01_03-demo-full/_extracted";

fn scan_config() -> Value {
    let mut c = config();
    c["paths"]["tasks"] = "work".into();
    c["protected_paths"] = json(
        r#"["AGENTS.md", "docs/process/", "keep-*.lock", "protected-demo.tmp", "work/2026-01/01_04-demo-guarded/"]"#,
    );
    c["trash"]["scan"] = json(r#"{"never": ["keep-demo/", "*/never-demo.tmp"]}"#);
    c
}

fn scan_case() -> Case {
    let c = case();
    c.config(&scan_config());
    let guarded = "work/2026-01/01_04-demo-guarded";
    for rel in [EMPTY[0], "work/2026-01/01_02-demo-nested/sub", "work/2026-03/09_01-demo-new-empty", guarded] {
        fs::create_dir_all(c.p(rel)).unwrap();
    }
    let old = [
        TEMP[1],
        TEMP[0],
        TEMP[2],
        "notes/never-demo.tmp",
        "keep-demo/demo.tmp",
        "protected-demo.tmp",
        "docs/process/demo.tmp",
        ".workflow/backup/demo.tmp",
        ".git/demo.tmp",
        "vendor/lib/.git/demo.tmp",
        "node_modules/demo.tmp",
        ".workflow/trash/20260201/demo.tmp",
    ];
    for rel in old {
        c.make(rel, DATA);
        age(&c.p(rel), 20);
    }
    c.make("work/2026-01/01_03-demo-full/out/demo-a.txt", DATA);
    c.make(&format!("{UNPACKED}/demo-zip/x.txt"), DATA);
    c.make("work/2026-03/09_02-demo-fresh/_extracted/demo-zip/x.txt", DATA);
    c.make("notes/new.tmp", DATA);
    for (rel, days) in [
        (EMPTY[0], 30),
        (EMPTY[1], 30),
        (guarded, 30),
        (UNPACKED, 30),
        ("notes/new.tmp", 3),
        ("work/2026-03/09_01-demo-new-empty", 1),
        ("work/2026-03/09_02-demo-fresh/_extracted", 2),
    ] {
        age(&c.p(rel), days);
    }
    c
}

impl Case {
    #[track_caller]
    fn scan(&self, args: &[&str]) -> Ran {
        let r = self.run(&[&["scan"], args].concat());
        assert!(r.out.lines().count() <= 40, "{}", r.out);
        r
    }
    #[track_caller]
    fn scan_json(&self, args: &[&str]) -> Value {
        json(&self.scan(&[&["--json"], args].concat()).ok().out)
    }
}

fn paths(data: &Value) -> Vec<String> {
    let mut v: Vec<String> = data["items"].as_array().unwrap().iter().map(|i| core::sv(&i["path"])).collect();
    v.sort();
    v
}

#[test]
fn scan_changes_nothing() {
    let c = scan_case();
    let before = c.snapshot();
    let out = c.p("scan-out.txt").to_string_lossy().into_owned();
    for args in [&[][..], &["--json"], &["--days", "1"], &["--limit", "2"], &["--out", &out]] {
        c.scan(args).ok();
    }
    let mut after = c.snapshot();
    assert!(after.remove("scan-out.txt").is_some(), "the only file scan writes, and only with --out");
    assert_eq!(after, before);
}

#[test]
fn exactly_three_kinds() {
    let c = scan_case();
    let data = c.scan_json(&[]);
    let mut kinds: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for i in data["items"].as_array().unwrap() {
        kinds.entry(core::sv(&i["kind"])).or_default().push(core::sv(&i["path"]));
    }
    assert_eq!(kinds.keys().collect::<Vec<_>>(), ["EMPTY_TASK", "EXTRACTED", "TEMP"]);
    assert_eq!(
        (&kinds["EMPTY_TASK"][..], &kinds["EXTRACTED"][..]),
        (&EMPTY.map(String::from)[..], &[UNPACKED.into()][..])
    );
    assert_eq!(kinds["TEMP"], TEMP);
    assert_eq!(data["summary"]["skipped"], json(r#"{"never": 2, "protected": 4, "newer": 3}"#));
    let r = c.scan(&[]);
    r.ok().has("trash scan: 6 candidate(s), ").has("skipped: never-list 2, protected 4, newer 3");
    r.has("next: q flow trash move <paths...> --reason \"<why>\" --dry-run")
        .has("move only after the approver confirms");
    r.lacks(".git").lacks(".workflow");
}

#[test]
fn task_folders_config() {
    let c = scan_case();
    let empty = || paths(&c.scan_json(&[])).into_iter().filter(|p| EMPTY.contains(&p.as_str())).count();
    assert_eq!(empty(), 2);
    c.set_cfg(|cfg| cfg["paths"]["tasks"] = "".into());
    assert_eq!(empty(), 0);
    c.set_cfg(|cfg| cfg["trash"]["scan"] = json(r#"{"never": [], "task_folders": "work/*/*"}"#));
    assert_eq!(empty(), 2);
}

/// Faults move-never-list-ignored, scan-never-list-ignored.
#[test]
fn never_list_leaves_scan_and_blocks_move() {
    let c = scan_case();
    let found = paths(&c.scan_json(&[]));
    assert!(!found.iter().any(|p| p.contains("keep-demo") || p.contains("never-demo")));
    c.make(LOG, "# TRASH-LOG\n");
    let before = c.snapshot();
    for arg in ["keep-demo/demo.tmp", "keep-demo", "notes/never-demo.tmp"] {
        c.refused(arg, "never-list (trash.scan.never): ");
    }
    c.refused("notes", "holds never-list (trash.scan.never): */never-demo.tmp");
    assert_eq!(c.snapshot(), before);
    let id = id_of(&c.mv(&["notes/demo-a.tmp"])); // a path outside the never-list still moves
    c.set_cfg(|cfg| cfg["trash"]["scan"]["never"] = json(r#"["notes/demo-a.tmp"]"#));
    c.run(&["restore", &id]).has("never-list (trash.scan.never): notes/demo-a.tmp"); // and is not written back over it
}

/// Fault never-bad-entry-dropped: a wrong list protects nothing, so nothing moves.
#[test]
fn wrong_never_list_fails_closed() {
    let c = scan_case();
    c.make(LOG, "# TRASH-LOG\n");
    for bad in [".", "./", "../keep-demo", "/keep-demo", "", "C:keep-demo"] {
        c.set_cfg(|cfg| cfg["trash"] = json(&format!(r#"{{"scan": {{"never": ["keep-demo/", "{bad}"]}}}}"#)));
        let r = c.scan(&[]);
        assert_eq!(r.exit, 2, "{bad} {}", r.out);
        r.has("trash.scan.never entry").has("fix it in .workflow/workflow.config.json");
        c.refused("notes/demo-a.tmp", "trash.scan.never entry");
    }
    for (scan, why) in [
        (r#"{"never": "keep-demo"}"#, "trash.scan.never must be a list"),
        (r#"{"never": [3]}"#, "trash.scan.never must be a list"),
        ("[]", "trash.scan is not an object"),
    ] {
        c.set_cfg(|cfg| cfg["trash"]["scan"] = json(scan));
        assert_eq!(c.scan(&[]).has(why).exit, 2);
        c.refused("notes/demo-a.tmp", why);
    }
}

/// Fault scan-protection-ignored.
#[test]
fn protected_flow_and_git_never_listed() {
    let c = scan_case();
    let data = c.scan_json(&["--days", "0"]);
    for p in paths(&data) {
        for bad in ["protected-demo", "docs/process", ".workflow", ".git", "01_04-demo-guarded", "node_modules"] {
            assert!(!p.contains(bad), "{p}");
        }
    }
    assert_eq!(data["summary"]["skipped"]["protected"], 4);
}

/// Fault scan-follows-links.
#[test]
fn scan_does_not_follow_links() {
    let c = scan_case();
    for rel in ["_extracted/demo-outside.txt", "demo-outside.tmp"] {
        wf(&c.outside(rel), DATA);
        age(&c.outside(rel), 40);
    }
    let out = c.outside("");
    need_link!(dir_link(&c.p("notes/_extracted"), &c.outside("_extracted")));
    need_link!(dir_link(&c.p("work/2026-01/01_09-demo-link"), &out));
    need_link!(dir_link(&c.p("plain-link"), &out));
    let data = c.scan_json(&[]);
    for p in paths(&data) {
        assert!(!p.contains("outside") && !p.contains("notes/_extracted") && !p.contains("01_09"), "{p}");
    }
    assert_eq!(data["summary"]["skipped"]["protected"], 4 + 2);
}

#[test]
fn scan_age_threshold() {
    let c = scan_case();
    let n = |args: &[&str]| paths(&c.scan_json(args)).len();
    // 20 days old is not older than 20
    for (days, want) in [("25", 3), ("20", 3), ("19", 6), ("0", 9), ("40", 0)] {
        assert_eq!(n(&["--days", days]), want, "{days}");
    }
    c.set_cfg(|cfg| cfg["trash"]["scan"]["older_days"] = 25.into());
    assert_eq!((n(&[]), n(&["--days", "19"])), (3, 6));
    assert_eq!(c.scan(&["--days", "-1"]).exit, 2);
}

#[test]
fn scan_config_values() {
    let c = scan_case();
    for (scan, key) in [
        (r#"{"older_days": "x"}"#, "trash.scan.older_days"),
        (r#"{"older_days": true}"#, "older_days"),
        (r#"{"older_days": -1}"#, "older_days"),
        (r#"{"temp_patterns": "*.tmp"}"#, "trash.scan.temp_patterns"),
        (r#"{"temp_patterns": [" "]}"#, "trash.scan.temp_patterns"),
        (r#"{"extracted_dirs": ["a/b"]}"#, "trash.scan.extracted_dirs"),
        (r#"{"task_folders": 5}"#, "trash.scan.task_folders"),
        (r#"{"task_folders": "../x/*"}"#, "trash.scan.task_folders"),
    ] {
        c.set_cfg(|cfg| cfg["trash"]["scan"] = json(scan));
        let r = c.scan(&[]);
        assert_eq!(r.exit, 2, "{scan} {}", r.out);
        r.has(key).has("fix it in .workflow/workflow.config.json");
    }
    c.set_cfg(|cfg| {
        cfg["trash"] = json(r#"{"keep_days": 7}"#);
        cfg["protected_paths"] = json("[]");
    });
    c.scan(&[]).ok().has("never-list 0"); // the defaults
}

#[test]
fn scan_json_shape() {
    let c = scan_case();
    let data = c.scan_json(&["--limit", "2"]);
    let keys: Vec<&String> = data.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["summary", "items", "offset", "more", "more_command", "next", "full_list"]);
    assert_eq!((data["items"].as_array().unwrap().len(), &data["more"]), (2, &Value::Bool(true)));
    assert_eq!(data["more_command"], "q flow trash scan --offset 2 --limit 2");
    for i in data["items"].as_array().unwrap() {
        assert_eq!(i.as_object().unwrap().keys().collect::<Vec<_>>(), ["kind", "path", "bytes", "age_days"]);
        assert!(i["bytes"].is_u64() && i["age_days"].as_i64().unwrap() >= 20);
    }
    assert_eq!(data["summary"]["older_days"], 14);
    c.scan_json(&["--limit", "1", "--out", "scan.json"]);
    let full = json(&c.read("scan.json"));
    assert_eq!((full["items"].as_array().unwrap().len(), &full["tool"]), (6, &Value::from("trash scan")));
    let none = c.scan_json(&["--days", "900"]);
    assert!(none["next"].is_null() && none["more_command"].is_null() && none["full_list"].is_null());
}

#[test]
fn scan_screen_cap_and_continue_command() {
    let c = scan_case();
    for n in 0..60 {
        let rel = format!("bulk/demo-{n:02}.tmp");
        c.make(&rel, DATA);
        age(&c.p(&rel), 20);
    }
    let r = c.scan(&[]);
    assert_eq!(r.ok().out.lines().filter(|l| l.starts_with("TEMP") || l.starts_with('E')).count(), 20);
    r.has("more: 46 candidate(s) not shown; next page: q flow trash scan --offset 20 --limit 20");
    c.scan(&["--limit", "100", "--days", "5"]).has("--offset 34 --limit 100 --days 5");
    c.scan(&["--offset", "20", "--limit", "20"]).has("bulk/demo-").has("--offset 40 --limit 20");
    c.scan(&["--offset", "9223372036854775807"]).ok().lacks("more:");
    c.scan(&["--out", "scan-all.txt"]).ok();
    assert_eq!(c.read("scan-all.txt").lines().count(), 1 + 66);
}

/// Faults out-overwrites-user-file, out-outside-project.
#[test]
fn scan_out_only_inside_and_never_over_a_user_file() {
    let c = scan_case();
    c.make("notes/precious-demo.docx", "precious demo");
    c.make("notes/empty.txt", "");
    let outside = c.outside("scan-demo.txt");
    let before = c.snapshot();
    for (arg, why) in [
        ("AGENTS.md", "ERROR: --out: protected path: AGENTS.md"),
        (".workflow/install-record.json", "ERROR: --out: flow file: "),
        (".git/x.txt", "ERROR: --out: .git"),
        (LOG, "ERROR: --out: the trash folder"),
        ("notes", "--out is a folder"),
        ("no-such-folder/x.txt", "--out: the folder does not exist"),
        (".", "--out: the project root itself"),
        ("", "--out is empty"),
        ("notes/precious-demo.docx", "already exists and was not written by trash scan"),
        ("notes/empty.txt", "already exists and was not written by trash scan"),
        (&outside.to_string_lossy(), "--out must be a file inside the project"),
    ] {
        let r = c.scan(&["--out", arg]);
        assert_eq!(r.exit, 1, "{arg} {}", r.out);
        r.has(why);
    }
    assert_eq!(c.snapshot(), before);
    assert!(!outside.exists());
    for (name, args) in [("own.txt", &[][..]), ("own.json", &["--json"])] {
        for days in ["0", "25"] {
            // a list that scan wrote may be written again; a shorter one leaves nothing of the longer one
            c.scan(&[&["--out", name, "--days", days], args].concat()).ok();
        }
        assert!(!c.read(name).contains("notes/new.tmp"), "{name}");
    }
}

/// The two looks at an existing file, each on its own: before the scan, and through the handle that writes.
#[test]
fn scan_out_looks_twice() {
    let c = scan_case();
    c.make("mine.txt", "mine");
    c.make("list.txt", "trash scan: 900 candidate(s), a longer line than the new one");
    let p = Project::new(&c.root).unwrap();
    assert!(trash::check_out_path(&p, "mine.txt", &c.root).is_err());
    assert!(trash::write_list(&c.p("mine.txt"), "mine.txt", "x").is_err());
    assert_eq!(c.read("mine.txt"), "mine");
    trash::check_out_path(&p, "list.txt", &c.root).unwrap();
    trash::write_list(&c.p("list.txt"), "list.txt", "new").unwrap().unwrap();
    assert_eq!(c.read("list.txt"), "new");
}

/// Fault out-through-link.
#[test]
fn scan_out_through_a_link_is_refused() {
    let c = scan_case();
    need_link!(dir_link(&c.p("notes/link-demo"), &c.outside("")));
    let r = c.scan(&["--out", "notes/link-demo/scan-demo.txt"]);
    assert_eq!(r.exit, 1);
    r.has("--out goes through a link");
    need_link!(file_link(&c.p("notes/file-link.txt"), &c.outside("scan-demo.txt")));
    c.scan(&["--out", "notes/file-link.txt"]).has("--out goes through a link");
    assert!(!c.outside("scan-demo.txt").exists());
}

// ---------------------------------------------------------------- the ground shifts between check and step

/// The first item is slow to move; meanwhile the folder of the second becomes a link to another place.
#[test]
fn a_folder_that_becomes_a_link_before_its_turn() {
    let c = case();
    need_link!(dir_link(&c.p("probe"), &c.outside("")));
    wf(&c.outside("trash-test-c.txt"), "not yours");
    let swap = |a: &Path, b: &Path| {
        if a.ends_with("trash-test-a.txt") {
            fs::rename(c.p("build"), c.p("build-old")).unwrap();
            assert!(dir_link(&c.p("build"), &c.outside("")));
        }
        fs::rename(a, b)
    };
    let r = c.mv_with(&Env { rename: &swap, ..c.env() }, &[A, C]);
    assert_eq!(r.exit, 1);
    r.has("Moved       notes/").has(&format!("FAILED: {C}: nothing moved (link (symlink / junction): build)"));
    assert_eq!(rf(&c.outside("trash-test-c.txt")), "not yours");
    c.run(&["list"]).has(A).lacks(C);
}

/// The last moment, after every check: what was moved is not what was checked, so it goes back.
#[test]
fn a_folder_that_becomes_a_link_at_the_last_moment() {
    let c = case();
    need_link!(dir_link(&c.p("probe"), &c.outside("")));
    wf(&c.outside("trash-test-c.txt"), "not yours");
    let first = Cell::new(true);
    let swap = |a: &Path, b: &Path| {
        if first.replace(false) {
            fs::rename(c.p("build"), c.p("build-old")).unwrap();
            assert!(dir_link(&c.p("build"), &c.outside("")));
        }
        fs::rename(a, b)
    };
    let r = c.mv_with(&Env { rename: &swap, ..c.env() }, &[C]);
    assert_eq!(r.exit, 1);
    r.has(&format!("FAILED: {C}: nothing moved (the item was replaced while it was moved)"));
    assert_eq!(rf(&c.outside("trash-test-c.txt")), "not yours");
    assert_eq!(c.read("build-old/trash-test-c.txt"), DATA);
    c.run(&["list"]).has("Trash is empty.");
}

/// The user saves the file again in the moment between the check and the restore.
#[test]
fn restore_does_not_overwrite_a_file_that_just_appeared() {
    let c = case();
    c.mv(&[A]).ok();
    let appear = |a: &Path, b: &Path| {
        fs::write(b, "just saved").unwrap();
        fs::hard_link(a, b)
    };
    let r = c.with(&Env { link: &appear, ..c.env() }, &["restore", A]);
    assert_eq!(r.exit, 1);
    r.has("nothing moved (the target exists)");
    assert_eq!((c.read(A), c.read(&format!("{TRASH}/{DAY}/{A}"))), ("just saved".into(), DATA.into()));
    fs::remove_file(c.p(A)).unwrap();
    // a drive without hard links; and a copy from another volume that takes a while
    let appear = |_: &Path, b: &Path| {
        fs::write(b, "just saved").unwrap();
        no_links(b, b)
    };
    c.with(&Env { link: &appear, ..c.env() }, &["restore", A]).has("nothing moved (the target exists)");
    fs::remove_file(c.p(A)).unwrap();
    let slow = |_: &Path, _: &Path| {
        fs::write(c.p(A), "just saved").unwrap();
        true
    };
    c.with(&Env { same_file: &slow, ..far_env(&c) }, &["restore", A]).has("nothing moved (the target exists)");
    assert_eq!((c.read(A), c.read(&format!("{TRASH}/{DAY}/{A}"))), ("just saved".into(), DATA.into()));
    assert!(!c.snapshot().keys().any(|k| k.contains(".trash-part-")));
}

// ---------------------------------------------------------------- a command that is stopped

fn stop<T>() -> T {
    std::panic::resume_unwind(Box::new("stopped"))
}

#[test]
fn stopped_before_the_move() {
    let c = case();
    c.stopped(&Env { rename: &|_, _| stop(), ..c.env() }, &["move", A, "--reason", "x"]);
    assert!(c.has(A) && c.has(PENDING));
    c.run(&["list"]).has("Trash is empty.");
    c.mv(&[A]).ok();
    assert!(!c.has(PENDING));
    assert_eq!(c.log().matches("| Move |").count(), 1);
}

/// Without the plan on the disk the file would be in the trash, unknown to list and restore.
#[test]
fn stopped_after_the_move_before_the_log() {
    let c = case();
    let env = Env {
        rename: &|a, b| {
            fs::rename(a, b).unwrap();
            stop()
        },
        ..c.env()
    };
    c.stopped(&env, &["move", A, C, "--reason", "why it went", "--by", "me"]);
    assert!(!c.has(A) && c.has(C) && c.log().is_empty());
    let before = c.snapshot();
    c.run(&["list"]).ok().matches(&format!("20260310-093000-01 .* restorable {A}")).lacks(C); // known, by reading only
    c.run(&["restore", A, "--dry-run"]).ok().has("Would restore");
    assert_eq!(c.snapshot(), before);
    // the next command writes the line, and gives out no id twice
    assert_eq!(id_of(&c.mv(&[C])), "20260310-093000-02");
    assert!(c.log().contains("| why it went | me |") && !c.has(PENDING));
    c.run(&["restore", A, C]).ok();
    assert_eq!((c.read(A), c.read(C)), (DATA.into(), DATA.into()));
}

#[test]
fn stopped_while_copying_to_another_volume() {
    let c = case();
    let env = Env { same_file: &|_, _| stop(), ..far_env(&c) };
    let part = format!("{TRASH}/{DAY}/build/.trash-part-20260310-093000-01");
    c.stopped(&env, &["move", "build/cache", "--reason", "x"]);
    assert!(c.has(&part) && c.has("build/cache/trash-test-b.bin"));
    c.run(&["list"]).has("Trash is empty."); // half a copy is no item
    c.mv(&["build/cache"]).ok();
    assert!(!c.has(&part));
    // and on the way back
    let part = "build/.trash-part-20260310-093000-01";
    c.stopped(&env, &["restore", "build/cache"]);
    assert!(c.has(part) && !c.has("build/cache"));
    c.run(&["restore", "build/cache"]).ok();
    assert_eq!(c.read("build/cache/trash-test-b.bin"), DATA);
    assert!(!c.has(part) && !c.has(PENDING));
}

/// The copy is whole and has its name; the source is still there, maybe in part.
#[test]
fn stopped_before_the_source_of_a_copy_is_removed() {
    let c = case();
    let env = Env {
        rename: &|a, b| {
            far(a, b)?;
            stop()
        },
        ..far_env(&c)
    };
    c.stopped(&env, &["move", "build/cache", "--reason", "x"]);
    c.run(&["list"]).matches("restorable build/cache");
    c.run(&["restore", "build/cache"]).has("the original path exists again (no overwrite)");
    fs::remove_dir_all(c.p("build/cache")).unwrap();
    c.stopped(&env, &["restore", "build/cache"]);
    assert_eq!(c.read("build/cache/trash-test-b.bin"), DATA);
    // nothing was removed from the trash yet: the item there is whole and stays in the list
    c.run(&["list"]).matches("restorable build/cache");
    // stopped a moment later: what is left in the trash may be half a folder, so it is not offered for restore again
    let plan = c.read(PENDING);
    c.make(PENDING, &(plan.clone() + &plan.replace("| Restore |", "| Restore-Partial |")));
    c.run(&["list"]).has("Trash is empty.");
    c.run(&["restore", "build/cache"]).has("no item for this path in the trash");
    assert!(c.log().contains("| Restore-Partial |"));
}

#[test]
fn a_log_that_cannot_be_written_after_the_move() {
    let c = case();
    let break_log = |a: &Path, b: &Path| {
        fs::create_dir(c.p(LOG)).unwrap();
        fs::rename(a, b)
    };
    let r = c.mv_with(&Env { rename: &break_log, ..c.env() }, &[A]);
    assert_eq!(r.exit, 1);
    r.has("but the log line was not written (");
    let r = c.mv(&[C]);
    assert_eq!(r.exit, 1);
    r.has("ERROR: TRASH-LOG.md cannot be read (");
    assert!(c.has(C), "nothing moves without a log");
    fs::remove_dir(c.p(LOG)).unwrap();
    c.run(&["restore", A]).ok();
    assert_eq!(c.log().matches("| Move |").count(), 1);
}

#[test]
fn stopped_purge_is_finished_by_the_next() {
    let c = purge_case();
    // the day folder has its other name, the log line is missing
    fs::rename(c.p(OLD), c.p(&format!("{TRASH}/.purge-20260228"))).unwrap();
    let row = "| 2026-03-10 09:30:00 | Purge | - | - | 20260228 | 39 | older than 7 days | - |\n";
    c.make(PENDING, row);
    c.run(&["list"]).lacks(A).has(C);
    c.run(&["purge"]).ok().lacks("Skipped");
    assert!(!c.has(&format!("{TRASH}/.purge-20260228")) && c.log().ends_with(row) && c.has(NEW));
    // with a link inside it is left alone
    fs::create_dir(c.p(&format!("{TRASH}/.purge-20260228"))).unwrap();
    need_link!(dir_link(&c.p(&format!("{TRASH}/.purge-20260228/x")), &c.outside("")));
    assert_eq!(c.run(&["purge"]).has("REFUSED: .purge-20260228: holds a link (symlink / junction)").exit, 1);
    assert!(c.outside("trash-test-outside.txt").exists());
}

/// TRASH-PENDING.md is a text file too: a made-up plan moves, writes and deletes nothing.
#[test]
fn a_hostile_plan_file() {
    let c = case();
    c.mv(&[A]).ok();
    let row = |action: &str, id: &str, orig: &str, trash: &str| {
        format!("| 2026-03-10 09:30:00 | {action} | {id} | {orig} | {trash} | 1 | x | - |\n")
    };
    let plan = [
        row("Move", "20260310-000000-01", "../outside/trash-test-outside.txt", &format!("{DAY}/x")),
        row("Move", "20260310-000000-02", "AGENTS.md", "../../AGENTS.md"),
        row("Move", "../../AGENTS.md", C, &format!("{DAY}/{C}")),
        row("Restore", "20260310-000000-03", "AGENTS.md", &format!("{DAY}/AGENTS.md")),
        row("Restore", "20260310-093000-01", C, &format!("{DAY}/{C}")),
        row("Purge", "-", "-", "../../docs"),
        row("Purge", "-", "-", "20200101"),
        row("Delete", "-", "-", DAY),
        "| not a row |\n\u{0}\u{ff}".into(),
    ];
    c.make(PENDING, &plan.concat());
    let (log, before) = (c.log(), c.snapshot());
    c.run(&["list"]).ok().has("1 item(s) in the trash").has(A);
    assert_eq!(c.snapshot(), before);
    c.run(&["restore", A]).ok();
    assert!(c.log().starts_with(&log) && c.log().lines().count() == log.lines().count() + 1, "{}", c.log());
    assert!(
        c.has("AGENTS.md") && c.has(C) && c.has("docs/trash-test-d.md") && c.outside("trash-test-outside.txt").exists()
    );
    need_link!(file_link(&c.p(PENDING), &c.outside("trash-test-outside.txt")));
    c.mv(&[A]).has("ERROR: TRASH-PENDING.md is a link");
    assert_eq!(rf(&c.outside("trash-test-outside.txt")), DATA);
}

#[test]
fn a_cut_off_or_reformatted_log_line() {
    let c = case();
    c.mv(&[A]).ok();
    let whole = c.log();
    c.make(LOG, &format!("{whole}| 2026-03-10 09:31:00 | Move | 20260310-0931")); // power loss in the middle of a line
    c.mv(&[C]).ok();
    assert_eq!(c.log().matches("\n| 2026-03-10").count(), 3);
    c.run(&["list"]).has(A).has(C);
    // an editor wrote CRLF and padded the table
    c.make(LOG, &c.log().replace(" | trash test", "    |   trash test").replace('\n', "\r\n"));
    c.run(&["restore", A, C]).ok();
}

/// Names that a table cell or a line could lose: two spaces, a wide space, a line separator, other scripts.
#[test]
fn unusual_names_come_back_unchanged() {
    let c = case();
    let names = [
        "n/two  spaces.txt",
        "n/\u{8cc7}\u{6599}\u{3000}\u{7248}2.txt",
        "n/line\u{2028}end.txt",
        "n/x\u{85}y",
        "n/-r.txt",
        "n/a (2).txt",
    ];
    for n in names {
        c.make(n, n);
    }
    c.mv(&names).ok();
    assert!(names.iter().all(|n| !c.has(n)));
    c.run(&[&["restore"][..], &names].concat()).ok();
    assert!(names.iter().all(|n| c.read(n) == *n));
    if cfg!(not(windows)) {
        for n in [" lead.txt", "trail.txt "] {
            c.make(n, DATA);
            c.refused(n, "unsupported name (a space at the start or the end is lost in the log)");
        }
        c.make("n/end /in. .txt", DATA);
        c.mv(&["n/end /in. .txt"]).ok();
        c.run(&["restore", "n/end /in. .txt"]).ok();
        let long = "l".repeat(255); // no room for " (2)"
        c.make(&long, "1");
        c.mv(&[&long]).ok();
        c.make(&long, "2");
        assert_eq!(c.mv(&[&long]).exit, 1);
        assert_eq!(c.read(&long), "2");
    }
}

/// Two commands in one second: one waits for the other; ids and trash names are given out once.
#[test]
fn one_command_at_a_time() {
    let c = case();
    for i in 0..8 {
        c.make(&format!("many/{i}/same.txt"), &i.to_string());
    }
    let _one = one_at_a_time();
    // output is captured per thread
    let o: String = std::thread::scope(|s| {
        let each = |i: usize| {
            let argv = ["move", &format!("many/{i}/same.txt"), "--reason", "x"].map(str::to_owned);
            let (o, _, code) = qlib::out::capture(|| trash::command(&argv, &c.root, &c.env()));
            assert_eq!(code, 0);
            o
        };
        let all: Vec<_> = (0..8).map(|i| s.spawn(move || each(i))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(o.matches("Moved").count(), 8);
    let ids: std::collections::BTreeSet<&str> = o.lines().filter_map(|l| l.rsplit_once(" id ")).map(|l| l.1).collect();
    assert_eq!(ids.len(), 8, "{o}");
    // held by another command: refused after the wait, nothing touched
    let before = c.snapshot();
    let slow = |a: &Path, b: &Path| {
        let argv = ["purge", "--days", "1"].map(str::to_owned);
        let env = Env { wait: Duration::from_millis(120), ..c.env() };
        let (o, _, code) = qlib::out::capture(|| trash::command(&argv, &c.root, &env));
        assert_eq!(code, 1);
        assert!(o.contains("ERROR: another trash command is running in this project"), "{o}");
        let _ = (a, b);
        Err(ErrorKind::PermissionDenied.into())
    };
    let argv = ["move", A, "--reason", "x"].map(str::to_owned);
    let env = Env { rename: &slow, ..c.env() };
    let (_, _, code) = qlib::out::capture(|| trash::command(&argv, &c.root, &env));
    assert_eq!(code, 1);
    let left: Vec<String> = c.snapshot().into_keys().filter(|k| !before.contains_key(k)).collect();
    assert_eq!(left.iter().filter(|k| !k.ends_with("notes")).count(), 0, "{left:?}"); // the slot folder stays, empty
}

// ---------------------------------------------------------------- nothing of the user is lost or hidden

/// A part of the item stayed at its old place: the copy in the trash is listed and comes back like any other item.
#[test]
fn a_partly_moved_item_is_listed_and_restored() {
    let c = case();
    let changed = |a: &Path, b: &Path| {
        let same = (c.env().same_file)(a, b);
        if a.ends_with("trash-test-b.bin") {
            fs::write(a, "a new version").unwrap();
        }
        same
    };
    c.make("build/cache/other.txt", "other");
    c.mv_with(&Env { same_file: &changed, ..far_env(&c) }, &["build/cache"]).has("PARTIAL: build/cache: ");
    assert!(!c.has("build/cache/other.txt"), "the only copy is in the trash");
    c.run(&["list"]).ok().matches("20260310-093000-01 .* restorable build/cache");
    c.run(&["restore", "build/cache"]).has("the original path exists again (no overwrite)");
    assert_eq!(c.read("build/cache/trash-test-b.bin"), "a new version");
    fs::rename(c.p("build/cache"), c.p("build/newer")).unwrap();
    c.run(&["restore", "build/cache"]).ok();
    assert_eq!(
        (c.read("build/cache/other.txt"), c.read("build/cache/trash-test-b.bin")),
        ("other".into(), DATA.into())
    );
    c.run(&["list"]).has("Trash is empty.");
}

/// `paths.trash` names a folder that the user keeps things in too.
fn archive_case() -> Case {
    let c = case();
    c.set_cfg(|v| v["paths"]["trash"] = "archive".into());
    c.mv_with(&c.on("2026-02-28T09:30:00"), &[A]).ok();
    c
}

const PURGED: &str = "| 2026-03-09 09:30:00 | Purge | - | - | 20260228 | 39 | older than 7 days | - |\n";

#[test]
fn purge_leaves_purge_folders_of_the_user() {
    let c = archive_case();
    c.make("archive/TRASH-LOG.md", &(c.read("archive/TRASH-LOG.md") + PURGED));
    let theirs = [
        ".purge-drafts/idea.md",
        ".purge-20260301/idea.md", // no such day was purged
        // no name that purge gives, whatever is in it
        ".purge-20260228 (x)/notes/trash-test-a.txt",
        ".purge-20260228 (1)/notes/trash-test-a.txt",
        ".purge-20260228-old/notes/trash-test-a.txt",
        ".purge-20260228 (3)/idea.md", // the name fits, what is in it does not
    ];
    for rel in theirs {
        c.make(&format!("archive/{rel}"), "mine");
    }
    // what two stopped purges left
    fs::rename(c.p("archive/20260228"), c.p("archive/.purge-20260228")).unwrap();
    c.make(&format!("archive/.purge-20260228 (2)/{A}"), DATA);
    let before = c.snapshot();
    let r = c.run(&["purge", "--dry-run"]);
    r.ok().has("Would purge archive/.purge-20260228 (").has("Would purge archive/.purge-20260228 (2) (");
    r.has("Skipped     .purge-drafts: not a day folder").lacks("Would purge archive/.purge-drafts");
    r.has("Skipped     .purge-20260228 (3): .purge-20260228 (3)/idea.md is no item of TRASH-LOG.md, not deleted");
    assert_eq!(c.snapshot(), before);
    let r = c.run(&["purge"]);
    r.ok().has("Purged      archive/.purge-20260228 (").has("Skipped     .purge-20260301: not a day folder");
    for rel in theirs {
        assert_eq!(c.read(&format!("archive/{rel}")), "mine", "{rel}");
    }
    assert!(!c.has("archive/.purge-20260228") && !c.has("archive/.purge-20260228 (2)"));
}

/// One logged item does not make the whole day folder a thing of trash.
#[test]
fn purge_skips_a_day_folder_that_holds_a_file_of_the_user() {
    for theirs in ["holiday.jpg", "notes/holiday.jpg", "notes/trash-test-a.txt.bak", "sub/deep/x", ".trash-part-x"] {
        let c = archive_case();
        c.make(&format!("archive/20260228/{theirs}"), "user photo");
        let why = format!("Skipped     20260228: 20260228/{theirs} is no item of TRASH-LOG.md, not deleted");
        let before = c.snapshot();
        c.run(&["purge", "--dry-run"]).ok().has(&why).lacks("Would purge");
        c.run(&["purge"]).ok().has(&why).lacks("Purged");
        assert_eq!(c.snapshot(), before);
        fs::remove_file(c.p(&format!("archive/20260228/{theirs}"))).unwrap();
        c.run(&["purge"]).ok().has("Purged      archive/20260228");
        assert!(!c.has("archive/20260228"));
    }
    // a restored item is no item of the trash any more; a file in its place is not known
    let c = archive_case();
    c.mv_with(&c.on("2026-02-28T09:31:00"), &[C]).ok();
    c.with(&c.on("2026-03-01T09:30:00"), &["restore", A]).ok();
    c.make(&format!("archive/20260228/{A}"), "user photo");
    c.run(&["purge"]).ok().has(&format!("20260228/{A} is no item of TRASH-LOG.md"));
    // what trash itself may leave there goes with the day
    fs::remove_file(c.p(&format!("archive/20260228/{A}"))).unwrap();
    c.make("archive/20260228/notes/.trash-part-20260228-093000-07/half.txt", "half");
    fs::create_dir_all(c.p("archive/20260228/empty/sub")).unwrap();
    c.run(&["purge"]).ok().has("Purged      archive/20260228");
    assert!(!c.has("archive/20260228"));
}

/// The file arrives between the look and the deletion.
#[test]
fn purge_gives_back_a_day_folder_that_got_a_file_meanwhile() {
    let c = archive_case();
    let late = |a: &Path, b: &Path| {
        if a.ends_with("20260228") {
            fs::write(a.join("holiday.jpg"), "user photo").unwrap();
        }
        fs::rename(a, b)
    };
    let r = c.with(&Env { rename: &late, ..c.env() }, &["purge"]);
    assert_eq!(r.exit, 1);
    r.has("FAILED: 20260228: ").lacks("Purged");
    assert_eq!(c.read("archive/20260228/holiday.jpg"), "user photo");
    c.run(&["list"]).matches(&format!("expired +{A}"));
    assert!(!c.log_of("archive").contains("| Purge |"));
}

#[test]
fn move_refuses_a_trash_folder_that_is_in_use() {
    for theirs in ["idea.md", "20260301/holiday.jpg", "photos/x.jpg", ".purge-drafts/x", "TRASH-LOG.md.bak"] {
        let c = case();
        c.set_cfg(|v| v["paths"]["trash"] = "archive".into());
        c.make(&format!("archive/{theirs}"), "mine");
        let before = c.snapshot();
        for dry in [&[][..], &["--dry-run"]] {
            let r = c.mv(&[&[A], dry].concat());
            assert_eq!(r.exit, 1, "{theirs}");
            let named = if theirs.starts_with("2026") { theirs } else { theirs.split('/').next().unwrap() };
            r.has(&format!("ERROR: paths.trash (archive) holds {named} but no TRASH-LOG.md"))
                .has("choose an empty folder");
        }
        assert_eq!(c.snapshot(), before);
        c.run(&["list"]).ok().has("Trash is empty."); // reading is no risk
    }
    let c = case();
    c.set_cfg(|v| v["paths"]["trash"] = "archive".into());
    for ours in [".gitignore", ".gitkeep", "README.md"] {
        c.make(&format!("archive/{ours}"), "");
    }
    // a move that failed or was stopped leaves folders, a half copy or its plan, and no log
    let fail = Env { rename: &|_, _| Err(ErrorKind::PermissionDenied.into()), ..c.env() };
    assert_eq!(c.mv_with(&fail, &[A]).exit, 1);
    c.stopped(&Env { same_file: &|_, _| stop(), ..far_env(&c) }, &["move", A, "--reason", "x"]);
    assert!(c.has("archive/TRASH-PENDING.md") && !c.has("archive/TRASH-LOG.md"));
    c.mv(&[A, "--dry-run"]).ok();
    c.mv(&[A]).ok();
    // an item that waits for its line in the log is no thing of the user
    let c = case();
    let env = Env {
        rename: &|a, b| {
            fs::rename(a, b).unwrap();
            stop()
        },
        ..c.env()
    };
    c.stopped(&env, &["move", A, "--reason", "x"]);
    c.mv(&[C, "--dry-run"]).ok();
    c.mv(&[C]).ok();
    c.run(&["list"]).has(A).has(C);
}

/// The copy cannot take its place because the user made the path meanwhile, and the process ends: nothing was restored,
/// and nothing says so.
#[test]
fn a_restore_that_did_not_happen_is_not_logged() {
    let c = case();
    c.mv_with(&far_env(&c), &[A, C]).ok();
    let first = Cell::new(true);
    let env = Env {
        rename: &|a, b| {
            if !core::file_name(a).starts_with(".trash-part-") {
                Err(ErrorKind::CrossesDevices.into())
            } else if first.replace(false) {
                fs::write(b, "the user's new file").unwrap();
                Err(ErrorKind::AlreadyExists.into())
            } else {
                stop()
            }
        },
        ..far_env(&c)
    };
    c.stopped(&env, &["restore", A, C]);
    let kept = format!("{TRASH}/{DAY}/{A}");
    for args in [&["list"][..], &["restore", C]] {
        c.run(args).ok();
        c.run(&["list"]).has(A);
    }
    assert!(!c.log().contains("| Restore-Partial |"), "{}", c.log());
    assert_eq!((c.read(A), c.read(&kept)), ("the user's new file".into(), DATA.into()));
    fs::remove_file(c.p(A)).unwrap();
    c.run(&["restore", A]).ok();
    assert_eq!(c.read(A), DATA);
}

/// Without the line that says "the copy is back", a stop while the source goes would leave half an item in the list.
#[test]
fn no_source_is_removed_when_the_step_cannot_be_written_down() {
    let c = case();
    let there = Cell::new(false);
    let mut fails = || {
        there.set(c.has("back/cache/trash-test-b.bin"));
        Err(ErrorKind::StorageFull.into())
    };
    let parts = ["back", "cache"].map(String::from);
    let state = trash::move_item(&far_env(&c), &c.p("build/cache"), &c.root, &parts, "x", true, &mut fails);
    assert!(matches!(&state, trash::Moved::Partial(why) if why.contains("nothing was removed")), "{state:?}");
    assert!(there.get(), "it is written down when the copy has its name");
    assert_eq!(c.read("build/cache/trash-test-b.bin"), c.read("back/cache/trash-test-b.bin"));
}

/// The clock of the machine is wrong: the item would be older than the keep window at once.
#[test]
fn move_refuses_when_the_clock_is_behind_the_log() {
    let c = case();
    c.mv(&[A]).ok();
    let before = c.snapshot();
    for now in ["2020-01-01T00:00:10", "2026-03-09T09:29:59"] {
        for dry in [&[][..], &["--dry-run"]] {
            let r = c.mv_with(&c.on(now), &[&[C], dry].concat());
            assert_eq!(r.exit, 1, "{now}");
            r.has("ERROR: the clock").has("2026-03-10 09:30:00").has(&now.replace('T', " "));
        }
    }
    assert_eq!(c.snapshot(), before);
    // another time zone, summer time
    c.mv_with(&c.on("2026-03-09T09:30:00"), &[C]).ok();
    c.run(&["restore", A, C]).ok(); // an item can always come back
    // a line whose time is no time does not count
    c.make(LOG, &(c.log() + "| 2099-99-99 09:30:00 | Note | - | - | - | - | - | - |\n"));
    c.mv(&[A]).ok();
}

fn files_below(c: &Case, folder: &str) -> Vec<String> {
    let start = format!("{folder}/");
    let all = c.snapshot().into_keys().map(|k| k.replace('\\', "/"));
    all.filter_map(|k| k.strip_prefix(&start).map(str::to_owned)).collect()
}

/// `move cache`, a new cache/, `move cache/new.txt`: the first item must come back as it was.
#[test]
fn an_item_is_never_placed_inside_another() {
    let c = case();
    let first = id_of(&c.mv(&["build/cache"]));
    c.make("build/cache/new.txt", "new");
    c.make("build/cache/trash-test-b.bin", "second version");
    let r = c.mv(&["build/cache/new.txt", "build/cache/trash-test-b.bin"]);
    r.ok().has(&format!("-> {TRASH}/{DAY}/build/cache (2)/new.txt"));
    r.has(&format!("-> {TRASH}/{DAY}/build/cache (2)/trash-test-b.bin"));
    fs::remove_dir(c.p("build/cache")).unwrap();
    c.run(&["restore", &first]).ok();
    assert_eq!(files_below(&c, "build/cache"), ["trash-test-b.bin"]);
    assert_eq!(c.read("build/cache/trash-test-b.bin"), DATA);
    c.run(&["restore", "build/cache/new.txt"]).ok();
    fs::remove_file(c.p("build/cache/trash-test-b.bin")).unwrap();
    c.run(&["restore", &format!("{TRASH}/{DAY}/build/cache (2)/trash-test-b.bin")]).ok();
    assert_eq!(c.read("build/cache/trash-test-b.bin"), "second version");
    assert!(!c.has(&format!("{TRASH}/{DAY}")), "empty folders of the trash are removed");
    // the day is purged whole: a suffixed folder is known to the log
    c.mv(&["build/cache"]).ok();
    c.make("build/cache/new.txt", "new");
    c.mv(&["build/cache/new.txt"]).ok();
    c.with(&c.on("2026-04-10T09:30:00"), &["purge"]).ok().has("Purged");
}

#[test]
fn an_item_goes_beside_a_file_an_item_of_this_call_and_a_rest() {
    let c = case();
    // a file has the name of the folder
    c.make("x", "file");
    c.mv(&["x"]).ok();
    fs::create_dir(c.p("x")).unwrap();
    c.make("x/y.txt", "y");
    c.mv(&["x/y.txt"]).ok().has(&format!("{DAY}/x (2)/y.txt"));
    // "d (2)" is wanted as a folder on the way and as an item, in both orders
    for (d, order) in [("d", [1, 0]), ("e", [0, 1])] {
        c.make(&format!("{d}/f"), "1");
        c.mv(&[d]).ok();
        let two = [format!("{d}/f"), format!("{d} (2)")];
        c.make(&two[0], "2");
        c.make(&format!("{}/g", two[1]), "3");
        c.mv(&order.map(|i| two[i].as_str())).ok();
        fs::remove_dir_all(c.p(d)).unwrap();
        c.run(&["restore", &two[1]]).ok();
        assert_eq!(files_below(&c, &two[1]), ["g"], "{d}");
        c.run(&["restore", &two[0]]).ok();
        assert_eq!(c.read(&two[0]), "2");
    }
    // the rest of a restore that was stopped is not a folder for new items
    let c = case();
    c.mv(&["build/cache"]).ok();
    let touch = |a: &Path, b: &Path| {
        let same = (c.env().same_file)(a, b);
        fs::write(a, "changed").unwrap();
        same
    };
    c.with(&Env { same_file: &touch, ..far_env(&c) }, &["restore", "build/cache"]).has("PARTIAL: ");
    c.make("build/cache/new.txt", "new");
    c.mv(&["build/cache/new.txt"]).ok().has(&format!("{DAY}/build/cache (2)/new.txt"));
}

/// Power loss after the move: the names of the copy must be on the disk before the source goes.
#[test]
fn a_copy_is_flushed_before_its_source_is_removed() {
    let c = case();
    c.make("build/cache/sub/deep.txt", "deep");
    let seen = std::cell::RefCell::new(Vec::new());
    let root = qlib::fs::realpath(&c.root); // the folder for temporary files may have a short name on Windows
    let flush = |p: &Path| {
        assert!(c.has("build/cache/sub/deep.txt") && c.has("build/cache/trash-test-b.bin"));
        seen.borrow_mut().push(under(p, &root).unwrap().replace('\\', "/"));
        Err(ErrorKind::InvalidInput.into()) // a drive that refuses to flush a folder: go on
    };
    c.mv_with(&Env { flush: &flush, ..far_env(&c) }, &["build/cache"]).ok();
    let part = format!("{TRASH}/{DAY}/build/.trash-part-20260310-093000-01");
    let seen = seen.into_inner();
    let place = |rel: &str| seen.iter().position(|s| s == rel).unwrap_or_else(|| panic!("{rel} not in {seen:?}"));
    let copied = place(&part).max(place(&format!("{part}/sub")));
    // the folders made for the copy too, up to the project
    for above in [&format!("{TRASH}/{DAY}/build"), &format!("{TRASH}/{DAY}"), TRASH, ".workflow", ""] {
        assert!(place(above) > copied, "{above} in {seen:?}");
    }
    assert!(!c.has("build/cache"));
    (c.env().flush)(&c.root).unwrap();
}

/// On a drive without locks a plan file may belong to a command that is running: its growing copy is not a rest.
#[cfg(not(windows))]
#[test]
fn without_locks_a_plan_file_is_left_alone() {
    let c = case();
    let no_locks = |_: &fs::File| Err(fs::TryLockError::Error(ErrorKind::Unsupported.into()));
    let part = format!("{TRASH}/{DAY}/build/.trash-part-20260310-093000-01");
    let other = |a: &Path, b: &Path| {
        let env = Env { try_lock: &no_locks, ..c.env() };
        for argv in [&["move", A, "--reason", "x"][..], &["restore", "x"], &["purge"]] {
            let argv: Vec<String> = argv.iter().map(|a| (*a).to_owned()).collect();
            let (o, _, code) = qlib::out::capture(|| trash::command(&argv, &c.root, &env));
            assert_eq!(code, 1, "{o}");
            assert!(o.contains("ERROR: this drive has no file locks and TRASH-PENDING.md is there"), "{o}");
            assert!(c.has(&part) && c.has(PENDING) && c.has(A));
        }
        (c.env().same_file)(a, b)
    };
    let env = Env { same_file: &other, try_lock: &no_locks, ..far_env(&c) };
    c.mv_with(&env, &["build/cache"]).ok(); // without a plan file it goes on
    c.with(&Env { try_lock: &no_locks, ..c.env() }, &["restore", "build/cache"]).ok();
    assert_eq!(c.read("build/cache/trash-test-b.bin"), DATA);
}

// ---------------------------------------------------------------- helpers other modules use

#[test]
fn under_compares_whole_names() {
    let top = Temp::new("under");
    let base = top.0.join("Proj");
    let sep = std::path::MAIN_SEPARATOR;
    assert_eq!(under(&base, &base).as_deref(), Some(""));
    assert_eq!(under(&base.join("a").join("b"), &base), Some(format!("a{sep}b")));
    assert_eq!(under(&top.0.join("Proj-other"), &base), None);
    assert_eq!(under(&top.0, &base), None);
    let low = under(&top.0.join("proj").join("A"), &base);
    assert_eq!(low.as_deref(), if cfg!(windows) { Some("A") } else { None });
    let root = top.0.ancestors().last().unwrap();
    assert_eq!(under(&root.join("x"), root).as_deref(), Some("x"));
}

#[test]
fn shown_and_is_link() {
    assert_eq!(trash::shown("a\tb\u{7f}\u{e9}"), "a?b?\u{e9}");
    let c = case();
    assert!(!is_link(&c.p(A)) && !is_link(&c.p("none")) && !is_link(&c.p(&format!("{A}/x"))));
}

#[test]
fn patterns_compile() {
    assert_eq!(qlib::re::force_all(&trash::statics()), Vec::<String>::new());
}
