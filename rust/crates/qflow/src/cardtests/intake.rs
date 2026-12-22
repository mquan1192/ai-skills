//! test_cards_intake.py: read-only, the same reasons as release --if-safe --dry-run, a suggested next step.

use crate::testkit::*;

const DRY: &str = "release 001-fake --if-safe --as LEAD --dry-run";

fn intake(t: &Tree) -> Ran {
    let before = t.hash();
    let r = t.run(&["intake", C]);
    assert_eq!(t.hash(), before, "intake writes nothing");
    r
}

#[test]
fn refusing_and_safe_card() {
    let (t, _) = release_tree("intake-refuse", Ready { protected: &[], verdict: "NG", ..Ready::default() });
    let r = intake(&t);
    r.ok()
        .has("Open ticket: none")
        .matches("last frozen .* MATCH")
        .has("Gate: PASS")
        .has("Protected changed: scripts/process/a.py (added): NOT in protected_paths")
        .has("Next: LEAD: send the FIX ticket to BUILD (ticket send --to BUILD --phase FIX)");
    assert_eq!(r.reasons(), t.cmd(DRY, &[]).reasons());
    assert!(r.reasons().len() >= 2, "{}", r.out);
    let (t, _) = release_tree("intake-safe", Ready::default());
    intake(&t).ok().has("Release dry-run: SAFE").has("Next: LEAD: release 001-fake --if-safe --as LEAD");
}

#[test]
fn early_and_unknown_card() {
    let t = tree("intake-early");
    t.card(C, NewCard::default());
    t.ticket(C, 1, "LEAD", "BUILD", "P1", "SENT", Hand::default());
    intake(&t).ok().has("Manifest: not available").has("Next: BUILD: manifest 001-fake --baseline");
    t.run(&["intake", "999-none"]).refused("not found");
}

#[test]
fn outdated_review_ticket() {
    // an open REVIEW ticket at an old digest: the next step is its OUTDATED close, and that close is no review result
    let send = "ticket send 001-fake --as LEAD --to REVIEW --phase VERIFY-FIX --freeze";
    let (t, _) = release_tree("intake-stale", Ready::default());
    t.cmd(send, &[]).ok();
    t.cmd("ticket accept 001-fake --as REVIEW", &[]).ok();
    t.write(&format!("{Z2}/a.py"), "print(61)\n");
    intake(&t).ok().matches(r"Next: REVIEW \(or LEAD\): H-03 is OUTDATED .* ticket done --note 'OUTDATED");
    t.cmd("ticket done 001-fake --as REVIEW --note STALE", &[]).ok();
    intake(&t)
        .ok()
        .has("Release dry-run: REFUSED")
        .has("files changed after review")
        .lacks("verdict is 'STALE'")
        .lacks("verdict is 'OUTDATED'");
    for hold in [false, true] {
        let (t, _) = release_tree("intake-out", Ready::default());
        t.cmd(send, &[]).ok();
        if hold {
            t.cmd("ticket hold 001-fake --as REVIEW --note waiting", &[]).ok();
        }
        t.write(&format!("{Z2}/a.py"), "print(65)\n");
        intake(&t).ok().has("Next: REVIEW (or LEAD): H-03 is OUTDATED");
    }
}
