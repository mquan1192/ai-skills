//! `q kb brief` and `q kb pending`.

use crate::support::{Fixture, list, q};
use qkb::{brief, pending};
use qlib::pyjson::{self, Value};
use std::path::Path;
use std::process::Command;

const CONFIG: &str = r#"{"knowledge_paths": ["kb"], "source_paths": ["src"]}"#;
const STORE: &str = "package store\n\n// Open reads the file of an order.\nfunc Open(name string) error { return nil }\n\nfunc clean() {}\n";
const MAIN: &str = "package main\n\nimport \"example.com/app/src/store\"\n\nfunc run() {\n\tstore.Open(\"a\")\n\tstore.Open(\"b\")\n}\n";
const TEST: &str = "package main\n\nimport \"example.com/app/src/store\"\n\nfunc TestRun() {\n\tstore.Open(\"a\")\n}\n";
const FILES: [(&str, &str); 7] = [
    ("src/store/store.go", STORE),
    ("src/main.go", MAIN),
    ("src/main_test.go", TEST),
    ("src/tools/open.py", "def Open():\n    pass\n\n\nOpen()\n"),
    ("kb/store.md", "# Store\n\n## Opening\nSee `src/store/store.go:4`: one file for each order.\nSecond line.\n\n## Limits\nRisk: a locked file, see `src/store/store.go:3-4`.\n"),
    ("kb/decisions/0001-files.md", "---\ntype: decision\nstatus: accepted\n---\n# One file for each order\nDecided for `src/store/store.go:1-6`.\n"),
    ("kb/other.md", "# Other\nThe door is open.\n"),
];

fn project() -> Fixture {
    Fixture::files(&FILES, &pyjson::loads(CONFIG).unwrap())
}

fn texts<'a>(v: &'a Value, key: &str) -> Vec<&'a str> {
    list(v).iter().map(|x| x[key].as_str().unwrap()).collect()
}

#[test]
fn a_symbol_has_users_tests_and_pages() {
    let f = project();
    let b = brief::brief(&f.store, "src/store/store.go:4").unwrap();
    assert_eq!(b["target"]["label"], "Open");
    let used = &b["used_by"];
    assert_eq!((&used["places"], &used["sure"], &used["files"]), (&Value::from(3), &Value::from(3), &Value::from(1)));
    assert_eq!((&used["list"][0]["path"], &used["list"][0]["line"], &used["list"][0]["places"]), (&Value::from("src/main.go"), &Value::from(6), &Value::from(2)));
    assert_eq!(used["tests"], Value::from(vec!["src/main_test.go"]));
    // the decision first, then the section with a risk, which stands for its page; a page that only holds the word stays away
    assert_eq!(texts(&b["pages"], "path"), ["kb/decisions/0001-files.md", "kb/store.md"]);
    assert_eq!((&b["pages"][0]["type"], &b["pages"][1]["heading"]), (&Value::from("decision"), &Value::from("Limits")));
}

#[test]
fn files_folders_and_names_are_targets() {
    let f = project();
    let of = |t: &str| brief::brief(&f.store, t).unwrap()["target"].clone();
    for (target, kind, label) in [
        ("src/store/store.go", "CODE_FILE", "src/store/store.go"),
        ("store/store.go", "CODE_FILE", "src/store/store.go"),
        ("src/store/", "FOLDER", "src/store"),
        ("clean", "CODE_SYMBOL", "clean"),
        ("clean()", "CODE_SYMBOL", "clean"),
    ] {
        let t = of(target);
        assert_eq!((t["type"].as_str(), t["label"].as_str()), (Some(kind), Some(label)), "{target}");
    }
    let folder = brief::brief(&f.store, "src/store").unwrap();
    assert_eq!(folder["called_by_folders"][0]["folder"], "src");
}

