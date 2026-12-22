//! test_cards_names.py: `to_name` maps the old script values to the new names.

use crate::core::{Name, to_name};

#[test]
fn table() {
    let kinds: &[(Name, &[(&str, &str)])] = &[
        (
            Name::CardState,
            &[
                ("DRAFT", "DRAFT"),
                ("READY", "READY"),
                ("BUILDING", "BUILDING"),
                ("CANDIDATE", "IN-REVIEW"),
                ("FIXES", "FIXING"),
                ("MERGED", "RELEASED"),
                ("CLOSED", "CANCELLED"),
            ],
        ),
        (
            Name::Phase,
            &[
                ("P1", "BUILD"),
                ("GATE", "TEST-GATE"),
                ("REVIEW", "REVIEW"),
                ("RELEASE", "RELEASE"),
                ("RETRO", "RETRO"),
                ("FIXES", "FIX"),
                ("VERIFY", "VERIFY-FIX"),
            ],
        ),
        (
            Name::TicketState,
            &[
                ("SENT", "SENT"),
                ("ACCEPTED", "ACCEPTED"),
                ("DONE", "DONE"),
                ("HOLD", "ON-HOLD"),
                ("TAKEOVER", "TAKEN-OVER"),
            ],
        ),
        (Name::Verdict, &[("PASS", "PASS"), ("NG", "FAIL"), ("FIXES_VERIFIED", "FIX-VERIFIED"), ("STALE", "OUTDATED")]),
        (Name::Receipt, &[("STALE", "OUTDATED"), ("PARTIAL", "PARTIAL")]),
    ];
    for (kind, pairs) in kinds {
        for (old, new) in *pairs {
            assert_eq!(to_name(*kind, old), *new, "{kind:?} old {old}");
            assert_eq!(to_name(*kind, &old.to_lowercase()).to_uppercase(), *new, "{kind:?} any case {old}");
            assert_eq!(to_name(*kind, new), *new, "{kind:?} new {new} -> itself");
        }
        assert_eq!(to_name(*kind, "NO-SUCH-VALUE"), "NO-SUCH-VALUE", "{kind:?}");
    }
    assert_eq!(to_name(Name::TicketState, "P1"), "P1");
    assert_eq!(to_name(Name::Receipt, "MERGED"), "MERGED");
}
