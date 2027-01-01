//! `q flow review start|done`: the steps of mode solo around the independent review, the report that a pass rests on,
//! and what the baseline and `intake` say at the start of a card.

use crate::testkit::*;
use qlib::pyjson::Value;

const START: &str = "review start 001-fake --as SOLO";
const DONE: &str = "review done 001-fake --as SOLO --agent subagent:test-model --report receipts/review-01.md --note";
const BASELINE: &str = "manifest 001-fake --baseline --as SOLO";
const GOOD: &str = "| AC-1 | Met | src/app/a.txt:1 |\n\nPASS\n";

fn report(n: u32) -> String {
    format!("docs/cards/{C}/receipts/review-{n:02}.md")
}

/// A solo card with a declared test that passes while `src/app/ok.py` says so, right after its baseline.
fn begun(tag: &str) -> Tree {
    let t = solo_tree(tag);
    t.card(C, NewCard { zones: &["src/app"], ..NewCard::default() });
    t.remove(&report(1));
    t.write("src/app/a.txt", "v1");
    t.write("tests/ok.py", "exit 0\n");
    let run = fake_command("tests/ok.py");
    t.set_cfg(|c| c["gate"]["tests"] = Value::from(vec![qlib::obj! {"name" => "unit", "run" => run.as_str()}]));
    std::thread::sleep(std::time::Duration::from_millis(20)); // the files above are older than the baseline
    t.cmd(BASELINE, &[]).ok().lacks("no test yet");
    t
}

fn changed(tag: &str) -> Tree {
    let t = begun(tag);
    t.write("src/app/a.txt", "v2");
    t
}

fn tickets(t: &Tree) -> Vec<String> {
    let dir = t.p("docs/cards/001-fake/handoff");
    if dir.is_dir() { files_under(&dir) } else { Vec::new() }
}

/// The low-risk path: baseline, review start, review done, release.
#[test]
fn a_small_card_in_four_commands() {
    let t = changed("review-short");
    let r = t.cmd(START, &[]);
    r.ok().has("OK: no file changed outside the zones.").has("gate: PASS").has("OK: H-01 written").has("ACCEPTED (SOLO)");
    r.has("  changed src/app/a.txt").has("receipts/review-01.md --note 'PASS ...'").lacks("then ticket accept");
    let one = t.json(&handoff(C, 1));
    assert_eq!((&one["state"], &one["manifest_digest"]), (&"ACCEPTED".into(), &t.digest(C).into()));
    t.cmd("intake 001-fake", &[]).has("Next: review done 001-fake --as SOLO");
    t.write(&report(1), GOOD);
    let r = t.cmd(DONE, &["PASS no findings"]);
    r.ok().has("logged, not proven").has("Release dry-run: SAFE").has("Next: release 001-fake --if-safe --as SOLO");
    t.cmd("release 001-fake --if-safe --as SOLO", &[]).ok().has("OK: 001-fake RELEASED");
    t.cmd(START, &[]).refused("card '001-fake' is RELEASED");
}

