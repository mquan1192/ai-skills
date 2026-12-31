//! tests/test_scope.py: files changed since the card started that lie outside its zones. The demo card is `001-demo`
//! with the zone `src/demo`; the whole project is older than the start point.

use super::outscan::dir_link;
use crate::scope::{parse_since, statics};
use crate::testkit::{Ran, Tree, json, rf, solo_tree, wf};
use qlib::hash::sha256_hex;
use qlib::pyjson::Value;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

const CARD: &str = "001-demo";
const BASE: &str = "docs/cards/001-demo/baseline.manifest";
const START: u64 = 3600;
const OLD: u64 = 86400;

struct Case(Tree);

fn ago(seconds: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(seconds)
}

impl Case {
    fn new() -> Case {
        let c = Case(solo_tree("scope"));
        std::fs::create_dir_all(c.0.p("src/demo")).unwrap();
        c.0.write(
            "docs/cards/001-demo/CARD.md",
            "---\ncard: 001-demo\ntitle: fake card\nzones: [src/demo]   # comment\nstate: BUILDING\nrisk_class: low\n\
             protected_paths: []\n---\n\n# fake card\n\n## Decisions\n",
        );
        c.0.write(BASE, "");
        for rel in ["docs/demo-old.md", "docs/process/demo-keep.md", "src/demo-keep.py"] {
            c.0.write(rel, "old");
        }
        c.age();
        c
    }
    /// The project was made before the card started.
    fn age(&self) {
        for f in crate::core::path_list_under(&self.0.w, &[]).unwrap() {
            touch(&f.full, OLD);
        }
        touch(&self.0.p(BASE), START);
    }
    fn put(&self, rel: &str) {
        self.0.write(rel, "x");
    }
    fn put_at(&self, rel: &str, seconds_ago: u64) {
        self.put(rel);
        touch(&self.0.p(rel), seconds_ago);
    }
    fn baseline(&self, entries: &[(&str, &str)]) {
        let lines: Vec<String> = entries.iter().map(|(t, p)| format!("{}  {p}\n", sha256_hex(t.as_bytes()))).collect();
        self.0.write(BASE, &lines.concat());
        touch(&self.0.p(BASE), START);
    }
    fn go(&self, args: &[&str]) -> Ran {
        self.0.run(&[&["scope-check"], args].concat())
    }
    fn at(&self, rel: &str) -> String {
        self.0.p(rel).to_string_lossy().into_owned()
    }
    /// Exit code and the paths of one run.
    fn check(&self) -> (i32, Vec<String>) {
        let r = self.go(&[CARD]);
        (r.exit, outside(&r))
    }
}

fn touch(path: &Path, seconds_ago: u64) {
    File::options().write(true).open(path).unwrap().set_modified(ago(seconds_ago)).unwrap();
}

fn outside(r: &Ran) -> Vec<String> {
    r.out.lines().filter_map(|l| l.strip_prefix("OUTSIDE ")).map(|l| l.split(' ').next().unwrap().to_owned()).collect()
}

fn since(seconds_ago: u64) -> String {
    let t = ago(seconds_ago).duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs_f64();
    qlib::time::from_timestamp(t).strftime("%Y-%m-%dT%H:%M").unwrap()
}

fn clean() -> (i32, Vec<String>) {
    (0, Vec::new())
}

fn found(paths: &[&str]) -> (i32, Vec<String>) {
    (1, paths.iter().map(|p| (*p).to_owned()).collect())
}

#[test]
fn patterns_compile() {
    assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
}

#[test]
fn clean_when_only_zone_files_changed() {
    let c = Case::new();
    c.put("src/demo/demo-new.py");
    let r = c.go(&[CARD]);
    r.ok().matches(
        r"^scope-check 001-demo: files changed since \d{4}-\d\d-\d\d \d\d[:]\d\d \(baseline.manifest time\) outside the zones
  allowed: src/demo, docs/cards/001-demo
OK: no file changed outside the zones.
$",
    );
}

