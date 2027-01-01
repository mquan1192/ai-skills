//! test_cards_cli.py: help of every command, one-line refusals for bad options, root handling of the module commands.

use crate::cli::run_module;
use crate::testkit::{Temp, one_at_a_time, run_in, solo_tree};
use qlib::err::QErr;
use std::path::Path;

const COMMANDS: &[&str] =
    &["manifest", "checkpoint", "gate", "ticket", "review", "intake", "release", "board", "stale", "preload", "steplog"];

#[test]
fn help() {
    let r = run_in(&["--help"], None);
    r.ok();
    for name in COMMANDS {
        r.has(name);
        for word in ["--help", "-h"] {
            run_in(&[name, word], None).ok().has(&format!("usage: q flow {name} [-h]"));
        }
        // argparse prints the help as soon as it reads the word; a bad option next to it does not hide it
        run_in(&[name, "--help", "--nope"], None).ok().has("usage:");
    }
    for name in ["trash", "daily", "scope-check", "outscan", "skills", "plan-check", "raid-check", "task", "ci-check", "repo-check", "autonomy"] {
        r.has(name);
    }
    assert_eq!(run_in(&[], None).exit, 1);
}

#[test]
fn bad_options_are_one_line_refusals() {
    let t = solo_tree("cli-bad");
    for (args, why) in [
        (vec!["release", "001-x", "--force"], "unrecognized arguments: --force (q flow --help)"),
        (vec!["release", "001-x", "--if-saf"], "unrecognized arguments: --if-saf (q flow --help)"),
        (vec!["nope"], "argument <command>: invalid choice: 'nope' (choose from 'manifest', 'checkpoint', "),
        (vec!["gate", "001-x", "--hosts"], "argument --hosts: expected one argument (q flow gate --help)"),
        (vec!["steplog", "purge", "--days", "x"], "argument --days: invalid int value: 'x' (q flow steplog --help)"),
        (vec!["manifest", "001-x", "extra"], "unrecognized arguments: extra (q flow --help)"),
        (vec!["--quiet", "gate"], "unrecognized arguments: --quiet"),
    ] {
        let r = t.run(&args);
        assert_eq!(r.exit, 1, "{args:?}");
        assert!(r.out.starts_with(&format!("REFUSED: {why}")), "{args:?}: {}", r.out);
        assert_eq!(r.out.lines().count(), 1, "{args:?}: {}", r.out);
    }
    let r = run_in(&["--quiet"], None);
    assert_eq!((r.exit, r.out.as_str()), (1, "REFUSED: unrecognized arguments: --quiet (q flow --help)\n"));
}

#[test]
fn board_errors_are_warnings_only() {
    let t = Temp::new("cli-board");
    let root = t.0.to_string_lossy().into_owned();
    run_in(&["board", "--root", &root], None).ok().matches("^WARNING: board: REFUSED: .*\\(warning only\\)");
    let t = solo_tree("cli-board-action");
    t.run(&["board", "nope"]).refused("board knows only 'part'");
    t.run(&["stale", "--now", "tomorrow"]).refused("--now 'tomorrow' is not yyyy-MM-ddTHH:mm");
}

fn show(argv: &[String], root: &Path) -> Result<i32, QErr> {
    crate::core::out(format!("stub {argv:?} {}", root.display()));
    if argv.iter().any(|a| a == "fail") { Err(QErr::code(4, "stop")) } else { Ok(3) }
}

#[test]
fn module_dispatch() {
    let t = solo_tree("cli-module");
    let (w, up) = (t.w.to_string_lossy().into_owned(), t.top.0.to_string_lossy().into_owned());
    let call = |args: &[&str]| {
        let _one = one_at_a_time();
        let argv: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let (o, e, exit) = qlib::out::capture(|| run_module(&argv, show).unwrap());
        assert_eq!(e, "", "refusals go to stdout");
        (exit, o)
    };
    let want = format!("stub [\"move\", \"a b.txt\", \"--reason\", \"old\"] {w}\n");
    assert_eq!(call(&["move", "a b.txt", "--reason", "old", "--root", &w]), (3, want.clone()));
    assert_eq!(call(&["move", "--root", &w, "a b.txt", "--reason", "old"]), (3, want));
    assert_eq!(call(&["list", &format!("--root={w}")]), (3, format!("stub [\"list\"] {w}\n")));
    let (exit, o) = call(&["list", "--root", &up]);
    assert!(exit == 1 && o.starts_with("REFUSED: ") && o.contains("is not a project root"), "{o}");
    // --help needs no project
    assert_eq!(call(&["list", "--help"]), (3, "stub [\"list\", \"--help\"] \n".into()));
    assert_eq!(call(&["fail", "--root", &w]), (4, format!("stub [\"fail\"] {w}\nERROR: stop\n")));
}
