//! The three git hooks (tools/githooks/{lib.sh,pre-commit,commit-msg,pre-push}) as `qdev githook <name> [args]`
//! (RS-16). Every hook fails closed: no word list, no repository or a scan that does not pass refuses the step.

use qlib::err::QErr;
use qlib::proc;
use std::io::Read;
use std::path::{Path, PathBuf};

fn refuse(hook: &str, why: &str) -> QErr {
    QErr::code(1, format!("ai-skills {hook}: {why}"))
}

/// Run a child, show its output as it was, and give its exit code.
fn show(cmd: &Path, args: &[String], cwd: &Path) -> Result<i32, QErr> {
    let opts = proc::Opts { cwd: Some(cwd.to_path_buf()), ..proc::Opts::default() };
    let out = proc::run(cmd, args, &opts)?;
    qlib::out::bytes(&out.stdout);
    qlib::out::err_text(&String::from_utf8_lossy(&out.stderr));
    Ok(out.code.unwrap_or(1))
}

/// Standard output of `git` in `root`; `None` when it failed.
fn git_text(git: &Path, root: &Path, args: &[&str], stdin: Option<Vec<u8>>) -> Option<String> {
    let opts = proc::Opts { cwd: Some(root.to_path_buf()), stdin, ..proc::Opts::default() };
    let out = proc::run(git, args, &opts).ok()?;
    (out.code == Some(0)).then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

struct Hook {
    name: &'static str,
    git: PathBuf,
    root: PathBuf,
    terms: String,
}

impl Hook {
    fn open(name: &'static str) -> Result<Hook, QErr> {
        let no_repo = || refuse(name, "not inside a git repository; refused");
        let git = proc::which("git").ok_or_else(no_repo)?;
        let top = git_text(&git, Path::new("."), &["rev-parse", "--show-toplevel"], None).ok_or_else(no_repo)?;
        let root = PathBuf::from(top.trim_end_matches(['\r', '\n']));
        let terms = std::env::var("AI_SKILLS_TERMS").unwrap_or_default();
        if terms.is_empty() {
            return Err(refuse(
                name,
                "AI_SKILLS_TERMS is not set (path of the private word list, kept outside the repository); \
                 ask the repository owner; refused",
            ));
        }
        if !Path::new(&terms).is_file() {
            return Err(refuse(name, "AI_SKILLS_TERMS does not point to a readable file; refused"));
        }
        let allow = std::env::var("AI_SKILLS_ALLOW").unwrap_or_default();
        if !allow.is_empty() && !Path::new(&allow).is_file() {
            return Err(refuse(name, "AI_SKILLS_ALLOW does not point to a readable file; refused"));
        }
        Ok(Hook { name, git, root, terms })
    }

    /// `qdev scan-terms <args> --terms <list>`.
    fn scan(&self, args: &[String], why: &str) -> Result<(), QErr> {
        let mut all = vec!["scan-terms".to_owned()];
        all.extend_from_slice(args);
        all.extend(["--terms".to_owned(), self.terms.clone()]);
        // the hook runs where git started it: a relative word list or message path still resolves
        match show(&proc::self_exe()?, &all, Path::new(".")) {
            Ok(0) => Ok(()),
            _ => Err(refuse(self.name, why)),
        }
    }

    fn root_text(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }
}

fn pre_commit() -> Result<i32, QErr> {
    let hook = Hook::open("pre-commit")?;
    hook.scan(
        &["--git-staged".to_owned(), hook.root_text()],
        "private word or pattern in the staged files (term#<n> lines above); change the text, never print the word; \
         commit refused",
    )?;
    Ok(0)
}

fn commit_msg(args: &[String]) -> Result<i32, QErr> {
    let hook = Hook::open("commit-msg")?;
    let Some(file) = args.first().filter(|f| Path::new(f).is_file()) else {
        return Err(refuse(hook.name, "no commit message file; refused"));
    };
    hook.scan(
        &["--message".to_owned(), file.clone()],
        "private word or pattern in the commit message (term#<n> lines above); rewrite it; commit refused",
    )?;
    Ok(0)
}

/// What the lines on stdin of pre-push ask to scan: `(--rev / --ref arguments, ids the remote already has)`.
fn pushed(lines: &str) -> (Vec<String>, Vec<String>) {
    let zero = |id: &str| id.chars().all(|c| c == '0');
    let mut scan = Vec::new();
    let mut known = Vec::new();
    for line in lines.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let (src_id, dst_ref, dst_id) =
            (words.get(1).copied().unwrap_or(""), words.get(2).copied().unwrap_or(""), words.get(3).copied().unwrap_or(""));
        if !zero(dst_id) {
            known.push(dst_id.to_owned());
        }
        if !zero(src_id) {
            scan.push(format!("--rev={src_id}"));
            scan.push(format!("--ref={dst_ref}"));
        }
    }
    (scan, known)
}

fn pre_push(args: &[String]) -> Result<i32, QErr> {
    let hook = Hook::open("pre-push")?;
    let remote = args.first().cloned().unwrap_or_else(|| "origin".to_owned());
    let url = args.get(1).cloned().unwrap_or(remote);
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|_| refuse(hook.name, "cannot read the refs on stdin; push refused"))?;
    let (scan, mut known) = pushed(&text);
    if scan.is_empty() {
        return Ok(0);
    }
    // "the remote has it" comes only from what the remote says; a remote that cannot be reached skips nothing
    if let Some(remote_ids) = git_text(&hook.git, &hook.root, &["ls-remote", &url], None) {
        known.extend(remote_ids.lines().filter_map(|l| l.split('\t').next()).map(str::to_owned));
    }
    known.sort();
    known.dedup();
    let mut all = vec!["--git".to_owned(), hook.root_text()];
    all.extend(scan);
    if !known.is_empty() {
        let ask = format!("{}\n", known.join("\n")).into_bytes();
        let format = "--batch-check=%(objectname) %(objecttype)";
        if let Some(found) = git_text(&hook.git, &hook.root, &["cat-file", format], Some(ask)) {
            all.extend(
                found.lines().filter_map(|l| l.strip_suffix(" commit")).map(|id| format!("--rev=^{id}")),
            );
        }
    }
    hook.scan(
        &all,
        "private word or pattern in the commits being pushed (term#<n> lines above); do not push, do not rewrite \
         history on your own; tell the repository owner; push refused",
    )?;
    let check = ["check".to_owned(), "--require-terms".to_owned(), "--root".to_owned(), hook.root_text()];
    match show(&proc::self_exe()?, &check, &hook.root) {
        Ok(0) => Ok(0),
        _ => Err(refuse(hook.name, "qdev check failed (lines above); push refused")),
    }
}

/// `qdev githook pre-commit|commit-msg|pre-push [the arguments git gives]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let rest = argv.get(1..).unwrap_or_default();
    match argv.first().map(String::as_str) {
        Some("pre-commit") => pre_commit(),
        Some("commit-msg") => commit_msg(rest),
        Some("pre-push") => pre_push(rest),
        _ => Err(QErr::usage("usage: qdev githook pre-commit|commit-msg|pre-push [args]")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushed_refs() {
        let zero = "0".repeat(40);
        let text = format!("refs/heads/a 1111 refs/heads/a {zero}\n(delete) {zero} refs/heads/b 2222\n");
        let (scan, known) = pushed(&text);
        assert_eq!(scan, ["--rev=1111", "--ref=refs/heads/a"]);
        assert_eq!(known, ["2222"]);
    }
}
