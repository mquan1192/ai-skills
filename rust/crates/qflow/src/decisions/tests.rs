//! tests/test_decisions.py, the decision table (the autonomy level is in `autonomy`).

use crate::tasks::tests::{T0, T1, at, held, multi};
use crate::testkit::{Tree, json};

const T2: &str = "2026-12-18T04:30:00Z";
const FILE: &str = ".workflow/tasks/T1/DECISIONS.json";

/// Task T1, DONE with CHOICE-1 and CHOICE-3.
#[track_caller]
pub fn done_task(t: &Tree) {
    let tok = held(t, "T1", "src/T1");
    t.write("src/T1/a.py", "print(1)\n");
    let choices = ["kept the old name | fewer changes | rename later", "CHOICE-3: no cache | simpler | add one"];
    let more = ["--token", &tok, "--choice", choices[0], "--choice", choices[1]];
    at(t, T1, "done T1 --file src/T1/a.py --report ok", &more).ok();
}

fn tree(tag: &str) -> Tree {
    let t = multi(tag);
    done_task(&t);
    t
}

#[test]
fn accept_and_reject_reach_the_file_the_status_and_the_log() {
    let t = tree("decide");
    at(&t, T1, "decide T1 CHOICE-1 accept --by coord", &[]).ok().has("OK: task T1 CHOICE-1 accepted by coord.");
    at(&t, T2, "decide T1 choice-3 REJECT", &[]).ok().has("CHOICE-3 rejected by coordinator - undo: add one");
    let want = format!(
        r#"{{"task": "T1", "decisions": [
            {{"choice": "CHOICE-1", "verdict": "accept", "by": "coord", "at": "{T1}"}},
            {{"choice": "CHOICE-3", "verdict": "reject", "by": "coordinator", "at": "{T2}"}}]}}"#
    );
    assert_eq!(t.json(FILE), json(&want));
    at(&t, T2, "status --write", &[]).ok().has("0 item(s) for the owner");
    let md = t.read(".workflow/STATUS.md");
    assert!(md.contains("| T1 | CHOICE-1 | kept the old name | fewer changes | rename later | accept |"), "{md}");
    assert!(md.contains("| T1 | CHOICE-3 | no cache | simpler | add one | reject |"), "{md}");
    assert!(t.read(".workflow/log/tasks.log").contains("decide T1 coord CHOICE-1 accept"));
}

#[test]
fn the_last_verdict_wins_and_the_same_one_writes_nothing() {
    let t = tree("verdict");
    at(&t, T1, "decide T1 CHOICE-1 reject", &[]).ok();
    let before = t.read(FILE);
    at(&t, T2, "decide T1 CHOICE-1 reject", &[]).ok().has("already rejected; nothing written");
    assert_eq!(t.read(FILE), before);
    at(&t, T2, "decide T1 CHOICE-1 accept", &[]).ok().has("accepted (was reject) by coordinator.");
    let rows = &t.json(FILE)["decisions"];
    assert_eq!([&rows[0]["verdict"], &rows[1]["verdict"]], ["reject", "accept"]);
    at(&t, T2, "status --write", &[]).ok();
    let rows = &t.json(".workflow/status.json")["decisions"];
    assert_eq!([&rows[0]["verdict"], &rows[1]["verdict"]], ["accept", ""]);
}

#[test]
fn without_a_choice_it_lists() {
    let t = tree("list");
    at(&t, T1, "decide T1 CHOICE-3 accept", &[]).ok();
    let r = at(&t, T1, "decide T1", &[]);
    r.ok().has("T1 CHOICE-1: waiting - kept the old name (undo: rename later)").has("T1 CHOICE-3: accept - no cache");
    r.has("decide: task T1 - 2 choice(s), 1 waiting");
}

