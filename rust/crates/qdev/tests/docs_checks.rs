//! readme-check, refs-check, rename-map-check, strings-check: green on a right tree, red on a broken one. From
//! tools/tests/test_readme_check.py, test_strings_check.py and the Refs / Readme / rename-map tests of
//! test_maint_checks.py and test_tools.py.

#![allow(clippy::expect_used, clippy::indexing_slicing)]

use qlib::pyjson::{self, Map, Opts, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A temporary tree, removed at the end of the test.
struct Tree(PathBuf);

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Tree {
    fn new() -> Tree {
        Tree(qlib::fs::temp_dir("qdev-docs-").expect("temp dir"))
    }
    fn at(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.0.clone(), |p, x| p.join(x))
    }
    fn put(&self, rel: &str, text: &str) {
        let path = self.at(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }
    fn swap(&self, rel: &str, old: &str, new: &str) {
        let text = std::fs::read_to_string(self.at(rel)).expect("read");
        assert!(text.contains(old), "test setup: {old:?} not in {rel}");
        self.put(rel, &text.replacen(old, new, 1));
    }
    fn remove(&self, rel: &str) {
        std::fs::remove_file(self.at(rel)).expect("remove");
    }
    /// `qdev <command> --root <tree> <extra>`: exit code, output.
    fn run(&self, command: &str, extra: &[&str]) -> (i32, String) {
        qdev(command, &self.0, extra)
    }
    /// The command must end with `code` and print every line part of `expect`.
    fn expect(&self, command: &str, extra: &[&str], code: i32, expect: &[&str]) -> String {
        let (got, out) = self.run(command, extra);
        assert_eq!(got, code, "{out}");
        for part in expect {
            assert!(out.contains(part), "{part:?} not in\n{out}");
        }
        out
    }
}

fn qdev(command: &str, root: &Path, extra: &[&str]) -> (i32, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_qdev"))
        .arg(command)
        .arg("--root")
        .arg(root)
        .args(extra)
        .current_dir(repo())
        .output()
        .expect("start qdev");
    let text = [done.stdout, done.stderr].concat();
    (done.status.code().unwrap_or(-1), String::from_utf8_lossy(&text).into_owned())
}

fn repo() -> PathBuf {
    qlib::fs::abspath(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join(".."))
}

#[test]
fn the_repository_passes_every_check() {
    for command in ["readme-check", "refs-check", "docs-check", "rename-map-check", "strings-check"] {
        let (code, out) = qdev(command, &repo(), &[]);
        assert_eq!(code, 0, "{command}\n{out}");
        assert!(out.contains("OK (0 error(s)"), "{out}");
    }
}

#[test]
fn bad_use_is_exit_2_and_quiet_prints_the_verdict_only() {
    for command in ["readme-check", "refs-check", "docs-check", "rename-map-check", "strings-check"] {
        assert_eq!(qdev(command, &repo(), &["--nope"]).0, 2, "{command}");
    }
    let t = Tree::new();
    let out = t.expect("rename-map-check", &["-q"], 1, &["rename-map: FAIL (1 error(s)"]);
    assert_eq!(out.lines().count(), 1, "{out}");
}

// ---------------------------------------------------------------- readme-check

const LEVELS: [&str; 7] = ["size", "skill_size", "pair", "images", "sections", "icons", "version"];
const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"1\" height=\"1\"/></svg>\n";
const ROOT_VI: &str = "Tiếng Việt · [English](README.en.md)\n\n# ai-skills: 2 gói skill\n\nPhiên bản 2.3.0 · Gói: `q-kb`, \
    `q-flow`.\n\n## ⏱️ Tóm tắt\n\nBộ này gồm hai gói.\n\n## 🧩 Các gói\n\n| Gói | Việc |\n|---|---|\n| `q-kb` | tra |\n";
const ROOT_EN: &str = "[Tiếng Việt](README.md) · English\n\n# ai-skills: 2 plugins\n\nVersion 2.3.0 · Plugins: `q-kb`, \
    `q-flow`.\n\n## ⏱️ Summary\n\nThis set has two plugins.\n\n## 🧩 The plugins\n\n| Plugin | Job |\n|---|---|\n\
    | `q-kb` | look up |\n";
const PLUGIN: &str = "First line\n\n# 📚 q-kb: one\n\n{ver} 2.3.0 · Apache License 2.0\n\n## 🪪 Plugin card\n\n| A | B |\n\
    |---|---|\n| x | y |\n\n## 🔬 Inside\n\n![Figure](docs/img/k1.{lang}.svg)\n\n1. `qkb status`\n\n## 📦 Install\n\n\
    Unzip `q-kb-v2.3.0.zip`.\n\n### ✅ Check\n\n- [ ] ok\n\n## More\n\n{ver} 2.2.0 added a line.\n";

fn budget(t: &Tree, change: impl FnOnce(&mut Map<String, Value>)) {
    let path = t.at("tools/budget.json");
    let from = if path.is_file() { path } else { repo().join("tools").join("budget.json") };
    let mut data = pyjson::load_file(&from).expect("budget.json");
    change(data["readme"].as_object_mut().expect("readme object"));
    t.put("tools/budget.json", &pyjson::dumps(&data, Opts::utf8().indent(2)));
}

fn level(t: &Tree, keys: &[&str], value: &str) {
    budget(t, |b| {
        for key in keys {
            b["level"][*key] = value.into();
        }
    });
}

/// Root README pair, plugin q-kb with a README pair and a figure with its spec, plugin q-flow without README; every
/// check at level "warn".
fn readme_tree() -> Tree {
    let t = Tree::new();
    t.put(
        ".claude-plugin/marketplace.json",
        r#"{"metadata": {"version": "2.3.0"}, "plugins": [{"name": "q-kb"}, {"name": "q-flow"}]}"#,
    );
    for name in ["q-kb", "q-flow"] {
        t.put(&format!("plugins/{name}/.claude-plugin/plugin.json"), &format!(r#"{{"name": "{name}", "version": "2.3.0"}}"#));
    }
    t.put("README.md", ROOT_VI);
    t.put("README.en.md", ROOT_EN);
    for (file, ver, lang) in [("README.md", "Phiên bản", "vi"), ("README.en.md", "Version", "en")] {
        t.put(&format!("plugins/q-kb/{file}"), &PLUGIN.replace("{ver}", ver).replace("{lang}", lang));
        t.put(&format!("plugins/q-kb/docs/img/k1.{lang}.svg"), SVG);
        t.put(&format!("plugins/q-kb/docs/img/k1.{lang}.json"), "{}\n");
    }
    level(&t, &LEVELS, "warn");
    t
}

#[test]
fn readme_right_tree_passes_strict() {
    let t = readme_tree();
    t.expect("readme-check", &["--strict"], 0, &["readme: OK (0 error(s), 0 warning(s))", "4 README file(s)"]);
    // a spec without the language part, or as .csv, counts too
    t.remove("plugins/q-kb/docs/img/k1.vi.json");
    t.put("plugins/q-kb/docs/img/k1.csv", "a\n");
    t.expect("readme-check", &["--strict"], 0, &["0 warning(s)"]);
}

#[test]
fn readme_template_passes_sections_icons_and_pair() {
    let t = readme_tree();
    for name in ["README.md", "README.en.md"] {
        let from = repo().join("tools").join("templates").join("readme").join(name);
        t.put(&format!("plugins/q-kb/{name}"), &std::fs::read_to_string(from).expect("template"));
    }
    level(&t, &["size", "pair", "sections", "icons", "version"], "error");
    let out = t.expect("readme-check", &[], 0, &[]);
    for bad in ["ERROR", "no heading with", "icon set", "headings, figures, tables"] {
        assert!(!out.contains(bad), "{out}");
    }
}

#[test]
fn red_readme_count_name_and_version() {
    let t = readme_tree();
    t.swap("README.md", "2 gói skill", "bốn gói skill");
    t.swap("README.en.md", "`q-flow`", "q-flow");
    t.swap("README.en.md", "two plugins.", "two plugins, tag `v2.1.0`, not `x/v2.0.0`; 4 zip gói, one plugin.");
    t.swap("README.md", "gồm hai gói.", "gồm hai gói cả bộ, `qkit-v2.1.0.zip`.");
    let lines = [
        "ERROR README.md:3: 'bốn gói' but marketplace.json has 2 plugins; write 2",
        "ERROR README.en.md: plugin `q-flow` of marketplace.json is not named",
        "ERROR README.en.md:9: tag v2.1.0; the bundle version is 2.3.0",
        "ERROR README.md:9: qkit-v2.1.0 names version 2.1.0; the bundle version is 2.3.0",
        "readme: FAIL (4 error(s)",
    ];
    t.expect("readme-check", &["--strict"], 1, &lines);
    t.expect("readme-check", &[], 0, &["WARN  README.md:3: 'bốn gói'"]);
}

#[test]
fn red_readme_size() {
    let t = readme_tree();
    let fill = 13 * 1024 - ROOT_VI.len();
    t.put("README.md", &format!("{ROOT_VI}{}\n", "x".repeat(fill - 1)));
    t.expect("readme-check", &[], 0, &["WARN  README.md: 13312 bytes > 12288 (budget.json readme.max_bytes)"]);
    level(&t, &["size"], "error");
    t.expect("readme-check", &[], 1, &["ERROR README.md: 13312 bytes > 12288"]);
}

#[test]
fn red_skill_readme_size_stays_a_warning_with_strict() {
    let t = readme_tree();
    for name in ["README.md", "README.en.md"] {
        t.put(&format!("plugins/q-kb/skills/search/{name}"), &format!("# s\n\n{}\n", "x".repeat(17000)));
    }
    t.expect("readme-check", &["--strict"], 0, &["WARN  plugins/q-kb/skills/search/README.md: 17006 bytes > 16384"]);
    level(&t, &["skill_size"], "error");
    t.expect("readme-check", &[], 1, &["(budget.json readme.skill_max_bytes)"]);
}

#[test]
fn red_readme_pair() {
    let t = readme_tree();
    t.swap("README.en.md", "## 🧩 The plugins\n", "The plugins:\n");
    t.swap("plugins/q-kb/README.md", "1. `qkb status`", "```mermaid\na --> b\n```\n\n| X |\n|---|\n| y |");
    t.put("docs/guide/auto.md", "# A\n");
    let lines = [
        "README.md / README.en.md: headings, figures, tables 3 / 0 / 1 vs 2 / 0 / 1",
        "plugins/q-kb/README.md / README.en.md: headings, figures, tables 6 / 2 / 2 vs 6 / 1 / 1",
        "docs/guide/auto.md: no auto.en.md next to it",
    ];
    t.expect("readme-check", &[], 0, &lines);
    t.expect("readme-check", &["--strict"], 1, &lines);
}

#[test]
fn red_readme_images() {
    let t = readme_tree();
    t.remove("plugins/q-kb/docs/img/k1.en.json");
    t.swap("README.md", "Bộ này gồm hai gói.", "![H](docs/img/h%201.svg) `![x](no.svg)` ![w](https://example.com/a.svg)");
    t.swap("README.en.md", "This set has two plugins.", "<img alt=\"h\" src=\"docs/img/h1.svg\">");
    let lines = [
        "plugins/q-kb/README.en.md:15: image docs/img/k1.en.svg has no spec next to it (k1.en.json or k1.en.csv)",
        "README.md:9: image docs/img/h%201.svg not found",
        "README.en.md:9: image docs/img/h1.svg not found",
    ];
    let out = t.expect("readme-check", &[], 0, &lines);
    assert!(!out.contains("no.svg") && !out.contains("example.com"), "{out}");
    level(&t, &["images"], "error");
    t.expect("readme-check", &[], 1, &["FAIL (3 error(s)"]);
    // %20 is a space
    t.put("docs/img/h 1.svg", SVG);
    t.put("docs/img/h 1.csv", "a\n");
    t.expect("readme-check", &[], 1, &["FAIL (2 error(s)"]);
}

#[test]
fn large_svg_and_long_summary_stay_warnings_with_strict() {
    let t = readme_tree();
    t.put("plugins/q-kb/docs/img/k1.vi.svg", &format!("{SVG}<!-- {} -->", "x".repeat(13000)));
    t.swap("README.md", "Bộ này gồm hai gói.", &"từ ".repeat(650));
    let lines = ["WARN  plugins/q-kb/docs/img/k1.vi.svg: SVG 13", "WARN  README.md:7: summary section has 650 words > 600"];
    t.expect("readme-check", &["--strict"], 0, &lines);
}

#[test]
fn red_readme_sections_and_icons() {
    let t = readme_tree();
    t.swap("plugins/q-kb/README.md", "## 🪪 ", "## ");
    t.swap("README.md", "## 🧩 Các gói", "## 🐍 Các gói");
    t.swap("README.en.md", "## 🧩 The plugins", "## 🧩 📦 The plugins");
    let lines = [
        "plugins/q-kb/README.md: no heading with 🪪 (plugin card)",
        "README.md:11: heading icon 🐍 is not in the icon set",
        "README.en.md:11: 2 icons in one heading; at most one",
    ];
    t.expect("readme-check", &[], 0, &lines);
    level(&t, &["sections"], "error");
    t.expect("readme-check", &[], 1, &["ERROR plugins/q-kb/README.md: no heading with 🪪", "WARN  README.md:11"]);
    level(&t, &["icons"], "error");
    t.expect("readme-check", &[], 1, &["FAIL (3 error(s)"]);
}

#[test]
fn red_readme_version() {
    let t = readme_tree();
    t.swap("README.md", "Phiên bản 2.3.0", "Phiên bản 2.2.1");
    t.swap("plugins/q-kb/README.md", "q-kb-v2.3.0.zip", "q-kb-v2.2.1.zip");
    t.put("plugins/q-kb/.claude-plugin/plugin.json", r#"{"name": "q-kb", "version": "2.4.0"}"#);
    level(&t, &["version"], "error");
    let lines = [
        "ERROR README.md:5: 'Phiên bản 2.2.1' but metadata.version of marketplace.json is 2.3.0; write 2.3.0",
        "plugins/q-kb/README.en.md:5: 'Version 2.3.0' but the version of plugins/q-kb/.claude-plugin/plugin.json is 2.4.0",
        "plugins/q-kb/README.md:21: q-kb-v2.2.1 names version 2.2.1; the plugin version is 2.4.0",
    ];
    let out = t.expect("readme-check", &[], 1, &lines);
    assert!(!out.contains("2.2.0"), "a version below the first ## heading is history\n{out}");
}

#[test]
fn red_readme_broken_inputs() {
    let t = readme_tree();
    level(&t, &["size"], "fatal");
    t.expect("readme-check", &[], 1, &["budget.json readme.level: 'size': 'fatal' is not a check"]);
    level(&t, &["size"], "warn");
    budget(&t, |b| b["max_bytes"] = "12288".into());
    t.expect("readme-check", &[], 1, &["budget.json readme.max_bytes: '12288' has the wrong type"]);
    t.put("tools/budget.json", "{}");
    t.expect("readme-check", &[], 1, &["budget.json has no \"readme\" object"]);
    t.put("tools/budget.json", "{");
    t.expect("readme-check", &[], 1, &["budget.json not readable"]);
    t.remove("README.en.md");
    t.expect("readme-check", &[], 1, &["ERROR README.en.md missing"]);
    t.swap(".claude-plugin/marketplace.json", "2.3.0", "2.3");
    t.expect("readme-check", &[], 1, &["metadata.version '2.3' is not SemVer"]);
    t.remove(".claude-plugin/marketplace.json");
    t.expect("readme-check", &[], 1, &["marketplace.json not readable"]);
}

#[test]
fn budget_icons_equal_the_standards_table() {
    let data = pyjson::load_file(&repo().join("tools").join("budget.json")).expect("budget.json");
    let icons: Vec<&str> = data["readme"]["icons"].as_array().expect("icons").iter().filter_map(Value::as_str).collect();
    let text = std::fs::read_to_string(repo().join("docs").join("maintainers").join("STANDARDS.md")).expect("STANDARDS.md");
    let part = text.split_once("### Icon set").expect("Icon set").1;
    let part = part.split("\n#").next().unwrap_or(part);
    let table: Vec<&str> = part
        .lines()
        .filter(|l| l.starts_with("| ") && l.matches('|').count() == 4)
        .filter_map(|l| l.split('|').nth(2).map(str::trim))
        .filter(|c| !["Icon", "---"].contains(c))
        .collect();
    assert_eq!((icons.len(), &table), (23, &icons));
}

// ---------------------------------------------------------------- refs-check

const SKILL: &str = "plugins/q-kb/skills/search/SKILL.md";

/// Plugin q-kb: skill `search` that names a template and an engine page, skill `index`.
fn refs_tree() -> Tree {
    let t = Tree::new();
    t.put("plugins/q-kb/.claude-plugin/plugin.json", "{}");
    t.put("plugins/q-flow/.claude-plugin/plugin.json", "{}");
    t.put("plugins/q-kb/engine/references/words.md", "x\n");
    t.put("plugins/q-kb/templates/pages/topic.md", "x\n");
    t.put("plugins/q-kb/skills/index/SKILL.md", "---\nname: index\n---\n");
    t.put("plugins/q-kb/skills/index/references/graph.md", "x\n");
    t.put("plugins/q-kb/skills/search/references/a.md", "x\n");
    t.put(
        SKILL,
        "---\nname: search\nallowed-tools: Bash(cat .qkb/engine/templates/pages/topic.md), Read\n---\n\
         See `references/a.md`, [a](references/a.md#top), `<skill dir>/references/a.md`, /index `references/graph.md`.\n\n\
         ```\ncat \"${CLAUDE_PLUGIN_ROOT}/engine/references/words.md\"\ncat <plugin>/templates/pages/topic.md\n```\n",
    );
    t
}

fn add(t: &Tree, line: &str) {
    let text = std::fs::read_to_string(t.at(SKILL)).expect("SKILL.md");
    t.put(SKILL, &format!("{text}{line}\n"));
}

#[test]
fn refs_right_tree_passes() {
    let t = refs_tree();
    t.expect("refs-check", &[], 0, &["refs: OK (0 error(s), 0 warning(s)) - 7 reference(s) in 2 SKILL.md"]);
    // project files, placeholders and web addresses are left alone
    add(&t, "`docs/cards/<card>/log.md`, `CLAUDE.md`, `sprint/S-YYYY.md`, `.workflow/local/x`, `a/*.md`, https://example.invalid/x.md, [w](https://example.invalid)");
    t.expect("refs-check", &[], 0, &["7 reference(s)"]);
}

#[test]
fn red_refs_missing_files() {
    let t = refs_tree();
    t.remove("plugins/q-kb/skills/search/references/a.md");
    let missing = "references/a.md, which does not exist (plugins/q-kb/skills/search/references/a.md); fix the path";
    let line = format!("ERROR {SKILL}:5: reference names {missing}");
    let link = format!("{SKILL}:5: link names references/a.md#top, which does not exist");
    t.expect("refs-check", &[], 1, &[&line, &link, "FAIL (3 error(s)"]);
}

#[test]
fn red_refs_other_skill_only_counts_when_named() {
    let t = refs_tree();
    add(&t, "`references/graph.md`");
    t.expect("refs-check", &[], 1, &["SKILL.md:11: reference names references/graph.md", "FAIL (1 error(s)"]);
}

#[test]
fn red_refs_file_after_placeholder_and_in_install_folder() {
    let t = refs_tree();
    t.remove("plugins/q-kb/engine/references/words.md");
    t.remove("plugins/q-kb/templates/pages/topic.md");
    let lines = [
        "SKILL.md:3: tool names .qkb/engine/templates/pages/topic.md, which does not exist (plugins/q-kb/templates/pages/topic.md)",
        "SKILL.md:8: reference names @PLUGIN/engine/references/words.md",
        "SKILL.md:9: reference names @PLUGIN/templates/pages/topic.md",
        "FAIL (3 error(s)",
    ];
    t.expect("refs-check", &[], 1, &lines);
}

/// 4.0 installs no script and no hook: the old paths in a project lead nowhere.
#[test]
fn red_refs_old_install_folders() {
    let t = refs_tree();
    add(&t, "`.workflow/scripts/card.py`, `.workflow/hooks/lib/a.sh`, `.qkb/engine/scripts/qkb.py`");
    let lines = [
        "names .workflow/scripts/card.py, which does not exist (plugins/q-flow/scripts/card.py)",
        "names .workflow/hooks/lib/a.sh, which does not exist (plugins/q-flow/hooks/lib/a.sh)",
        "names .qkb/engine/scripts/qkb.py, which does not exist (plugins/q-kb/engine/scripts/qkb.py)",
    ];
    t.expect("refs-check", &[], 1, &lines);
}

#[test]
fn red_refs_unknown_q_command() {
    let t = refs_tree();
    add(&t, "`q write lint-txt a.md`, `q write` checks, `q kb find x`, `q version`, `q <group>`, `let q nope`, `q nogroup x`");
    // no command table in the tree: not checked
    t.expect("refs-check", &[], 0, &["7 reference(s)"]);
    t.put("rust/crates/qwrite/src/lib.rs", "const TABLE: X = &[\n    (\"write lint-text\", lint_text::main),\n];\n");
    t.put("rust/crates/qkb/src/lib.rs", "const TABLE: X = &[\n    (\"kb\", cli::main),\n];\n");
    t.put("rust/crates/qdev/src/lib.rs", "const TABLE: X = &[\n    (\"nogroup\", x::main),\n];\n");
    let lines = [
        "SKILL.md:11: command q write lint-txt: q has no such command",
        "SKILL.md:11: command q nogroup: q has no such command",
        "FAIL (2 error(s)",
    ];
    t.expect("refs-check", &[], 1, &lines);
}

// ---------------------------------------------------------------- rename-map-check

const MAP: &str = "shared/rename-map.json";
const ROW: &str = r#"{"kind": "skill", "package": "q-kb", "old": "kb-search", "new": "q-kb:search", "redirect": true, "remove_in": "9.0.0"}"#;

fn map_tree(rows: &[&str]) -> Tree {
    let t = Tree::new();
    t.put("plugins/q-kb/.claude-plugin/plugin.json", r#"{"name": "q-kb", "version": "3.1.0"}"#);
    t.put(SKILL, "x\n");
    t.put(MAP, &format!(r#"{{"schema": 1, "since": "2.0.0", "entries": [{}]}}"#, rows.join(",\n")));
    t
}

#[test]
fn rename_map_right_rows_pass() {
    let chain = ROW.replace("kb-search", "old-search").replace("q-kb:search", "kb-search");
    let gone = r#"{"kind": "tool", "package": "*", "old": "x.py", "new": null, "note": "gone", "redirect": false, "remove_in": "9.0.0"}"#;
    let new = gone.replace(r#""package": "*""#, r#""package": "q-stack""#).replace("x.py", "y.py");
    let t = map_tree(&[ROW, &chain, gone, &new]);
    t.expect("rename-map-check", &[], 0, &["rename-map: OK (0 error(s), 0 warning(s)) - 4 row(s)"]);
    let other = t.at("other.json");
    t.put("other.json", "[");
    t.expect("rename-map-check", &["--map", &other.to_string_lossy()], 1, &["cannot read the rename map: JSONDecodeError"]);
}

#[test]
fn red_rename_map_copy_in_q() {
    let copy = "rust/crates/qhook/src/data/rename-map.json";
    let t = map_tree(&[ROW]);
    t.put(copy, &std::fs::read_to_string(t.at(MAP)).expect("map"));
    t.expect("rename-map-check", &[], 0, &["rename-map: OK"]);
    t.put(copy, "{}");
    t.expect("rename-map-check", &[], 1, &[&format!("ERROR {copy} differs from shared/rename-map.json")]);
}

#[test]
fn red_rename_map_rows() {
    let cases = [
        (r#""kind": "skill""#, r#""kind": "word""#, "row 1: unknown kind 'word'"),
        (r#""package": "q-kb""#, r#""package": "q-none""#, "row 1: unknown package 'q-none'"),
        (r#""old": "kb-search", "#, "", "row 1: old missing"),
        (r#""old": "kb-search""#, r#""old": "search""#, "row 1: old skill search still exists in plugins/q-kb/skills/"),
        (r#""old": "kb-search""#, r#""old": "q-kb:docs""#, "row 1: old q-kb:docs must not hold the plugin name q-kb:"),
        (r#""new": "q-kb:search""#, r#""new": null"#, "row 1: new is null without a note"),
        (r#""new": "q-kb:search""#, r#""new": """#, "row 1: new must be a name or null"),
        (r#""new": "q-kb:search""#, r#""new": "q-kb:nope""#, "row 1: new skill q-kb:nope not found in plugins/q-kb/skills/"),
        (r#""new": "q-kb:search""#, r#""new": "kb-search""#, "row 1: new skill kb-search not found"),
        (r#""redirect": true"#, r#""redirect": 1"#, "row 1: redirect must be true or false"),
        (r#""kind": "skill""#, r#""kind": "tool""#, "row 1: only skill rows can have a redirect"),
        ("9.0.0", "9.0", "row 1: remove_in must be SemVer"),
        ("9.0.0", "2.0.0", "row 1: remove_in must be later than since"),
    ];
    for (old, new, want) in cases {
        let row = ROW.replace(old, new);
        assert_ne!(row, ROW, "test setup: {old}");
        map_tree(&[&row]).expect("rename-map-check", &[], 1, &[want]);
    }
    map_tree(&[ROW, ROW]).expect("rename-map-check", &[], 1, &["row 2: duplicate row skill q-kb kb-search"]);
    map_tree(&["1"]).expect("rename-map-check", &[], 1, &["row 1: not an object"]);
    let (there, back) = (ROW.replace("q-kb:search", "aa"), ROW.replace("kb-search", "aa").replace("q-kb:search", "kb-search"));
    map_tree(&[&there, &back]).expect("rename-map-check", &[], 1, &["row 1: the chain of skill names from kb-search loops"]);
}

#[test]
fn red_rename_map_header_and_due_row() {
    let t = map_tree(&[&ROW.replace("9.0.0", "3.1.0")]);
    t.expect("rename-map-check", &[], 0, &["WARN  row 1: skill kb-search is due for removal in 3.1.0 (plugin q-kb is at 3.1.0)"]);
    t.put(MAP, r#"{"schema": 2, "since": "x", "entries": []}"#);
    t.expect("rename-map-check", &[], 1, &["schema must be 1", "since must be SemVer", "entries must be a non-empty list"]);
    t.remove(MAP);
    t.expect("rename-map-check", &[], 1, &["cannot read the rename map: FileNotFoundError"]);
}

// ---------------------------------------------------------------- strings-check

const TABLES: &str = "rust/crates/qx/src/data/i18n";

/// Three equal tables in `TABLES`.
fn strings_tree() -> Tree {
    let t = Tree::new();
    for code in ["vi", "en", "ja"] {
        t.put(&format!("{TABLES}/{code}.json"), r#"{"x.hello": "text", "x.count": "{n} of {all}"}"#);
    }
    t
}

#[test]
fn strings_equal_tables_pass() {
    let t = strings_tree();
    // other JSON files of a crate, and tables outside src/data/, are not looked at
    t.put("rust/crates/qx/src/data/rules.json", "[]");
    t.put("rust/crates/qx/tests/i18n/vi.json", "{");
    t.expect("strings-check", &[], 0, &["strings: OK (0 error(s), 0 warning(s)) - 2 key(s) in 1 folder(s)"]);
}

#[test]
fn red_strings_keys_and_fields_differ() {
    let t = strings_tree();
    t.put(&format!("{TABLES}/en.json"), r#"{"x.hello": "text {who}", "x.count": "{all}: {n}", "x.more": "text"}"#);
    let lines = [
        format!("ERROR {TABLES}/vi.json: no text for x.more"),
        format!("ERROR {TABLES}/ja.json: no text for x.more"),
        format!("ERROR {TABLES}/en.json: x.hello has other {{fields}} than vi.json"),
        "FAIL (3 error(s)".to_owned(),
    ];
    t.expect("strings-check", &[], 1, &lines.each_ref().map(String::as_str));
}

#[test]
fn red_strings_table_missing_or_not_an_object() {
    let t = strings_tree();
    t.remove(&format!("{TABLES}/ja.json"));
    t.put(&format!("{TABLES}/en.json"), "[");
    let lines = [format!("ERROR {TABLES}/ja.json: missing"), format!("ERROR {TABLES}/en.json: not a JSON object of texts")];
    t.expect("strings-check", &[], 1, &lines.each_ref().map(String::as_str));
    t.put(&format!("{TABLES}/en.json"), r#"{"x.hello": 1, "x.count": "{n} of {all}"}"#);
    t.expect("strings-check", &[], 1, &[&format!("ERROR {TABLES}/en.json: not a JSON object of texts")]);
}

/// A tree without the Rust crates has nothing to compare; this repository has tables.
#[test]
fn strings_of_an_empty_tree_and_of_this_repository() {
    Tree::new().expect("strings-check", &[], 0, &["strings: OK (0 error(s), 0 warning(s)) - 0 key(s) in 0 folder(s)"]);
    let (_, out) = qdev("strings-check", &repo(), &[]);
    assert!(!out.contains(" in 0 folder(s)"), "{out}");
}

// ---------------------------------------------------------------- docs-check

const TABLE: &str = "pub const TABLE: &[(&str, Entry)] = &[\n    (\"kb\", cli::main),\n    (\"kb scan\", scan::main),\n];\n";

fn docs_tree() -> Tree {
    let t = Tree::new();
    t.put("rust/crates/qkb/src/lib.rs", TABLE);
    t.put("rust/crates/qkb/src/cli.rs", "Opt::flag(\"all\")");
    t.put("rust/crates/qkb/src/scan.rs", "Opt::flag(\"deep\")");
    t.put("ok.md", "target\n");
    t
}

#[test]
fn docs_of_this_repository_are_really_read() {
    let (code, out) = qdev("docs-check", &repo(), &[]);
    assert_eq!(code, 0, "{out}");
    let count = |word: &str| {
        let (before, _) = out.split_once(word).expect("count in the verdict");
        before.rsplit([' ', '-']).find_map(|n| n.parse::<usize>().ok()).unwrap_or(0)
    };
    assert!(count(" link(s)") > 300 && count(" option(s)") > 300, "the scan found almost nothing: {out}");
}

#[test]
fn red_docs_link_to_nothing() {
    let t = docs_tree();
    t.put(
        "doc.md",
        "[a](ok.md) [b](ok.md#top) [c](https://example.org/x.md) [d](#here) `[e](code.md)`\n```\n[f](block.md)\n```\n",
    );
    t.put("tools/templates/README.md", "[x](nope.md)\n");
    t.put("plugins/demo/evals/data/x.md", "[x](nope.md)\n");
    t.expect("docs-check", &[], 0, &["2 link(s)"]);
    t.put("doc.md", "[a](ok.md)\n[b](missing.md) [c](nothing/here.md#part)\n");
    t.expect("docs-check", &[], 1, &["doc.md: link missing.md points", "doc.md: link nothing/here.md#part points", "2 error(s)"]);
}

#[test]
fn red_docs_option_that_the_command_does_not_have() {
    let t = docs_tree();
    t.put(
        "doc.md",
        "`q kb scan x --deep --help` and `q kb list --all`, `q kb scan --cmd \"tool --other\"`, `tool --other`\n\n\
         Bash(q kb list *), Bash(q kb scan --deep)\n",
    );
    t.put("CHANGELOG.md", "`q kb scan --gone`\n");
    t.expect("docs-check", &[], 1, &["q kb scan has no option --cmd", "1 error(s)"]);
    // the option of another command of the group, a command that goes on in the next line, a full path
    t.put("doc.md", "`q kb scan --all`\n\n```bash\n<dir>/bin/q kb scan x \\\n  --fake\n```\n");
    t.expect(
        "docs-check",
        &[],
        1,
        &["doc.md:1: q kb scan has no option --all", "doc.md:4: q kb scan has no option --fake", "2 error(s)"],
    );
}
