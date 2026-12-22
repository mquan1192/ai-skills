//! test_cards_stale.py: SENT > 30 min, ACCEPTED with no zone change > 3 h, closed cards skipped, read-only.

use crate::testkit::*;
use qlib::time::{from_timestamp, parse_at};
use std::time::{Duration, UNIX_EPOCH};

const NOW: &str = "2026-11-09T15:00";

/// A card with one ticket in `state` since `age` minutes and one zone file changed `file_age` minutes ago.
fn mk(t: &Tree, card: &str, card_state: &str, state: &str, age: u32, file_age: u32, to: &str) {
    let zone = format!("2026-11/09_01-fake-task/out/tools/{card}");
    t.card(card, NewCard { zones: &[&zone], state: card_state, ..NewCard::default() });
    let before = |min: u32| parse_at(NOW).unwrap().timestamp() - f64::from(min) * 60.0;
    let at = crate::core::now_text(&from_timestamp(before(age)));
    let steps = [[at.as_str(), "LEAD", "SENT", "go"], [at.as_str(), to, state, "ok"]];
    let steps = if state == "SENT" { &steps[..1] } else { &steps[..] };
    t.ticket(card, 1, "LEAD", to, "P1", state, Hand { steps, ..Hand::default() });
    let file = format!("{zone}/work.txt");
    t.write(&file, "w");
    let f = std::fs::File::options().write(true).open(t.p(&file)).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs_f64(before(file_age))).unwrap();
}

#[test]
fn stale() {
    let t = tree("stale");
    mk(&t, "001-sent29", "BUILDING", "SENT", 29, 600, "BUILD");
    mk(&t, "002-sent31", "BUILDING", "SENT", 31, 600, "BUILD");
    mk(&t, "003-acc-quiet", "BUILDING", "ACCEPTED", 240, 240, "BUILD");
    mk(&t, "004-acc-busy", "BUILDING", "ACCEPTED", 240, 60, "BUILD");
    mk(&t, "005-merged", "MERGED", "SENT", 120, 600, "BUILD");
    mk(&t, "006-closed", "CLOSED", "ACCEPTED", 600, 600, "BUILD");
    mk(&t, "007-acc-new", "BUILDING", "ACCEPTED", 179, 600, "BUILD");
    mk(&t, "008-takeover", "BUILDING", "TAKEOVER", 200, 200, "REVIEW");
    mk(&t, "009-hold", "BUILDING", "HOLD", 600, 600, "BUILD");
    let before = t.hash();
    let r = t.run(&["stale", "--now", NOW]);
    r.ok()
        .has("STALE 002-sent31 H-01 SENT BUILD")
        .has("STALE 003-acc-quiet H-01 ACCEPTED BUILD")
        .has("STALE 008-takeover H-01 TAKEN-OVER REVIEW")
        .has("time base: local clock");
    for quiet in ["001-sent29", "004-acc-busy", "005-merged", "006-closed", "007-acc-new", "009-hold"] {
        r.lacks(quiet);
    }
    assert_eq!(t.hash(), before, "stale writes nothing");
    tree("stale-empty").run(&["stale", "--now", NOW]).ok().has("nothing stale");
    t.run(&["stale", "--now", "09/11/2026"]).refused("--now");
}