#[test]
fn file_outside_zone_is_listed_and_exit_1() {
    let c = Case::new();
    c.put("src/demo/demo-new.py");
    c.put("docs/demo-new.md");
    let r = c.go(&[CARD]);
    assert_eq!((r.exit, outside(&r)), found(&["docs/demo-new.md"]));
    r.matches(r"\nOUTSIDE docs/demo-new.md changed \d\d/\d\d \d\d[:]\d\d\n");
    r.has("FOUND: 1 file(s) outside the zones - check each one (yours by mistake, or another session's work).\n");
}

#[test]
fn what_is_allowed() {
    let c = Case::new();
    c.put_at("docs/demo-untouched.md", OLD);
    c.put("SRC/Demo/demo-case.py");
    c.put("docs/cards/001-demo/log.md");
    c.put("node_modules/demo-pkg/index.js");
    c.put(".git/demo-head");
    c.put(".workflow/trash/20260310/demo-gone.txt");
    c.put(".workflow/log/demo-step.jsonl");
    assert_eq!(c.check(), clean());
    c.put("src/demo-other/demo-a.py"); // the same first letters are not the zone
    c.put("docs/cards/002-demo-other/CARD.md");
    assert_eq!(c.check(), found(&["docs/cards/002-demo-other/CARD.md", "src/demo-other/demo-a.py"]));
}

#[test]
fn a_file_of_the_start_second_counts() {
    let c = Case::new();
    let start = std::fs::metadata(c.0.p(BASE)).unwrap().modified().unwrap();
    c.put("docs/same.md");
    File::options().write(true).open(c.0.p("docs/same.md")).unwrap().set_modified(start).unwrap();
    assert_eq!(c.check(), found(&["docs/same.md"]));
}

