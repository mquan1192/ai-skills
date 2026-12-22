//! `qdev rules-pack` on a small pack (CO-09: `staticcheck:`; CO-03: the Go group `PROJ`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)] // test helpers

use std::path::PathBuf;
use std::process::Command;

struct Tree(PathBuf);

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const HEAD: &str = "code\tlevel\tsince\tstatus\trule\tcheck\tsources\n";
const TOPIC: &str = "plugins/q-code/skills/go/references/go-project.md";

fn rule(code: &str, check: &str, sentence: &str) -> String {
    format!("{code}\thigh\t1.0\tstable\t{sentence}\t{check}\town\n")
}

impl Tree {
    fn new(name: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!("qdev-pack-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let tree = Tree(dir);
        tree.put("plugins/q-code/.claude-plugin/plugin.json", "{\"name\": \"q-code\"}\n");
        let rows = rule("GO-PROJ-01", "vet:waitgroup;staticcheck:SA2000", "Keep it.")
            + &rule("GO-PROJ-02", "scan:one-go", "Keep that.");
        tree.put("shared/rules/go.rules.tsv", &format!("{HEAD}{rows}"));
        tree.put("shared/rules/go.scan.tsv", "id\tcode\tscope\tpattern\none-go\tGO-PROJ-02\tcode\t\\bgoto\\b\n");
        tree.put("shared/rules/samples/go/one-go.bad.go", "package a\n");
        tree.put("shared/rules/samples/go/one-go.good.go", "package a\n");
        tree.put(TOPIC, "# Go\n\n- GO-PROJ-01 [high] Keep it.\n- GO-PROJ-02 [high] Keep that.\n");
        tree
    }
    fn put(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        std::fs::write(path, text).expect("write");
    }
    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.0.join(rel)).expect("read")
    }
    fn run(&self, extra: &[&str]) -> (i32, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_qdev"))
            .args(["rules-pack", "--root"])
            .arg(&self.0)
            .args(["--q", "no-such-q"])
            .args(extra)
            .output()
            .expect("qdev runs");
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.code().unwrap_or(-1), text)
    }
    fn fails(&self, expect: &str) {
        let (code, out) = self.run(&["--check"]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains(expect), "{expect:?} not in: {out}");
    }
}

#[test]
fn a_good_pack_passes_and_says_the_samples_were_not_scanned() {
    let tree = Tree::new("good");
    let (code, out) = tree.run(&["--check", "--lang", "go"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("rules-pack: OK (0 error(s), 1 warning(s)) - 2 rule(s), 1 pattern(s) with samples"), "{out}");
    assert!(out.contains("WARN  the samples were not scanned"), "{out}");
}

#[test]
fn a_changed_topic_line_fails_and_write_puts_it_back() {
    let tree = Tree::new("topic");
    tree.put(TOPIC, "# Go\n\n- GO-PROJ-01 [high] Keep this.\n- GO-PROJ-02 [high] Keep that.\n");
    tree.fails("the line of GO-PROJ-01 differs from the pack");
    let (code, out) = tree.run(&["--write"]);
    assert_eq!(code, 0, "{out}");
    assert!(tree.read(TOPIC).contains("- GO-PROJ-01 [high] Keep it.\n"));
    tree.put(TOPIC, "# Go\n\n- GO-PROJ-03 [high] Gone.\n");
    tree.fails("GO-PROJ-03 is not in the pack");
}

#[test]
fn bad_rows_are_named() {
    let tree = Tree::new("rows");
    let rows = rule("GO-PROJ-02", "scan:one-go", "Keep that.") + &rule("GO-PROJ-01", "staticchek:SA2000", "Keep it.");
    tree.put("shared/rules/go.rules.tsv", &format!("{HEAD}{rows}"));
    tree.fails("unknown check staticchek:SA2000");
    tree.fails("code GO-PROJ-01 is out of order");
    std::fs::remove_file(tree.0.join("shared/rules/samples/go/one-go.good.go")).expect("remove");
    tree.fails("samples/go/one-go.bad.go and .good.go are both needed");
}

#[test]
fn a_tree_without_a_pack_passes() {
    let tree = Tree::new("none");
    std::fs::remove_dir_all(tree.0.join("shared")).expect("remove");
    let (code, out) = tree.run(&[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("no rule pack in this tree"), "{out}");
}

#[test]
fn a_rust_test_group_and_its_examples() {
    let tree = Tree::new("rust");
    let topic = "plugins/q-code/skills/rust/references/rust-testing.md";
    let rows = rule("RUST-TEST-01", "read", "Test it.");
    tree.put("shared/rules/rust.rules.tsv", &format!("{HEAD}{rows}"));
    let examples = "```rust\npub fn one() -> u8 { 1 }\n```\n\n```rust,compile_fail\npub fn two() -> u8 { \"\" }\n```\n\n```rust,ignore\nnot code\n```\n";
    tree.put(topic, &format!("- RUST-TEST-01 [high] Test it.\n\n{examples}"));
    let (code, out) = tree.run(&["--lang", "rust", "--compile"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("2 Rust example(s) checked"), "{out}");
    tree.put(topic, "- RUST-TEST-01 [high] Test it.\n\n```rust\nlet x = ;\n```\n```rust,compile_fail\npub fn f() {}\n```\n");
    let (code, out) = tree.run(&["--lang", "rust", "--compile"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("rust-testing.md:3: the example does not build"), "{out}");
    assert!(out.contains("rust-testing.md:6: the compile_fail example builds"), "{out}");
    tree.put(topic, "- RUST-TEST-01 [high] Test that.\n");
    let (code, out) = tree.run(&["--lang", "rust"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("the line of RUST-TEST-01 differs from the pack"), "{out}");
}
