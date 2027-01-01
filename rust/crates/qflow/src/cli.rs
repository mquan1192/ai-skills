//! Port of plugins/q-flow/scripts/flow.py @c1575713fd86 and cardflow/cli.py.
//!
//! The one command line of the card flow: `q flow <command> [options]`. Every refusal is one line on stdout with exit
//! code 1, as in the Python program (hooks and skills read stdout). The project root is `--root`, else the current
//! folder upward; there is no script folder any more, so the third place Python looked in is gone.

use crate::core::{self, Project, message_of, out, refuse};
use crate::{board, gate, preload, release, review, steplog, ticket};
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::{Kind, QErr};
use std::path::Path;

type Run = fn(&Project, &Args) -> Result<i32, QErr>;

/// One command of this module: its options, its `--help` text and its function.
struct Command {
    name: &'static str,
    spec: Spec,
    help: &'static str,
    run: Run,
}

const HELP: Opt = Opt::flag("help").short('h');
const ROOT: Opt = Opt::value("root");
const AS: Opt = Opt::value("as");
const CARD: &[Pos] = &[Pos::optional("card")];

const COMMANDS: &[Command] = &[
    Command {
        name: "manifest",
        spec: Spec::new("q flow manifest", &[HELP, Opt::flag("baseline"), Opt::flag("keep-copy"), AS, ROOT], CARD)
            .no_abbrev(),
        help: include_str!("data/help/manifest.txt"),
        run: |p, a| ticket::manifest(p, pos(a, "card"), a.flag("baseline"), a.flag("keep-copy"), val(a, "as")),
    },
    Command {
        name: "checkpoint",
        spec: Spec::new(
            "q flow checkpoint",
            &[HELP, AS, Opt::value("done"), Opt::value("doing"), Opt::value("next"), Opt::value("check"), ROOT],
            CARD,
        )
        .no_abbrev(),
        help: include_str!("data/help/checkpoint.txt"),
        run: |p, a| {
            let texts = ["done", "doing", "next", "check"].map(|n| val(a, n));
            ticket::checkpoint(p, pos(a, "card"), val(a, "as"), texts)
        },
    },
    Command {
        name: "gate",
        spec: Spec::new("q flow gate", &[HELP, AS, Opt::value("hosts"), ROOT], CARD).no_abbrev(),
        help: include_str!("data/help/gate.txt"),
        run: |p, a| {
            let hosts = val(a, "hosts").split(',').map(qlib::text::strip).filter(|h| !h.is_empty());
            let hosts: Vec<String> = hosts.map(str::to_owned).collect();
            gate::gate(p, pos(a, "card"), val(a, "as"), if hosts.is_empty() { None } else { Some(&hosts) })
        },
    },
    Command {
        name: "ticket",
        spec: Spec::new(
            "q flow ticket",
            &[
                HELP,
                AS,
                Opt::value("to"),
                Opt::value("phase"),
                Opt::value("note"),
                Opt::value("agent"),
                Opt::value("session"),
                Opt::value("report"),
                Opt::flag("freeze"),
                Opt::value("session-map"), // tests only, not in --help
                ROOT,
            ],
            &[Pos::optional("action"), Pos::optional("card")],
        )
        .no_abbrev(),
        help: include_str!("data/help/ticket.txt"),
        run: |p, a| {
            ticket::ticket(
                p,
                pos(a, "action"),
                pos(a, "card"),
                &ticket::Opts {
                    as_: val(a, "as"),
                    to: val(a, "to"),
                    phase: val(a, "phase"),
                    note: val(a, "note"),
                    agent: val(a, "agent"),
                    session: val(a, "session"),
                    report: val(a, "report"),
                    freeze: a.flag("freeze"),
                    session_map: val(a, "session-map"),
                    joined: false,
                },
            )
        },
    },
    Command {
        name: "review",
        spec: Spec::new(
            "q flow review",
            &[HELP, AS, Opt::value("note"), Opt::value("agent"), Opt::value("report"), Opt::value("outside"), ROOT],
            &[Pos::optional("action"), Pos::optional("card")],
        )
        .no_abbrev(),
        help: include_str!("data/help/review.txt"),
        run: |p, a| {
            let o = review::Opts {
                as_: val(a, "as"),
                note: val(a, "note"),
                agent: val(a, "agent"),
                report: val(a, "report"),
                outside: val(a, "outside"),
            };
            review::review(p, pos(a, "action"), pos(a, "card"), &o)
        },
    },
    Command {
        name: "intake",
        spec: Spec::new("q flow intake", &[HELP, ROOT], CARD).no_abbrev(),
        help: include_str!("data/help/intake.txt"),
        run: |p, a| release::intake(p, pos(a, "card")),
    },
    Command {
        name: "release",
        spec: Spec::new("q flow release", &[HELP, Opt::flag("if-safe"), Opt::flag("dry-run"), AS, ROOT], CARD)
            .no_abbrev(),
        help: include_str!("data/help/release.txt"),
        run: |p, a| release::release(p, pos(a, "card"), val(a, "as"), a.flag("if-safe"), a.flag("dry-run")),
    },
    Command {
        name: "board",
        spec: Spec::new(
            "q flow board",
            &[HELP, Opt::value("session"), Opt::value("state"), Opt::value("result"), Opt::value("next"), ROOT],
            &[Pos::optional("action"), Pos::optional("task"), Pos::optional("part")],
        )
        .no_abbrev(),
        help: include_str!("data/help/board.txt"),
        run: |p, a| {
            // with an action: only "board part" (the plain board is in `main`)
            if pos(a, "action") != "part" {
                return refuse("board knows only 'part' (q flow board --help).");
            }
            let texts = ["session", "state", "result", "next"].map(|n| val(a, n));
            board::part(p, pos(a, "task"), pos(a, "part"), texts).map(|()| 0)
        },
    },
    Command {
        name: "stale",
        // --now yyyy-MM-ddTHH:mm: tests only, not in --help
        spec: Spec::new("q flow stale", &[HELP, Opt::value("now"), ROOT], &[]).no_abbrev(),
        help: include_str!("data/help/stale.txt"),
        run: |p, a| {
            let now = val(a, "now");
            let when = if now.is_empty() { Some(core::now()) } else { core::parse_at(now) };
            match when {
                Some(when) => board::stale(p, &when).map(|()| 0),
                None => refuse(format!("--now '{now}' is not yyyy-MM-ddTHH:mm.")),
            }
        },
    },
    Command {
        name: "preload",
        spec: Spec::new("q flow preload", &[HELP, ROOT], &[]).no_abbrev(),
        help: include_str!("data/help/preload.txt"),
        run: |p, _| preload::preload(p),
    },
    Command {
        name: "steplog",
        spec: Spec::new(
            "q flow steplog",
            &[
                HELP,
                Opt::value("task"),
                Opt::value("step"),
                AS,
                Opt::value("type"),
                Opt::value("model"),
                Opt::value("note"),
                Opt::value("result"),
                Opt::value("from"),
                Opt::value("to"),
                Opt::value("csv"),
                Opt::value("days").int(),
                Opt::flag("dry-run"),
                ROOT,
            ],
            &[Pos::optional("action"), Pos::optional("task")],
        )
        .no_abbrev(),
        help: include_str!("data/help/steplog.txt"),
        run: |p, a| {
            let word = pos(a, "task");
            steplog::steplog(
                p,
                &steplog::Opts {
                    action: pos(a, "action"),
                    task: if word.is_empty() { val(a, "task") } else { word },
                    step: val(a, "step"),
                    as_: val(a, "as"),
                    type_: val(a, "type"),
                    model: val(a, "model"),
                    note: val(a, "note"),
                    result: val(a, "result"),
                    from: val(a, "from"),
                    to: val(a, "to"),
                    csv: val(a, "csv"),
                    days: a.int("days"),
                    dry_run: a.flag("dry-run"),
                },
            )
        },
    },
];

