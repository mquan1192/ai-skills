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
            .env("CARGO_TARGET_DIR", self.0.join("built"))
            .output()
            .expect("qdev runs");
        (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"))
    }
    /// A Rust workspace in `rust/`: one crate with these tests.
    fn rust(&self, tests: &str) {
        self.put("rust/Cargo.toml", "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n");
        self.put("rust/Cargo.lock", "version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n");
        self.put("rust/src/lib.rs", tests);
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const TESTS: &str = "#[test]
fn green() {}

#[test]
fn red_one() {
    println!(\"plain case\");
    assert_eq!(1, 2);
}

#[test]
#[should_panic]
fn red_calm() {}

#[test]
#[ignore = \"not on this machine\"]
fn skipped() {}
";

fn log_of(path: &Path) -> String {
    String::from_utf8(std::fs::read(path).expect("log file")).expect("utf-8")
}

#[test]
fn screen_names_every_failed_case_and_the_log_holds_everything() {
    let tree = Tree::new("red");
    tree.rust(TESTS);
    let log = tree.0.join("out").join("check.log");
    let (code, out) = tree.check(&["--log", &log.to_string_lossy()]);
    assert_eq!(code, 1, "{out}");
    for part in [
        "[FAIL] rust         cargo test: 1 passed, 2 failed, 1 ignored",
        "[FAIL] rust         red_one\n",
        "[FAIL] rust         red_calm\n",
        "[SKIP] rust         skipped: not on this machine\n",
    ] {
        assert!(out.contains(part), "{part}\n{out}");
    }
    assert!(!out.contains("panicked"), "{out}");
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines[lines.len() - 2], format!("log: {}", log.display()), "{out}");
    assert!(lines[lines.len() - 1].starts_with("check: FAIL ("), "{out}");
    let text = log_of(&log);
    for part in ["===== rust [FAIL] =====", "panicked at", "plain case"] {
        assert!(text.contains(part), "{part}");
    }
    assert!(!text.contains('\r'));
    assert!(text.trim_end().ends_with(lines[lines.len() - 1]));
}

#[test]
fn no_log_writes_nothing_and_verbose_prints_the_whole_output() {
    let tree = Tree::new("nolog");
    tree.rust(TESTS);
    let (_, out) = tree.check(&["--no-log", "-v"]);
    assert!(!tree.0.join("default.log").exists());
    assert!(!out.contains("log:"), "{out}");
    assert!(out.contains("panicked at"), "{out}");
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
fn a_release_needs_both_programs_with_the_hashes_of_the_boot_files() {
    let tree = Tree::new("programs");
    tree.put("built/q-linux-x64", "the program\n");
    tree.put("built/q-windows-x64.exe", "another program\n");
    let hash = qlib::hash::sha256_hex(b"the program\n");
    let sums = format!("{hash}  linux-x64/q\n{hash}  q.exe\n");
    tree.put("plugins/q-core/boot/SHA256SUMS", &sums);
    let at = |name: &str| tree.0.join("built").join(name).to_string_lossy().into_owned();
    let (_, out) = tree.check(&["--no-tests", "--release", "--binary", &at("q-linux-x64")]);
    assert!(out.contains("ERROR q-windows-x64.exe: a release needs it"), "{out}");
    let both = ["--no-tests", "--release", "--binary", &at("q-linux-x64"), "--binary", &at("q-windows-x64.exe")];
    let (_, out) = tree.check(&both);
    assert!(out.contains("ERROR q-windows-x64.exe: its SHA-256 is not the line of q.exe"), "{out}");
    assert!(!out.contains("ERROR q-linux-x64"), "{out}");
    let alone = |name: &str| {
        let mut run = Command::new(env!("CARGO_BIN_EXE_qdev"));
        run.args(["program-check", &at(name)]).env_remove("AI_SKILLS_TERMS").env_remove("AI_SKILLS_ALLOW");
        let run = run.output().expect("qdev runs");
        (run.status.code(), String::from_utf8_lossy(&run.stdout).into_owned())
    };
    assert_eq!(alone("q-linux-x64"), (Some(0), "binary: OK - 1 program(s) scanned\n".to_owned()));
    tree.put("built/bad", concat!("text /ho", "me/someone/x\n"));
    assert_eq!(alone("bad").0, Some(1));
}

#[test]
fn no_tests_leaves_the_rust_tests_out() {
    let tree = Tree::new("notests");
    tree.rust(TESTS);
    let (_, out) = tree.check(&["--no-tests", "--no-log"]);
    assert!(!out.contains("] rust  "), "{out}");
    assert!(!tree.0.join("built").exists());
}

#[test]
fn the_tests_of_the_tree_never_see_the_repository_of_a_hook() {
    // a git hook of a worktree sets GIT_DIR; a test that runs git would then write into that repository
    let tree = Tree::new("hookenv");
    tree.rust(
        "#[test]\nfn env() {\n    for k in [\"GIT_DIR\", \"GIT_WORK_TREE\", \"GIT_INDEX_FILE\"] {\n        \
         assert!(std::env::var_os(k).is_none(), \"{k}\");\n    }\n}\n",
    );
    let out = Command::new(env!("CARGO_BIN_EXE_qdev"))
        .args(["check", "--no-log", "--root"])
        .arg(&tree.0)
        .env_remove("AI_SKILLS_TERMS")
        .env("CARGO_TARGET_DIR", tree.0.join("built"))
        .env("GIT_DIR", tree.0.join("hook.git"))
        .env("GIT_WORK_TREE", &tree.0)
        .env("GIT_INDEX_FILE", tree.0.join("hook.index"))
        .output()
        .expect("qdev runs");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.lines().any(|l| l.starts_with("[ok  ] rust         cargo test: 1 passed, 0 failed")), "{text}");
}
