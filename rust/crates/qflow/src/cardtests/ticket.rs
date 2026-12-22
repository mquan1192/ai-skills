//! test_cards_ticket.py: send / accept / done / hold / takeover, one open ticket, the bell, freeze, REVIEW verdict and
//! OUTDATED closes, readable names, refusals. Plus: two processes that send at the same moment make one ticket.

use crate::testkit::*;
use qlib::pyjson::Value;
use std::process::Command;

const A: &str = "2026-11/09_01-fake-task/out/tools/fake/a.py";

/// An id with the form of a session id, put together at run time.
fn session_id() -> String {
    format!("local{}{}", "_", "0a1b2c3d-1111-4222-8333-444455556666")
}

fn last<'a>(j: &'a Value, key: &str) -> &'a str {
    j["history"].as_array().unwrap().last().unwrap()[key].as_str().unwrap()
}

fn steps(j: &Value) -> usize {
    j["history"].as_array().unwrap().len()
}

#[test]
fn full_cycle() {
    let t = tree("ticket");
    t.card(C, NewCard::default());
    t.write(A, "print(1)\n");
    let (h1, h2, h3, h4) = (handoff(C, 1), handoff(C, 2), handoff(C, 3), handoff(C, 4));
    t.cmd("ticket send 001-fake --as BUILD --to REVIEW --phase P1", &[]).refused("");
    assert!(!t.exists(&h1), "the first ticket is sent by LEAD");
    // the local session map: the id of the receiver is printed, never stored
    let id = session_id();
    let map = t.top.0.join("sessions.json");
    wf(&map, &format!(r#"{{"BUILD": {{"title": "Dev-H", "id": "{id}"}}, "LEAD": {{"title": "Lead-0", "id": "x"}}}}"#));
    let map = map.to_string_lossy();
    let more = ["--note", "start P1", "--agent", "Claude Opus high", "--session-map", &map];
    let r = t.cmd("ticket send 001-fake --as LEAD --to BUILD --phase P1", &more);
    r.ok().has(&id).matches(
        "(?m)^\\[TICKET 001-fake H-01\\] LEAD → BUILD · BUILD\nCard: docs/cards/001-fake/CARD.md \\(Takeover\\)\n\
         Ticket: docs/cards/001-fake/handoff/H-01.json · manifest —\n\
         Sent \\d\\d/\\d\\d \\d{2}:\\d{2} by Lead-0\n\n",
    );
    let text = t.read(&h1);
    assert!(!text.contains(&id[..6]));
    assert!(text.contains("    { \"at\": \""), "one history entry a line: {text}");
    let j = t.json(&h1);
    let keys: Vec<_> = j.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["card", "n", "from", "to", "phase", "manifest_digest", "state", "agent", "history"]);
    assert_eq!((&j["state"], &j["n"], steps(&j)), (&"SENT".into(), &1.into(), 1));
    t.cmd("ticket send 001-fake --as LEAD --to REVIEW --phase REVIEW", &[]).refused("");
    assert!(!t.exists(&h2), "SENT counts as open");
    for args in ["accept 001-fake --as LEAD", "done 001-fake --as BUILD", "hold 001-fake --as LEAD --note pause"] {
        t.cmd(&format!("ticket {args}"), &[]).refused("");
        assert_eq!(t.read(&h1), text, "{args}");
    }
    t.cmd("ticket accept 001-fake --as BUILD --note ok", &[]).ok();
    let j = t.json(&h1);
    assert_eq!((&j["state"], steps(&j)), (&"ACCEPTED".into(), 2));
    assert_eq!((&j["history"][0]["note"], &j["history"][0]["by"]), (&"start P1".into(), &"LEAD".into()));
    t.cmd("ticket accept 001-fake --as BUILD", &[]).refused("");
    t.cmd("ticket send 001-fake --as BUILD --to REVIEW --phase REVIEW", &[]).refused("");
    t.cmd("manifest 001-fake --baseline --as BUILD", &[]).ok();
    t.cmd("ticket done 001-fake --as BUILD --note", &["P1 done"]).ok();
    assert_eq!(t.json(&h1)["state"], "DONE");
    t.cmd("ticket done 001-fake --as BUILD", &[]).refused("no open ticket").has("ticket send 001-fake --as LEAD");
    t.cmd("ticket send 001-fake --as REVIEW --to BUILD --phase FIXES", &[]).refused("not REVIEW's turn");
    let r = t.cmd("ticket send 001-fake --as BUILD --to REVIEW --phase review --session Dev-H", &[]);
    let digest = t.digest(C);
    r.ok().has(&format!("manifest {}", &digest[..12])).has("paste the 4 bell lines");
    let j = t.json(&h2);
    assert_eq!((&j["manifest_digest"], &j["phase"]), (&digest.as_str().into(), &"REVIEW".into()));
    let lines = j["manifest"].as_array().unwrap();
    assert_eq!(lines.len(), 1);
    Ran { exit: 0, out: lines[0].as_str().unwrap().into() }.matches(r"^[0-9a-f]{64}  tools/fake/a\.py$");

    // REVIEW: a verdict is required, at the frozen digest only
    t.cmd("ticket accept 001-fake --as REVIEW", &[]).ok();
    let before = t.read(&h2);
    let review = |note: &str| t.cmd("ticket done 001-fake --as REVIEW --note", &[note]);
    review("looks good").refused("PASS, FAIL or FIX-VERIFIED");
    review("pass").refused("PASS, FAIL or FIX-VERIFIED");
    t.write(A, "print(2)\n");
    review("PASS").refused("OUTDATED");
    assert_eq!(t.read(&h2), before);
    t.write(A, "print(1)\n");
    review("NG 2 findings").ok();
    assert_eq!(t.json(&h2)["state"], "DONE");

    // FIX ticket by the last receiver, takeover, hold, never overwrite
    t.cmd("ticket send 001-fake --as REVIEW --to BUILD --phase FIXES --note", &["see qa report"]).ok();
    t.cmd("ticket takeover 001-fake --as BUILD", &[]).refused("--session");
    t.cmd("ticket takeover 001-fake --as BUILD --session Dev-X", &[]).ok();
    assert_eq!(t.json(&h3)["state"], "TAKEN-OVER");
    let log = t.read("docs/cards/001-fake/log.md");
    assert!(log.contains(&format!("Dev-X as BUILD took over 001-fake at {digest}")), "{log}");
    t.cmd("ticket hold 001-fake --as BUILD", &[]).refused("--note");
    t.cmd("ticket hold 001-fake --as BUILD --note", &["waiting for LEAD"]).ok();
    assert_eq!(t.json(&h3)["state"], "ON-HOLD");
    t.cmd("ticket send 001-fake --as LEAD --to OPS --phase GATE", &[]).refused("");
    assert!(!t.exists(&h4), "ON-HOLD counts as open");
    t.cmd("ticket accept 001-fake --as BUILD", &[]).ok();
    t.cmd("ticket done 001-fake --as BUILD --note fixed", &[]).ok();
    let j = t.json(&h3);
    assert_eq!((steps(&j), &j["state"]), (5, &"DONE".into()));
    assert_eq!(j["history"][0]["note"], "see qa report");
    std::fs::create_dir(t.p(&h4)).unwrap(); // something already has the next name
    assert_eq!(t.cmd("ticket send 001-fake --as LEAD --to REVIEW --phase VERIFY", &[]).exit, 1);
    assert!(t.p(&h4).is_dir(), "nothing overwritten");
}

#[test]
fn guards() {
    let t = tree("ticket2");
    let send = |card: &str, more: &[&str]| t.cmd(&format!("ticket send {card} --as LEAD --to BUILD --phase P1"), more);
    let card = "002-other";
    t.card(card, NewCard::default());
    send(card, &["--note", &format!("ring {}", session_id())]).refused("session ID");
    assert!(!t.exists(&handoff(card, 1)));
    t.cmd("ticket send 002-other --as LEAD --to BUILD --phase P9", &[]).refused("--phase");
    send("009-missing", &[]).refused("not found");
    t.cmd("ticket fly 002-other --as LEAD", &[]).refused("action must be one of");
    let broken = r#"{ "card": "002-other", "n": 1, "#;
    t.write(&handoff(card, 1), broken);
    t.cmd("ticket accept 002-other --as BUILD", &[]).refused("malformed");
    assert_eq!(t.read(&handoff(card, 1)), broken);

    t.card("003-misnamed", NewCard::default());
    t.ticket("003-misnamed", 3, "LEAD", "BUILD", "P1", "SENT", Hand::default());
    std::fs::rename(t.p(&handoff("003-misnamed", 3)), t.p("docs/cards/003-misnamed/handoff/H-3.json")).unwrap();
    send("003-misnamed", &[]).refused(r"H-3\.json is not a ticket name");
    assert_eq!(files_under(&t.p("docs/cards/003-misnamed/handoff")), ["H-3.json"]);
    t.card("004-stray", NewCard::default());
    t.write("docs/cards/004-stray/handoff/notes.txt", "x");
    send("004-stray", &[]).refused(r"notes\.txt is not a ticket name");
    t.card("005-dup", NewCard::default());
    t.ticket("005-dup", 1, "LEAD", "BUILD", "P1", "DONE", Hand::default());
    std::fs::copy(t.p(&handoff("005-dup", 1)), t.p("docs/cards/005-dup/handoff/H-001.json")).unwrap();
    send("005-dup", &[]).refused("two tickets with n=1");

    let value = "Hn4tR8wQ2zL";
    send(card, &["--note", &format!("to{}: {value}", "ken")]).refused("looks like a secret").lacks(value);
    let kb = t.p("kb").to_string_lossy().into_owned();
    run_in(&["ticket", "send", card, "--as", "LEAD", "--to", "BUILD", "--phase", "P1", "--root", &kb], None)
        .refused("not a project root");
    t.ticket(card, 1, "LEAD", "BUILD", "P1", "SENT", Hand::default());
    t.ticket(card, 2, "LEAD", "REVIEW", "P1", "SENT", Hand::default());
    t.cmd("ticket accept 002-other --as BUILD", &[]).refused("2 open tickets");
}

#[test]
fn outdated_close() {
    let t = tree("ticket-stale");
    let card = "006-stale";
    t.card(card, NewCard::default());
    t.write(A, "print(1)\n");
    let tk = |action: &str, more: &[&str]| t.cmd(&format!("ticket {}", action.replace('@', card)), more);
    let freeze = "send @ --as LEAD --to REVIEW --phase REVIEW --freeze";
    tk("send @ --as LEAD --to BUILD --phase P1", &[]).ok();
    tk("accept @ --as BUILD", &[]).ok();
    t.cmd("manifest 006-stale --baseline --as BUILD", &[]).ok();
    tk("done @ --as BUILD --note built", &[]).ok();
    tk(freeze, &[]).ok();
    let d1 = t.digest(card);
    assert_eq!(t.json(&handoff(card, 2))["manifest_digest"], d1);
    tk("accept @ --as REVIEW", &[]).ok();
    let before = t.read(&handoff(card, 2));
    tk("done @ --as REVIEW --note", &["STALE nothing changed"]).refused("is not OUTDATED");
    assert_eq!(t.read(&handoff(card, 2)), before);
    t.write(A, "print(2)\n");
    let d2 = t.digest(card);
    tk("hold @ --as REVIEW --note", &["files changed after the freeze"]).ok();
    tk(freeze, &[]).refused("");
    assert!(!t.exists(&handoff(card, 3)));
    tk("accept @ --as REVIEW", &[]).ok();
    tk("done @ --as REVIEW --note PASS", &[]).refused("close it with --note 'OUTDATED");
    tk("done @ --as BUILD --note STALE", &[]).refused("only the receiver");
    tk("hold @ --as REVIEW --note", &["waiting for LEAD"]).ok();
    tk("done @ --as REVIEW --note", &["STALE zone changed"]).ok().has("no verdict");
    let tag = format!("closed OUTDATED at {} (current {})", &d1[..12], &d2[..12]);
    let j = t.json(&handoff(card, 2));
    assert_eq!(j["state"], "DONE");
    assert!(last(&j, "note").starts_with("OUTDATED zone changed") && last(&j, "note").contains(&tag), "{j}");
    assert!(t.read("docs/cards/006-stale/log.md").contains(&format!("REVIEW H-02 {tag} (no verdict)")));
    tk(freeze, &[]).ok();
    assert_eq!(t.json(&handoff(card, 3))["manifest_digest"], d2);
    t.write(A, "print(3)\n");
    tk("done @ --as LEAD --note", &["STALE REVIEW gone"]).ok();
    let j = t.json(&handoff(card, 3));
    assert_eq!((&j["state"], last(&j, "by")), (&"DONE".into(), "LEAD"));
    tk(freeze, &[]).ok();
    tk("done @ --as LEAD --note PASS", &[]).refused("only the receiver");
    tk("done @ --as LEAD --note STALE", &[]).refused("is not OUTDATED");
}

#[test]
fn readable_names() {
    let t = tree("ticket-names");
    let card = "008-names";
    t.card(card, NewCard::default());
    t.write(A, "print(1)\n");
    let tk = |action: &str, more: &[&str]| t.cmd(&format!("ticket {}", action.replace('@', card)), more);
    let old = [["2026-01-05T09:00", "LEAD", "SENT", "start"], ["2026-01-05T09:10", "BUILD", "HOLD", "wait for LEAD"]];
    t.ticket(card, 1, "LEAD", "BUILD", "P1", "HOLD", Hand { steps: &old, ..Hand::default() });
    t.cmd("manifest 008-names --baseline --as BUILD", &[]).ok();
    tk("accept @ --as BUILD", &[]).ok().has("ON-HOLD");
    let j = t.json(&handoff(card, 1));
    assert_eq!((&j["state"], &j["phase"], steps(&j)), (&"ACCEPTED".into(), &"P1".into(), 3));
    assert_eq!(j["history"][1]["state"], "HOLD", "old lines stay as written");
    tk("done @ --as BUILD --note built", &[]).ok();
    tk("send @ --as BUILD --to REVIEW --phase VERIFY", &[]).ok();
    assert_eq!(t.json(&handoff(card, 2))["phase"], "VERIFY-FIX");
    tk("accept @ --as REVIEW", &[]).ok();
    tk("done @ --as REVIEW --note", &["NG 2 findings"]).ok();
    assert_eq!(last(&t.json(&handoff(card, 2)), "note"), "FAIL 2 findings");
    tk("send @ --as REVIEW --to BUILD --phase NOPE", &[])
        .refused("BUILD, TEST-GATE, REVIEW, FIX, VERIFY-FIX, RELEASE, RETRO");
    tk("send @ --as REVIEW --to BUILD --phase fix", &[]).ok();
    assert_eq!(t.json(&handoff(card, 3))["phase"], "FIX");
    tk("accept @ --as BUILD", &[]).ok();
    tk("done @ --as BUILD --note fixed", &[]).ok();
    tk("send @ --as BUILD --to REVIEW --phase VERIFY-FIX", &[]).ok();
    tk("accept @ --as REVIEW", &[]).ok();
    tk("done @ --as REVIEW --report receipts/review-01.md --note", &["FIX-VERIFIED all closed"]).ok();
    assert_eq!(last(&t.json(&handoff(card, 4)), "note"), "FIX-VERIFIED all closed");
    let text = t.read(&handoff(card, 4));
    assert!(["\"NG", "\"FIXES_VERIFIED", "\"STALE"].iter().all(|old| !text.contains(old)), "{text}");
}

const RACE: &str = "QFLOW_TEST_RACE_ROOT";

/// The child of `two_processes_send_one_ticket`; does nothing in a usual run. It waits for the start file, so that
/// all children send at the same moment, and gives the exit code of the command as its own.
#[test]
fn race_child() {
    let Some(root) = std::env::var_os(RACE) else { return };
    let root = std::path::PathBuf::from(root);
    wf(&root.join(format!("kb/ready-{}", std::process::id())), "");
    while !root.join("kb/go").exists() {
        std::thread::yield_now();
    }
    let r = root.to_string_lossy();
    let sent = run_in(&["ticket", "send", C, "--as", "LEAD", "--to", "BUILD", "--phase", "P1", "--root", &r], None);
    std::process::exit(if sent.exit == 0 { 10 } else { 11 });
}

#[test]
fn two_processes_send_one_ticket() {
    for round in 0..5 {
        let t = tree("ticket-race");
        t.card(C, NewCard::default());
        let mut children: Vec<_> = (0..4)
            .map(|_| {
                Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "cardtests::ticket::race_child", "--nocapture"])
                    .env(RACE, &t.w)
                    .stdout(std::process::Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        let start = std::time::Instant::now();
        while files_under(&t.p("kb")).len() < children.len() {
            assert!(start.elapsed().as_secs() < 60, "a child did not start");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        t.write("kb/go", "");
        let codes: Vec<_> = children.iter_mut().map(|c| c.wait().unwrap().code()).collect();
        assert_eq!(codes.iter().filter(|c| **c == Some(10)).count(), 1, "round {round}: {codes:?}");
        assert!(codes.iter().all(|c| matches!(c, Some(10 | 11))), "round {round}: {codes:?}");
        assert_eq!(files_under(&t.p("docs/cards/001-fake/handoff")), ["H-01.json"], "round {round}");
        assert_eq!(steps(&t.json(&handoff(C, 1))), 1);
    }
}