/// The commands that have a module of their own (`lib.rs` routes them there), in the order of `--help`.
const MODULES: &[&str] =
    &["trash", "daily", "scope-check", "outscan", "skills", "plan-check", "raid-check", "task", "ci-check", "repo-check", "autonomy"];
const TOP_HELP: &str = include_str!("data/help/flow.txt");

fn val<'a>(a: &'a Args, name: &str) -> &'a str {
    a.value(name).unwrap_or("")
}

fn pos<'a>(a: &'a Args, name: &str) -> &'a str {
    a.pos(name).unwrap_or("")
}

/// argparse's `<prog>: <reason>` as the one-line refusal of q-flow.
fn bad_use(prog: &str, e: QErr) -> QErr {
    if e.kind != Kind::Usage {
        return e;
    }
    let why = e.msg.strip_prefix(prog).and_then(|m| m.strip_prefix(": ")).unwrap_or(&e.msg);
    // unknown words are found by the parser of `q flow` itself, after the one of the command
    let prog = if why.starts_with("unrecognized arguments") { "q flow" } else { prog };
    QErr::refused(format!("{why} ({prog} --help)"))
}

fn is_help(w: &String) -> bool {
    w == "-h" || w == "--help"
}

/// A refusal is a line on stdout; the exit code is the one of the error.
fn shown(r: Result<i32, QErr>) -> i32 {
    r.unwrap_or_else(|e| {
        out(message_of(&e));
        e.exit_code()
    })
}

