//! docs-check: what the Markdown pages say must be true of the repository. From tools/tests/test_doc_consistency.py.
//!
//! - links: every relative link `[text](path)` names a file or folder that exists. Left out: code, web addresses,
//!   anchors, the templates in tools/templates and the test documents in evals/data.
//! - options: every `--option` written after `q <command>` or `qdev <command>` is an option in the source of that
//!   command: its module when the command table names one, else its crate. Quoted arguments are left out (they can hold
//!   the command line of another program), and so are changelogs (they name old commands).

use crate::repo_lib::{self, Report};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::re::{Re, StaticRe};
use qlib::{re_static, text};
use std::collections::BTreeMap;
use std::path::Path;

re_static!(BLOCK, r"(?s)```.*?```");
re_static!(INLINE, r"`[^`\n]*`");
re_static!(LINK, r#"\]\(([^)\s]+)(?:\s+"[^"]*")?\)"#);
re_static!(WEB, r"^[A-Za-z][A-Za-z0-9+.-]*:");
re_static!(ROW, r#"^\s*\("([a-z][a-z0-9 -]*)", ([A-Za-z_][\w:]*)\),"#);
re_static!(CALL, r#"(?:^|[^\w.-])(q|qdev)(?:\.exe)?["'>]?(?: --)? +([a-z][^`|;&)\n]*)"#);
re_static!(QUOTED, r#""[^"]*"|'[^']*'"#);
re_static!(FLAG, r"(?:^|[^\w-])--([a-z][a-z0-9-]*)");

const SPEC: Spec = Spec::new(
    "qdev docs-check",
    &[
        Opt::value("root").help("repository (default: the one around the current folder)"),
        Opt::flag("quiet").short('q'),
    ],
    &[],
);

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(Clone::clone)
}

/// README templates hold placeholder links; evals/data holds pages with planted errors.
fn left_out(rel: &str) -> bool {
    rel.starts_with("tools/templates/") || rel.contains("/evals/data/") || rel.starts_with("rust/target/")
}

/// The source text that answers one command.
fn command_source(krate: &Path, entry: &str) -> String {
    let src = krate.join("src");
    let module: Vec<&str> = entry.split("::").collect();
    let parts = module.split_last().map(|(_, m)| m).unwrap_or_default();
    // "cli" answers for the whole crate; a function of lib.rs has no module of its own
    if !parts.is_empty() && parts != ["cli"] {
        let base = parts.iter().fold(src.clone(), |p, x| p.join(x));
        let own = repo_lib::read_text(&base.with_extension("rs")).unwrap_or_default() + &folder_source(&base);
        if own.contains("Opt::") {
            return own;
        }
    }
    folder_source(&src)
}

fn folder_source(folder: &Path) -> String {
    repo_lib::walk_files(folder)
        .iter()
        .filter(|f| f.ends_with(".rs"))
        .filter_map(|f| repo_lib::read_text(&folder.join(f)).ok())
        .collect()
}

/// `"q <words>"` / `"qdev <words>"` -> source text, from the command table of every crate.
fn commands(root: &Path) -> Result<BTreeMap<String, String>, QErr> {
    let row = re(&ROW)?;
    let crates = root.join("rust").join("crates");
    let mut out = BTreeMap::new();
    for name in repo_lib::list_dir(&crates) {
        let krate = crates.join(&name);
        let Ok(lib) = repo_lib::read_text(&krate.join("src").join("lib.rs")) else { continue };
        let program = if name == "qdev" { "qdev" } else { "q" };
        for m in text::splitlines(&lib, false).iter().filter_map(|l| row.match_start(l)) {
            out.insert(format!("{program} {}", m.group_str(1)), command_source(&krate, m.group_str(2)));
        }
    }
    Ok(out)
}

/// Lines with their number; a line that ends in `\` goes on in the next one.
fn logical_lines(source: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut open = false;
    for (i, line) in source.split('\n').enumerate() {
        let more = line.trim_end().strip_suffix('\\');
        let part = more.unwrap_or(line);
        match out.last_mut().filter(|_| open) {
            Some((_, text)) => {
                text.push(' ');
                text.push_str(part.trim_start());
            }
            None => out.push((i + 1, part.to_owned())),
        }
        open = more.is_some();
    }
    out
}

fn check_links(rep: &mut Report, root: &Path, rel: &str, source: &str) -> Result<usize, QErr> {
    let plain = re(&INLINE)?.sub("", &re(&BLOCK)?.sub("", source, 0)?, 0)?;
    let web = re(&WEB)?;
    let page = root.join(rel);
    let folder = page.parent().unwrap_or(root);
    let mut count = 0;
    for m in re(&LINK)?.find_iter(&plain) {
        let link = m.group_str(1);
        let target = link.split('#').next().unwrap_or_default();
        if target.is_empty() || web.is_match(link) || target.contains(['<', '>', '[', ']', '$']) {
            continue;
        }
        count += 1;
        if !folder.join(target).exists() {
            rep.error(format!("{rel}: link {link} points to nothing; fix the path or restore the file"));
        }
    }
    Ok(count)
}

fn check_options(
    rep: &mut Report,
    commands: &BTreeMap<String, String>,
    rel: &str,
    source: &str,
) -> Result<usize, QErr> {
    let (call, quoted, flag) = (re(&CALL)?, re(&QUOTED)?, re(&FLAG)?);
    let mut count = 0;
    for (no, line) in logical_lines(source) {
        for m in call.find_iter(&line) {
            let rest = m.group_str(2);
            let words: Vec<&str> = rest.split(' ').filter(|w| !w.is_empty()).take(3).collect();
            let found = (1..=words.len()).rev().find_map(|n| {
                let name = format!("{} {}", m.group_str(1), words.get(..n)?.join(" "));
                commands.get_key_value(&name)
            });
            let Some((name, code)) = found else { continue };
            for f in flag.find_iter(&quoted.sub("", rest, 0)?) {
                let option = f.group_str(1);
                count += 1;
                if option != "help" && !code.contains(&format!("\"{option}\"")) && !code.contains(&format!("\"--{option}\"")) {
                    rep.error(format!("{rel}:{no}: {name} has no option --{option}; fix the page or the command"));
                }
            }
        }
    }
    Ok(count)
}

fn run(root: &Path, quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("docs");
    let commands = commands(root)?;
    let (mut pages, mut links, mut options) = (0, 0, 0);
    for rel in repo_lib::walk_files(root) {
        if !rel.ends_with(".md") || left_out(&rel) {
            continue;
        }
        let source = repo_lib::read_text(&root.join(&rel))?;
        pages += 1;
        links += check_links(&mut rep, root, &rel, &source)?;
        if !rel.rsplit('/').next().is_some_and(|n| n.starts_with("CHANGELOG")) {
            options += check_options(&mut rep, &commands, &rel, &source)?;
        }
    }
    Ok(rep.finish(quiet, &format!("{links} link(s) and {options} option(s) in {pages} page(s)")))
}

/// `qdev docs-check [--root <repo>] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.flag("quiet"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&[&BLOCK, &INLINE, &LINK, &WEB, &ROW, &CALL, &QUOTED, &FLAG]).is_empty());
    }

    #[test]
    fn a_backslash_joins_lines() {
        let got = logical_lines("a \\\n  --b\nc");
        assert_eq!(got, vec![(1, "a  --b".to_owned()), (3, "c".to_owned())]);
    }
}
