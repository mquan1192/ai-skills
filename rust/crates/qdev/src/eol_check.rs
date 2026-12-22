//! Port of tools/eol_check.py @fe8f68c355f1 (RS-16): every text file of the repository ends its lines with LF only.
//!
//! `.gitattributes` says `* text=auto eol=lf`: a file saved with CRLF has another SHA-256 in MANIFEST.json than the
//! copy git checks out elsewhere. Read: every file under the root except `__pycache__`, `.git`, the binary kinds of
//! `.gitattributes`, any file that holds a NUL byte, and (not in Python) two build outputs: a cargo `target`
//! beside a Cargo.toml, and the top-level `bin/` of a plugin with a `boot/` folder.

use crate::repo_lib::{self, Report};
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use std::path::Path;

const BINARY: [&str; 3] = [".png", ".jpg", ".zip"];
const SHOWN: usize = 30;

static OPTS: &[Opt] = &[
    Opt::value("root").help("repository root"),
    Opt::flag("quiet").short('q').help("print the verdict line only"),
];
static SPEC: Spec = Spec::new("qdev eol-check", OPTS, &[]);

/// `repo_lib::walk_files` without the build outputs, which are not entered.
fn files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    qlib::fs::walk(root, &mut |w| {
        let cargo = w.files.iter().any(|f| f == "Cargo.toml");
        let boot = w.dirs.iter().any(|d| d == "boot") && w.dir.join(".claude-plugin").join("plugin.json").is_file();
        let built = |d: &str| (cargo && d == "target") || (boot && d == "bin");
        w.dirs.retain(|d| d != "__pycache__" && d != ".git" && !built(d));
        let rel = w.dir.strip_prefix(root).map(qlib::fs::as_posix).unwrap_or_default();
        for name in w.files.iter().filter(|n| !n.ends_with(".pyc")) {
            out.push(if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") });
        }
    });
    out.sort();
    out
}

/// `(relative path, lines with a CR)` of the text files that hold a CR byte, sorted by path; and the count read.
pub fn cr_files(root: &Path) -> Result<(Vec<(String, usize)>, usize), QErr> {
    let (mut found, mut read) = (Vec::new(), 0);
    for rel in files(root) {
        let low = rel.to_lowercase();
        if BINARY.iter().any(|b| low.ends_with(b)) {
            continue;
        }
        let data = qlib::fs::read_bytes(&root.join(&rel))?;
        if data.contains(&0) {
            continue;
        }
        read += 1;
        let lines = data.split(|b| *b == b'\n').filter(|l| l.contains(&b'\r')).count();
        if lines > 0 {
            found.push((rel, lines));
        }
    }
    Ok((found, read))
}

pub fn run(root: &Path, quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("eol");
    let (found, read) = cr_files(root)?;
    for (rel, lines) in found.iter().take(SHOWN) {
        let then = if rel.starts_with("plugins/") { ", then build_manifest.py --write" } else { "" };
        rep.error(format!(
            "{rel}: {lines} line(s) with a CR; save the file with LF line endings (.gitattributes eol=lf){then}"
        ));
    }
    if found.len() > SHOWN {
        rep.error(format!(
            "{} more file(s) with a CR not listed; fix the ones above and run again",
            found.len() - SHOWN
        ));
    }
    Ok(rep.finish(quiet, &format!("{read} text file(s) read, {} with a CR", found.len())))
}

/// `qdev eol-check [--root <repo>] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.flag("quiet"))
}