/// `core::resolve_root`, with a warning when the search upward left a git worktree: the command then reads and writes the
/// files of the main checkout, not the ones next to the user. `--root` is a choice: no warning.
fn found_root(root: &str) -> Result<std::path::PathBuf, QErr> {
    let found = core::resolve_root(root)?;
    if root.is_empty()
        && let Some(tree) = core::worktree_below(&found, &qlib::fs::abspath(Path::new(".")))
    {
        core::warn(format!(
            "the current folder is in the git worktree '{}', but the project root is '{}': this command uses the files of \
             the project root (pass --root to choose).",
            tree.display(),
            found.display()
        ));
    }
    Ok(found)
}

fn command(c: &Command, argv: &[String]) -> Result<i32, QErr> {
    let a = match args::parse(&c.spec, argv).map_err(|e| bad_use(c.spec.prog, e)) {
        Ok(a) => a.filter(|a| !a.flag("help")),
        Err(e) if !argv.iter().any(is_help) => return Err(e),
        Err(_) => None,
    };
    let Some(a) = a else {
        qlib::out::text(c.help);
        return Ok(0);
    };
    let project = || Project::new(&found_root(val(&a, "root"))?);
    if c.name == "board" && pos(&a, "action").is_empty() {
        // errors are warnings only: the exit code is always 0
        if let Err(e) = project().and_then(|p| board::board(&p)) {
            core::warn(format!("board: {} (warning only)", message_of(&e)));
        }
        return Ok(0);
    }
    (c.run)(&project()?, &a)
}

fn flow(argv: &[String]) -> Result<i32, QErr> {
    if argv.first().is_some_and(is_help) {
        qlib::out::text(TOP_HELP);
        return Ok(0);
    }
    let Some(at) = argv.iter().position(|w| !w.starts_with('-')) else {
        if argv.is_empty() {
            qlib::out::text(TOP_HELP);
            return Ok(1);
        }
        return refuse(format!("unrecognized arguments: {} (q flow --help)", argv.join(" ")));
    };
    let name = argv.get(at).map_or("", String::as_str);
    match COMMANDS.iter().find(|c| c.name == name) {
        Some(c) if at == 0 => command(c, argv.get(1..).unwrap_or(&[])),
        Some(_) => {
            refuse(format!("unrecognized arguments: {} (q flow --help)", argv.get(..at).unwrap_or(&[]).join(" ")))
        }
        None => {
            let known: Vec<String> =
                COMMANDS.iter().map(|c| c.name).chain(MODULES.iter().copied()).map(|n| format!("'{n}'")).collect();
            refuse(format!(
                "argument <command>: invalid choice: {} (choose from {}) (q flow --help)",
                qlib::text::repr(name),
                known.join(", ")
            ))
        }
    }
}

/// `q flow …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    Ok(shown(flow(argv)))
}

/// `q flow trash|daily|scope-check|outscan|task|…`: takes `--root` out of `argv`, checks the project and calls
/// `f(the other words, root)`. With `-h` / `--help` the root is empty and nothing is checked: `f` prints its help.
/// An error of `f` is printed like every other refusal (stdout), with the exit code of the error.
pub fn run_module(argv: &[String], f: fn(&[String], &Path) -> Result<i32, QErr>) -> Result<i32, QErr> {
    let (mut rest, mut root) = (Vec::with_capacity(argv.len()), String::new());
    let mut words = argv.iter().peekable();
    while let Some(w) = words.next() {
        if w == "--root" && words.peek().is_some() {
            root = words.next().cloned().unwrap_or_default();
        } else if let Some(r) = w.strip_prefix("--root=") {
            root = r.to_owned();
        } else {
            rest.push(w.clone());
        }
    }
    if rest.iter().any(is_help) {
        return Ok(shown(f(&rest, Path::new(&root))));
    }
    let checked = found_root(&root).and_then(|r| Project::new(&r));
    Ok(shown(checked.and_then(|p| f(&rest, &p.root))))
}
