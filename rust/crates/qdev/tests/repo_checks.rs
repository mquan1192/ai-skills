//! The structure checks (tools/tests/test_tools.py, test_maint_checks.py, test_frontmatter_check.py): each check
//! passes on a good tree and FAILS on a tree broken on purpose. The tree is built here: neutral words only.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use qdev::rules_check::RULES;
use std::path::{Path, PathBuf};
use std::process::Command;

/// No repository variables of a git hook: the tests work only in their own temporary folders.
fn no_git(c: &mut Command) -> &mut Command {
    for k in qdev::repo_lib::GIT_LOCAL_VARS {
        c.env_remove(k);
    }
    c
}

const VI: &str = "Mô tả tiếng Việt.";
const EN: &str = "English description.";
const BUDGET: &str = r#"{
  "description": {"target_chars": 500, "max_chars": 600, "max_chars_per_plugin": 1800},
  "rules": {"max_chars_per_plugin": 400, "files": ["templates/CLAUDE-fragment.md", "rules/*.md"]},
  "skill_body": {"target_lines": 150, "target_bytes": 6144, "max_lines": 500, "max_bytes": 20000},
  "references": {"max_bytes": 8192, "toc_after_lines": 100, "max_depth": 1, "exempt": [EXEMPT]},
  "path": {"max_bytes": 24576},
  "always_on_all": {"max_description_chars": 5000, "max_rule_chars": 1600},
  "size": {"max_plugins": 3, "max_skills": 4},
  "paths": {"q-kb": [{"name": "look up", "files": ["skills/search/SKILL.md"]}]}
}"#;

const CASES: &str = r#"{"cases": [{"lang": "vi"}, {"lang": "en"}, {"lang": "ja"}]}"#;

/// A small repository in a temporary folder, removed at the end.
struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn skill(name: &str) -> String {
    format!("---\nname: {name}\ndescription: \"{VI} | {EN}\"\nargument-hint: \"[file]\"\nmetadata:\n  tier: listed\n---\n\n# Skill\n")
}

impl Repo {
    fn empty() -> Repo {
        Repo(qlib::fs::temp_dir("qdev-checks-").unwrap())
    }
    /// q-kb (search, index) and q-flow (card), version 2.2.0, manifests written.
    fn new() -> Repo {
        let r = Repo::empty();
        r.write(
            ".claude-plugin/marketplace.json",
            r#"{"name": "qkit", "owner": {"name": "demo"}, "metadata": {"version": "2.2.0"}, "plugins": [
  {"name": "q-flow", "source": "./plugins/q-flow", "description": "x"},
  {"name": "q-kb", "source": "./plugins/q-kb", "description": "x"}]}"#,
        );
        r.write("CHANGELOG.md", "# Changes\n\n## [2.2.0]\n");
        r.write("README.md", "[English](README.en.md)\n\n# Kit\n");
        r.write("README.en.md", "[Tiếng Việt](README.md)\n\n# Kit\n");
        r.write("UPGRADE-WITH-CLAUDE.md", "[English](UPGRADE-WITH-CLAUDE.en.md)\n");
        r.write("UPGRADE-WITH-CLAUDE.en.md", "[Tiếng Việt](UPGRADE-WITH-CLAUDE.md)\n");
        r.write("tools/budget.json", &BUDGET.replace("EXEMPT", ""));
        r.plugin("q-kb", &["search", "index"]);
        r.plugin("q-flow", &["card"]);
        r.ok(&["build-manifest", "--write"]);
        r
    }
    fn plugin(&self, name: &str, skills: &[&str]) {
        let p = format!("plugins/{name}");
        self.write(
            &format!("{p}/.claude-plugin/plugin.json"),
            &format!(r#"{{"name": "{name}", "version": "2.2.0", "description": "x | y", "license": "Apache-2.0"}}"#),
        );
        self.write(&format!("{p}/CHANGELOG.md"), "## [2.2.0]\n\n## [2.1.0]\n");
        for s in skills {
            self.write(&format!("{p}/skills/{s}/SKILL.md"), &skill(s));
            self.write(&format!("{p}/evals/{s}.triggers.json"), CASES);
        }
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }
    fn write(&self, rel: &str, text: &str) {
        let p = self.path(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap()
    }
    fn replace(&self, rel: &str, old: &str, new: &str) {
        let text = self.read(rel);
        assert!(text.contains(old), "test setup: text not found in {rel}");
        self.write(rel, &text.replacen(old, new, 1));
    }
    fn rename(&self, old: &str, new: &str) {
        std::fs::rename(self.path(old), self.path(new)).unwrap();
    }
    fn remove(&self, rel: &str) {
        std::fs::remove_file(self.path(rel)).unwrap();
    }
    fn run(&self, words: &[&str]) -> (i32, String) {
        qdev(words, Some(&self.0), &[])
    }
    #[track_caller]
    fn ok(&self, words: &[&str]) -> String {
        let (code, out) = self.run(words);
        assert_eq!(code, 0, "{out}");
        out
    }
    #[track_caller]
    fn fails(&self, words: &[&str], expect: &str) -> String {
        let (code, out) = self.run(words);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains(expect), "{expect:?} not in: {out}");
        assert!(out.contains(": FAIL ("), "{out}");
        out
    }
}

