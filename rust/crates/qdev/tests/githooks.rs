//! `qdev githook` in throw-away repositories (port of tools/tests/test_githooks.py). Made-up word list only.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)] // test helpers

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// No repository variables of a git hook: the tests work only in their own temporary folders.
fn no_git(c: &mut Command) -> &mut Command {
    for k in qdev::repo_lib::GIT_LOCAL_VARS {
        c.env_remove(k);
    }
    c
}

const WORD: &str = "zorblatt-quux";

struct Repo {
    dir: PathBuf,
    terms: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Repo {
        let base = std::env::temp_dir().join(format!("qdev-hook-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("repo");
        std::fs::create_dir_all(&dir).expect("dirs");
        let terms = base.join("terms.txt");
        std::fs::write(&terms, format!("{WORD}\n")).expect("terms");
        let repo = Repo { dir, terms };
        repo.git(&["init", "-q"]);
        repo.git(&["config", "user.name", "Test Person"]);
        repo.git(&["config", "user.email", &["tester", "users.noreply.github.com"].join("@")]);
        repo
    }
    fn git(&self, args: &[&str]) {
        let status = no_git(&mut Command::new("git")).arg("-C").arg(&self.dir).args(args).status().expect("git");
        assert!(status.success(), "{args:?}");
    }
    fn hook(&self, args: &[&str], stdin: &str, terms: bool) -> (i32, String) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_qdev"));
        no_git(&mut cmd);
        cmd.arg("githook").args(args).current_dir(&self.dir).env_remove("AI_SKILLS_ALLOW");
        if terms {
            cmd.env("AI_SKILLS_TERMS", &self.terms);
        } else {
            cmd.env_remove("AI_SKILLS_TERMS");
        }
        let mut child =
            cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("qdev runs");
        // a hook that refuses early does not read stdin: a closed pipe is fine
        let _ = child.stdin.take().expect("stdin").write_all(stdin.as_bytes());
        let out = child.wait_with_output().expect("output");
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.code().unwrap_or(-1), text)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        if let Some(base) = self.dir.parent() {
            let _ = std::fs::remove_dir_all(base);
        }
    }
}

#[test]
fn no_word_list_refuses_every_hook() {
    let repo = Repo::new("nolist");
    for hook in ["pre-commit", "commit-msg", "pre-push"] {
        let (code, out) = repo.hook(&[hook], "", false);
        assert_eq!(code, 1, "{hook}: {out}");
        assert!(out.contains("AI_SKILLS_TERMS is not set"), "{out}");
    }
}

#[test]
fn pre_commit_passes_clean_files_and_refuses_a_listed_word_without_printing_it() {
    let repo = Repo::new("commit");
    std::fs::write(repo.dir.join("a.txt"), "plain text\n").expect("write");
    repo.git(&["add", "a.txt"]);
    let (code, out) = repo.hook(&["pre-commit"], "", true);
    assert_eq!(code, 0, "{out}");
    std::fs::write(repo.dir.join("b.txt"), format!("about {WORD} here\n")).expect("write");
    repo.git(&["add", "b.txt"]);
    let (code, out) = repo.hook(&["pre-commit"], "", true);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("commit refused"), "{out}");
    assert!(!out.contains(WORD), "the word must never be printed");
}

#[test]
fn commit_msg_refuses_a_listed_word_and_a_missing_file() {
    let repo = Repo::new("msg");
    std::fs::write(repo.dir.join("ok.txt"), "feat: a change\n").expect("write");
    std::fs::write(repo.dir.join("bad.txt"), format!("feat: {WORD}\n")).expect("write");
    assert_eq!(repo.hook(&["commit-msg", "ok.txt"], "", true).0, 0);
    let (code, out) = repo.hook(&["commit-msg", "bad.txt"], "", true);
    assert_eq!(code, 1, "{out}");
    assert!(!out.contains(WORD));
    assert_eq!(repo.hook(&["commit-msg", "none.txt"], "", true).0, 1);
}

#[test]
fn pre_push_scans_what_the_remote_lacks() {
    let repo = Repo::new("push");
    std::fs::write(repo.dir.join("a.txt"), format!("{WORD}\n")).expect("write");
    repo.git(&["add", "a.txt"]);
    repo.git(&["commit", "-q", "-m", "first"]);
    let head = no_git(&mut Command::new("git")).arg("-C").arg(&repo.dir).args(["rev-parse", "HEAD"]).output().expect("git");
    let head = String::from_utf8_lossy(&head.stdout).trim().to_owned();
    let zero = "0".repeat(40);
    let line = format!("refs/heads/x {head} refs/heads/x {zero}\n");
    let (code, out) = repo.hook(&["pre-push", "nowhere", "nowhere"], &line, true);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("push refused") && !out.contains(WORD), "{out}");
    // a deleted ref has nothing to scan
    let gone = format!("(delete) {zero} refs/heads/x {head}\n");
    assert_eq!(repo.hook(&["pre-push", "nowhere", "nowhere"], &gone, true).0, 0);
}
