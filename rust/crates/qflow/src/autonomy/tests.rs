//! tests/test_decisions.py, the autonomy level; and the one list of reading and writing commands (FL D-12).

use super::*;
use crate::repocheck::tests::github;
use crate::tasks::tests::{at, multi, new};
use crate::testkit::{Ran, Tree, one_at_a_time, run_in};
use qlib::obj;
use std::cell::Cell;
use std::collections::BTreeSet;

fn tree(tag: &str, level: &str) -> Tree {
    let t = multi(tag);
    t.set_cfg(|c| c["autonomy"] = obj! {"level" => level});
    t
}

fn auto(t: &Tree, line: &str) -> Ran {
    t.cmd(&format!("autonomy {line}"), &[])
}

/// `autonomy merge <words>` with these answers of GitHub.
fn merge(t: &Tree, words: &[&str], ask: &dyn Fn(&str) -> Answer) -> Ran {
    let _one = one_at_a_time();
    let root = t.w.to_string_lossy();
    let argv: Vec<String> = ["merge"].iter().chain(words).chain(&["--root", &root]).map(|w| (*w).to_owned()).collect();
    let (o, e, exit) = qlib::out::capture(|| run(&argv, Some(ask)).unwrap());
    Ran { exit, out: o + &e }
}

#[track_caller]
fn says(r: Ran, exit: i32, line: &str) {
    assert_eq!((r.exit, r.out.trim_end()), (exit, line));
}

// ---------------------------------------------------------------- level and environment

#[test]
fn level_names_the_level_in_force() {
    let t = tree("lvl", "standard");
    let standard = "autonomy: level standard - work inside the task's write set goes on; the four stops ask; merge \
                    alone only when repo-check finds a required check";
    says(auto(&t, "level"), 0, standard);
    t.set_cfg(|c| drop(c.as_object_mut().unwrap().remove("autonomy")));
    says(auto(&t, "level"), 0, standard);
    t.set_cfg(|c| c["autonomy"] = obj! {"level" => "Cautious "});
    auto(&t, "level").ok().has("level cautious - ask before every command that writes");
    t.set_cfg(|c| c["autonomy"] = obj! {"level" => "yolo"});
    let r = auto(&t, "level");
    r.ok().has("WARN autonomy: autonomy.level 'yolo' is not standard or cautious; read as cautious");
    r.has("level cautious");
}

#[test]
fn the_environment_is_asked_once() {
    let t = tree("env", "standard");
    t.set_cfg(|c| c["environment"] = obj! {"kind" => "local"});
    says(auto(&t, "env"), 0, "env: local (environment.kind)");
    for kind in ["laptop", ""] {
        t.set_cfg(|c| c["environment"] = obj! {"kind" => kind});
        let before = t.hash();
        let r = auto(&t, "env");
        assert_eq!(r.has("QUESTION env: does this project run on this machine (local) or in a cloud").exit, 1);
        assert_eq!(t.hash(), before);
    }
}

// ---------------------------------------------------------------- write

#[test]
fn write_goes_on_inside_the_write_set_only() {
    let t = tree("write", "standard");
    new(&t, "T1", &["src/a", "docs/b.md"], &[]);
    says(
        auto(&t, "write --task T1 --path src/a/x.py --path ./docs/b.md"),
        0,
        "autonomy: GO - 2 file(s) inside the write set",
    );
    says(auto(&t, "write --task T1 --path src/ab/x.py"), 1, "autonomy: ASK - outside the write set: src/ab/x.py");
    auto(&t, "write --write-set src/a --path src/a/x.py").ok();
    for (flag, why) in STOPS {
        let r = auto(&t, &format!("write --task T1 --path src/a/x.py --{flag}"));
        assert_eq!(r.has(&format!("ASK - stop case: {why}")).exit, 1);
    }
    for line in
        ["write --path src/a/x.py", "write --task T1", "write --task T9 --path x", "write --task T1 --path ../x"]
    {
        assert_eq!(auto(&t, line).exit, 2, "{line}");
    }
    t.set_cfg(|c| c["autonomy"] = obj! {"level" => "cautious"});
    let r = auto(&t, "write --task T1 --path src/a/x.py");
    assert_eq!(r.has("ASK - autonomy.level cautious: ask before every file change (1 file(s)").exit, 1);
}

// ---------------------------------------------------------------- command

#[test]
fn cautious_asks_before_every_command_that_writes() {
    let t = tree("cmd", "cautious");
    for line in [
        "task claim T1 --worker w1",
        "task new T1",
        "task close T1 --reason x",
        "task done T1",
        "task submit T1",
        "task resume T1",
        "task edit T1 --write-set a --reason x",
        "task decide T1 CHOICE-1 accept",
        "task decide T1 --all accept",
        "task decide T1 --all=accept",
        "task status --write",
        "task archive --days 3 --apply",
        "scope-check 001-x --out rep.txt",
        "ticket send 001-x",
        "gate 001-x",
        "release 001-x --if-safe",
        "trash move a",
        "trash scan --out=r.json",
        "daily --apply",
        "daily --app",
        "outscan out --out r.json",
        "board",
        "board part T-1 a",
        "steplog start T-20261218-01",
        "steplog report --csv r.csv",
        "manifest 001-x --baseline",
        "manifest 001-x --keep-copy",
        "ma-run plan T1",
        "something-new",
        // the word "report" is the value of an option here, not the action
        "steplog --task report start",
        "--quiet task list",
        "task",
    ] {
        let r = auto(&t, &format!("command -- {line}"));
        assert_eq!(r.has("ASK - autonomy.level cautious: q flow ").has(" writes; ask first").exit, 1, "{line}");
    }
    for line in [
        "task list",
        "task status",
        "task tier T1",
        "task token T1 --worker w1",
        "task decide T1",
        "task archive --days 3",
        "repo-check",
        "ci-check",
        "intake 001-x",
        "manifest 001-x",
        "plan-check plan.csv",
        "preload",
        "raid-check now.csv --prev last.csv",
        "stale",
        "daily",
        "outscan out",
        "scope-check 001-x",
        "trash list",
        "trash purge --dry-run",
        "release 001-x --if-safe --dry-run",
        "task claim --help",
        "autonomy level",
    ] {
        auto(&t, &format!("command -- {line}")).ok().has("does not write");
    }
    auto(&t, "command task list").ok();
    assert_eq!(auto(&t, "command --").has("give the q flow command after '--'").exit, 2);
}

