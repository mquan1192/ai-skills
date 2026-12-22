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

/// The hook files of tools/githooks, started by real git commands. `cargo` is a stand-in on PATH that starts the
/// `qdev` under test, so no test builds anything.
#[cfg(unix)]
mod through_git {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct Clone {
        repo: Repo,
        path: String,
    }

    impl Clone {
        fn new(name: &str) -> Clone {
            let repo = Repo::new(name);
            let hooks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/githooks");
            let hooks = hooks.canonicalize().expect("tools/githooks");
            repo.git(&["config", "core.hooksPath", hooks.to_str().expect("path")]);
            let base = repo.dir.parent().expect("base").to_path_buf();
            let bin = base.join("bin");
            std::fs::create_dir_all(&bin).expect("bin");
            let cargo = bin.join("cargo");
            let text = "#!/bin/sh\nwhile [ \"$1\" != -- ]; do shift; done\nshift\nexec \"$QDEV_UNDER_TEST\" \"$@\"\n";
            std::fs::write(&cargo, text).expect("cargo");
            std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o755)).expect("mode");
            repo.git(&["init", "-q", "--bare", base.join("remote.git").to_str().expect("path")]);
            repo.git(&["remote", "add", "origin", base.join("remote.git").to_str().expect("path")]);
            let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
            Clone { repo, path }
        }
        fn git(&self, args: &[&str]) -> (bool, String) {
            self.git_on(&self.path, args)
        }
        fn git_on(&self, path: &str, args: &[&str]) -> (bool, String) {
            let git = qlib::proc::which("git").expect("git");
            let mut c = Command::new(git);
            no_git(&mut c).arg("-C").arg(&self.repo.dir).args(args).env("PATH", path);
            c.env("QKIT_CHECK_LOG", self.repo.dir.with_file_name("check.log"));
            c.env("QDEV_UNDER_TEST", env!("CARGO_BIN_EXE_qdev")).env("AI_SKILLS_TERMS", &self.repo.terms);
            let out = c.env_remove("AI_SKILLS_ALLOW").output().expect("git");
            let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
            assert!(!text.contains(WORD) || args.contains(&"--no-verify"), "the word must never be printed");
            (out.status.success(), text)
        }
        fn write(&self, file: &str, text: &str) {
            std::fs::write(self.repo.dir.join(file), text).expect("write");
            assert!(self.git(&["add", file]).0);
        }
        /// A commit made before the hooks were on.
        fn old_commit(&self, file: &str, text: &str) {
            self.write(file, text);
            assert!(self.git(&["commit", "-q", "--no-verify", "-m", "feat: old"]).0);
        }
        fn commits(&self) -> usize {
            let (ok, out) = self.git(&["rev-list", "--count", "HEAD"]);
            if ok { out.trim().parse().expect("count") } else { 0 }
        }
        fn push_refused(&self, args: &[&str], why: &str) {
            let (ok, out) = self.git(&[&["push", "-q"], args].concat());
            assert!(!ok && out.contains(why), "{out}");
        }
    }

    #[test]
    fn commit_passes_clean_and_is_refused_on_a_word_in_file_or_message() {
        let c = Clone::new("g-commit");
        c.write("a.md", "plain\n");
        let (ok, out) = c.git(&["commit", "-q", "-m", "feat: a"]);
        assert!(ok && c.commits() == 1, "{out}");
        c.write("b.md", &format!("the {WORD} list\n"));
        let (ok, out) = c.git(&["commit", "-q", "-m", "feat: b"]);
        assert!(!ok && out.contains("b.md:1: term#1") && out.contains("commit refused"), "{out}");
        c.write("b.md", "plain\n");
        let git = c.repo.dir.join("msg.txt");
        std::fs::write(&git, format!("fix: {WORD}\n")).expect("write");
        let (ok, out) = c.git(&["commit", "-q", "-F", "msg.txt"]);
        assert!(!ok && out.contains("message:1: term#1"), "{out}");
        assert_eq!(c.commits(), 1);
    }

    #[test]
    fn no_cargo_refuses_the_commit() {
        let c = Clone::new("g-nocargo");
        c.write("a.md", "plain\n");
        // only the programs the hook files need, and no cargo
        let bin = c.repo.dir.parent().expect("base").join("small");
        std::fs::create_dir_all(&bin).expect("bin");
        for name in ["sh", "git", "dirname"] {
            std::os::unix::fs::symlink(qlib::proc::which(name).expect(name), bin.join(name)).expect("link");
        }
        let (ok, out) = c.git_on(bin.to_str().expect("path"), &["commit", "-q", "-m", "feat: a"]);
        assert!(!ok && out.contains("cargo not found") && c.commits() == 0, "{out}");
    }

    #[test]
    fn push_reads_history_and_ref_names() {
        let c = Clone::new("g-push");
        c.old_commit("a.md", &format!("{WORD}\n"));
        c.old_commit("a.md", "clean\n");
        c.push_refused(&["origin", "HEAD:refs/heads/main"], "a.md:1: term#1");
        let c = Clone::new("g-ref");
        c.old_commit("a.md", "clean\n");
        c.push_refused(&["origin", &format!("HEAD:refs/heads/{WORD}-test")], "term#1-test:0: term#1 [name]");
    }

    #[test]
    fn push_skips_only_what_the_remote_really_has_and_runs_the_check() {
        let c = Clone::new("g-known");
        c.old_commit("old.md", &format!("{WORD}\n"));
        // the local record says the remote has this commit, but the remote is empty
        assert!(c.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]).0);
        c.old_commit("new.md", "clean\n");
        c.push_refused(&["origin", "HEAD:refs/heads/main"], "old.md:1: term#1");
        // now the remote has it: only the new commit is read, and then the check of the tree decides
        assert!(c.git(&["push", "-q", "--no-verify", "origin", "HEAD~1:refs/heads/main"]).0);
        c.push_refused(&["origin", "HEAD:refs/heads/main"], "qdev check failed");
        let (_, out) = c.git(&["push", "-q", "origin", "HEAD:refs/heads/main"]);
        assert!(out.contains("scanned 1 blobs, 1 commits"), "{out}");
    }
}
