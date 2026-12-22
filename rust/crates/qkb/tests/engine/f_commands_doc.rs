//! `test_f_commands_doc.py`, the engine side: the command reference `skills/index/references/commands.md` and the
//! commands of `q kb` do not drift. The list of commands and options is read from `q kb --help`, never typed here.

use crate::support::q;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Every command has them; they are documented once at the top.
const COMMON: [&str; 3] = ["--format", "--max-chars", "--max-tokens"];
/// Before the command.
const GLOBAL: [&str; 2] = ["--root", "--version"];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn doc() -> String {
    let path = root().join("../../../plugins/q-kb/skills/index/references/commands.md");
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// Words of a text that look like `--option`, or like a command when `prefix` is empty.
fn words<'a>(text: &'a str, prefix: &str) -> BTreeSet<&'a str> {
    let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    text.split(|c: char| !word(c)).filter(|w| w.len() > prefix.len() && w.starts_with(prefix)).collect()
}

struct Command {
    options: BTreeSet<String>,
    actions: BTreeSet<String>,
}

fn help(args: &[&str]) -> String {
    let (code, stdout, stderr) = q(root(), &[args, &["--help"]].concat());
    assert_eq!(code, 0, "{args:?}: {stderr}");
    stdout
}

/// Commands, options and actions of `q kb`.
fn commands() -> BTreeMap<String, Command> {
    let list = help(&[]);
    let list = list.split_once("commands:\n").unwrap().1;
    let mut out = BTreeMap::new();
    for name in list.lines().map(|l| l.split_whitespace().next().unwrap()) {
        let text = help(&[name]);
        let options = |l: &str| words(l.split_whitespace().next()?, "--").first().map(|o| (*o).to_owned());
        let options: BTreeSet<String> = text.lines().filter(|l| l.starts_with("  --")).filter_map(options).collect();
        for common in COMMON {
            assert!(options.contains(common), "{name} lacks {common}");
        }
        let actions = text.lines().find_map(|l| l.strip_prefix("  action ")).unwrap_or("");
        let actions = words(actions, "").into_iter().filter(|w| *w != "or").map(str::to_owned).collect();
        let options = options.into_iter().filter(|o| !COMMON.contains(&o.as_str())).collect();
        out.insert(name.to_owned(), Command { options, actions });
    }
    out
}

/// Command -> `(words after it, row)` from the tables: rows whose first cell starts with a command in backticks.
fn rows(text: &str) -> BTreeMap<&str, Vec<(Vec<&str>, &str)>> {
    let mut out: BTreeMap<&str, Vec<(Vec<&str>, &str)>> = BTreeMap::new();
    for line in text.lines() {
        let Some(cell) = line.strip_prefix('|').and_then(|l| l.trim_start().strip_prefix('`')) else { continue };
        let mut found = cell.split_once('`').unwrap().0.split_whitespace();
        out.entry(found.next().unwrap()).or_default().push((found.collect(), line));
    }
    out
}

#[test]
fn same_commands() {
    let (text, commands) = (doc(), commands());
    assert!(commands.len() > 20);
    assert_eq!(rows(&text).into_keys().collect::<Vec<_>>(), commands.keys().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn documented_options_exist() {
    let (text, commands) = (doc(), commands());
    for (name, rows) in rows(&text) {
        for option in rows.iter().flat_map(|r| words(r.1, "--")) {
            let known = commands[name].options.contains(option) || COMMON.contains(&option);
            assert!(known, "{name}: documented option {option} is not in q kb");
        }
    }
}

#[test]
fn options_documented() {
    let text = doc();
    let rows = rows(&text);
    for (name, command) in commands() {
        let documented: BTreeSet<&str> = rows[name.as_str()].iter().flat_map(|r| words(r.1, "--")).collect();
        for option in command.options {
            assert!(documented.contains(option.as_str()), "{name}: option {option} is missing in commands.md");
        }
    }
}

#[test]
fn subcommands_both_ways() {
    let text = doc();
    let rows = rows(&text);
    let mut seen = 0;
    for (name, command) in commands() {
        let documented: BTreeSet<&str> = rows[name.as_str()].iter().flat_map(|r| words(r.1, "")).collect();
        for action in &command.actions {
            seen += 1;
            assert!(documented.contains(action.as_str()), "{name}: {action} is missing in commands.md");
        }
        // Placeholders such as <ID> or "<terms>" are not actions.
        let typed = rows[name.as_str()].iter().flat_map(|r| &r.0).filter(|w| !w.starts_with(['<', '"', '[']));
        for word in typed {
            assert!(command.actions.contains(*word), "{name}: documented sub-command {word} is not in q kb");
        }
    }
    assert_eq!(seen, 7);
}

#[test]
fn common_and_global_options() {
    let text = doc();
    let head = words(text.split("\n## ").next().unwrap(), "--");
    for option in COMMON.iter().chain(&GLOBAL) {
        assert!(head.contains(option), "option {option} is not documented at the top of commands.md");
    }
    let general = help(&[]);
    let general = general.split_once("commands:\n").unwrap().0.lines().filter(|l| l.starts_with("  --"));
    let general: BTreeSet<&str> = general.flat_map(|l| words(l, "--")).collect();
    assert_eq!(general, BTreeSet::from(GLOBAL));
}

#[test]
fn red_proof_detects_drift() {
    let text = doc();
    let fake = text.replace("| `doctor` |", "| `doctorx` |").replacen("`--dry-run`", "`--dry-runx`", 1);
    let (rows, commands) = (rows(&fake), commands());
    assert_ne!(rows.keys().copied().collect::<Vec<_>>(), commands.keys().map(String::as_str).collect::<Vec<_>>());
    let bad = rows["init"].iter().flat_map(|r| words(r.1, "--"));
    let bad: Vec<&str> = bad.filter(|o| !commands["init"].options.contains(*o) && !COMMON.contains(o)).collect();
    assert_eq!(bad, ["--dry-runx"]);
}
