//! test_cards_board.py: PROGRESS.md from cards and tickets; its errors are warnings only, also inside another command.

use crate::testkit::*;

const PROG: &str = "docs/process/PROGRESS.md";

#[test]
fn board_writes_one_file_and_skips_a_broken_card() {
    let t = tree("board");
    t.card("001-good", NewCard::default());
    t.ticket("001-good", 1, "LEAD", "BUILD", "P1", "ACCEPTED", Hand::default());
    t.card("002-broken", NewCard::default());
    t.write(&handoff("002-broken", 1), "{ broken");
    let before = t.hash();
    t.run(&["board"]).ok().has("board: card 002-broken skipped");
    let page = Ran { exit: 0, out: t.read(PROG) };
    page.matches(r"\| 001-good \| BUILDING \| H-01 LEAD.BUILD ACCEPTED").matches(r"\| 002-broken \| \(unreadable");
    let changed: Vec<_> = t.hash().into_iter().filter(|f| !before.contains(f)).map(|f| f.0).collect();
    assert_eq!(changed, [PROG]);

    // a board that cannot be written never changes the exit code of the command around it
    t.remove(PROG);
    std::fs::create_dir(t.p(PROG)).unwrap();
    t.cmd("ticket done 001-good --as BUILD --note ok", &[]).ok().has("OK: H-01 ACCEPTED").has("board: not refreshed");
    let point = "checkpoint 001-good --done a --doing b --next c --check d --as";
    t.cmd(point, &["LEAD"]).ok().has("board: not refreshed");
    assert_eq!(t.cmd(point, &["BUILD"]).exit, 1, "a refusal stays exit 1");
    t.run(&["board"]).ok().has("WARNING");
    let kb = t.p("kb").to_string_lossy().into_owned();
    run_in(&["board", "--root", &kb], None).ok();
}

#[test]
fn board_part_adds_task_then_rows() {
    let t = tree("board-part");
    let part = |a: &[&str]| t.run(&[&["board", "part"], a].concat());
    part(&["TASK-1", "PART-01", "--session", "Build", "--state", "doing", "--result", "out/a.md"])
        .ok()
        .has("added (new task)");
    part(&["TASK-1", "PART-02", "--session", "Build 2", "--state", "todo"]).has("board part: TASK-1 PART-02 added");
    part(&["TASK-1", "PART-01", "--session", "Build", "--state", "done", "--next", "merge|now"]).has("replaced");
    part(&["TASK-2", "PART-01", "--session", "Review", "--state", "review"]).ok().has("added (new task)");
    let text = t.read("docs/process/PARTS.md");
    assert_eq!(text.matches("### TASK-1").count(), 1);
    assert_eq!(text.matches("| PART-01 |").count(), 2);
    assert!(text.contains("| PART-01 | Build | done | out/a.md | merge\\|now |"), "{text}");
    assert!(text.find("| PART-02 | Build 2 | todo").unwrap() < text.find("### TASK-2").unwrap());
    part(&["TASK-1", "PART-03", "--session", "Build", "--state", "started"]).refused("is not one of");
    part(&["TASK-1", "", "--session", "Build", "--state", "doing"]).refused("board part needs");
    t.run(&["board", "list"]).refused("board knows only");
}
