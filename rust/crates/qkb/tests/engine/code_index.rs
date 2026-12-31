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
    let uses = r.uses(std::slice::from_ref(target)).unwrap();
    let same_name: i64 = uses.same_name.values().map(|x| x.1).sum();
    let mut out: Vec<String> = uses.lists.iter().flatten().map(|u| format!("{}:{} {:?}", u.file.path, u.site.line, u.tier)).collect();
    out.extend((same_name > 0).then(|| format!("name only: {same_name}")));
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
    let places = |path: &str| r.uses(&[of(path)]).unwrap().lists.iter().flatten().map(|u| (u.file.path.clone(), u.site.line)).collect::<Vec<_>>();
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
fn a_package_or_module_in_front_of_a_name() {
    let f = project(&[
        ("src/text/token.go", "package text\n\nfunc New() int {\n\treturn 1\n}\n"),
        ("src/shop/order.go", "package shop\n\nfunc New() int {\n\treturn 2\n}\n"),
    ]);
    let r = Resolver::new(&f.store);
    let paths = |name: &str| find::by_name(&r, name).unwrap().iter().map(|s| s.file.path.clone()).collect::<Vec<_>>();
    assert_eq!(paths("text.New"), ["src/text/token.go"]);
    assert_eq!(paths("order.New"), ["src/shop/order.go"]);
    assert!(paths("xt.New").is_empty());
}

