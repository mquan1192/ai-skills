//! `qdev check` on small trees (port of tools/tests/test_check_log.py, plus the Rust-only steps).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)] // test helpers

use std::path::{Path, PathBuf};
use std::process::Command;

/// No repository variables of a git hook: the tests work only in their own temporary folders.
fn no_git(c: &mut Command) -> &mut Command {
    for k in qdev::repo_lib::GIT_LOCAL_VARS {
        c.env_remove(k);
    }
    c
}

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let dir = std::env::temp_dir().join(format!("qdev-check-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Tree(dir)
    }
    fn put(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        std::fs::write(path, text).expect("write");
    }
    fn check(&self, extra: &[&str]) -> (i32, String) {
        let out = no_git(&mut Command::new(env!("CARGO_BIN_EXE_qdev")))
            .args(["check", "--root"])
            .arg(&self.0)
            .args(extra)
            .env_remove("AI_SKILLS_TERMS")
            .env("QKIT_CHECK_LOG", self.0.join("default.log"))
            .output()
            .expect("qdev runs");
        (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"))
    }
    fn red(&self) {
        self.put("tools/tests/test_a.py", TESTS_A);
        self.put("plugins/p/tests/test_b.py", TESTS_B);
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const TESTS_A: &str = "import unittest


class A(unittest.TestCase):
    def test_green(self):
        pass

    def test_red_one(self):
        self.assertEqual(1, 2)

    def test_boom(self):
        raise RuntimeError(\"boom\")

    def test_skip(self):
        self.skipTest(\"not on this machine\")

    def test_sub(self):
        for n in (1, 2):
            with self.subTest(n=n):
                self.assertEqual(n, 1)
";
const TESTS_B: &str = "import unittest


class B(unittest.TestCase):
    def test_plugin_red(self):
        self.fail(\"plugin case\")
";

fn log_of(path: &Path) -> String {
    String::from_utf8(std::fs::read(path).expect("log file")).expect("utf-8")
}

#[test]
fn screen_names_every_failed_case_and_the_log_holds_everything() {
    let tree = Tree::new("red");
    tree.red();
    let log = tree.0.join("out").join("check.log");
    let (code, out) = tree.check(&["--log", &log.to_string_lossy()]);
    assert_eq!(code, 1, "{out}");
    for part in [
        "FAIL: test_red_one (test_a.A.test_red_one",
        "ERROR: test_boom (test_a.A.test_boom",
        "FAIL: test_sub (test_a.A.test_sub",
    ] {
        assert!(out.contains(&format!("[FAIL] tests        {part}")), "{part}\n{out}");
    }
    assert!(out.contains("[FAIL] tests:p      FAIL: test_plugin_red (test_b.B.test_plugin_red"), "{out}");
    assert!(out.contains("[SKIP] tests        test_a.A.test_skip: not on this machine"), "{out}");
    assert!(!out.contains("Traceback"), "{out}");
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines[lines.len() - 2], format!("log: {}", log.display()), "{out}");
    assert!(lines[lines.len() - 1].starts_with("check: FAIL ("), "{out}");
    let text = log_of(&log);
    for part in ["===== tests [FAIL] =====", "===== tests:p [FAIL] =====", "RuntimeError: boom", "plugin case"] {
        assert!(text.contains(part), "{part}");
    }
    assert!(!text.contains('\r'));
    assert!(text.trim_end().ends_with(lines[lines.len() - 1]));
}

#[test]
fn no_log_writes_nothing_and_verbose_prints_the_whole_output() {
    let tree = Tree::new("nolog");
    tree.red();
    let (_, out) = tree.check(&["--no-log", "-v"]);
    assert!(!tree.0.join("default.log").exists());
    assert!(!out.contains("log:"), "{out}");
    assert!(out.contains("Traceback"), "{out}");
}

#[test]
fn a_log_that_cannot_be_written_is_said() {
    let tree = Tree::new("blocked");
    tree.put("blocker", "a file, not a folder");
    let log = tree.0.join("blocker").join("sub").join("check.log");
    let (_, out) = tree.check(&["--no-tests", "--log", &log.to_string_lossy()]);
    assert!(out.contains("log: not written ("), "{out}");
}

#[test]
fn require_terms_without_a_list_fails_and_outside_a_clone_skips_hooks() {
    let tree = Tree::new("terms");
    let (code, out) = tree.check(&["--no-tests", "--require-terms"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("[FAIL] privacy      privacy: FAIL - no word list"), "{out}");
    assert!(out.contains("[SKIP] hooks        hooks: SKIP - "), "{out}");
}

#[test]
fn a_clone_needs_the_hooks_path_and_the_boot_files() {
    let tree = Tree::new("clone");
    tree.put(".claude-plugin/marketplace.json", "{\"metadata\": {\"version\": \"4.0.0\"}}\n");
    tree.put("plugins/q-core/boot/q", "#!/bin/sh\n");
    tree.put("plugins/q-core/boot/SOURCE", "https://example.invalid/releases/download/v3.9.9\n");
    tree.put("plugins/q-core/boot/SHA256SUMS", "00  q\n");
    tree.put("plugins/q-core/bin/q", "built\n");
    let git = |args: &[&str]| {
        let status = no_git(&mut Command::new("git")).arg("-C").arg(&tree.0).args(args).status().expect("git");
        assert!(status.success(), "{args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["update-index", "--chmod=-x", "plugins/q-core/boot/q"]);
    let (_, out) = tree.check(&["--no-tests", "--require-terms"]);
    assert!(out.contains("[FAIL] hooks        hooks: FAIL - git config core.hooksPath is"), "{out}");
    for part in [
        "boot/SOURCE does not name the release tag v4.0.0",
        "boot/SHA256SUMS: the line of q does not match",
        "boot/SHA256SUMS: no line for SOURCE",
        "plugins/q-core/bin/q: bin/ is built at run time",
        "plugins/q-core/boot/q: not 100755 in git",
    ] {
        assert!(out.contains(part), "{part}\n{out}");
    }
}

#[test]
fn shared_copies_must_match_their_source() {
    let tree = Tree::new("sync");
    tree.put(
        "shared/sync-map.json",
        r#"{"plugins": ["p"], "files": [{"src": "lib", "dest": "lib/x"}, {"src": "one.py", "dest": "setup/one.py"}],
            "extra": [{"src": "one.py", "dest": "tools/copy/one.py"}]}"#,
    );
    for rel in ["shared/lib/a.txt", "plugins/p/lib/x/a.txt"] {
        tree.put(rel, "a\n");
    }
    for rel in ["shared/one.py", "plugins/p/setup/one.py", "tools/copy/one.py"] {
        tree.put(rel, "1\n");
    }
    let (_, out) = tree.check(&["--no-tests", "--no-log"]);
    assert!(out.contains("[ok  ] sync-shared  sync-shared: OK (0 error(s), 0 warning(s)) - 3 copies checked"), "{out}");

    tree.put("plugins/p/lib/x/a.txt", "changed\n");
    tree.put("plugins/p/lib/x/more.txt", "more\n");
    std::fs::remove_file(tree.0.join("tools/copy/one.py")).expect("remove");
    let (code, out) = tree.check(&["--no-tests", "--no-log"]);
    assert_eq!(code, 1, "{out}");
    for part in [
        "ERROR differs from shared/: plugins/p/lib/x/a.txt",
        "ERROR extra file in a shared copy: plugins/p/lib/x/more.txt",
        "ERROR missing: tools/copy/one.py",
    ] {
        assert!(out.contains(part), "{part}\n{out}");
    }
}

#[test]
fn the_tests_of_the_tree_never_see_the_repository_of_a_hook() {
    // a git hook of a worktree sets GIT_DIR; a test that runs git would then write into that repository
    let tree = Tree::new("hookenv");
    tree.put(
        "tools/tests/test_env.py",
        "import os\nimport unittest\n\n\nclass E(unittest.TestCase):\n    def test_env(self):\n        \
         self.assertEqual([k for k in ('GIT_DIR', 'GIT_WORK_TREE', 'GIT_INDEX_FILE') if k in os.environ], [])\n",
    );
    let out = Command::new(env!("CARGO_BIN_EXE_qdev"))
        .args(["check", "--no-log", "--root"])
        .arg(&tree.0)
        .env_remove("AI_SKILLS_TERMS")
        .env("GIT_DIR", tree.0.join("hook.git"))
        .env("GIT_WORK_TREE", &tree.0)
        .env("GIT_INDEX_FILE", tree.0.join("hook.index"))
        .output()
        .expect("qdev runs");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.lines().any(|l| l.starts_with("[ok  ] tests ")), "{text}");
}
