//! test_cards_release.py: only --if-safe, LEAD only (mode team), every refusal leaves the project unchanged, a dry run
//! gives the same reasons, happy path, the approver's lines, the review waiver, OUTDATED closes.

use super::outscan::dir_link;
use crate::core::sha256_text;
use crate::testkit::*;

const RS: &str = "release 001-fake --if-safe --as LEAD";
const DRY: &str = "release 001-fake --if-safe --as LEAD --dry-run";
const WAIVE: &str = "owner 16/11 10:00: \"ok, release without review\" -> waives review";
const PAGE: &str = "docs/cards/001-fake/CARD.md";
const LOG: &str = "docs/cards/001-fake/log.md";
const BASE: &str = "docs/cards/001-fake/baseline.manifest";

#[track_caller]
fn refused_by(t: &Tree, cmd: &str, pattern: &str) -> Ran {
    let before = t.hash();
    let r = t.cmd(cmd, &[]);
    r.refused(pattern);
    assert_eq!(t.hash(), before, "a refusal writes nothing");
    r
}

#[track_caller]
fn refused(t: &Tree, pattern: &str) -> Ran {
    refused_by(t, RS, pattern)
}

#[track_caller]
fn safe(t: &Tree, extra: &str) -> Ran {
    let before = t.hash();
    let r = t.cmd(DRY, &[]);
    r.ok().has("DRY RUN: all checks pass").has(extra);
    assert_eq!(t.hash(), before, "a dry run writes nothing");
    r
}

fn ready(tag: &str) -> (Tree, String) {
    release_tree(tag, Ready::default())
}

/// H-02: a REVIEW ticket DONE at `digest`.
fn reviewed(t: &Tree, digest: &str, verdict: &str) {
    t.ticket(C, 2, "BUILD", "REVIEW", "REVIEW", "DONE", Hand { digest, verdict, ..Hand::default() });
}

fn gate(t: &Tree, digest: &str, result: &str) {
    t.receipt(C, digest, result, &["ps7"], true);
}

// ------------------------------------------------------------------ options and basic refusals

#[test]
fn options_cannot_skip_a_check() {
    let help = run_in(&["release", "--help"], None);
    let option = qlib::re::Re::new(r"--[a-z][a-z-]*", 0).unwrap();
    let usage = help.ok().out.split("\n\n").next().unwrap().to_owned();
    for m in option.find_iter(&usage) {
        assert!(["--if-safe", "--as", "--dry-run", "--root", "--help"].contains(&m.as_str()), "{}", m.as_str());
    }
    let (t, _) = ready("rel-flags");
    refused_by(&t, "release 001-fake --as LEAD", "no release without --if-safe");
    refused_by(&t, "release 001-fake --if-safe --as BUILD", "logged, not proven");
    for more in ["--force", "--skip-gate"] {
        refused_by(&t, &format!("{RS} {more}"), "unrecognized arguments");
    }
}

#[test]
fn review_state() {
    let (t, digest) = ready("rel-norev");
    t.ticket(C, 2, "BUILD", "REVIEW", "REVIEW", "ACCEPTED", Hand { digest: &digest, ..Hand::default() });
    refused(&t, "no REVIEW ticket DONE");
    refused(&release_tree("rel-ng", Ready { verdict: "NG", ..Ready::default() }).0, "verdict is 'FAIL'");
    let (t, _) = ready("rel-old");
    t.write(&format!("{Z2}/a.py"), "print(3)\n");
    gate(&t, &t.digest(C), "PASS");
    refused(&t, "files changed after review");
}

#[test]
fn gate_receipt() {
    refused(&release_tree("rel-nogate", Ready { gate: false, ..Ready::default() }).0, "gate receipt missing");
    let (t, digest) = ready("rel-stale");
    gate(&t, &"0".repeat(64), "PASS");
    refused(&t, "gate receipt OUTDATED");
    for result in ["FAIL", "PARTIAL"] {
        gate(&t, &digest, result);
        refused(&t, &format!("gate result is '{result}'"));
    }
    t.receipt(C, &digest, "PASS", &["ps7"], false);
    refused(&t, r"gate receipt has no python PASS for .*test_ok\.py");
}