#[test]
fn refusals_write_nothing() {
    let t = tree("refuse");
    for (line, why) in [
        ("decide T1 CHOICE-2 accept", r"no CHOICE-2 in RESULT.json \(choices: CHOICE-1, CHOICE-3\)"),
        ("decide T1 CHOICE-1 maybe", "must be accept or reject"),
        ("decide T1 C-1 accept", "is not CHOICE-n"),
        ("decide T1 CHOICE-1", "must be accept or reject"),
        ("decide T9 CHOICE-1 accept", "not found"),
        ("decide T1 CHOICE-1 accept --by bad|name", "--by"),
        ("decide T1 --by x", "give CHOICE-n"),
    ] {
        at(&t, T1, line, &[]).refused(why);
    }
    t.cmd("task decide", &[]).refused("give the task ID");
    assert!(!t.exists(FILE));
}

#[test]
fn only_a_done_task_has_choices_to_decide() {
    let t = tree("state");
    at(&t, T0, "new T2 --title x --write-set src/T2 --done-when d", &[]).ok();
    at(&t, T1, "decide T2 CHOICE-1 accept", &[]).refused("T2 is OPEN; only a DONE task");
    at(&t, T0, "claim T2 --worker w2 --context 1", &[]).ok();
    at(&t, T1, "decide T2 CHOICE-1 accept", &[]).refused("T2 is CLAIMED");
    // a DONE task cannot be cancelled by a command; a cancel order written by hand still wins
    t.write(
        ".workflow/tasks/T1/STOP.json",
        &format!(r#"{{"kind": "cancel", "reason": "x", "by": "o", "at": "{T1}"}}"#),
    );
    at(&t, T1, "decide T1 CHOICE-1 accept", &[]).refused("T1 is CANCELLED");
    assert!(!t.exists(FILE));
}

#[test]
fn a_file_of_another_layout_is_never_rewritten() {
    let t = tree("foreign");
    for foreign in [r#"{"task": "OTHER", "decisions": []}"#, r#"{"task": "T1", "decisions": [1]}"#] {
        t.write(FILE, foreign);
        at(&t, T1, "decide T1 CHOICE-1 accept", &[]).refused("is not .*fix or move it by hand");
        assert_eq!(t.read(FILE), foreign);
    }
}

#[test]
fn all_gives_one_verdict_to_every_waiting_choice() {
    let t = tree("decide-all");
    at(&t, T1, "decide T1 CHOICE-1 --all accept", &[]).refused("not both");
    at(&t, T1, "decide T1 --all maybe", &[]).refused("must be accept or reject");
    at(&t, T1, "decide T1 CHOICE-1 reject", &[]).ok();
    at(&t, T2, "decide T1 --all accept --by coord", &[]).ok().has("1 choice(s) accepted by coord: CHOICE-3");
    let rows = t.json(FILE)["decisions"].clone();
    assert_eq!([&rows[0]["verdict"], &rows[1]["verdict"]], ["reject", "accept"]);
    let before = t.read(FILE);
    at(&t, T2, "decide T1 --all reject", &[]).ok().has("nothing written");
    assert_eq!(t.read(FILE), before);
    at(&t, T1, "new T2 --title x --write-set src/T2 --done-when d", &[]).ok();
    at(&t, T2, "decide T2 --all accept", &[]).refused("only a DONE task");
}

#[test]
fn all_with_reject_prints_the_undo_of_every_choice() {
    let t = tree("decide-all-reject");
    let r = at(&t, T2, "decide T1 --all REJECT", &[]);
    r.ok().has("OK: task T1 2 choice(s) rejected by coordinator: CHOICE-1, CHOICE-3");
    r.has("T1 CHOICE-1 - undo: rename later").has("T1 CHOICE-3 - undo: add one");
    let log = t.read(".workflow/log/tasks.log");
    for cid in ["CHOICE-1", "CHOICE-3"] {
        assert!(log.contains(&format!("decide T1 coordinator {cid} reject (--all)")), "{log}");
    }
    at(&t, T2, "status --write", &[]).ok().has("0 item(s) for the owner");
}
