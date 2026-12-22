//! Port of plugins/q-kb/scripts/kb_scaffold.py (RS-10).
//!
//! Creates the empty KB of a project part. Never overwrites a file; a dry run unless `--apply`. `kb.config.json` is
//! never changed. Exit code: 0 done or dry run, 2 bad use.

use crate::scope::{setting, strings};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::{fs, kbcfg, out, time};
use std::io::Write;
use std::path::Path;

/// `(path below kb_root, template)`; `{{PROJECT}}`, `{{SUB}}` and `{{DATE}}` are filled in both.
const FILES: &[(&str, &str)] = &[
    ("VERSION", include_str!("data/templates/kb/VERSION")),
    ("CHANGELOG.md", include_str!("data/templates/kb/CHANGELOG.md")),
    ("{{PROJECT}}/README.md", include_str!("data/templates/pages/project-README.md")),
    ("{{PROJECT}}/{{SUB}}/INDEX.md", include_str!("data/templates/pages/INDEX.md")),
    ("{{PROJECT}}/{{SUB}}/_sources.md", include_str!("data/templates/pages/_sources.md")),
    ("{{PROJECT}}/{{SUB}}/notes.md", include_str!("data/templates/pages/notes.md")),
];

const SPEC: Spec = Spec::new(
    "kb_scaffold.py",
    &[
        Opt::value("project").help("project name"),
        Opt::value("sub").help("part of the project (default main)"),
        Opt::flag("apply").help("create the files (default: dry run)"),
        Opt::value("root").help("project root (default: this project)"),
    ],
    &[],
);

/// `^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$`
fn is_name(s: &str) -> bool {
    s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// `q kb scaffold …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let root = match a.value("root").filter(|r| !r.is_empty()) {
        Some(r) => fs::abspath(Path::new(r)),
        None => kbcfg::project_root(&[]),
    };
    let cfg = kbcfg::load(&root);
    let s = strings(cfg.as_ref());
    let Some(project) = a.value("project").filter(|p| !p.is_empty()) else {
        return Err(QErr::usage(s.t("kb.scaffold.usage", &[])));
    };
    let sub = a.value("sub").unwrap_or("main");
    if let Some(name) = [project, sub].into_iter().find(|n| !is_name(n)) {
        return Err(QErr::usage(s.t("kb.scaffold.bad_name", &[("name", name)])));
    }
    let Some(cfg) = cfg else { return Err(QErr::usage(s.t("kb.scaffold.no_config", &[]))) };
    let kb = setting(&cfg, "kb_root", "kb");
    let date = time::Clock::system().today_iso();
    let fill = |t: &str| t.replace("{{PROJECT}}", project).replace("{{SUB}}", sub).replace("{{DATE}}", &date);
    let mut todo = Vec::new();
    for (rel, template) in FILES {
        let rel = format!("{}/{}", kb.trim_matches('/'), fill(rel));
        let path = root.join(&rel);
        let exists = path.exists();
        out::line(&s.t(if exists { "kb.scaffold.keep" } else { "kb.scaffold.create" }, &[("path", &rel)]));
        if !exists {
            todo.push((path, fill(&fs::universal_newlines(template))));
        }
    }
    if todo.is_empty() {
        out::line(&s.t("kb.scaffold.nothing", &[]));
    } else if !a.flag("apply") {
        out::line(&s.t("kb.scaffold.dry_run", &[]));
    } else {
        for (path, text) in &todo {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::File::create_new(path)?.write_all(text.as_bytes())?;
        }
        let (count, scope) = (todo.len().to_string(), format!("{project}/{sub}"));
        out::line(&s.t("kb.scaffold.done", &[("count", &count), ("scope", &scope)]));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for ok in ["a", "Demo-1.x_y", &"a".repeat(64)] {
            assert!(is_name(ok), "{ok}");
        }
        for bad in ["", ".a", "a/b", "é", "a b", &"a".repeat(65)] {
            assert!(!is_name(bad), "{bad}");
        }
    }
}
