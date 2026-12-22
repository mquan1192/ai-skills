//! test_cards_checkpoint.py: turn holder only, LEAD only without an open ticket, append-only, one line.

use crate::testkit::*;

const LOG: &str = "docs/cards/001-fake/log.md";

fn point(t: &Tree, role: &str, done: &str) -> Ran {
    t.run(&["checkpoint", C, "--as", role, "--done", done, "--doing", "b", "--next", "c", "--check", "d"])
}

#[test]
fn checkpoint() {
    let t = tree("checkpoint");
    t.card(C, NewCard::default());
    let b0 = t.read(LOG);
    point(&t, "BUILD", "x").refused("");
    assert_eq!(t.read(LOG), b0, "no open ticket: BUILD is refused, log.md unchanged");
    point(&t, "LEAD", "card start").ok();
    let b1 = t.read(LOG);
    let new = Ran { exit: 0, out: b1.strip_prefix(&b0).unwrap().to_owned() };
    assert_eq!(new.out.lines().count(), 1);
    new.matches(r"^- \d\d/\d\d \d{2}:\d{2} LEAD · done: card start · doing: b · next: c · check: d\n$");

    t.ticket(C, 1, "LEAD", "BUILD", "P1", "ACCEPTED", Hand::default());
    for role in ["LEAD", "REVIEW"] {
        point(&t, role, "x").refused("");
        assert_eq!(t.read(LOG), b1, "{role}");
    }
    point(&t, "BUILD", "line one\nline two\r\nthree").ok();
    let b2 = t.read(LOG);
    let new = b2.strip_prefix(&b1).unwrap();
    assert_eq!(new.lines().count(), 1);
    assert!(new.contains("done: line one line two three "), "{new}");

    t.cmd("checkpoint 001-fake --as BUILD --done a --doing b --next c", &[]).refused("--check is required");
    point(&t, "BUILD", "   ").refused("");
    point(&t, "BOSS", "a").refused("not a role");
    let value = "Abcdefgh12345";
    point(&t, "BUILD", &format!("pass{} = \"{value}\"", "word")).refused("looks like a secret").lacks(value);
    assert_eq!(t.read(LOG), b2);

    // a log.md without the last newline still gets one clean line
    let cut = b2.trim_end_matches('\n');
    t.write(LOG, cut);
    point(&t, "BUILD", "z").ok();
    assert!(t.read(LOG).starts_with(&format!("{cut}\n- ")));
}