#[test]
fn zones_ignore_from_config_is_used() {
    let c = Case::new();
    c.0.set_cfg(|cfg| cfg["zones"]["ignore"] = json(r#"["demo-cache"]"#));
    c.age();
    c.put("docs/demo-cache/a.bin");
    c.put("node_modules/b.js");
    assert_eq!(c.check(), found(&["node_modules/b.js"]));
}

#[test]
fn baseline_entries_outside_the_zones() {
    let c = Case::new();
    c.baseline(&[("gone", "docs/demo-gone.md"), ("old", "docs/demo-old.md")]);
    let r = c.go(&[CARD]);
    r.has("\nOUTSIDE docs/demo-gone.md deleted -\n");
    assert_eq!((r.exit, outside(&r)), found(&["docs/demo-gone.md"]));
    c.baseline(&[("different", "docs/demo-old.md")]);
    let r = c.go(&[CARD]);
    r.has("OUTSIDE docs/demo-old.md changed ");
    assert_eq!((r.exit, outside(&r)), found(&["docs/demo-old.md"]));
    c.baseline(&[("gone", "src/demo/demo-gone.py")]);
    assert_eq!(c.check(), clean());
    // changed since the start and in the baseline: one line
    c.baseline(&[("different", "docs/demo-new.md")]);
    c.put("docs/demo-new.md");
    assert_eq!(c.check(), found(&["docs/demo-new.md"]));
}

/// `git init` in `dir`, with `add` in the index.
fn git_init(dir: &Path, add: &[&str]) {
    let run = |args: &[&str]| {
        let o = std::process::Command::new("git").args(args).current_dir(dir).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    };
    run(&["init", "-q"]);
    run(&[&["-c", "core.autocrlf=false", "add", "-f", "--"], add].concat());
}

#[test]
fn what_git_ignores_is_counted_in_one_line() {
    if qlib::proc::which("git").is_none() {
        return;
    }
    let c = Case::new();
    c.0.write(".gitignore", "target/\n*.log\n.env\nCLAUDE.md\n");
    c.0.write("logs/kept.log", "tracked");
    c.age();
    // more than one run of git: 600 names of 60 bytes
    (0..600).for_each(|i| c.put(&format!("target/debug/{}{i:03}.o", "x".repeat(40))));
    for f in ["logs/kept.log", "logs/表 1.log", ".env", "docs/new.md", "CLAUDE.md"] {
        c.put(f);
    }
    // no repository: every file, as before
    let before = c.go(&[CARD]);
    before.has("FOUND: 605 file(s)").lacks("git ignores");
    git_init(&c.0.w, &[".gitignore", "logs/kept.log", "docs/demo-old.md"]);
    let r = c.go(&[CARD]);
    // a tracked file counts although a pattern fits it; CLAUDE.md is a protected path
    assert_eq!((r.exit, outside(&r)), found(&["CLAUDE.md", "docs/new.md", "logs/kept.log"]));
    r.has("\n  left out, git ignores them: 602 file(s) (.env 1, logs/ 1, target/ 600); --ignored lists them\n");
    c.go(&[CARD, "--ignored"]).has("FOUND: 605 file(s)");
    assert_eq!(json(&c.go(&[CARD, "--json"]).out)["ignored"], Value::from(602));
    // a file that the card names, and a baseline entry, are listed
    c.0.write("docs/cards/001-demo/CARD.md", &(c.0.read("docs/cards/001-demo/CARD.md") + "\nThe key goes into `.env`.\n"));
    c.baseline(&[("different", "logs/表 1.log")]);
    let r = c.go(&[CARD]);
    let all = ["CLAUDE.md", ".env", "docs/new.md", "logs/kept.log", "logs/表"];
    assert!(all.iter().all(|f| r.out.contains(&format!("OUTSIDE {f}"))), "{}", r.out);
    // only ignored files: nothing to check
    for f in ["CLAUDE.md", ".env", "docs/new.md", "logs/kept.log", "logs/表 1.log"] {
        c.0.remove(f);
    }
    c.0.write(BASE, "");
    touch(&c.0.p(BASE), START);
    c.go(&[CARD]).ok().has("target/ 600").has("OK: no file changed outside the zones.");
}

#[test]
fn a_project_in_an_ignored_folder_is_checked_as_without_git() {
    if qlib::proc::which("git").is_none() {
        return;
    }
    let c = Case::new();
    wf(&c.0.top.0.join(".gitignore"), "/*\n");
    git_init(&c.0.top.0, &[".gitignore"]);
    c.put("docs/new.md");
    assert_eq!(c.check(), found(&["docs/new.md"]));
}

/// Python kept one of two names that differ in case only.
#[test]
#[cfg(target_os = "linux")]
fn names_that_differ_in_case_are_two_files() {
    let c = Case::new();
    c.put("docs/Two.md");
    c.put("docs/two.md");
    assert_eq!(c.check(), found(&["docs/Two.md", "docs/two.md"]));
}

#[test]
fn since_option_overrides_baseline_time() {
    let c = Case::new();
    c.put_at("docs/demo-new.md", 7200);
    assert_eq!(c.check(), clean());
    let r = c.go(&[CARD, "--since", &since(10800)]);
    assert_eq!((r.exit, outside(&r)), found(&["docs/demo-new.md"]));
    r.has(" (--since) outside the zones\n");
    std::fs::remove_file(c.0.p(BASE)).unwrap(); // the baseline is optional then
    assert_eq!(c.go(&[CARD, "--since", &since(10800)]).exit, 1);
    let r = c.go(&[CARD]);
    assert_eq!(r.exit, 2);
    r.has(
        "USAGE: docs/cards/001-demo/baseline.manifest is missing, so there is no start point. Run the card's baseline \
         step (q flow manifest 001-demo --baseline --as <role>) or pass --since YYYY-MM-DDTHH:MM.\n",
    );
}

#[test]
fn read_only() {
    let c = Case::new();
    c.put("docs/demo-new.md");
    let all = || {
        let list = crate::core::path_list_under(&c.0.w, &[]).unwrap();
        list.iter().map(|e| (e.rel.clone(), std::fs::read(&e.full).unwrap())).collect::<Vec<_>>()
    };
    let before = all();
    c.go(&[CARD]);
    c.go(&[CARD, "--json"]);
    assert!(all() == before);
}

// ---------------------------------------------------------------- input

#[test]
fn bad_since_is_exit_2() {
    let c = Case::new();
    let r = c.go(&[CARD, "--since", "yesterday"]);
    assert_eq!(r.exit, 2);
    r.has(
        "USAGE: --since 'yesterday' is not a time: write it as YYYY-MM-DDTHH:MM (local time), e.g. 2026-03-10T09:30.\n",
    );
    let r = c.go(&[CARD, "--since", "2026-13-45T99:99"]);
    assert_eq!(r.exit, 2);
    r.has("USAGE: --since '2026-13-45T99:99' is not a real date and time (YYYY-MM-DDTHH:MM).\n");
    for bad in ["2026-02-30T10:00", "2026-01-01T24:00", "0000-01-01T00:00", "2026-01-01T10:00:00", " 2026-01-01T10:00"]
    {
        assert!(parse_since(bad).is_err(), "{bad}");
    }
    assert!(parse_since("2028-02-29T23:59").is_ok());
}

#[test]
fn wrong_input_is_exit_2() {
    let c = Case::new();
    let r = c.go(&["999-demo-missing"]);
    assert_eq!(r.exit, 2);
    r.has("REFUSED: card '999-demo-missing' not found");
    let r = c.go(&[]);
    assert_eq!(r.exit, 2);
    r.has("q flow scope-check: the following arguments are required: card\n");
    crate::testkit::run_in(&["scope-check", "-h"], None).ok().has("usage: q flow scope-check [-h] [--since SINCE]");
}

#[test]
fn link_in_the_tree_is_exit_2() {
    let c = Case::new();
    if dir_link(&c.0.top.0.join("demo-link-target"), &c.0.p("docs/demo-link")) {
        let r = c.go(&[CARD]);
        assert_eq!(r.exit, 2);
        assert!(r.out.starts_with("REFUSED: junction / symlink"), "{}", r.out);
    }
}

#[test]
fn out_file_rules() {
    let c = Case::new();
    let keep = c.at("docs/demo-old.md");
    let outside = c.0.top.0.join("demo-scope-outside.txt");
    for (out, why) in
        [(c.at(""), "root"), (keep, "already exists"), (outside.to_string_lossy().into_owned(), "inside the project")]
    {
        let r = c.go(&[CARD, "--out", &out]);
        assert_eq!(r.exit, 2);
        r.has("USAGE: --out").has(why);
    }
    assert_eq!(c.0.read("docs/demo-old.md"), "old");
    assert!(!outside.exists());
}

// ---------------------------------------------------------------- output

#[test]
fn json_output() {
    let c = Case::new();
    let r = c.go(&[CARD, "--json"]);
    assert_eq!(json(&r.ok().out)["files"], json("[]"));
    c.put("docs/demo-new.md");
    let r = c.go(&[CARD, "--json"]);
    assert_eq!(r.exit, 1);
    let d = json(&r.out);
    let keys: Vec<&String> = d.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["card", "since", "since_source", "zones", "files", "count", "ignored", "truncated"]);
    assert_eq!((&d["card"], &d["count"], &d["truncated"]), (&CARD.into(), &1.into(), &0.into()));
    assert_eq!((&d["files"][0]["path"], &d["files"][0]["kind"]), (&"docs/demo-new.md".into(), &"changed".into()));
    assert_eq!(d["zones"], json(r#"["src/demo", "docs/cards/001-demo"]"#));
}

#[test]
fn summary_is_capped_and_out_file_has_all() {
    let c = Case::new();
    for i in 0..70 {
        c.put(&format!("docs/demo-many/f{i:02}.md"));
    }
    let r = c.go(&[CARD]);
    r.has("\n... 34 more; full list: rerun with --out <file>\n");
    assert_eq!((r.exit, r.out.lines().count()), (1, 40));
    let file = c.at("demo-scope-report.txt");
    let r = c.go(&[CARD, "--out", &file]);
    r.has(&format!("more; full list: {file}\n"));
    assert_eq!((r.exit, r.out.lines().count()), (1, 40));
    let full = rf(Path::new(&file));
    assert_eq!((full.matches("OUTSIDE ").count(), full.contains('\r')), (70, false));
}

#[test]
fn json_is_capped_under_30000_chars() {
    let c = Case::new();
    for i in 0..300 {
        c.put(&format!("docs/demo-many/{}{i:03}.md", "long-name-".repeat(16)));
    }
    let r = c.go(&[CARD, "--json"]);
    assert!(qlib::text::len(&r.out) <= 30001);
    let d = json(&r.out);
    assert_eq!((&d["count"], &d["truncated"]), (&300.into(), &200.into()));
    assert_eq!(d["more"], Value::from("rerun with --out <file> for the full list"));
}