#[test]
fn standard_goes_on_and_the_stops_still_ask() {
    let t = tree("cmd2", "standard");
    let go = "autonomy: GO - q flow task claim writes inside the protocol (autonomy.level standard)";
    says(auto(&t, "command -- task claim T1 --worker w1"), 0, go);
    let r = auto(&t, "command --irreversible -- trash purge");
    assert_eq!(r.has("stop case: cannot be undone").exit, 1);
}

/// The words between quotes after "choose from" in the refusal of `q flow <group> no-such-word`.
fn choices(argv: &[&str]) -> BTreeSet<String> {
    let t = multi("names");
    let r = run_in(&[argv, &["no-such-word", "--root", &t.w.to_string_lossy()]].concat(), None);
    let list = r.out.split("choose from ").nth(1).unwrap_or_else(|| panic!("{}", r.out));
    list.split('\'').skip(1).step_by(2).map(str::to_owned).collect()
}

/// A new command that is not in CLASSES makes this red; so does a class for a command that is gone.
#[test]
fn every_command_has_a_class() {
    let mut commands = choices(&[]);
    commands.extend(crate::TABLE.iter().filter_map(|(w, _)| w.strip_prefix("flow ")).map(str::to_owned));
    commands.retain(|c| c != "task tier"); // a word of `task`
    let mut found = BTreeSet::new();
    for c in commands {
        let actions: BTreeSet<String> = match c.as_str() {
            "task" | "trash" => choices(&[&c]),
            // its refusal names the actions in another way
            "steplog" => ["start", "end", "wait", "resume", "report", "purge"].map(str::to_owned).into(),
            _ => {
                found.insert(c);
                continue;
            }
        };
        found.extend(actions.iter().map(|a| format!("{c} {a}")));
    }
    let listed: BTreeSet<String> = CLASSES.iter().map(|(n, _)| (*n).to_owned()).collect();
    assert_eq!(found, listed);
    let t = multi("names2");
    t.cmd("steplog no-such-word", &[]).has("is not start, end, wait, resume, report or purge.");
}

// ---------------------------------------------------------------- merge

#[test]
fn merge_alone_only_with_a_required_check() {
    let t = tree("merge", "standard");
    let repo = ["--repo", "demo-owner/sample"];
    let r = merge(&t, &repo, &github("full"));
    r.ok().has("GO - repo-check required_checks OK (required on main: qkit-check");
    let r = merge(&t, &repo, &github("none"));
    assert_eq!(r.has("ASK - repo-check required_checks WARN").exit, 1);
    for case in ["403", "404"] {
        let r = merge(&t, &repo, &github(case));
        assert_eq!(r.has(&format!("required_checks UNKNOWN (rulesets: HTTP {case}")).exit, 1);
    }
    let r = auto(&t, "merge --gh no/such/gh");
    assert_eq!(r.has("UNKNOWN (gh not found").has("merge only with the owner").exit, 1);
    let r = merge(&t, &["--plan-broken"], &github("full"));
    assert_eq!(r.has("stop case: the plan no longer holds").exit, 1);
    assert_eq!(merge(&t, &["--repo", "not a repo"], &github("full")).exit, 2);
    assert_eq!(merge(&t, &["--branch", "../x"], &github("full")).exit, 2);
}

#[test]
fn cautious_never_merges_alone_and_does_not_ask_github() {
    let t = tree("merge2", "cautious");
    let calls = Cell::new(0);
    let ask = |path: &str| {
        calls.set(calls.get() + 1);
        github("full")(path)
    };
    let r = merge(&t, &[], &ask);
    assert_eq!(r.has("ASK - autonomy.level cautious: never merge alone").exit, 1);
    assert_eq!(calls.get(), 0);
}

// ---------------------------------------------------------------- command line

#[test]
fn wrong_input_is_exit_2() {
    let t = tree("usage", "standard");
    for line in ["fly", "level extra", "write --colour x"] {
        assert_eq!(auto(&t, line).exit, 2, "{line}");
    }
    assert_eq!(t.run(&["autonomy"]).has("give a command: level, write").exit, 2);
    let r = run_in(&["autonomy", "level", "--root", "no-such-folder"], None);
    assert_eq!(r.has("is not a project root").exit, 2);
    t.write(crate::testkit::CFG, "{");
    assert_eq!(auto(&t, "level").exit, 2);
    for line in ["autonomy --help", "autonomy write -h"] {
        t.cmd(line, &[]).ok().has("usage: q flow autonomy <command>");
    }
}

#[test]
fn it_reads_the_write_set_of_a_claimed_task() {
    let t = tree("held", "standard");
    new(&t, "T1", &["src/a"], &[]);
    at(&t, crate::tasks::tests::T0, "claim T1 --worker w --context 1", &[]).ok();
    auto(&t, "write --task T1 --path src/a").ok();
}
