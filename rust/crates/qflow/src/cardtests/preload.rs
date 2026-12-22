//! test_cards_preload.py: CLAUDE.md, its @imports (not inside code, up to 5 levels, outside / missing listed),
//! .claude/rules/*.md without paths: counted, with paths: not counted, limits from the config (bytes, lines per file).

use crate::preload::{has_paths_key, imports_of};
use crate::testkit::{Ran, Tree, json, solo_tree};

/// The first column of the line of `rel`.
fn size_of<'a>(r: &'a Ran, rel: &str) -> Option<&'a str> {
    r.out.lines().find(|l| l.split_whitespace().next_back() == Some(rel)).and_then(|l| l.split_whitespace().next())
}

#[track_caller]
fn fails(t: &Tree, parts: &[&str]) -> Ran {
    let r = t.run(&["preload"]);
    assert_eq!(r.exit, 1, "{}", r.out);
    parts.iter().for_each(|p| {
        r.has(p);
    });
    r
}

fn limits(t: &Tree, preload: &str) {
    t.set_cfg(|c| c["preload"] = json(preload));
}

fn project(tag: &str) -> Tree {
    let t = solo_tree(tag);
    let main =
        "Rules\n@docs/a.md\n`@docs/code.md`\n```\n@docs/fenced.md\n```\n@~/home.md\n@docs/missing.md\n@../outside.md\n";
    for (rel, text) in [
        ("CLAUDE.md", main),
        ("docs/a.md", "A @docs/b.md and @c.md\n"), // relative to docs/
        ("docs/c.md", "C\n"),
        ("docs/code.md", "never counted\n"),
        ("docs/fenced.md", "never counted\n"),
        (".claude/rules/always.md", "always loaded\n"),
        (".claude/rules/sub/also.md", "---\nname: x\n---\nalso always\n"),
        (".claude/rules/scoped.md", "---\npaths:\n  - \"src/**\"\n---\nonly for src\n"),
    ] {
        t.write(rel, text);
    }
    t
}

#[test]
fn counts_imports_and_rules() {
    let t = project("preload");
    let before = t.hash();
    let r = t.run(&["preload"]);
    r.ok().has("missing").has("outside, not measured").has("rule with paths:, not counted").has("preload: OK");
    let mut total = 0;
    for rel in ["CLAUDE.md", "docs/a.md", "docs/c.md", ".claude/rules/always.md", ".claude/rules/sub/also.md"] {
        let size = t.read(rel).len();
        assert_eq!(size_of(&r, rel), Some(&*size.to_string()), "{rel}");
        total += size;
    }
    // relative to docs/: docs/docs/b.md is missing
    for rel in ["docs/docs/b.md", "docs/missing.md", ".claude/rules/scoped.md", "~/home.md", "../outside.md"] {
        assert_eq!(size_of(&r, rel), Some("-"), "{rel}");
    }
    r.lacks("code.md").lacks("fenced.md").has(&format!("loaded every turn {total} bytes"));
    assert_eq!(t.hash(), before, "read-only");
}

