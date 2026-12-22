//! test_cards_pathlist.py: every file listing of the card flow is in `core.rs` (a scan of the sources, with its
//! mutation check); the listing itself; the protected / shared path rules.

use crate::core::{Change, find_secrets_in_text, path_list_compare, path_list_in, path_list_item, path_list_under};
use crate::testkit::{Temp, json, tree, wf};
use std::path::Path;

/// Words that list a folder. `trash.rs` moves files and has its own rules; `core.rs` holds the path-list functions.
const LISTING: &[&str] = &["read_dir", "fs::walk", "walk(", "glob::", "WalkDir"];
const ALLOWED: &[&str] = &["core.rs", "trash.rs", "testkit.rs"];

fn violations(name: &str, source: &str) -> Vec<String> {
    let shipped = source.split("#[cfg(test)]").next().unwrap_or_default();
    let code = shipped.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//"));
    code.filter(|(_, l)| LISTING.iter().any(|w| l.contains(w))).map(|(i, _)| format!("{name}:{}", i + 1)).collect()
}

fn sources() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let names = path_list_in(&src, false, "*.rs").unwrap();
    names.into_iter().map(|n| (n.clone(), std::fs::read_to_string(src.join(n)).unwrap())).collect()
}

#[test]
fn one_place_lists_files() {
    let files = sources();
    assert!(files.len() >= 20);
    for (name, text) in files.iter().filter(|(n, _)| !ALLOWED.contains(&n.as_str())) {
        assert_eq!(violations(name, text), Vec::<String>::new(), "a file listing outside core.rs");
    }
    // mutation check: the scan sees a second routine
    for extra in ["for e in std::fs::read_dir(d)? {}", "qlib::fs::walk(d, &mut f);", "let x = qlib::glob::glob(d);"] {
        assert_eq!(violations("x.rs", &format!("fn a() {{}}\n{extra}\n")), ["x.rs:2"], "{extra}");
    }
}

#[test]
fn sources_hold_no_secret() {
    for (name, text) in sources() {
        assert_eq!(find_secrets_in_text(&text), [], "{name}");
    }
}

fn names(dir: &Path, skip: &[&str]) -> Vec<String> {
    let skip: Vec<String> = skip.iter().map(|s| (*s).to_owned()).collect();
    path_list_under(dir, &skip).unwrap().into_iter().map(|e| e.rel).collect()
}

#[test]
fn listings() {
    let t = Temp::new("list");
    let d = t.0.join("zone");
    for rel in ["b.txt", "a/z.txt", "a/.hidden", "Node_Modules/x.js", "a.txt", "tests/T.Tests.ps1"] {
        wf(&crate::core::join(&d, rel), "x");
    }
    assert_eq!(names(&d, &["node_modules"]), ["a.txt", "a/.hidden", "a/z.txt", "b.txt", "tests/T.Tests.ps1"]);
    assert_eq!(names(&d, &[]).len(), 6);
    assert_eq!(names(&t.0.join("missing"), &[]).len(), 0);
    let one = path_list_item(&d.join("b.txt")).unwrap();
    assert_eq!((one.len(), one[0].rel.as_str(), one[0].length), (1, "", 1));
    assert!(path_list_item(&d).unwrap().is_empty() && path_list_item(&d.join("nope")).unwrap().is_empty());
    assert_eq!(path_list_in(&d, true, "*").unwrap(), ["Node_Modules", "a", "tests"]);
    assert_eq!(path_list_in(&d, false, "*.TXT").unwrap(), ["a.txt", "b.txt"]);
    assert_eq!(path_list_in(&d, false, "?.txt").unwrap(), ["a.txt", "b.txt"]);
    assert_eq!(path_list_in(&d.join("tests"), false, "*.tests.ps1").unwrap(), ["T.Tests.ps1"]);
}

#[cfg(unix)]
#[test]
fn links_are_refused() {
    let t = Temp::new("link");
    wf(&t.0.join("outside/x.txt"), "x");
    wf(&t.0.join("zone/a.txt"), "x");
    for (target, name) in [("outside", "dir-link"), ("outside/x.txt", "file-link"), ("gone", "dangling")] {
        let link = t.0.join("zone").join(name);
        std::os::unix::fs::symlink(t.0.join(target), &link).unwrap();
        let e = path_list_under(&t.0.join("zone"), &[]).unwrap_err().line();
        assert!(e.starts_with("REFUSED: junction / symlink '") && e.contains(name), "{e}");
        assert!(path_list_item(&link).is_err() || target == "outside", "{name}");
        std::fs::remove_file(&link).unwrap();
    }
    assert_eq!(names(&t.0.join("zone"), &[]), ["a.txt"]);
}

#[test]
fn compare() {
    let old = [("a.txt", "1"), ("B.txt", "2"), ("c.txt", "3"), ("gone.txt", "4")];
    let new = [("new.txt", "9"), ("a.txt", "1"), ("b.txt", "2"), ("c.txt", "5")];
    let got = path_list_compare(old, new);
    let want =
        [("b.txt", "2", "changed"), ("c.txt", "5", "changed"), ("gone.txt", "-", "removed"), ("new.txt", "9", "added")];
    let want: Vec<Change> =
        want.iter().map(|(p, h, c)| Change { path: (*p).into(), hash: (*h).into(), change: c }).collect();
    assert_eq!(got, want);
}

#[test]
fn protected_and_shared_rules() {
    let t = tree("pathlist");
    let p = t.project();
    for path in [
        ".github/workflows/ci.yml",
        "repo/.GitHub/Workflows/build.yml",
        "AGENTS.md",
        "x/CLAUDE.md",
        ".Claude/settings.json",
        "scripts/process/a.py",
        "app/.git/hooks/pre-commit",
        "db/migrations/001.sql",
        "db\\migrations\\001.sql",
    ] {
        assert!(p.protected(path), "{path}");
    }
    for path in [".github/ISSUE_TEMPLATE/x.md", "tools/fake/a.py", "scripts/other/a.py"] {
        assert!(!p.protected(path), "{path}");
    }
    for path in
        ["docs/process/ROLES.md", "docs/cards/README.md", "docs/cards/_TEMPLATE/CARD.md", "scripts/process/a.py"]
    {
        assert!(p.shared(path), "{path}");
    }
    for path in ["docs/process/STATUS.md", "docs/process/roles/QUEUE_X.md", "kb/a.md"] {
        assert!(!p.shared(path), "{path}");
    }
    t.set_cfg(|c| {
        c["protected_paths"] = json(r#"["tools/secret/", "Makefile"]"#);
        c["team"]["shared_paths"] = json(r#"["kb/"]"#);
        c["team"]["shared_paths_except"] = json(r#"["kb/drafts/"]"#);
    });
    let p = t.project();
    assert!(p.protected("tools/secret/a.txt") && p.protected("sub/Makefile"));
    assert!(!p.protected(".claude/settings.json"), ".claude/ is not built in");
    assert!(p.shared("kb/x.md") && !p.shared("kb/drafts/x.md"));
    assert!(p.protected("../x"), "a path with '..' is always protected");
}