#[test]
fn an_unclear_name_gives_candidates() {
    let f = project();
    let (code, out, _) = q(&f.root, &["brief", "Open", "--format", "json"]);
    let answer = pyjson::loads(&out).unwrap();
    assert_eq!((code, &answer["code"], &answer["candidate_count"]), (3, &Value::from("AMBIGUOUS"), &Value::from(2)));
    let (code, out, _) = q(&f.root, &["brief", "nowhere"]);
    assert!(code == 4 && out.contains("NOT_FOUND"), "{out}");
    let (code, out, _) = q(&f.root, &["brief", "kb/store.md"]);
    assert!(code == 4 && out.contains("qkb impact"), "{out}");
}

/// No use found is never told as "nobody uses it" while places of the same name are left.
#[test]
fn text_says_what_was_not_counted() {
    let files = [("kb/a.md", "# A\n"), ("src/a.py", "class Order:\n    def save(self):\n        pass\n"), ("src/b.py", "def run(x):\n    x.save()\n")];
    let f = Fixture::files(&files, &pyjson::loads(CONFIG).unwrap());
    let (code, out, _) = q(&f.root, &["brief", "Order.save"]);
    assert_eq!(code, 0);
    assert!(out.contains("used by: no use found that is sure or likely") && out.contains("not counted: 1 place(s) in 1 file(s) share only the name; check: git grep -nwF -- save"), "{out}");
    assert!(out.contains("KB: nothing cites or names it (1 pages read)"), "{out}");
}

#[test]
fn text_is_short_at_any_limit() {
    let f = project();
    for limit in ["200", "400", "2000"] {
        let (code, out, _) = q(&f.root, &["brief", "src/store/store.go", "--max-chars", limit]);
        assert!(code == 0 && out.trim_end().chars().count() < limit.parse().unwrap(), "{limit}: {out}");
    }
}

#[test]
fn a_file_that_changed_since_the_update_is_said() {
    let f = project();
    f.write("src/main.go", &format!("{MAIN}\n// more\n"));
    let b = brief::brief(&f.store, "src/store/store.go").unwrap();
    assert_eq!((&b["stale"], &b["next"][0]), (&Value::Bool(true), &Value::from("qkb update")));
}

fn git(root: &Path, args: &[&str]) {
    let fixed = ["-c", "user.name=t", "-c", "user.email=t", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "-c", "init.defaultBranch=main"];
    let done = Command::new("git").current_dir(root).args(fixed).args(args).output().unwrap();
    assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
}

#[test]
fn a_diff_names_functions_users_and_what_still_names_them() {
    let f = project();
    git(&f.root, &["init", "-q"]);
    git(&f.root, &["add", "src", "kb"]);
    git(&f.root, &["commit", "-qm", "one"]);
    let none = brief::changed::brief(&f.store, "HEAD").unwrap();
    assert!(list(&none["changes"]).is_empty());
    let changed = STORE.replace("name string", "name string, mode int").replace("func clean() {}", "func tidy() {}");
    f.write("src/store/store.go", &changed);
    f.write("src/main.go", &MAIN.replace("func run() {\n", "func run() {\n\tclean()\n"));
    f.update();
    let b = brief::changed::brief(&f.store, "HEAD").unwrap();
    let states: Vec<(&str, &str)> = list(&b["changes"]).iter().map(|c| (c["name"].as_str().unwrap(), c["state"].as_str().unwrap())).collect();
    assert_eq!(states, [("clean", "removed"), ("Open", "signature"), ("run", "body")]);
    assert_eq!(b["changes"][0]["still_named"], 1);
    assert_eq!(b["changes"][0]["list"][0]["path"], "src/main.go");
    assert_eq!(b["new"], Value::from(vec!["tidy"]));
    assert_eq!(b["tests"], Value::from(vec!["src/main_test.go"]));
    assert!(texts(&b["pages"], "path").contains(&"kb/store.md"));
    let (code, out, _) = q(&f.root, &["brief", "--diff", "--base", "no-such-commit"]);
    assert!(code == 2 && out.contains("git found no such commit"), "{out}");
}

#[test]
fn a_target_and_a_diff_do_not_go_together() {
    let f = project();
    assert_eq!(q(&f.root, &["brief"]).0, 2);
    assert_eq!(q(&f.root, &["brief", "clean", "--diff"]).0, 2);
}