#[test]
fn byte_limits() {
    let t = project("preload-kb");
    t.write("CLAUDE.md", &"a".repeat(27 * 1024));
    t.run(&["preload"]).ok().has("preload: WARN");
    t.write("CLAUDE.md", &"a".repeat(31 * 1024));
    fails(&t, &["preload: FAIL - CLAUDE.md above claude_md_max_kb"]);
    let t = project("preload-total");
    limits(&t, r#"{"total_max_kb": 1}"#);
    t.write(".claude/rules/big.md", &"b".repeat(2048));
    fails(&t, &["total above total_max_kb"]);
    limits(&t, r#"{"total_max_kb": "x"}"#);
    fails(&t, &["REFUSED"]);
}

#[test]
fn no_claude_md() {
    solo_tree("preload-none").run(&["preload"]).ok().has("CLAUDE.md 0 bytes");
}

#[test]
fn import_cycle_and_depth() {
    let t = solo_tree("preload-cycle");
    t.write("CLAUDE.md", "@l1.md\n");
    for i in 1..8 {
        t.write(&format!("l{i}.md"), &format!("@l{}.md @CLAUDE.md\n", i + 1));
    }
    let r = t.run(&["preload"]);
    assert!(size_of(r.ok(), "l5.md").is_some());
    assert_eq!(size_of(&r, "l6.md"), None, "at most 5 levels below CLAUDE.md");
    assert_eq!(r.out.matches(" CLAUDE.md\n").count(), 1, "a cycle is measured once");
}

/// CLAUDE.md 3 lines, AGENTS.md (import) 120 lines, a rule of 60 lines, a scoped rule of 204 lines.
fn lines_project(tag: &str) -> Tree {
    let t = solo_tree(tag);
    t.write("CLAUDE.md", &["Rules", "@AGENTS.md", "end", ""].join("\n"));
    t.write("AGENTS.md", &"x\n".repeat(120));
    t.write(".claude/rules/plain.md", &"r\n".repeat(60));
    t.write(".claude/rules/scoped.md", &format!("---\npaths:\n  - \"src/**\"\n---\n{}", "s\n".repeat(200)));
    t
}

#[test]
fn line_limits_off_by_default() {
    let t = lines_project("preload-off");
    t.write(".claude/rules/huge.md", &"h\n".repeat(5000));
    t.run(&["preload"]).ok().has("preload: OK").lacks("lines:");
    limits(&t, r#"{"import_max_lines": 0, "rule_max_lines": ""}"#);
    t.run(&["preload"]).ok();
}

#[test]
fn line_limits_at_the_limit_pass() {
    let t = lines_project("preload-at");
    limits(&t, r#"{"claude_md_max_lines": 3, "import_max_lines": 120, "rule_max_lines": 60}"#);
    t.run(&["preload"]).ok().has("preload: OK").lacks("lines:"); // the rule with paths: is not checked
    t.write(".claude/rules/nofinalnewline.md", "a\nb"); // 2 lines, last one without newline
    t.write(".claude/rules/empty.md", ""); // 0 lines
    limits(&t, r#"{"rule_max_lines": 2}"#);
    let r = fails(&t, &["lines: 60 (max 2)  .claude/rules/plain.md", "1 file(s) above a line limit"]);
    assert!(!r.out.rsplit("preload:").next().unwrap().contains("nofinalnewline"), "{}", r.out);
    assert!(!r.out.rsplit("lines:").next().unwrap().contains("empty.md"), "{}", r.out);
}

#[test]
fn line_limit_over_fails() {
    let t = lines_project("preload-over");
    limits(&t, r#"{"import_max_lines": 120, "rule_max_lines": 60}"#);
    t.write("AGENTS.md", &"x\n".repeat(121));
    let line = "lines: 121 (max 120)  AGENTS.md";
    fails(&t, &[line, "preload: FAIL - 1 file(s) above a line limit: AGENTS.md 121 > 120"]);
    t.write("AGENTS.md", &"x\n".repeat(120));
    t.write(".claude/rules/plain.md", &"r\n".repeat(61));
    fails(&t, &["lines: 61 (max 60)  .claude/rules/plain.md"]);
    limits(&t, r#"{"claude_md_max_lines": 2, "import_max_lines": 50}"#);
    fails(&t, &["lines: 3 (max 2)  CLAUDE.md", "lines: 120 (max 50)  AGENTS.md", "2 file(s) above a line limit"]);
}

#[test]
fn line_limit_rule_with_paths_not_checked() {
    let t = lines_project("preload-scoped");
    limits(&t, r#"{"rule_max_lines": 60}"#);
    let r = t.run(&["preload"]);
    let after = r.ok().out.rsplit("rule with paths:, not counted").next().unwrap();
    assert!(!after.split_once('\n').unwrap().1.contains("scoped"), "{}", r.out);
}

#[test]
fn line_limit_bad_value_refused() {
    let t = lines_project("preload-bad");
    for bad in [r#""x""#, "-1", "1.5", "true"] {
        limits(&t, &format!(r#"{{"rule_max_lines": {bad}}}"#));
        t.run(&["preload"]).refused(r"preload\.rule_max_lines");
    }
}

#[test]
fn helpers() {
    let mail = "mail(at)c.org".replace("(at)", "@");
    let text = ["x @a.md, `@b.md`", &mail, "```", "@d.md", "```", "@e/f.md."].join("\n");
    assert_eq!(imports_of(&text), ["a.md", "e/f.md"]);
    assert!(has_paths_key("---\npaths: [\"a/**\"]\n---\n"));
    assert!(!has_paths_key("text\n---\npaths: x\n---\n"));
    assert!(!has_paths_key("---\nname: p\n  paths: nested\n---\n"));
}
