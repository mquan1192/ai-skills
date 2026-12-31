//! Code in the index: symbols of seven language groups, who calls them and how sure that is, and the hits of a search.

use crate::support::{Fixture, list, put, q};
use qkb::code::resolve::Resolver;
use qkb::code::{self, find};
use qkb::engine;
use qlib::obj;
use qlib::pyjson::Value;

const CONFIG: &str = r#"{"knowledge_paths": ["kb"], "source_paths": ["src"]}"#;

fn project(files: &[(&str, &str)]) -> Fixture {
    let page = ("kb/a.md", "# Notes\nNothing about code.\n");
    Fixture::files(&[&[page], files].concat(), &qlib::pyjson::loads(CONFIG).unwrap())
}

/// `path:line tier` of every place that uses the one symbol of this name.
fn uses(f: &Fixture, name: &str) -> Vec<String> {
    let r = Resolver::new(&f.store);
    let found = find::by_name(&r, name).unwrap();
    let target = found.iter().find(|s| s.kind != "decl" && s.kind != "impl").unwrap_or_else(|| panic!("{name}: no symbol"));
    let uses = r.uses(target).unwrap();
    let mut out: Vec<String> = uses.list.iter().map(|u| format!("{}:{} {:?}", u.file.path, u.site.line, u.tier)).collect();
    out.extend((uses.same_name > 0).then(|| format!("name only: {}", uses.same_name)));
    out.sort();
    out
}

#[test]
fn rust_calls() {
    let f = project(&[
        ("src/app/src/lib.rs", "pub mod store;\npub mod order;\n"),
        ("src/app/src/store.rs", "pub struct Store;\n\nimpl Store {\n    pub fn open() -> Store {\n        Store\n    }\n    pub fn save_row(&self) {}\n}\n\npub fn fold(x: &str) {}\n"),
        ("src/app/src/order.rs", "use crate::store::{self, Store, fold};\n\npub fn run() {\n    let s = Store::open();\n    s.save_row();\n    fold(\"a\");\n    store::fold(\"b\");\n}\n"),
        ("src/app/src/other.rs", "fn fold(x: u8) {}\n\nfn go(open: bool) {\n    fold(1);\n    let f = std::fs::File::open(\"x\");\n}\n"),
    ]);
    assert_eq!(uses(&f, "Store::open"), ["src/app/src/order.rs:4 Sure"]);
    assert_eq!(uses(&f, "Store::save_row"), ["src/app/src/order.rs:5 Likely"]);
    // the other `fold` is a function of its own file
    let r = Resolver::new(&f.store);
    let of = |path: &str| find::by_name(&r, "fold").unwrap().into_iter().find(|s| s.file.path.ends_with(path)).unwrap();
    let places = |path: &str| r.uses(&of(path)).unwrap().list.iter().map(|u| (u.file.path.clone(), u.site.line)).collect::<Vec<_>>();
    assert_eq!(places("store.rs"), [("src/app/src/order.rs".to_owned(), 6), ("src/app/src/order.rs".to_owned(), 7)]);
    assert_eq!(places("other.rs"), [("src/app/src/other.rs".to_owned(), 4)]);
}

#[test]
fn a_method_of_a_crate_that_is_not_used_here_is_only_a_name() {
    let method = "pub struct Table;\n\nimpl Table {\n    pub fn get_row(&self) {}\n}\n";
    let user = "pub fn run(x: &Other) {\n    x.get_row();\n}\n";
    let f = project(&[("src/one/src/lib.rs", method), ("src/two/src/lib.rs", user)]);
    assert_eq!(uses(&f, "Table::get_row"), ["name only: 1"]);
    let f = project(&[("src/one/src/lib.rs", method), ("src/two/src/lib.rs", &format!("use one::Table;\n\n{user}"))]);
    assert_eq!(uses(&f, "Table::get_row"), ["src/two/src/lib.rs:4 Likely"]);
}

#[test]
fn a_type_is_used_where_it_is_imported() {
    let f = project(&[
        ("src/app/src/lib.rs", "pub struct Cursor;\n"),
        ("src/app/src/a.rs", "use crate::Cursor;\n\npub fn f(c: &Cursor) {}\n"),
        ("src/app/src/b.rs", "use std::io::Cursor;\n\npub fn g(c: &Cursor<u8>) {}\n"),
    ]);
    assert_eq!(uses(&f, "Cursor"), ["src/app/src/a.rs:3 Likely"]);
}

