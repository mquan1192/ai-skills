//! `q`: the one Q Kit command (03-commands.md § 1–2). Reads argv, picks the crate by the first word, calls its
//! `dispatch`, flushes `qlib::out`, exits. No logic of its own (04-crate-contracts.md § 3). Written by RS-04.
#![forbid(unsafe_code)]

use qlib::out;

type Dispatch = fn(&[String]) -> i32;

/// Group word -> crate. The group word is passed on to `dispatch` (RS-04 CHOICE-3).
const GROUPS: &[(&str, Dispatch, &str)] = &[
    ("hook", qhook::dispatch, "run a hook; no name = the router (reads the hook JSON on stdin)"),
    ("auto", qhook::dispatch, "router items on / off / status"),
    ("selftest", qhook::dispatch, "one router run in a temporary state folder"),
    ("doctor", qhook::dispatch, "check the Q Kit install"),
    ("core", qhook::dispatch, "q-core commands"),
    ("setup", qsetup::dispatch, "install, migrate, roll back"),
    ("flow", qflow::dispatch, "q-flow: cards, tickets, gate, release, tasks"),
    ("kb", qkb::dispatch, "q-kb: knowledge base index and search"),
    ("write", qwrite::dispatch, "q-write checks"),
    ("design", qdesign::dispatch, "q-design checks and renderers"),
    ("review", qreview::dispatch, "q-review tools"),
    ("code", qcode::dispatch, "q-code tools"),
    ("lab", qopt::dispatch, "q-lab (optional)"),
    ("video", qopt::dispatch, "q-video (optional)"),
    ("motion", qopt::dispatch, "q-motion (optional)"),
    ("research", qopt::dispatch, "q-research (optional)"),
];

fn help_text() -> String {
    let mut s = format!("q {} - Q Kit\n\nusage: q <group> <command> [options]\n\n", qlib::VERSION);
    for (w, _, d) in GROUPS {
        s.push_str(&format!("  {w:<10} {d}\n"));
    }
    s.push_str("  version    print the version\n  help       this list\n");
    s
}

fn run(argv: &[String]) -> i32 {
    let Some(first) = argv.first() else {
        // As `auto.py` without a command: the list on stderr, exit 2.
        out::err_text(&help_text());
        return 2;
    };
    match first.as_str() {
        "version" | "--version" => {
            out::line(&format!("q {}", qlib::VERSION));
            0
        }
        "help" | "--help" | "-h" => {
            out::text(&help_text());
            0
        }
        word => match GROUPS.iter().find(|(w, _, _)| *w == word) {
            Some((_, d, _)) => d(argv),
            None => qlib::err::finish(Err(qlib::err::QErr::usage(format!("q: unknown group '{word}' (q help)")))),
        },
    }
}

fn main() {
    let code = match qlib::args::os_args() {
        Ok(argv) => run(&argv),
        Err(e) => qlib::err::finish(Err(e)),
    };
    out::flush();
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn top_level_smoke() {
        let (o, _, c) = out::capture(|| run(&s(&["version"])));
        assert_eq!((o, c), (format!("q {}\n", qlib::VERSION), 0));
        let (_, e, c) = out::capture(|| run(&[]));
        assert!(e.contains("usage: q") && c == 2);
        // A refusal of a group is one line and exit 1 (04-crate-contracts § 3), whether the command is built or not.
        let (o, e, c) = out::capture(|| run(&s(&["flow", "no-such-command"])));
        assert!((o + &e).starts_with("REFUSED: ") && c == 1);
        let (_, _, c) = out::capture(|| run(&s(&["nogroup"])));
        assert_eq!(c, 2);
    }
}
