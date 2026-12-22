//! Port of tools/strings_check.py @a2a1ef7daab2 (RS-16): every fixed text a Python script asks for by key is in the
//! string tables.
//!
//! `strings.t("kb.guard.search")` returns the key itself when no table holds it, so no script breaks and no test
//! fails. This check finds such a key: each literal key of a `.t("<key>")` call in a .py file (copies under lib/ and
//! tests excepted) must be in the vi AND the en table of the i18n/ folders of its own plugin (or of shared/, or of
//! tools/sample-plugin) or of shared/aiskills and shared/migrate. A call with a variable key is only counted.
//! A tree without any string table passes: its missing keys give one warning, not errors.

use crate::repo_lib::{self, Report};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::re::{Re, StaticRe};
use qlib::{re_static, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

// literal key | anything else
re_static!(CALL, r#"\.t\(\s*(?:(["'])([^"'\n]*)\1(?=\s*[,)])|(\S[^,)]*))"#);
re_static!(KEY, r"^[a-z][a-z0-9_]*(\.[a-z0-9_]+)+$");
re_static!(LITERAL, r#"["']([a-z][a-z0-9_]*(?:\.[a-z0-9_]+)+)["']"#);

const SKIP_DIRS: [&str; 5] = ["__pycache__", ".git", "lib", "tests", "node_modules"];
const TABLE_SKIP_DIRS: [&str; 3] = ["__pycache__", ".git", "lib"];
const REQUIRED: [&str; 2] = ["vi", "en"];

const SPEC: Spec = Spec::new(
    "qdev strings-check",
    &[
        Opt::value("root").help("repository (default: the one around the current folder)"),
        Opt::flag("quiet").short('q'),
    ],
    &[],
);

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(Clone::clone)
}

/// Every i18n/ folder under `base` that holds vi.json (lib/ copies excepted).
fn i18n_folders(base: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    qlib::fs::walk(base, &mut |w| {
        w.dirs.retain(|d| !TABLE_SKIP_DIRS.contains(&d.as_str()));
        if repo_lib::base_name(w.dir) == "i18n" && w.dir.join("vi.json").is_file() {
            out.push(w.dir.to_path_buf());
        }
    });
    out
}

fn table_keys(folders: &[PathBuf], code: &str) -> BTreeSet<String> {
    folders
        .iter()
        .filter_map(|f| repo_lib::read_json(&f.join(format!("{code}.json"))).ok())
        .filter_map(|v| v.as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()))
        .flatten()
        .collect()
}

/// The folder a script belongs to: plugins/<name>, tools/sample-plugin, or shared.
fn owner_of(rel: &str) -> Option<String> {
    let parts: Vec<&str> = rel.split('/').collect();
    match parts.as_slice() {
        ["plugins", name, _, ..] => Some(format!("plugins/{name}")),
        ["tools", "sample-plugin", _, ..] => Some("tools/sample-plugin".to_owned()),
        ["shared", ..] => Some("shared".to_owned()),
        _ => None,
    }
}

/// `(relative path, owner)` of the .py files whose calls are checked.
fn scripts(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for top in ["plugins", "shared", "tools/sample-plugin"] {
        qlib::fs::walk(&root.join(top), &mut |w| {
            w.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
            w.dirs.sort();
            let folder = w.dir.strip_prefix(root).map(qlib::fs::as_posix).unwrap_or_default();
            let mut names: Vec<&String> = w.files.iter().filter(|n| n.ends_with(".py")).collect();
            names.sort();
            for name in names {
                let rel = format!("{folder}/{name}");
                if let Some(owner) = owner_of(&rel) {
                    out.push((rel, owner));
                }
            }
        });
    }
    out
}

#[derive(Debug, Default)]
struct Found {
    /// `path:line key is not in the … table`.
    problems: Vec<String>,
    checked: usize,
    dynamic: usize,
    /// At least one i18n folder was found.
    tables: bool,
}

fn scan(root: &Path) -> Result<Found, QErr> {
    let (call, key_form, literal) = (re(&CALL)?, re(&KEY)?, re(&LITERAL)?);
    let shared: Vec<PathBuf> = ["aiskills", "migrate"]
        .iter()
        .map(|n| root.join("shared").join(n).join("i18n"))
        .filter(|p| p.is_dir())
        .collect();
    let mut found = Found {
        tables: ["plugins", "shared", "tools/sample-plugin"].iter().any(|t| !i18n_folders(&root.join(t)).is_empty()),
        ..Found::default()
    };
    let mut cache: BTreeMap<String, Vec<(&str, BTreeSet<String>)>> = BTreeMap::new();
    for (rel, owner) in scripts(root) {
        let tables = cache.entry(owner).or_insert_with_key(|owner| {
            let mut folders = i18n_folders(&root.join(owner));
            folders.extend(shared.iter().cloned());
            REQUIRED.iter().map(|code| (*code, table_keys(&folders, code))).collect()
        });
        let Ok(source) = repo_lib::read_text(&root.join(&rel)) else { continue };
        for (no, line) in text::splitlines(&source, false).into_iter().enumerate() {
            if text::lstrip(line).starts_with('#') {
                continue;
            }
            for m in call.find_iter(line) {
                let keys = match m.group(2) {
                    Some(k) => vec![k],
                    None => {
                        // not a plain literal: a literal key inside ("a.b" if x else "c.d") is still checked
                        let inside = literal.findall(m.group_str(3));
                        found.dynamic += usize::from(inside.is_empty());
                        inside
                    }
                };
                // a dict.t("x")-like call has no key of a string table
                for key in keys.into_iter().filter(|k| key_form.is_match(k)) {
                    found.checked += 1;
                    let lacking: Vec<&str> = tables.iter().filter(|(_, t)| !t.contains(key)).map(|(c, _)| *c).collect();
                    if !lacking.is_empty() {
                        found.problems.push(format!("{rel}:{} {key} is not in the {} table", no + 1, lacking.join(" and ")));
                    }
                }
            }
        }
    }
    Ok(found)
}

/// `qdev strings-check [--root <repo>] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let found = scan(&repo_lib::repo_root(a.value("root")))?;
    let mut rep = Report::new("strings");
    if found.tables {
        for text in &found.problems {
            rep.error(text.as_str());
        }
    } else if !found.problems.is_empty() {
        rep.warn(format!("no string table (i18n/vi.json) in this tree; {} key(s) could not be looked up", found.problems.len()));
    }
    Ok(rep.finish(
        a.flag("quiet"),
        &format!("{} key(s) checked, {} call(s) with a variable key not checked", found.checked, found.dynamic),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&[&CALL, &KEY, &LITERAL]).is_empty());
    }

    #[test]
    fn owners() {
        assert_eq!(owner_of("plugins/q-x/hooks/h.py").as_deref(), Some("plugins/q-x"));
        assert_eq!(owner_of("tools/sample-plugin/a.py").as_deref(), Some("tools/sample-plugin"));
        assert_eq!(owner_of("shared/aiskills/a.py").as_deref(), Some("shared"));
        assert_eq!(owner_of("plugins/a.py"), None);
    }
}
