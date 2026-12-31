//! Documents that wait to be taken into the KB: files of `<projects_root>/<project>/<part>/docs/`, source trees of `src/` and
//! files of the `document_folders` of `kb.config.json` that no `_sources.md` names. The hook `kb-session` counts the first
//! two the same way (`qhook::kb`). What the index already reads as a page is searched as it is and does not wait.

use crate::core::{Scope, strs};
use crate::scope::{Cfg, setting};
use qlib::text::strip;
use qlib::{fs, kbcfg};
use std::collections::BTreeSet;
use std::path::Path;

const LIST: &str = "_sources.md";
/// Words of the head row of `_sources.md`.
const HEAD: [&str; 3] = ["path", "source", "file"];

fn names(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut out: Vec<String> = entries.map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
    out.sort();
    out
}

/// Every file below a folder, hidden ones left out, as paths that start with `rel`.
fn files(root: &Path, rel: &str) -> Vec<String> {
    let mut out = Vec::new();
    fs::walk(&root.join(rel), &mut |w| {
        w.dirs.retain(|d| !d.starts_with('.'));
        let below = w.dir.strip_prefix(root).map(fs::as_posix).unwrap_or_default();
        out.extend(w.files.iter().filter(|n| !n.starts_with('.')).map(|n| format!("{below}/{n}")));
    });
    out.sort();
    out
}

/// The paths in the first column of a `_sources.md`; one that does not start with `top` stands below `base`.
fn listed(text: &str, top: &str, base: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in text.lines().map(strip).filter(|l| l.starts_with('|')) {
        let cell = line.trim_matches('|').split('|').next().map_or("", strip);
        let value = cell.split('`').nth(1).unwrap_or(cell).replace('\\', "/");
        let value = strip(&value).trim_start_matches("./").trim_matches('/');
        if value.is_empty() || value.bytes().all(|b| matches!(b, b'-' | b':')) || HEAD.contains(&value.to_lowercase().as_str()) {
            continue;
        }
        out.insert(value.to_owned());
        if !value.starts_with(top) {
            out.insert(format!("{base}{value}"));
        }
    }
    out
}

fn known(path: &str, list: &BTreeSet<String>) -> bool {
    let below = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|r| r.is_empty() || r.starts_with('/'));
    list.iter().any(|x| below(path, x) || below(x, path))
}

/// The waiting documents by path, a source tree with `/` at its end; empty without `kb.config.json`.
pub fn waiting(root: &Path, engine: &Cfg) -> Vec<String> {
    let Some(cfg) = kbcfg::load(root) else { return Vec::new() };
    let folder = |key: &str, default: &str| setting(&cfg, key, default).trim_matches('/').to_owned();
    let (projects, kb) = (folder("projects_root", "projects"), folder("kb_root", "kb"));
    let scope = Scope::new(root, engine);
    let page = |p: &str| scope.category(p) == Some("markdown") && scope.allowed(p, false).unwrap_or(false);
    let read = |p: &str| fs::read_text(&root.join(p)).unwrap_or_default();
    // an imported data pack is read-only
    let packs: Vec<String> = names(&root.join(".qkb/packs")).iter().filter_map(|n| n.split("__").next().map(str::to_owned)).collect();
    let mut out = Vec::new();
    for project in names(&root.join(&projects)).into_iter().filter(|p| !packs.contains(p)) {
        for part in names(&root.join(&projects).join(&project)) {
            let base = format!("{projects}/{project}/{part}/");
            let list = listed(&read(&format!("{kb}/{project}/{part}/{LIST}")), &format!("{projects}/"), &base);
            let src = format!("{base}src/");
            let trees = names(&root.join(&src)).into_iter().map(|t| format!("{src}{t}")).filter(|t| root.join(t).is_dir());
            out.extend(files(root, &format!("{base}docs")).into_iter().filter(|p| !known(p, &list) && !page(p)));
            out.extend(trees.filter(|t| !known(t, &list)).map(|t| format!("{t}/")));
        }
    }
    let folders = strs(&cfg, "document_folders");
    if !folders.is_empty() {
        let lists = files(root, &kb).into_iter().filter(|p| p.ends_with(&format!("/{LIST}")));
        let list: BTreeSet<String> = lists.flat_map(|p| listed(&read(&p), "", "")).collect();
        for f in folders.iter().map(|f| f.trim_matches('/')).filter(|f| !f.is_empty() && !f.split('/').any(|x| x == "..")) {
            out.extend(files(root, f).into_iter().filter(|p| !known(p, &list) && !page(p)));
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_names_files_and_folders() {
        let table = "| Path | Size |\n|---|---|\n| `docs/a.md` | 1 |\n| projects/p/x/src/app/ | 9 |\n| ./docs/old | |\n";
        let list = listed(table, "projects/", "projects/p/x/");
        for yes in ["projects/p/x/docs/a.md", "projects/p/x/src/app", "projects/p/x/docs/old/b.pdf"] {
            assert!(known(yes, &list), "{yes}: {list:?}");
        }
        for no in ["projects/p/x/docs/b.md", "projects/p/x/docs/a.md.bak", "projects/p/x/src/app2"] {
            assert!(!known(no, &list), "{no}");
        }
    }
}