#[test]
fn pending_ranks_folders_without_a_page_by_their_users() {
    let files = [
        ("kb/told.md", "# Told\n- Source: `src/told/` · Files: 1\n"),
        ("src/told/a.py", "def shown():\n    pass\n"),
        ("src/busy/b.py", "def often():\n    pass\n"),
        ("src/quiet/c.py", "def never():\n    pass\n"),
        ("src/main.py", "from busy.b import often\n\n\ndef main():\n    often()\n"),
        ("src/tests/test_x.py", "def test_x():\n    pass\n"),
    ];
    let f = Fixture::files(&files, &pyjson::loads(CONFIG).unwrap());
    let p = pending::report(&f.store, 10).unwrap();
    assert_eq!(texts(&p["without_page"], "folder"), ["src/busy", "src", "src/quiet"]);
    assert_eq!((&p["folders"], &p["without_page"][0]["user_files"]), (&Value::from(4), &Value::from(1)));
    let (code, out, _) = q(&f.root, &["pending"]);
    assert!(code == 0 && out.starts_with("code: 3 of 4 folder(s) have no page"), "{out}");
}

#[test]
fn pending_asks_names_sections_without_a_question() {
    let page = "# T\n\n## Done\n<!-- kb-ask: When? -->\na\nb\n\n## Open\na\nb\n";
    let f = Fixture::files(&[("kb/a.md", page), ("kb/README.md", "# R\na\nb\n")], &pyjson::loads(CONFIG).unwrap());
    let p = pending::asks(&f.store, 10).unwrap();
    assert_eq!((&p["sections_without_ask"], &p["pages_without_ask"][0]["sections"][0]["heading"]), (&Value::from(1), &Value::from("Open")));
}

/// The interface still has the old signature: that is what makes it part of the change.
#[test]
fn a_new_signature_names_the_interfaces_that_ask_for_the_old_one() {
    let kv = "package kv\n\ntype Client struct{}\n\nfunc (c *Client) Get(key string) string { return \"\" }\n";
    let files = [("kb/a.md", "# A\n"), ("src/kv/a.go", kv), ("src/svc/b.go", "package svc\n\ntype Store interface {\n\tGet(key string) string\n}\n")];
    let f = Fixture::files(&files, &pyjson::loads(CONFIG).unwrap());
    let b = brief::brief(&f.store, "Client.Get").unwrap();
    assert_eq!((texts(&b["same_contract"], "path"), &b["same_contract_count"]), (vec!["src/svc/b.go"], &Value::from(1)));
    git(&f.root, &["init", "-q"]);
    git(&f.root, &["add", "src"]);
    git(&f.root, &["commit", "-qm", "one"]);
    f.write("src/kv/a.go", &kv.replace("(key string)", "(key string, old bool)"));
    f.update();
    let (code, out, _) = q(&f.root, &["brief", "--diff"]);
    assert!(code == 0 && out.contains("same contract (a new signature must reach these and their callers too): Store.Get src/svc/b.go:4"), "{out}");
}

fn committed(files: &[(&str, &str)]) -> Fixture {
    let f = Fixture::files(files, &pyjson::loads(CONFIG).unwrap());
    git(&f.root, &["init", "-q"]);
    git(&f.root, &["add", "."]);
    git(&f.root, &["commit", "-qm", "one"]);
    f
}

const TYPES: &str = "package shop\n\ntype Order struct{}\n\nconst Limit = 5\n\nfunc Show() {}\n";
const USER: &str = "package shop\n\nfunc list(a []Order) int {\n\tif len(a) > Limit {\n\t\treturn 0\n\t}\n\troute(\"/\", Show)\n\treturn 1\n}\n";

/// A type in a signature, a constant and a handler have no call: the word still tells who needs them.
#[test]
fn a_removed_type_constant_or_handler_is_still_named() {
    let f = committed(&[("kb/a.md", "# A\n"), ("src/shop/a.go", TYPES), ("src/shop/b.go", USER)]);
    f.write("src/shop/a.go", "package shop\n");
    f.update();
    let (code, out, _) = q(&f.root, &["brief", "--diff"]);
    assert!(code == 0 && out.contains("3 removed") && !out.contains("nothing names it"), "{out}");
    assert_eq!(out.matches("src/shop/b.go:").count(), 3, "{out}");
}