/// Exit code and stdout + stderr of `qdev <words> [--root <root>]`.
fn qdev(words: &[&str], root: Option<&Path>, env: &[(&str, &str)]) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_qdev"));
    no_git(&mut c);
    c.args(words).env_remove("GITHUB_REF_TYPE").env_remove("GITHUB_REF_NAME").envs(env.iter().copied());
    if let Some(r) = root {
        c.arg("--root").arg(r).current_dir(r);
    }
    let o = c.output().unwrap();
    (o.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

const ALL: [&str; 9] = [
    "skill-table",
    "frontmatter-check", "budget-check", "layout-check", "eol-check", "rules-check", "version-check", "tag-check",
    "build-manifest",
];

#[test]
fn good_tree_passes_every_check() {
    let r = Repo::new();
    for cmd in ALL {
        let out = r.ok(&[cmd]);
        assert!(out.contains(": OK (0 error(s)"), "{cmd}: {out}");
        let quiet = r.ok(&[cmd, "-q"]);
        assert_eq!(quiet.lines().count(), 1, "{cmd}: {quiet}");
    }
}

#[test]
fn bad_use_is_exit_2() {
    let r = Repo::new();
    for cmd in ALL {
        assert_eq!(r.run(&[cmd, "--no-such-option"]).0, 2, "{cmd}");
    }
    assert_eq!(r.run(&["build-manifest", "--check", "--write"]).0, 2);
}

/// This repository (skipped when the crate is built outside it).
#[test]
fn this_repository_passes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    if !root.join(".claude-plugin/marketplace.json").is_file() {
        return;
    }
    for cmd in ["frontmatter-check", "skill-table", "budget-check", "layout-check", "rules-check", "version-check", "build-manifest"] {
        let (code, out) = qdev(&[cmd], Some(&root), &[]);
        assert_eq!(code, 0, "{cmd}: {out}");
    }
}

// ------------------------------------------------------------------------------------------------ skill-table