#[test]
fn a_failed_gate_sends_no_ticket() {
    let t = changed("review-gate");
    t.write("tests/ok.py", "exit 1\n");
    let r = t.cmd(START, &["--outside", "the test itself"]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.has("gate: FAIL").has("no ticket was sent");
    assert_eq!(tickets(&t), Vec::<String>::new());
    // nothing changed: the refusal of the gate, as alone
    let t = begun("review-empty");
    t.cmd(START, &[]).refused("the manifest is empty");
    assert_eq!(tickets(&t), Vec::<String>::new());
}

#[test]
fn a_file_outside_the_zones_needs_a_reason_on_both_sides() {
    let t = changed("review-scope");
    t.write("tests/other.py", "x\n");
    t.cmd(START, &[]).refused("--outside").has("OUTSIDE tests/other.py").lacks("gate:");
    assert_eq!((tickets(&t), t.exists(&receipt(C))), (Vec::new(), false));
    t.cmd(START, &["--outside", "a helper for the test"]).ok();
    let sent = t.json(&handoff(C, 1))["history"][0]["note"].clone();
    assert_eq!(sent, "outside the zones (1 file(s)): a helper for the test");
    t.write(&report(1), GOOD);
    let before = t.read(&handoff(C, 1));
    t.cmd(DONE, &["PASS ok"]).refused("--outside");
    assert_eq!(t.read(&handoff(C, 1)), before);
    t.cmd(DONE, &["PASS ok", "--outside", "a helper for the test"]).ok();
}

#[test]
fn a_fail_then_a_verified_fix() {
    let t = changed("review-fix");
    t.cmd(START, &[]).ok();
    // an open ticket: the second start says so before the gate runs
    t.cmd(START, &[]).refused("H-01 is still open").lacks("gate:");
    let fail = "review done 001-fake --as SOLO --agent subagent:test-model --note";
    t.cmd(fail, &["FAIL rounds down"]).ok().has("REVIEW verdict is 'FAIL'").has("then review start 001-fake --as SOLO");
    t.write("src/app/a.txt", "v3");
    t.write(&report(1), GOOD);
    let r = t.cmd(START, &[]);
    r.ok().has("receipts/review-02.md --note 'FIX-VERIFIED ...'");
    assert_eq!(t.json(&handoff(C, 2))["phase"], "VERIFY-FIX");
    // the change goes on after the freeze: no verdict, as with ticket done
    t.write("src/app/a.txt", "v4");
    t.cmd(DONE, &["FIX-VERIFIED ok"]).refused("OUTDATED review");
}

/// A pass whose card may still not be released: exit 1, and the ticket is closed.
#[test]
fn a_recorded_pass_that_release_refuses() {
    let t = changed("review-notready");
    t.cmd(START, &[]).ok();
    t.write(&report(1), GOOD);
    let gate = t.read(&receipt(C)).replace(r#""result": "PASS","#, r#""result": "FAIL","#);
    t.write(&receipt(C), &gate);
    let r = t.cmd(DONE, &["PASS ok"]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.has("the verdict is recorded; do not run this command again").has("gate result is 'FAIL'");
    assert_eq!(t.json(&handoff(C, 1))["state"], "DONE");
}

#[test]
fn a_report_must_carry_the_pass() {
    let t = changed("review-report");
    t.cmd(START, &[]).ok();
    let before = t.read(&handoff(C, 1));
    let done = "ticket done 001-fake --as SOLO --agent subagent:test-model --report receipts/review-01.md --note";
    for (text, why) in [
        ("PASS\n", "it names no place in the files"),
        ("| AC-1 | Not met | src/app/a.txt:1 |\n\nCritical: src/app/a.txt:1 wrong\n\nFAIL\n", "it has the line 'FAIL'; 1 row"),
        ("src/app/a.txt:1\n\nVerdict: NOT PASS\n", "its verdict is 'NOT PASS'"),
        ("src/app/a.txt:1\n\n> Verdict: PASS\n\nKết luận: không đạt\n", "its verdict is 'không đạt'"),
        ("- Critical: src/app/a.txt:1 wrong\n\nPASS\n", "1 Critical or Major finding(s) are open"),
        ("| AC-2 | Not met: rounding is missing | src/app/a.txt:1 |\n\nPASS\n", "1 row(s) or item(s) are open, the first in line 1"),
        ("Verdict: FAIL\n\n| CR-01 | Major | r | src/app/a.txt:1 | v2 | f |\n", "its verdict is 'FAIL'"),
    ] {
        t.write(&report(1), text);
        for line in [done, DONE] {
            t.cmd(line, &["PASS ok"]).refused("does not carry a pass").has(why);
            assert_eq!(t.read(&handoff(C, 1)), before, "{line}");
        }
    }
    // no verdict of its own: a doubt, not a refusal
    t.write(&report(1), "src/app/a.txt:1 holds what AC-1 asks for.\n");
    t.cmd(done, &["PASS ok"]).ok().has("WARN").has("has no verdict of its own");
}

#[test]
fn only_mode_solo_and_two_words() {
    let t = changed("review-args");
    t.cmd("review go 001-fake --as SOLO", &[]).refused("start or done");
    t.cmd("review start 001-fake --as LEAD", &[]).refused("--as SOLO");
    let t = tree("review-multi");
    t.card(C, NewCard::default());
    t.cmd("review start 001-fake --as LEAD", &[]).refused("mode multi each role does its own");
}

#[test]
fn a_baseline_without_a_test_says_so() {
    let base = |t: &Tree| t.cmd(BASELINE, &[]);
    let t = solo_tree("baseline-tests");
    let zones = NewCard { zones: &["src/app"], ..NewCard::default() };
    t.card(C, zones);
    base(&t).ok().has("WARN").has("no test yet: gate.tests is empty").has("OK: baseline.manifest written");
    let t = solo_tree("baseline-tests-file");
    t.card(C, zones);
    t.write("src/app/tests/test_ok.py", TEST_OK);
    base(&t).ok().lacks("no test yet");
}

#[test]
fn intake_after_the_baseline_asks_for_the_change() {
    let t = begun("intake-fresh");
    let r = t.cmd("intake 001-fake", &[]);
    r.ok().has("Next: make the change inside the zones; made already: correct the zones").has("Nothing is changed yet");
    t.write("src/app/a.txt", "v2");
    t.cmd("intake 001-fake", &[]).has("Next: review start 001-fake --as SOLO");
}