#[test]
fn go_calls() {
    let f = project(&[
        ("src/store/store.go", "package store\n\ntype File struct{}\n\nfunc Open(name string) *File { return nil }\n\nfunc (f *File) SaveAll() error { return f.flush() }\n\nfunc (f *File) flush() error { return nil }\n"),
        ("src/main.go", "package main\n\nimport (\n\t\"context\"\n\n\t\"example.com/app/src/store\"\n)\n\nfunc main() {\n\tf := store.Open(\"a\")\n\tf.SaveAll()\n\tcontext.Open()\n}\n"),
    ]);
    assert_eq!(uses(&f, "Open"), ["src/main.go:10 Sure"]);
    assert_eq!(uses(&f, "File.SaveAll"), ["src/main.go:11 Likely"]);
    assert_eq!(uses(&f, "File.flush"), ["src/store/store.go:7 Sure"]);
}

#[test]
fn python_calls() {
    let f = project(&[
        ("src/shop/__init__.py", ""),
        ("src/shop/json.py", "def loads(x):\n    return x\n"),
        ("src/shop/base.py", "class Base:\n    def total(self):\n        return 1\n"),
        ("src/shop/order.py", "import json\nfrom .base import Base\nfrom shop import json as own\n\n\nclass Order(Base):\n    def pay(self):\n        json.loads('1')\n        own.loads('1')\n        return self.total()\n"),
    ]);
    assert_eq!(uses(&f, "Base.total"), ["src/shop/order.py:10 Sure"]);
    // `import json` is never a file inside a package
    assert_eq!(uses(&f, "loads"), ["src/shop/order.py:9 Sure"]);
}

#[test]
fn typescript_calls() {
    let f = project(&[
        ("src/lib/money.ts", "export function round(x: number) {\n  return x;\n}\n\nexport const $total = (x: number) => round(x);\n"),
        ("src/pages/cart.tsx", "import { round as r, $total } from '@/lib/money';\nimport { Box } from './box';\n\nexport function Cart() {\n  $total(r(1));\n  return <Box size={1} />;\n}\n"),
        ("src/pages/box.tsx", "export function Box() {\n  return null;\n}\n"),
        ("src/pages/other.ts", "import { round } from 'mathlib';\n\nexport const x = round(1);\n"),
    ]);
    assert_eq!(uses(&f, "round"), ["src/lib/money.ts:5 Sure", "src/pages/cart.tsx:5 Sure"]);
    assert_eq!(uses(&f, "$total"), ["src/pages/cart.tsx:1 Likely", "src/pages/cart.tsx:5 Sure"]);
    assert_eq!(uses(&f, "Box"), ["src/pages/cart.tsx:2 Likely", "src/pages/cart.tsx:6 Sure"]);
}

/// Languages whose calls were never measured against a compiler never say "sure".
#[test]
fn languages_that_were_not_measured_are_likely_at_most() {
    let f = project(&[
        ("src/a.h", "int addOne(int x);\n"),
        ("src/a.cpp", "#include \"a.h\"\n\nint addOne(int x) {\n    return x + 1;\n}\n"),
        ("src/b.cpp", "#include \"a.h\"\n\nint run() {\n    return addOne(1);\n}\n"),
        ("src/P.cs", "class Shop {\n    int Sum() { return 1; }\n    int Run() { return Sum(); }\n}\n"),
        ("src/t.ps1", "function Get-Total {\n    1\n}\n\nfunction Show-Total {\n    get-total\n}\n"),
    ]);
    assert_eq!(uses(&f, "addOne"), ["src/b.cpp:4 Likely"]);
    assert_eq!(uses(&f, "Shop.Sum"), ["src/P.cs:3 Likely"]);
    assert_eq!(uses(&f, "Get-Total"), ["src/t.ps1:6 Likely"]);
}