#[test]
fn a_value_named_after_its_type_is_likely() {
    let dao = |t: &str| format!("package dao\n\ntype {t} struct{{}}\n\nfunc (d *{t}) GetByID(id int) int {{\n\treturn id\n}}\n");
    let f = project(&[
        ("src/dao/file.go", &dao("FileDAO")),
        ("src/dao/user.go", &dao("UserDAO")),
        ("src/svc/a.go", "package svc\n\nimport \"example.com/app/src/dao\"\n\nfunc run(s *Svc) {\n\ts.fileDAO.GetByID(1)\n\ts.other.GetByID(2)\n}\n"),
    ]);
    assert_eq!(uses(&f, "FileDAO.GetByID"), ["name only: 1", "src/svc/a.go:6 Likely"]);
    assert_eq!(uses(&f, "UserDAO.GetByID"), ["name only: 1"]);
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
    assert_eq!(f.number("SELECT count(*) FROM sqlite_master WHERE name LIKE 'code_symbols%' OR name IN ('code_calls', 'code_imports')"), 0);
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

/// Names of the functions beside the sections, best first.
fn found(f: &Fixture, question: &str) -> Vec<String> {
    let r = engine::search(&f.store, question, engine::Search { top: 5, project: None, semantic: None }).unwrap();
    r.get("code").and_then(Value::as_array).into_iter().flatten().map(|h| h["label"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_question_about_code_finds_it() {
    let f = project(&[
        ("src/app/src/lib.rs", "pub struct Orders;\n\nimpl Orders {\n    pub fn list_rows(&self) {}\n}\n\npub fn list_orders_request() {}\n\npub fn defined_words() {}\n\npub fn tidy() {\n    // drops the oldest invoices\n    let kept = \"warehouse\";\n    let key = \"Kho2024abcdef\";\n}\n"),
        ("src/app/box.py", "class Box:\n    size = 1\n\n    def hold(self):\n        return 'pallet'\n"),
        ("src/app/zip.h", "class Zip {\npublic:\n  /** Packs the crates. */\n  int packCrates(int n);\n};\n"),
        ("src/app/zip.cpp", "#include \"zip.h\"\n\nint Zip::packCrates(int n) {\n  return n;\n}\n"),
    ]);
    // a name inside a sentence, and the words around it that every such question has
    assert_eq!(found(&f, "where is list_orders_request defined?").first().map(String::as_str), Some("list_orders_request"));
    assert_eq!(found(&f, "Orders list_rows").first().map(String::as_str), Some("Orders::list_rows"));
    // the text of the body, but no key in it
    assert_eq!(found(&f, "oldest invoices warehouse").first().map(String::as_str), Some("tidy"));
    assert!(found(&f, "Kho2024abcdef").is_empty());
    // a class does not answer for its methods
    let r = Resolver::new(&f.store);
    let names: Vec<String> = f.rows("SELECT rowid FROM code_fts WHERE code_fts MATCH 'pallet'").iter()
        .map(|row| r.by_id(row["rowid"].as_i64().unwrap()).unwrap().unwrap().name.clone()).collect();
    assert_eq!(names, ["Box.hold"]);
    // the definition stands for its declaration
    let r = engine::search(&f.store, "packs the crates", engine::Search { top: 5, project: None, semantic: None }).unwrap();
    let all = r["code"].as_array().into_iter().chain(r["results"].as_array()).flatten();
    assert!(all.clone().any(|h| h["path"] == "src/app/zip.cpp"), "{r:?}");
}

/// `path:line` of the methods bound to the signature of this one.
fn bound(f: &Fixture, name: &str) -> Vec<String> {
    let r = Resolver::new(&f.store);
    let target = find::by_name(&r, name).unwrap().into_iter().next().unwrap_or_else(|| panic!("{name}: no symbol"));
    r.contracts(&target, &target.sig).unwrap().iter().map(|s| format!("{}:{}", s.file.path, s.line)).collect()
}

#[test]
fn go_types_fulfil_an_interface_without_naming_it() {
    let f = project(&[
        ("src/kv/a.go", "package kv\n\ntype Client struct{}\n\nfunc (c *Client) Get(ctx Ctx, key string) (string, error) { return \"\", nil }\n"),
        ("src/kv/b.go", "package kv\n\nfunc (c *Client) Set(ctx Ctx, key, value string) bool { return true }\n"),
        ("src/svc/use.go", "package svc\n\ntype Store interface {\n\tGet(ctx Ctx, k string) (v string, err error)\n\tSet(ctx Ctx, k string, v string) bool\n}\n"),
        ("src/svc/more.go", "package svc\n\ntype Bigger interface {\n\tGet(ctx Ctx, k string) (string, error)\n\tDrop(k string)\n}\n\ntype Other interface {\n\tGet(Ctx, string) ([]byte, bool, error)\n}\n"),
    ]);
    // one that asks for a method the type does not have, and one with other results, are not its interfaces
    assert_eq!(bound(&f, "Client.Get"), ["src/svc/use.go:4"]);
    assert_eq!(bound(&f, "Store.Set"), ["src/kv/b.go:3"]);
    assert!(bound(&f, "Other.Get").is_empty());
}

#[test]
fn a_trait_or_base_class_binds_its_methods() {
    let f = project(&[
        ("src/app/src/lib.rs", "pub trait Shape {\n    fn area(&self) -> u8;\n}\n\npub struct Box;\n\nimpl Shape for Box {\n    fn area(&self) -> u8 {\n        1\n    }\n}\n\npub struct Loose;\n\nimpl Loose {\n    pub fn area(&self) -> u8 {\n        2\n    }\n}\n"),
        ("src/shop/order.py", "class Base:\n    def total(self):\n        return 1\n\n\nclass Order(Base):\n    def total(self):\n        return 2\n\n\nclass Alone:\n    def total(self):\n        return 3\n"),
        ("src/net/Mail.cs", "interface ISender {\n    void Send(string to);\n}\nclass Mail : ISender {\n    public void Send(string to) { }\n}\n"),
    ]);
    assert_eq!(bound(&f, "Shape::area"), ["src/app/src/lib.rs:8"]);
    assert_eq!(bound(&f, "Box::area"), ["src/app/src/lib.rs:2"]);
    assert!(bound(&f, "Loose::area").is_empty());
    assert_eq!(bound(&f, "Base.total"), ["src/shop/order.py:7"]);
    assert_eq!(bound(&f, "Order.total"), ["src/shop/order.py:2"]);
    assert_eq!(bound(&f, "Mail.Send"), ["src/net/Mail.cs:2"]);
}

/// `errors.New` and `getLogger` belong to the standard library, not to the one function of this project with that name.
#[test]
fn the_standard_library_is_not_this_project() {
    let go = [
        ("src/go.mod", "module example.com/app\n"),
        ("src/errors/errors.go", "package errors\n\nfunc New(s string) error { return nil }\n"),
        ("src/a/a.go", "package a\n\nimport \"errors\"\n\nfunc run() { errors.New(\"a\") }\n"),
        ("src/b/b.go", "package b\n\nimport \"example.com/app/errors\"\n\nfunc run() { errors.New(\"b\") }\n"),
    ];
    assert_eq!(uses(&project(&go), "New"), ["src/b/b.go:5 Sure"]);
    let py = [
        ("src/log/logging.py", "def getLogger(name):\n    return name\n"),
        ("src/a.py", "import logging\nfrom logging import getLogger\n\nlogging.getLogger('a')\ngetLogger('b')\n"),
        ("src/b.py", "from log.logging import getLogger\n\ngetLogger('c')\n"),
    ];
    let found = uses(&project(&py), "getLogger");
    assert!(found.iter().any(|x| x == "src/b.py:3 Sure") && !found.iter().any(|x| x.starts_with("src/a.py")), "{found:?}");
}

/// A parameter or a variable hides the function of the same name.
#[test]
fn a_local_name_hides_the_function() {
    let f = project(&[
        ("src/view.ts", "export function render() {}\n"),
        ("src/a.ts", "import { render } from './view';\nexport function show(render: () => void) {\n  render();\n}\nexport function real() {\n  render();\n}\n"),
    ]);
    assert_eq!(uses(&f, "render"), ["name only: 1", "src/a.ts:1 Likely", "src/a.ts:6 Sure"]);
}

/// A handler is passed on by its name and never called.
#[test]
fn a_function_handed_on_is_used() {
    let f = project(&[
        ("src/go.mod", "module example.com/app\n"),
        ("src/web/web.go", "package web\n\nfunc Show() {}\n"),
        ("src/main.go", "package main\n\nimport \"example.com/app/web\"\n\nfunc main() {\n\troute(\"/a\", web.Show)\n}\n"),
    ]);
    assert_eq!(uses(&f, "Show"), ["src/main.go:6 Likely"]);
}