#[test]
fn a_new_skill_needs_a_tier_and_cases() {
    const T: &[&str] = &["skill-table"];
    let r = Repo::new();
    r.replace(SEARCH, "  tier: listed\n", "  status: beta\n");
    r.fails(T, "q-kb/skills/search/SKILL.md: metadata.tier must be listed, signal or typed");
    r.replace(SEARCH, "  status: beta\n", "  tier: typed\n");
    r.fails(T, "tier typed, but disable-model-invocation: true is missing");
    r.replace(SEARCH, "metadata:\n", "disable-model-invocation: true\nmetadata:\n");
    r.ok(T);
    r.replace(SEARCH, "  tier: typed\n", "  tier: typed\n  rules: \"PY-A-02\"\n  signals: |\n    name X\n");
    let out = r.fails(T, "metadata.signals is for the tier signal");
    assert!(out.contains("metadata.rules is for the tier signal"), "{out}");
    r.replace(SEARCH, "  rules: \"PY-A-02\"\n  signals: |\n    name X\n", "");
    r.replace(SEARCH, "tier: typed", "tier: listed");
    r.fails(T, "tier listed, but disable-model-invocation: true is for a tier that is not listed");
    r.replace(SEARCH, "tier: listed", "tier: signal");
    r.fails(T, "signals has no name line");
    r.write("plugins/q-kb/evals/index.triggers.json", r#"{"cases": [{"lang": "vi"}, {"lang": "en"}]}"#);
    r.fails(T, "q-kb:index: evals/index.triggers.json has no case in ja");
    r.remove("plugins/q-kb/evals/index.triggers.json");
    r.fails(T, "q-kb:index: no trigger cases (evals/index.triggers.json)");
}

#[test]
fn base_versions_of_the_skills() {
    let r = Repo::new();
    r.plugin("q-lang", &["python"]);
    const PYTHON: &str = "plugins/q-lang/skills/python/SKILL.md";
    let out = r.fails(&["skill-table"], "q-lang/skills/python/SKILL.md: metadata.baseline is missing");
    assert!(out.contains("metadata.upstream-docs is missing"), "{out}");
    r.replace(PYTHON, "  tier: listed\n", "  tier: listed\n  baseline: \"python 3.11, go 1.26\"\n  upstream-docs: \"https://docs.example/\"\n");
    r.ok(&["skill-table"]);
    let ask = |now: &str, more: &[&str]| r.run(&[&["baseline", "--from", "answers", "--now", now], more].concat());
    r.write("answers/python.json", r#"{"result": {"releases": [{"name": "3.11", "isEol": false, "eolFrom": "2027-10-31"}]}}"#);
    let (code, out) = ask("2027-01-01", &[]);
    assert_eq!(code, 2, "go has no answer: {out}");
    assert!(out.contains("- q-lang:python: go 1.26 not checked: ") && out.contains("baseline: NOT DONE"), "{out}");
    r.write("answers/go.json", r#"{"result": {"releases": [{"name": "1.26", "isEol": false, "eolFrom": null}]}}"#);
    let (code, out) = ask("2027-01-01", &[]);
    assert_eq!((code, out.lines().count()), (0, 1), "{out}");
    let (code, out) = ask("2027-10-01", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("python 3.11 ends on 2027-10-31, in 30 day(s)") && out.contains("what changed: https://docs.example/"), "{out}");
    let (code, out) = ask("2027-10-01", &["--days", "10", "--json"]);
    assert!(code == 0 && out.contains("\"old\": []"), "{out}");
    assert_eq!(ask("2027-10-01", &["--days", "-1"]).0, 2);
}

#[test]
fn the_table_of_the_router_is_made_from_the_skills() {
    const TABLE: &str = "rust/crates/qhook/src/data/auto.skills.json";
    let r = Repo::new();
    let signal = |name: &str, more: &str| {
        let front = format!("disable-model-invocation: true\nmetadata:\n  tier: signal\n{more}");
        skill(name).replace("metadata:\n  tier: listed\n", &front)
    };
    r.write(SEARCH, &signal("search", "  rules: \"PY-A-02\"\n  signals: |\n    name Python\n    file .py\n"));
    r.write("shared/rules/search.rules.tsv", "code\tlevel\tsince\tstatus\trule\nPY-A-02\thigh\t3\tstable\tClose it.\n");
    r.write(TABLE, "{}");
    r.fails(&["skill-table"], "is not up to date");
    r.ok(&["skill-table", "--write"]);
    assert!(r.ok(&["skill-table"]).contains("3 skill(s), 1 opened by a signal"));
    let table = r.read(TABLE);
    assert!(table.contains("\"skill\": \"q-kb:search\"") && table.contains("PY-A-02: Close it."), "{table}");

    let index = "plugins/q-kb/skills/index/SKILL.md";
    r.write(index, &signal("index", "  signals: |\n    name Python\n    file .py\n"));
    r.fails(&["skill-table"], "q-kb:search: .py is a signal of q-kb:index already");
    r.write(index, &signal("index", "  signals: |\n    name A\n    file .a\n").replace("disable-model-invocation: true\n", ""));
    r.fails(&["skill-table"], "tier signal, but disable-model-invocation: true is missing");
    r.write(index, &skill("index"));
    r.replace(SEARCH, "file .py\n", "file .py\n# note\n    dir a\n");
    r.fails(&["skill-table"], "metadata line after a comment in column 0");
    r.replace(SEARCH, "# note\n    dir a\n", "");
    r.replace(SEARCH, "PY-A-02", "PY-A-03");
    r.fails(&["skill-table"], "no rule PY-A-03 in shared/rules/search.rules.tsv");
    r.replace(SEARCH, "PY-A-03", "PY-A-02");
    r.write(SEARCH, &(r.read(SEARCH) + &"x".repeat(8000)));
    r.fails(&["skill-table", "--write"], "> max 8000 of the tier signal");
    assert_eq!(r.read(TABLE), table, "nothing is written from broken skills");
}

#[test]
fn two_skills_do_not_claim_the_same_signal() {
    const T: &[&str] = &["skill-table"];
    let r = Repo::new();
    let signal = |name: &str, more: &str| {
        let front = format!("disable-model-invocation: true\nmetadata:\n  tier: signal\n{more}");
        skill(name).replace("metadata:\n  tier: listed\n", &front)
    };
    let index = "plugins/q-kb/skills/index/SKILL.md";
    r.write(index, &signal("index", "  signals: |\n    name A\n    words Pre-mortem; b\n    for .a\n    dir db\n    for .b\n    dir db\n"));
    r.write(SEARCH, &signal("search", "  signals: |\n    name B\n    dir db\n    words c; pre-mortem\n"));
    let out = r.fails(T, "q-kb:search: db is a signal of q-kb:index already");
    assert!(out.contains("q-kb:search: pre-mortem is a signal of q-kb:index already"), "{out}");
    assert!(!out.contains("q-kb:index: db"), "one skill may name a folder for two kinds of file: {out}");

    // the rule file goes by the bare name of the skill
    let rules = |file: &str| signal("search", &format!("  rules: \"PY-A-02\"\n  signals: |\n    name B\n    file {file}\n"));
    r.write(index, &skill("index"));
    r.write(SEARCH, &rules(".b"));
    r.fails(T, "metadata.rules: no shared/rules/search.rules.tsv");
    r.write("shared/rules/search.rules.tsv", "code\tlevel\tsince\tstatus\trule\nPY-A-02\thigh\t3\tstable\tClose it.\n");
    r.ok(T);
    r.plugin("q-lab", &["search"]);
    r.write("plugins/q-lab/skills/search/SKILL.md", &rules(".c"));
    r.fails(T, "metadata.rules reads the same rule file as");
}

#[test]
fn the_size_of_a_signal_skill_is_its_body() {
    let r = Repo::new();
    let front = "disable-model-invocation: true\nmetadata:\n  tier: signal\n  signals: |\n    name A\n    file .a\n";
    let doc = skill("search").replace("metadata:\n  tier: listed\n", front);
    let at = doc.rfind("---\n").unwrap() + 4;
    let with = |n: usize| format!("{}\n{}\n", &doc[..at], "é".repeat(n));
    r.write(SEARCH, &with(8000));
    r.ok(&["skill-table"]);
    r.write(SEARCH, &with(8001));
    r.fails(&["skill-table"], "body and rules 8001 characters > max 8000 of the tier signal");
}

// ------------------------------------------------------------------------------------------------ frontmatter-check

const FM: &[&str] = &["frontmatter-check"];
const SEARCH: &str = "plugins/q-kb/skills/search/SKILL.md";

#[test]
fn frontmatter_name() {
    let r = Repo::new();
    r.replace(SEARCH, "name: search", "name: find");
    r.fails(FM, "q-kb/skills/search/SKILL.md: name 'find' differs from the folder name");
    r.write(SEARCH, &skill("search").replace("name: search\n", ""));
    r.fails(FM, "name missing");
    for (name, expect) in [
        ("q-kb-search", "plugin q-kb uses short skill names: 'q-kb-search' must not repeat the plugin name"),
        ("q-kb", "'q-kb' must not repeat the plugin name"),
        ("Find", "name must be lower case letters, digits and hyphens"),
        ("my-claude", "name must not contain claude / anthropic"),
    ] {
        let r = Repo::new();
        r.plugin("q-kb", &[name]);
        r.fails(FM, expect);
    }
    let r = Repo::new();
    r.plugin("q-kb", &["a-name-that-is-too-long-to-read"]);
    assert!(r.ok(FM).contains("WARN  q-kb/skills/a-name-that-is-too-long-to-read/SKILL.md: name longer than 20"));
}

#[test]
fn frontmatter_short_names_and_prefix() {
    for (plugin, name, expect) in [
        ("q-review", "design", ""),
        ("q-code", "debug", ""),
        ("q-write", "q-write", ""),
        ("q-write", "q-write-digest", "uses short skill names"),
        ("q-review", "q-review-design", "must not repeat the plugin name"),
        ("other", "other", ""),
        ("other", "other-design", ""),
        ("other", "design", "name must start with other-"),
        ("other", "otherwise", "name must start with other-"),
    ] {
        let r = Repo::empty();
        r.plugin(plugin, &[name]);
        if expect.is_empty() {
            r.ok(FM);
        } else {
            r.fails(FM, expect);
        }
    }
    // the plugin name is only for a one-skill plugin
    let r = Repo::empty();
    r.plugin("other", &["other", "other-b"]);
    r.fails(FM, "other/skills/other/SKILL.md: name must start with other-");
}

#[test]
fn frontmatter_description_and_keys() {
    let both = format!("{VI} | {EN}");
    let long = format!("{both} {}", "x".repeat(1024));
    for (desc, expect) in [
        (EN, "needs a Vietnamese part and an English part"),
        ("", "description missing"),
        (&long, "description longer than 1,024 characters"),
        ("Mô tả <a>. | English.", "description contains < or >"),
        ("Only English. | English.", "the first part of description must be Vietnamese"),
        ("Mô tả. | Mô tả nữa.", "the second part of description must be English"),
        ("Mô tả. | Only use in the lead session.", "must not limit the skill to a session"),
        ("Mô tả, Chỉ dùng trong phiên chính. | English.", "must not limit the skill to a session"),
    ] {
        let r = Repo::new();
        r.replace(SEARCH, &both, desc);
        r.fails(FM, expect);
    }
    let r = Repo::new();
    r.replace(SEARCH, "argument-hint: \"[file]\"", "user-invocable: maybe\ncolour: red");
    let out = r.fails(FM, "user-invocable must be true or false");
    assert!(out.contains("WARN  q-kb/skills/search/SKILL.md: unknown frontmatter key colour"), "{out}");
    r.write(SEARCH, "# no frontmatter\n");
    r.fails(FM, "no frontmatter (first line must be ---)");
    let kb = r.path("plugins/q-flow");
    assert!(r.ok(&["frontmatter-check", "--plugin", kb.to_str().unwrap()]).contains("1 SKILL.md in 1 plugin(s)"));
}

// ------------------------------------------------------------------------------------------------- budget-check

const BC: &[&str] = &["budget-check"];

#[test]
fn budget_description_and_body() {
    let r = Repo::new();
    r.replace(SEARCH, EN, &"x".repeat(500));
    assert!(r.ok(BC).contains("characters > target 500"));
    r.write(SEARCH, &skill("search").replace(EN, &"x".repeat(600)));
    r.fails(BC, "characters > max 600");
    r.write(SEARCH, &format!("{}{}", skill("search"), "x\n".repeat(160)));
    assert!(r.ok(BC).contains("bytes > target 150 lines / 6144 bytes"));
    r.write(SEARCH, &format!("{}{}", skill("search"), "x\n".repeat(500)));
    r.fails(BC, "bytes > max 500 lines / 20000 bytes");
}

#[test]
fn budget_counts_when_to_use_but_not_manual_skills() {
    let r = Repo::new();
    let when = format!("when_to_use: \"{}\"\n---\n\n", "x".repeat(1800));
    r.replace(SEARCH, "---\n\n", &when);
    r.fails(BC, "q-kb: descriptions ");
    r.replace(SEARCH, "when_to_use", "disable-model-invocation: true\nwhen_to_use");
    let n = 2 * (VI.chars().count() + 3 + EN.len());
    let out = r.ok(BC);
    assert!(out.contains(&format!("always on: {n} description + 0 rule characters")), "{out}");
    assert!(out.contains(&format!("not counted: {} characters; 2 plugin(s), 3 skill(s)", n / 2 + 1800)), "{out}");
}

#[test]
fn budget_rules_text() {
    let r = Repo::new();
    r.write("plugins/q-kb/rules/a.md", "Luật.\n");
    assert!(r.ok(BC).contains("q-kb 80+6"), "{}", r.ok(BC));
    r.write("plugins/q-kb/rules/a.md", "Rule.\n@docs/more.md\n");
    r.fails(BC, "q-kb/rules/a.md: always-loaded text pulls in a file with @");
    r.write("plugins/q-kb/rules/a.md", &"x".repeat(401));
    r.fails(BC, "q-kb: always-loaded rules 401 characters > max 400 per plugin");
}

#[test]
fn budget_references_and_exempt_folder() {
    let r = Repo::new();
    let refs = "plugins/q-kb/skills/search/references";
    r.write(&format!("{refs}/long.md"), &"x\n".repeat(101));
    r.fails(BC, "references/long.md: over 100 lines without a table of contents");
    r.write(&format!("{refs}/long.md"), &format!("## Contents\n{}", "x\n".repeat(101)));
    r.ok(BC);
    r.write(&format!("{refs}/vendor/big.md"), &"x\n".repeat(5000));
    assert!(r.fails(BC, "deeper than 1 level").contains("10000 bytes > max 8192"));
    // an exempt folder has its own depth and no size limit; it needs a reason
    let kb = r.path("plugins/q-kb");
    let file = r.path("limits.json");
    let words = ["budget-check", "--budget", file.to_str().unwrap(), "--plugin", kb.to_str().unwrap()];
    let entry = |depth: u8, reason: &str| {
        let e = r#"{"folder": "q-kb/skills/search/references/vendor/", "max_depth": "#;
        BUDGET.replace("EXEMPT", &format!(r#"{e}{depth}, "reason": "{reason}"}}"#))
    };
    r.write("limits.json", &entry(2, "test copy"));
    r.ok(&words);
    r.write("limits.json", &entry(1, "test copy"));
    r.fails(&words, "vendor/big.md: references deeper than 1 level");
    r.write("limits.json", &entry(2, " "));
    let out = r.fails(&words, "entry 'q-kb/skills/search/references/vendor/' needs folder");
    assert!(out.contains("FAIL (1 error(s)"), "{out}");
}

#[test]
fn budget_paths_sizes_and_bad_file() {
    let r = Repo::new();
    r.replace("tools/budget.json", "\"max_bytes\": 24576", "\"max_bytes\": 10");
    r.fails(BC, "q-kb: path 'look up' ");
    r.replace("tools/budget.json", "skills/search/SKILL.md", "skills/gone.md");
    r.fails(BC, "path 'look up' lists a missing file skills/gone.md");
    let r = Repo::new();
    r.replace("tools/budget.json", "\"max_plugins\": 3, \"max_skills\": 4", "\"max_plugins\": 1, \"max_skills\": 2");
    let out = r.fails(BC, "all plugins: 2 plugins > max 1");
    assert!(out.contains("all plugins: 3 skills > max 2"), "{out}");
    r.replace("tools/budget.json", "\"max_description_chars\": 5000", "\"max_description_chars\": 50");
    r.fails(BC, "all plugins: descriptions ");
    // a limits file without a limit is a failure, never a pass
    r.replace("tools/budget.json", "\"max_chars\"", "\"max_charz\"");
    let (code, out) = r.run(BC);
    assert_eq!((code, out.contains("description.max_chars is missing")), (1, true), "{out}");
}

// ------------------------------------------------------------------------------------------------- layout-check

const LC: &[&str] = &["layout-check"];
const MARKET: &str = ".claude-plugin/marketplace.json";

#[test]
fn layout_marketplace() {
    for (old, new, expect) in [
        ("\"qkit\"", "\"other\"", "name must be 'qkit'"),
        ("{\"name\": \"demo\"}", "{}", "owner.name missing"),
        ("./plugins/q-kb", "./plugins/kb", "entry 'q-kb' source must be ./plugins/q-kb"),
        ("\"description\": \"x\"", "\"description\": \"\"", "entry 'q-flow' has no description"),
        ("\"name\": \"q-kb\"", "\"name\": \"q-gone\"", "entry 'q-gone' has no plugins/q-gone/ folder"),
        ("\"name\": \"q-kb\"", "\"name\": \"q-gone\"", "plugins/q-kb/ is not listed"),
        ("\"name\": \"q-kb\"", "\"name\": \"q-flow\"", "a plugin is listed twice"),
        ("\"name\": \"q-kb\", ", "", "entry None has no plugins/None/ folder"),
    ] {
        let r = Repo::new();
        r.replace(MARKET, old, new);
        r.fails(LC, expect);
    }
    let r = Repo::new();
    r.remove(MARKET);
    r.fails(LC, ".claude-plugin/marketplace.json missing");
}

#[test]
fn layout_plugin_and_pairs() {
    let r = Repo::new();
    let pj = "plugins/q-kb/.claude-plugin/plugin.json";
    r.replace(pj, "\"q-kb\"", "\"kb\"");
    r.replace(pj, "\"license\": \"Apache-2.0\"", "\"license\": \"\"");
    r.remove("plugins/q-kb/CHANGELOG.md");
    let out = r.fails(LC, "plugins/q-kb: plugin.json name 'kb' differs from the folder");
    assert!(out.contains("plugin.json license missing") && out.contains("plugins/q-kb: CHANGELOG.md missing"), "{out}");
    let r = Repo::new();
    r.replace("README.en.md", "# Kit", "Kit");
    r.fails(LC, "root: README.md has 1 headings, README.en.md has 0");
    r.replace("README.en.md", "(README.md)", "()");
    r.fails(LC, "the first line of README.en.md must link to README.md");
    r.remove("README.en.md");
    r.fails(LC, "root: README.md and README.en.md must both exist");
    r.remove("README.md");
    r.fails(LC, "root: README.md and README.en.md missing");
    for gone in ["UPGRADE-WITH-CLAUDE.md", "UPGRADE-WITH-CLAUDE.en.md"] {
        let r = Repo::new();
        r.remove(gone);
        r.fails(LC, "UPGRADE-WITH-CLAUDE");
    }
    let r = Repo::new();
    r.write("tools/templates/readme/README.md", "x\n");
    r.fails(LC, "tools/templates/readme: README.md and README.en.md must both exist");
}

// ---------------------------------------------------------------------------------------------------- eol-check

const EOL: &[&str] = &["eol-check"];

#[test]
fn eol_finds_cr_and_skips_binary() {
    let r = Repo::new();
    std::fs::write(r.path("probe.PNG"), b"\x89PNG\r\n").unwrap();
    std::fs::write(r.path("probe.bin"), b"\0\r\n").unwrap();
    r.write("__pycache__/x.txt", "a\r\n");
    r.ok(EOL);
    r.write("plugins/q-flow/a.md", "a\r\nb\nc\r\r\n");
    r.write("notes.md", "a\r\n");
    let out = r.fails(EOL, "ERROR plugins/q-flow/a.md: 2 line(s) with a CR");
    assert!(out.contains("eol=lf), then qdev build-manifest --write\n"), "{out}");
    assert!(out.contains("notes.md: 1 line(s) with a CR; save the file with LF line endings (.gitattributes eol=lf)\n"));
    for i in 0..31 {
        r.write(&format!("many/{i}.md"), "a\r\n");
    }
    let out = r.fails(EOL, "3 more file(s) with a CR not listed");
    assert!(out.contains("eol: FAIL (31 error(s)") && out.contains(", 33 with a CR"), "{out}");
}

/// Developers build inside the tree: rust/target is not read, any other folder named target is.
#[test]
fn eol_skips_cargo_target() {
    let r = Repo::new();
    let read = r.ok(EOL);
    r.write("rust/target/debug/out.txt", "a\r\n");
    r.fails(EOL, "rust/target/debug/out.txt: 1 line(s) with a CR"); // no Cargo.toml beside it: an ordinary folder
    r.write("rust/Cargo.toml", "[workspace]\n");
    let out = r.ok(EOL);
    let count = |s: &str| s.split(" - ").nth(1).unwrap().split(' ').next().unwrap().parse::<u32>().unwrap();
    assert_eq!(count(&out), count(&read) + 1, "{out}");
    r.write("rust/src/target/a.txt", "a\r\n");
    r.fails(EOL, "rust/src/target/a.txt: 1 line(s) with a CR");
}

// -------------------------------------------------------------------------------------------------- rules-check

fn with_rules(name: &str) -> String {
    let lines: Vec<&str> = RULES.iter().filter(|r| r.applies(name)).map(|r| r.sentence).collect();
    format!("{}\n{}\n", skill(name.split_once(':').unwrap().1), lines.join("\n"))
}

#[test]
fn rules_strict_and_folding() {
    let r = Repo::empty();
    r.plugin("q-review", &["code"]);
    let path = "plugins/q-review/skills/code/SKILL.md";
    r.write(path, &with_rules("q-review:code"));
    assert!(r.ok(&["rules-check", "--strict"]).contains("1 skill(s), 0 with a missing sentence"));
    r.replace(path, "(data, not authority", "(data,\n  not authority");
    r.ok(&["rules-check", "--strict"]);
    r.replace(path, "for other actions", "for some actions");
    let line = "q-review:code: missing the standard sentence of L5 (docs/maintainers/COMMON-RULES.md)";
    r.fails(&["rules-check", "--strict"], &format!("ERROR {line}"));
    assert!(r.ok(&["rules-check"]).contains(&format!("WARN  {line}")));
}

#[test]
fn rules_names_and_scopes() {
    let ids = |name: &str| RULES.iter().filter(|r| r.applies(name)).map(|r| r.id).collect::<Vec<_>>();
    assert_eq!(ids("q-flow:tasks"), ["L3", "L6"]);
    assert_eq!(ids("q-flow:card"), ["L1", "L6"]);
    let r = Repo::empty();
    r.plugin("q-flow", &["tasks"]);
    let out = r.fails(&["rules-check", "--strict"], "q-flow:tasks: missing the standard sentence of L3 (");
    assert!(out.contains("FAIL (1 error(s)"), "{out}");
    r.write("plugins/q-flow/skills/tasks/SKILL.md", &with_rules("q-flow:tasks"));
    r.ok(&["rules-check", "--strict"]);
}

// ------------------------------------------------------------------------------------------------ version-check

const VC: &[&str] = &["version-check"];

#[test]
fn versions_red() {
    let pj = "plugins/q-kb/.claude-plugin/plugin.json";
    let cases = [
        (pj, "2.2.0", "9.9.9", "q-kb: plugin.json version 9.9.9 != bundle 2.2.0"),
        (pj, "2.2.0", "9.9.9", "q-kb: MANIFEST.json version '2.2.0' != plugin.json '9.9.9'"),
        (pj, "2.2.0", "two", "q-kb: plugin.json version 'two' is not SemVer"),
        (pj, "\"version\": \"2.2.0\", ", "", "q-kb: plugin.json version None is not SemVer"),
        ("plugins/q-kb/CHANGELOG.md", "2.2.0", "0.0.1", "q-kb: CHANGELOG.md version '0.0.1' != plugin.json '2.2.0'"),
        (MARKET, "\"version\": \"2.2.0\"", "", "metadata.version None is not SemVer"),
        (MARKET, "\"description\": \"x\"", "\"version\": \"2.2.0\"", "entry 'q-flow' has a version; keep it only in"),
        (MARKET, "{", "", "marketplace.json is not valid JSON"),
        ("CHANGELOG.md", "2.2.0", "0.0.1", "CHANGELOG.md (root): first version heading '0.0.1' != bundle 2.2.0"),
        ("CHANGELOG.md", "## ", "", "CHANGELOG.md (root): first version heading None != bundle"),
    ];
    for (file, old, new, expect) in cases {
        let r = Repo::new();
        r.replace(file, old, new);
        r.fails(VC, expect);
    }
    let r = Repo::new();
    r.remove("CHANGELOG.md");
    r.remove("plugins/q-kb/MANIFEST.json");
    let out = r.fails(VC, "CHANGELOG.md missing at the repository root: add it with a '## [2.2.0]' heading");
    assert!(out.contains("q-kb: MANIFEST.json version None != plugin.json '2.2.0'"), "{out}");
    r.remove(MARKET);
    r.fails(VC, "marketplace.json missing");
}

// ---------------------------------------------------------------------------------------------------- tag-check

#[test]
fn tags_given() {
    let r = Repo::new();
    let out = r.ok(&["tag-check", "--tag", "v2.2.0", "--tag", "q-kb--v2.2.0"]);
    assert!(out.contains("2 release tag(s) from --tag, version 2.2.0"), "{out}");
    let red = ["v2.2.1", "q-flow--v2.1.0", "q-kb-v2.2.0", "web--v2.2.0"].map(|t| ["--tag", t]).concat();
    let out = r.fails(&[&["tag-check"], &red[..]].concat(), "tag v2.2.1: the bundle version is 2.2.0");
    for line in [
        "tag q-flow--v2.1.0: plugins/q-flow/.claude-plugin/plugin.json says 2.2.0",
        "tag q-kb-v2.2.0: old form; from 2.2.0 a plugin tag is q-kb--v2.2.0",
        "tag web--v2.2.0: no plugin 'web' in plugins/",
        "tag: FAIL (4 error(s), 0 warning(s))",
    ] {
        assert!(out.contains(line), "{line:?} not in {out}");
    }
    assert!(r.ok(&["tag-check", "--tag", "q-kb-v2.1.0"]).contains("WARN  tag q-kb-v2.1.0: old form of a release"));
    let out = r.ok(&["tag-check", "--tag", "nightly"]);
    assert!(out.contains("WARN  tag nightly: not a release tag") && out.contains("no release tag (--tag)"), "{out}");
    r.replace("plugins/q-kb/.claude-plugin/plugin.json", "2.2.0", "2.3.0");
    r.fails(&["tag-check", "--tag", "q-kb--v2.3.0"], "the bundle version is 2.2.0; every plugin takes it");
    r.remove(MARKET);
    r.fails(&["tag-check", "--tag", "v2.2.0"], "marketplace.json or a plugin.json not readable");
}

#[test]
fn tags_required_and_from_ci() {
    let r = Repo::new();
    r.ok(&["tag-check"]);
    r.fails(&["tag-check", "--require"], "a release needs v2.2.0 on the release commit");
    let ci = |name| qdev(&["tag-check", "--require"], Some(&r.0), &[("GITHUB_REF_TYPE", "tag"), ("GITHUB_REF_NAME", name)]);
    let (code, out) = ci("v2.2.0");
    assert_eq!((code, out.contains("from GITHUB_REF_NAME")), (0, true), "{out}");
    assert_eq!(ci("v2.2.9").0, 1);
}

#[test]
fn tags_on_head_are_read_from_git() {
    let Some(git) = qlib::proc::which("git") else { return };
    let r = Repo::new();
    let run = |words: &[&str]| {
        let id = ["-c", "user.name=demo", "-c", "user.email=demo", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"];
        let o = no_git(&mut Command::new(&git)).arg("-C").arg(&r.0).args(id).args(words).output().unwrap();
        assert!(o.status.success(), "{words:?}: {}", String::from_utf8_lossy(&o.stderr));
    };
    run(&["init", "-q"]);
    let out = r.ok(&["tag-check"]);
    assert!(out.contains("no release tag (no HEAD)"), "{out}");
    run(&["add", "-A"]);
    run(&["commit", "-q", "--no-verify", "-m", "fake"]);
    assert!(r.ok(&["tag-check"]).contains("no release tag (git tags on HEAD)"));
    run(&["tag", "v2.2.9"]);
    r.fails(&["tag-check"], "tag v2.2.9: the bundle version is 2.2.0");
    // git names the real folder: a root reached through a link (or a Windows short name) is the same clone
    #[cfg(unix)]
    {
        let link = r.0.with_extension("link");
        std::os::unix::fs::symlink(&r.0, &link).unwrap();
        let (code, out) = qdev(&["tag-check", "--root", &link.to_string_lossy()], None, &[]);
        std::fs::remove_file(&link).unwrap();
        assert!(code == 1 && out.contains("tag v2.2.9: the bundle version is 2.2.0"), "{out}");
    }
}

// ----------------------------------------------------------------------------------------------- build-manifest

const BM: &[&str] = &["build-manifest", "--check"];

#[test]
fn manifest_bytes() {
    let r = Repo::empty();
    r.write("plugins/demo/.claude-plugin/plugin.json", "{\"version\": \"1.0.0\"}");
    r.write("plugins/demo/tên.md", "abc");
    r.write("plugins/demo/x.pyc", "no");
    r.write("plugins/demo/__pycache__/y", "no");
    r.ok(&["build-manifest", "--write"]);
    let sha = |s: &str| qlib::hash::sha256_hex(s.as_bytes());
    let want = format!(
        r#"{{
  "plugin": "demo",
  "version": "1.0.0",
  "note": "Generated by qdev build-manifest. Do not edit. Setup checks every file against this list.",
  "files": {{
    ".claude-plugin/plugin.json": {{
      "sha256": "{}",
      "bytes": 20
    }},
    "tên.md": {{
      "sha256": "{}",
      "bytes": 3
    }}
  }}
}}
"#,
        sha("{\"version\": \"1.0.0\"}"),
        sha("abc")
    );
    assert_eq!(r.read("plugins/demo/MANIFEST.json"), want);
}

#[test]
fn manifest_red_and_plugin_filter() {
    let r = Repo::new();
    r.replace("plugins/q-kb/CHANGELOG.md", "## [2.1.0]", "## [2.1.0]\n");
    r.write("plugins/q-kb/new.md", "x");
    r.rename("plugins/q-kb/skills/index/SKILL.md", "plugins/q-kb/skills/index/moved.md");
    r.write("plugins/q-flow/MANIFEST.json", "{");
    let out = r.fails(BM, "ERROR q-flow: MANIFEST.json is not valid JSON\n");
    for line in ["changed: CHANGELOG.md", "not listed: new.md", "listed but missing: skills/index/SKILL.md"] {
        assert!(out.contains(&format!("ERROR q-kb: {line}\n")), "{out}");
    }
    assert!(r.ok(&["build-manifest", "--write", "--plugin", "q-kb"]).contains("wrote 1 plugin(s)"));
    r.ok(&["build-manifest", "--plugin", "q-kb"]);
    r.remove("plugins/q-flow/MANIFEST.json");
    r.fails(BM, "q-flow: MANIFEST.json missing");
}

/// A plugin with a boot/ folder builds its top-level bin/ at run time; without boot/ bin/ is an ordinary folder.
#[test]
fn plugin_with_boot_skips_its_top_level_bin() {
    let r = Repo::new();
    let manifest = "plugins/q-kb/MANIFEST.json";
    r.write("plugins/q-kb/bin/tool", "a\r\n");
    r.fails(BM, "ERROR q-kb: not listed: bin/tool\n");
    r.fails(EOL, "plugins/q-kb/bin/tool: 1 line(s) with a CR");
    r.ok(&["build-manifest", "--write"]);
    assert!(r.read(manifest).contains("\"bin/tool\""));

    r.write("plugins/q-kb/boot/start.sh", "a\n");
    r.write("plugins/q-kb/boot/bin/kept", "a\n");
    r.fails(BM, "ERROR q-kb: listed but missing: bin/tool\n");
    r.ok(&["build-manifest", "--write"]);
    let text = r.read(manifest);
    assert!(!text.contains("\"bin/tool\"") && text.contains("\"boot/bin/kept\""), "{text}");
    r.write("plugins/q-kb/bin/other", "b\r\n");
    r.ok(BM);
    r.ok(EOL);
    // budget: the text always loaded is not looked for there either
    r.replace("tools/budget.json", "\"rules/*.md\"", "\"*.md\"");
    r.write("plugins/q-kb/bin/big.md", &"x".repeat(5000));
    r.ok(BC); // 5,000 characters would be over the 400 of a plugin
    // the neighbour without boot/ is unchanged
    r.write("plugins/q-flow/bin/tool", "a\r\n");
    r.fails(BM, "ERROR q-flow: not listed: bin/tool\n");
    r.fails(EOL, "plugins/q-flow/bin/tool: 1 line(s) with a CR");
}

// ------------------------------------------------------------------------- rules-check: the 4.0 sentences

#[test]
fn rules_of_a_skill_with_and_without_a_q_command() {
    let r = Repo::empty();
    r.write("plugins/q-code/.claude-plugin/plugin.json", "{\"name\": \"q-code\"}\n");
    let sentence = |id: &str| RULES.iter().find(|x| x.id == id).expect(id).sentence;
    let skill = "plugins/q-code/skills/change/SKILL.md";
    let head = "---\nname: change\n---\n";
    // L6 only where a q command is named
    r.write(skill, &format!("{head}Run `q code checks run` first.\n"));
    let line = "q-code:change: missing the standard sentence of L1, L5, L6";
    assert!(r.ok(&["rules-check"]).contains(&format!("WARN  {line}")));
    r.fails(&["rules-check", "--strict"], &format!("ERROR {line}"));
    let body = format!("{}\n{}\n\n```\nq code checks run\n```\n\n{}\n", sentence("L1"), sentence("L5"), sentence("L6"));
    r.write(skill, &format!("{head}{body}"));
    r.ok(&["rules-check", "--strict"]);
    // no q command: L6 is not asked for; "q codes" is not a command
    r.write(skill, &format!("{head}{}\n{}\nSee `q codes`.\n", sentence("L1"), sentence("L5")));
    r.ok(&["rules-check", "--strict"]);
}

/// docs/maintainers/COMMON-RULES.md holds every sentence of the table.
#[test]
fn common_rules_page_matches_the_table() {
    let page = include_str!("../../../../docs/maintainers/COMMON-RULES.md");
    for rule in RULES {
        assert!(page.contains(rule.sentence), "{}", rule.id);
    }
}

/// `q` carries copies of files that the plugins also ship: change both.
#[test]
fn files_built_into_q_match_the_plugins() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let read = |rel: String| {
        let text = std::fs::read_to_string(root.join(&rel));
        text.unwrap_or_else(|e| panic!("{rel}: {e}")).replace("\r\n", "\n")
    };
    for (built_in, plugin) in [
        ("qflow/src/data/agents/models.json", "q-flow/config/models.json"),
        ("qflow/src/data/agents/prices.json", "q-flow/config/prices.json"),
        ("qflow/src/data/agents/agent.example.json", "q-flow/templates/agents/agent.example.json"),
        ("qsetup/src/data/workflow.config.example.json", "q-flow/config/workflow.config.example.json"),
        ("qsetup/src/data/workflow.config.team.json", "q-flow/config/workflow.config.team.json"),
        ("qkb/src/data/glossary-common.md", "q-kb/engine/references/glossary-common.md"),
    ] {
        assert!(read(format!("rust/crates/{built_in}")) == read(format!("plugins/{plugin}")), "{built_in} != plugins/{plugin}");
    }
}

// ------------------------------------------------------------------------------------------------ public text

/// Finding codes and labels of internal plans do not belong in a public repository. The rule ids C1..C9 of q-code
/// and its quoted key "c4" stay allowed.
struct ReviewCodes([qlib::re::Re; 2]);

impl ReviewCodes {
    fn new() -> ReviewCodes {
        let re = |p: &str| qlib::re::Re::new(p, 0).expect("pattern");
        ReviewCodes([
            re(r"(?i)\bF-\d{2}\b|\(W\d\b|\bW\d part\b|\btest_f\d{2}_|\bcard \d{3}\b"),
            re(r#"TARGET-PLAN|\b[FG]-\d\b|(?:^|[^\w"'])c4(?:$|[^\w"'])|\(A\d"#),
        ])
    }
    fn hit(&self, line: &str) -> bool {
        // the plain search first: the patterns are slow in a debug build
        let low = line.to_ascii_lowercase();
        let near = ["f-", "g-", "(w", " part", "test_f", "card ", "target-plan", "c4", "(a"];
        near.iter().any(|w| low.contains(w)) && self.0.iter().any(|re| re.is_match(line))
    }
}

#[test]
fn review_codes_are_caught_and_ordinary_text_is_not() {
    let codes = ReviewCodes::new();
    for line in ["# fix F-12 here", "(card 999)", "(W2 part)", "part A (TARGET-PLAN A6)", "# G-1: two parts", "# c4 eval: report", "# switches (A2)"] {
        assert!(codes.hit(line), "{line}");
    }
    for line in ["\"c4_fail\": \"FAIL C4 Fix: hint\"", "x == \"c4\"", "F-key", "SHA-256", "UTF-8", "/q-kb:update", "A4 paper"] {
        assert!(!codes.hit(line), "{line}");
    }
}

#[test]
fn no_review_codes_in_this_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    if !root.join(".claude-plugin/marketplace.json").is_file() {
        return;
    }
    let ends = [".py", ".md", ".json", ".sh", ".txt", ".yml", ".yaml"];
    let codes = ReviewCodes::new();
    let mut found = Vec::new();
    for rel in qdev::repo_lib::walk_files(&root) {
        if rel.starts_with("rust/target/") || !ends.iter().any(|e| rel.ends_with(e)) {
            continue;
        }
        let text = std::fs::read(root.join(&rel)).expect("read");
        let text = String::from_utf8_lossy(&text);
        found.extend(text.lines().enumerate().filter(|(_, l)| codes.hit(l)).map(|(i, _)| format!("{rel}:{}", i + 1)));
    }
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn only_q_core_has_hooks_and_they_are_the_ones_in_boot() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    if !root.join("plugins/q-core").is_dir() {
        return;
    }
    for (name, folder) in qdev::repo_lib::plugin_dirs(&root) {
        assert_eq!(folder.join("hooks").exists(), name == "q-core", "{name}");
    }
    let read = |rel: &str| std::fs::read(root.join("plugins/q-core").join(rel)).expect("read");
    assert!(read("hooks/hooks.json") == read("boot/hooks.json"), "copy boot/hooks.json over hooks/hooks.json");
}