#[test]
fn search_names_code_beside_the_sections() {
    let f = project(&[("src/order.go", "package shop\n\n// parseOrder reads one order from the import file.\nfunc parseOrder(line string) error { return nil }\n")]);
    for question in ["parseOrder", "parse order", "read an order from the import file"] {
        let hits = f.search(question);
        let code = list(&hits["code"]);
        assert_eq!((code[0]["label"].as_str(), code[0]["start"].as_i64()), (Some("parseOrder"), Some(4)), "{question}");
    }
    // the ID of a hit is read like any other
    let id = f.search("parseOrder")["code"][0]["id"].as_str().unwrap().to_owned();
    let read = engine::read_section(&f.store, &id).unwrap();
    assert!(read["sections"][0]["content"].as_str().unwrap().starts_with("func parseOrder"));
    // a changed file gives no old text
    f.write("src/order.go", "package shop\n");
    assert!(engine::read_section(&f.store, &id).is_err());
}

#[test]
fn a_changed_or_deleted_file_leaves_nothing_behind() {
    let f = project(&[("src/a.py", "def one():\n    two()\n\n\ndef two():\n    pass\n"), ("src/b.py", "def three():\n    pass\n")]);
    f.write("src/a.py", "def four():\n    pass\n");
    std::fs::remove_file(f.root.join("src/b.py")).unwrap();
    f.update();
    let names: Vec<String> = f.rows("SELECT name FROM code_symbols ORDER BY name").iter().map(|r| r["name"].as_str().unwrap().to_owned()).collect();
    assert_eq!(names, ["four"]);
    assert_eq!((f.number("SELECT count(*) FROM code_calls"), f.number("SELECT count(*) FROM code_files")), (0, 1));
    assert_eq!(f.number("SELECT count(*) FROM code_fts WHERE code_fts MATCH 'three OR two'"), 0);
}

/// An index from before 4.3, or one that 4.2 updated later, asks for one update.
#[test]
fn an_index_without_code_symbols_asks_for_one_update() {
    let f = project(&[("src/a.py", "def one():\n    pass\n")]);
    assert!(!engine::status(&f.store, false).unwrap().contains_key("code_index_old"));
    f.store.run("DELETE FROM meta WHERE key='code_format'", []).unwrap();
    for state in [engine::status(&f.store, false).unwrap(), engine::quick_status(&f.store).unwrap()] {
        assert_eq!((&state["state"], &state["code_index_old"]), (&Value::from("STALE"), &Value::Bool(true)));
    }
    assert!(!f.search("one").contains_key("code"));
    assert_eq!(f.update()["modified"], 0);
    assert!(code::ready(&f.store).unwrap());
    assert_eq!(f.number("SELECT count(*) FROM code_symbols"), 1);
}

#[test]
fn code_can_be_left_out() {
    let f = project(&[("src/a.py", "def one():\n    pass\n")]);
    f.configure(&obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"], "skip_code_index" => true});
    let f = f.reopen();
    f.update();
    assert_eq!(f.number("SELECT count(*) FROM sqlite_master WHERE name LIKE 'code_symbols%' OR name='code_calls'"), 0);
    assert_eq!(engine::status(&f.store, false).unwrap()["state"], "CURRENT");
    let (exit, out, _) = q(&f.root, &["brief", "one"]);
    assert!(exit == 2 && out.contains("skip_code_index"), "{out}");
}

#[test]
fn a_secret_in_a_comment_is_not_kept() {
    let key = ["AKIA", "ABCDEFGHIJKLMNOP"].concat();
    let f = project(&[("src/a.py", &format!("# key {key}\ndef one():\n    pass\n"))]);
    assert_eq!(f.number(&format!("SELECT count(*) FROM code_symbols WHERE doc LIKE '%{key}%'")), 0);
}

#[test]
fn a_name_that_is_code_and_no_node_points_to_brief() {
    let f = project(&[("src/a.go", "package a\n\nfunc countRows() {}\n")]);
    let (exit, out, _) = q(&f.root, &["impact", "countRows"]);
    assert!(exit == 4 && out.contains("qkb brief"), "{out}");
}

#[test]
fn a_translation_file_is_no_typescript() {
    let f = project(&[("src/app_ja.ts", "<?xml version=\"1.0\"?>\n<!DOCTYPE TS>\n<TS><context><name>f</name></context></TS>\n")]);
    put(&f.root, "src/x.ts", "export function g() {}\n");
    f.update();
    assert_eq!(f.number("SELECT count(*) FROM code_symbols"), 1);
}