#[test]
fn a_type_without_a_call_names_the_files_that_hold_the_word() {
    let f = Fixture::files(&[("kb/a.md", "# A\n"), ("src/shop/a.go", TYPES), ("src/shop/b.go", USER), ("src/shop/c.go", "package shop\n\nfunc none(o Orders) {}\n")], &pyjson::loads(CONFIG).unwrap());
    let (_, out, _) = q(&f.root, &["brief", "Order"]);
    assert!(out.contains("src/shop/b.go:3") && !out.contains("src/shop/c.go"), "{out}");
}

#[test]
fn a_range_that_ends_at_the_files_of_now_is_a_base() {
    let f = committed(&FILES);
    f.write("src/store/store.go", &STORE.replace("name string", "name []byte"));
    f.update();
    git(&f.root, &["commit", "-qam", "two"]);
    let count = |base: &str| list(&brief::changed::brief(&f.store, base).unwrap()["changes"]).len();
    assert_eq!((count("HEAD"), count("HEAD~1"), count("HEAD~1..HEAD"), count("HEAD~1...HEAD"), count("HEAD~1..")), (0, 1, 1, 1, 1));
    for base in ["HEAD..HEAD~1", "..HEAD", "--all", "HEAD:src", ""] {
        let (code, out, _) = q(&f.root, &["brief", "--diff", &format!("--base={base}")]);
        assert_eq!(code, 2, "{base}: {out}");
    }
}

/// A caller that the change touched as well is not outside of it, and still has to fit the new signature.
#[test]
fn a_new_signature_names_its_users_inside_the_change() {
    let f = committed(&FILES);
    f.write("src/store/store.go", &STORE.replace("name string", "name string, mode int"));
    f.write("src/main.go", &MAIN.replace("func run() {\n", "func run() {\n\tprintln()\n"));
    f.update();
    let b = brief::changed::brief(&f.store, "HEAD").unwrap();
    let open = list(&b["changes"]).iter().find(|c| c["name"] == "Open").unwrap();
    assert_eq!((&open["in_change"]["places"], &open["in_change"]["list"][0]["path"]), (&Value::from(2), &Value::from("src/main.go")));
    let (_, out, _) = q(&f.root, &["brief", "--diff"]);
    assert!(out.contains("look at these in the change too: src/main.go:7"), "{out}");
}

/// The answer is as old as the index: a new or changed file elsewhere may hold one more user.
#[test]
fn files_changed_since_the_update_are_counted() {
    let f = project();
    assert!(brief::brief(&f.store, "clean").unwrap().get("changed_since").is_none());
    f.write("src/tools/open.py", "def Open():\n    pass\n");
    f.write("src/more/new.go", "package more\n");
    let b = brief::brief(&f.store, "clean").unwrap();
    assert_eq!(b["changed_since"]["files"], 1);
    assert!(b["changed_since"]["folders"].as_i64().unwrap() >= 1);
    std::fs::remove_dir_all(f.root.join("src/tools")).unwrap();
    assert_eq!(brief::brief(&f.store, "src/tools/").unwrap()["stale"], true);
}

/// Page text goes to a terminal and to a model: no control or direction character gets through.
#[test]
fn a_page_cannot_write_to_the_terminal() {
    let page = "---\ntype: \"\u{1b}[31mred\u{202e}\u{9b}2J and a long tail\"\n---\n# Title\u{1b}]0;x\u{7}\u{202e}\nSee `src/store/store.go:4`.\n";
    let f = Fixture::files(&[("src/store/store.go", STORE), ("kb/a.md", page)], &pyjson::loads(CONFIG).unwrap());
    let (code, out, _) = q(&f.root, &["brief", "src/store/store.go"]);
    assert!(code == 0 && out.contains("kb/a.md"), "{out}");
    assert!(!out.contains(|c: char| c.is_control() && c != '\n' || c == '\u{202e}'), "{out:?}");
}