#[test]
fn powershell_test_hosts_in_the_receipt() {
    // gate.hosts ps5 + ps7: a *.Tests.ps1 under paths.scripts with '#Requires -Version 7' needs a ps7 PASS only; the
    // same line in a test OUTSIDE paths.scripts still needs ps5
    let (t, _) = release_tree("rel-ps7only", Ready { gate: false, ..Ready::default() });
    t.set_cfg(|c| c["gate"]["hosts"] = json(r#"["ps5", "ps7"]"#));
    t.rules(C);
    let add = |file: String, hosts: &[&str]| {
        t.write(&file, "#Requires -Version 7\nexit 0\n");
        let digest = t.digest(C);
        reviewed(&t, &digest, "PASS");
        t.receipt(C, &digest, "PASS", hosts, true);
    };
    add(format!("{Z2}/tests/p.Tests.ps1"), &["ps7"]);
    safe(&t, "");
    add(format!("{Z1}/tests/x.Tests.ps1"), &["ps7"]);
    refused(&t, r"gate receipt has no ps5 PASS for .*tools/fake/tests/x\.Tests\.ps1");
    add(format!("{Z1}/tests/x.Tests.ps1"), &["ps5", "ps7"]);
    safe(&t, "");
}

#[test]
fn old_card_states_and_misnamed_ticket() {
    let (t, _) = ready("rel-closed");
    let page = t.read(PAGE);
    for (old, new) in [("MERGED", "RELEASED"), ("CLOSED", "CANCELLED")] {
        t.write(PAGE, &page.replace("state: BUILDING", &format!("state: {old}")));
        refused(&t, &format!("card is {new}"));
    }
    t.write(PAGE, &page);
    t.ticket(C, 3, "REVIEW", "BUILD", "FIXES", "SENT", Hand::default());
    std::fs::rename(t.p(&handoff(C, 3)), t.p("docs/cards/001-fake/handoff/H-3.json")).unwrap();
    refused(&t, r"handoff/H-3\.json is not a ticket name");
}

// ------------------------------------------------------------------ protected paths

#[test]
fn protected_paths() {
    for (zone, file, reason) in [
        (".github/workflows", "ci.yml", r"not in protected_paths: \.github/workflows/ci\.yml"),
        (".Claude/skills/x", "SKILL.md", r"not in protected_paths: \.Claude/skills/x/SKILL\.md"),
    ] {
        let t = tree("rel-prot");
        let zone = format!("2026-11/09_01-fake-task/out/{zone}");
        t.card(C, NewCard { zones: &[&zone], ..NewCard::default() });
        t.baseline(C, "");
        t.write(&format!("{zone}/{file}"), "x");
        t.write(&format!("{zone}/t/test_ok.py"), TEST_OK);
        let digest = t.digest(C);
        t.ticket(C, 1, "LEAD", "BUILD", "P1", "DONE", Hand::default());
        reviewed(&t, &digest, "PASS");
        gate(&t, &digest, "PASS");
        refused(&t, reason);
    }
    let not_listed = Ready { protected: &[], ..Ready::default() };
    refused(&release_tree("rel-notlisted", not_listed).0, r"not in protected_paths: scripts/process/a\.py");
    for line in [
        "2026-11-09 LEAD: scripts/process/ is the install target",
        "2026-11-09 owner has NOT approved \"install later\" for scripts/process/",
        "owner 09/11 09:40: \"ok, build and install it\" -> approves scripts/other/",
        "owner 09/11 09:40: \"ok, build and install it\" -> approves scripts/process/ but not yet",
        "owner 09/11 09:40: \"ok\" -> approves scripts/process/",
        "boss 09/11 09:40: \"ok, build and install it\" -> approves scripts/process/",
    ] {
        let (t, _) = release_tree("rel-line", Ready { decisions: &[line], ..Ready::default() });
        refused(&t, "no Decisions line with the owner's quoted sentence");
    }
    let curly = "owner 09/11 09:40: “duoc, cai dat di” → approves tools/fake/, scripts/process/";
    safe(&release_tree("rel-unicode", Ready { decisions: &[curly], ..Ready::default() }).0, "");
    let case = "owner 09/11 09:40: \"ok, go ahead\" -> approves SCRIPTS\\PROCESS\\";
    let r = Ready { protected: &["Scripts/Process/"], decisions: &[case], ..Ready::default() };
    safe(&release_tree("rel-case", r).0, "");
}

#[test]
fn protected_file_moved_out() {
    let (t, _) = release_tree("rel-moved", Ready { protected: &[], ..Ready::default() });
    t.remove(&format!("{Z2}/a.py"));
    std::fs::remove_dir_all(t.p(&format!("{Z2}/tests"))).unwrap();
    t.write("scripts/process/guard.py", "guard");
    t.write(BASE, &format!("{}  scripts/process/guard.py\n", sha256_text("guard")));
    t.write(&format!("{Z1}/guard.py"), "guard"); // out of scripts/process/ into tools/fake/
    t.write(&format!("{Z1}/tests/test_ok.py"), TEST_OK);
    let digest = t.digest(C);
    reviewed(&t, &digest, "PASS");
    gate(&t, &digest, "PASS");
    refused(&t, r"scripts/process/guard\.py \(removed\)");
}

#[test]
fn link_drift_open_ticket() {
    let (t, _) = ready("rel-junction");
    if dir_link(&t.p("kb"), &t.p(&format!("{Z1}/j"))) {
        // `Tree::hash` refuses links as the listing does, so only the answer is checked here
        t.cmd(RS, &[]).refused("junction / symlink");
    }
    let (t, _) = ready("rel-drift");
    t.write("tools/fake/sneaky.txt", "added by someone else");
    refused(&t, "live target changed since baseline");
    let (t, _) = ready("rel-open");
    t.ticket(C, 3, "REVIEW", "BUILD", "FIXES", "SENT", Hand::default());
    refused(&t, "H-03 is open with BUILD");
}

#[test]
fn dry_run_gives_the_same_reasons() {
    let (t, _) = release_tree("rel-same", Ready { protected: &[], gate: false, ..Ready::default() });
    let dry = refused_by(&t, DRY, "dry run, nothing written");
    assert_eq!(dry.reasons(), refused(&t, "").reasons());
    assert_eq!(dry.reasons().len(), 3, "{}", dry.out);
}

#[test]
fn happy_path() {
    let (t, digest) = ready("rel-happy");
    t.ticket(C, 3, "REVIEW", "LEAD", "RELEASE", "ACCEPTED", Hand::default());
    safe(&t, "release --if-safe 001-fake (DRY RUN)");
    t.cmd(RS, &[]).ok().has("install card 001-fake").has(&digest).has("  scripts/process/a.py");
    let short = &digest[..12];
    let page = Ran { exit: 0, out: t.read(PAGE) };
    page.matches("(?m)^state: RELEASED$").matches(&format!(
        "## State log\n- 09/11 09:00 DRAFT - LEAD\n- \\d\\d/\\d\\d \\d{{2}}:\\d{{2}} BUILDING → RELEASED — LEAD \
         \\(release --if-safe, manifest {short}; --as LEAD logged, not proven\\)\n\n## NEXT"
    ));
    let j = t.json(&handoff(C, 3));
    assert_eq!(j["state"], "DONE");
    assert_eq!(j["history"].as_array().unwrap().last().unwrap()["by"], "LEAD");
    let log = t.read(LOG);
    assert!(log.contains(&format!("LEAD · done: release --if-safe (--as LEAD) at {short}")), "{log}");
    assert!(!t.exists("scripts/process"), "nothing is copied in mode team");
    refused(&t, "card is RELEASED");
}

// ------------------------------------------------------------------ the review waiver

/// A card with a waiver: zone bundle_JP (no live target) and maybe `extra`; H-02 is a RELEASE ticket with LEAD.
fn waiver(decisions: &[&str], extra: &str, protected: &[&str], live: &str) -> (Tree, String) {
    let t = tree("rel-waive");
    if !live.is_empty() {
        std::fs::create_dir_all(t.p(live)).unwrap();
    }
    let zones = ["2026-11/09_01-fake-task/out/bundle_JP".to_owned(), format!("2026-11/09_01-fake-task/out/{extra}")];
    let used: Vec<&str> = zones.iter().map(String::as_str).take(if extra.is_empty() { 1 } else { 2 }).collect();
    t.card(C, NewCard { zones: &used, protected, decisions, ..NewCard::default() });
    t.baseline(C, "");
    t.write(&format!("{}/report.md", zones[0]), "deliverable");
    t.write(&format!("{}/tests/test_ok.py", zones[0]), TEST_OK);
    if !extra.is_empty() {
        t.write(&format!("{}/x.md", zones[1]), "x");
    }
    let digest = t.digest(C);
    t.ticket(C, 1, "LEAD", "BUILD", "P1", "DONE", Hand::default());
    t.ticket(C, 2, "BUILD", "LEAD", "RELEASE", "ACCEPTED", Hand::default());
    gate(&t, &digest, "PASS");
    (t, digest)
}

#[test]
fn review_waiver() {
    let (t, _) = waiver(&[WAIVE], "", &[], "");
    safe(&t, "review: waived by owner");
    t.cmd(RS, &[]).ok();
    Ran { exit: 0, out: t.read(PAGE) }
        .matches("(?m)^state: RELEASED$")
        .matches(r"(?m)^- .*RELEASED .*released without review \(waived by owner\)");
    Ran { exit: 0, out: t.read(LOG) }
        .matches(r"release --if-safe \(--as LEAD\) at \w+; released without review \(waived by owner\)");
    let j = t.json(&handoff(C, 2));
    assert_eq!(j["state"], "DONE");
    assert!(j["history"].as_array().unwrap().last().unwrap()["note"].as_str().unwrap().contains("waived by owner"));
    let curly = "owner 16/11 10:00: “khong can review” → waives review";
    safe(&waiver(&[curly], "", &[], "").0, "review: waived by owner");
    for line in [
        "owner 16/11 10:00: \"ok, release without review\" -> waives the review",
        "owner: \"ok, release without review\" -> waives review",
        "LEAD 16/11 10:00: \"ok, release without review\" -> waives review",
    ] {
        refused(&waiver(&[line], "", &[], "").0, "no REVIEW ticket DONE");
    }
}

#[test]
fn waiver_limits() {
    let install = "owner 16/11 10:00: \"ok, install it\" -> approves scripts/process/";
    let not = "review waiver not allowed: ";
    refused(
        &waiver(&[WAIVE, install], "scripts/process", &["scripts/process/"], "").0,
        &format!(r"{not}shared / protected or existing path changed \(scripts/process/x\.md\)"),
    );
    refused(
        &waiver(&[WAIVE], "docs/process/rules", &[], "").0,
        &format!(
            r"{not}(live target exists in the workspace \(docs/process|shared / protected or existing path changed \(docs/process/rules/x\.md)"
        ),
    );
    for (extra, live) in [
        ("projects/demo/core/src", "projects/demo"),
        ("tools/fake", "tools/fake"),
        ("lead/tasks", "lead"),
        ("docs/cards/002-other", ""),
        ("2026-11/09_02-deliv/in", ""),
    ] {
        let (t, _) = waiver(&[WAIVE], extra, &[], live);
        refused(&t, &format!(r"{not}live target exists in the workspace \(.*{extra}"));
    }
    safe(&waiver(&[WAIVE], "bundle_EN", &[], "").0, "review: waived by owner");

    // a recorded review is never overridden; a PASS at the current digest is used as usual
    let old = "1".repeat(64);
    for (at_old, verdict, shown) in [(false, "NG", "FAIL"), (true, "PASS", "PASS")] {
        let (t, digest) = waiver(&[WAIVE], "", &[], "");
        reviewed(&t, if at_old { &old } else { &digest }, verdict);
        t.ticket(C, 3, "REVIEW", "LEAD", "RELEASE", "ACCEPTED", Hand::default());
        refused(&t, &format!(r"{not}H-02 is a REVIEW ticket DONE \('{shown}'\)"));
    }
    let (t, digest) = waiver(&[WAIVE], "", &[], "");
    reviewed(&t, &digest, "PASS");
    t.ticket(C, 3, "REVIEW", "LEAD", "RELEASE", "ACCEPTED", Hand::default());
    t.cmd(RS, &[]).ok().lacks("waived");
    let page = t.read(PAGE);
    assert!(page.contains("\nstate: RELEASED\n") && !page.contains("waived by owner)"), "{page}");

    let (t, digest) = waiver(&[WAIVE], "", &[], "");
    gate(&t, &digest, "FAIL");
    refused(&t, "gate result is 'FAIL'");
    t.remove(&receipt(C));
    refused(&t, "gate receipt missing");
}

#[test]
fn waiver_and_held_review_ticket() {
    let at = ago(5);
    let sent = [at.as_str(), "BUILD", "SENT", "sent"];
    let step = |state: &'static str, note: &'static str| [at.as_str(), "REVIEW", state, note];
    // H-02 = a REVIEW ticket in `state` with this history
    let held = |steps: &[[&str; 4]], state: &str, decisions: &[&str]| {
        let (t, digest) = waiver(decisions, "", &[], "");
        t.ticket(C, 2, "BUILD", "REVIEW", "REVIEW", state, Hand { digest: &digest, steps, ..Hand::default() });
        t
    };
    let t = held(&[sent, step("ACCEPTED", "ok"), step("HOLD", "review waived by owner 16/11")], "HOLD", &[WAIVE]);
    t.cmd(RS, &[]).ok();
    let j = t.json(&handoff(C, 2));
    let last = j["history"].as_array().unwrap().last().unwrap();
    assert_eq!((&j["state"], &last["by"]), (&"DONE".into(), &"LEAD".into()));
    assert!(last["note"].as_str().unwrap().contains("waived by owner"));
    let waived = [sent, step("HOLD", "review waived by owner")];
    held(&waived, "HOLD", &[WAIVE])
        .run(&["intake", C])
        .has("Next: LEAD: release 001-fake --if-safe --as LEAD (review waived by owner)")
        .lacks("resolve the ON-HOLD");

    // an older REVIEW FAIL, then the latest REVIEW ticket ON-HOLD "review waived": the waiver holds
    let (t, digest) = waiver(&[WAIVE], "", &[], "");
    reviewed(&t, &"1".repeat(64), "NG");
    t.ticket(C, 3, "REVIEW", "BUILD", "FIXES", "DONE", Hand::default());
    t.ticket(C, 4, "BUILD", "REVIEW", "VERIFY", "HOLD", Hand { digest: &digest, steps: &waived, ..Hand::default() });
    safe(&t, "review: waived by owner");

    // the note must START with "review waived" and be the last history entry
    let open = r"H-02 is open with REVIEW \(ON-HOLD\)";
    for steps in [
        &[sent, step("HOLD", "NOT review waived yet")][..],
        &[sent, step("HOLD", "review waived"), step("ACCEPTED", "resumed"), step("HOLD", "waiting")],
        &[sent, step("HOLD", "waiting for the owner")],
    ] {
        refused(&held(steps, "HOLD", &[WAIVE]), open);
    }
    refused(&held(&waived, "HOLD", &[]), open);
    let accepted = held(&[sent, step("ACCEPTED", "review waived")], "ACCEPTED", &[WAIVE]);
    refused(&accepted, r"H-02 is open with REVIEW \(ACCEPTED\)");
}

// ------------------------------------------------------------------ OUTDATED closes

#[test]
fn outdated_close_is_no_review() {
    refused(&release_tree("rel-staleclose", Ready { verdict: "STALE", ..Ready::default() }).0, "no REVIEW ticket DONE");
    let (t, _) = waiver(&[WAIVE], "", &[], "");
    reviewed(&t, &"0".repeat(64), "STALE");
    safe(&t, "review: waived by owner");
}

#[test]
fn freeze_change_outdated_refreeze_release() {
    let (t, _) = ready("rel-refreeze");
    let send = "ticket send 001-fake --as LEAD --to REVIEW --phase VERIFY --freeze";
    t.cmd(send, &[]).ok();
    t.cmd("ticket accept 001-fake --as REVIEW", &[]).ok();
    t.write(&format!("{Z2}/a.py"), "print(59)\n");
    gate(&t, &t.digest(C), "PASS");
    t.cmd("ticket hold 001-fake --as REVIEW --note", &["STALE files changed"]).ok();
    refused_by(&t, DRY, "H-03 is open with REVIEW");
    t.cmd("ticket done 001-fake --as REVIEW --note", &["STALE zone changed after freeze"]).ok();
    refused_by(&t, DRY, "files changed after review").lacks("verdict is 'STALE'").lacks("verdict is 'OUTDATED'");
    t.cmd(send, &[]).ok();
    t.cmd("ticket accept 001-fake --as REVIEW", &[]).ok();
    t.write("docs/cards/001-fake/receipts/review-02.md", "src/x.py:1 fits.\nPASS after the second look\n");
    t.cmd("ticket done 001-fake --as REVIEW --report receipts/review-02.md --note", &["PASS refrozen"]).ok();
    t.cmd(RS, &[]).ok();
    assert!(t.read(PAGE).contains("\nstate: RELEASED\n"));
}
