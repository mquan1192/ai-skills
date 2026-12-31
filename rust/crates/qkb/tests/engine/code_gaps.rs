//! Users that an answer must not leave out in silence, and changes that `q kb brief --diff` must name rightly.

use crate::support::{Fixture, git, list, q};
use qkb::code::resolve::Resolver;
use qkb::code::{self, find};
use qkb::brief;
use qlib::pyjson::{self, Value};
use std::fs;
use std::time::Instant;

const CONFIG: &str = r#"{"knowledge_paths": ["kb"], "source_paths": ["src", "tests", "crates", "web", "three"]}"#;

fn project(files: &[(&str, &str)]) -> Fixture {
    Fixture::files(&[&[("kb/a.md", "# Notes\nNothing about code.\n")], files].concat(), &pyjson::loads(CONFIG).unwrap())
}

/// The project after a first commit.
fn committed(files: &[(&str, &str)]) -> Fixture {
    let f = project(files);
    git(&f.root, &["init", "-q"]);
    git(&f.root, &["add", "-A"]);
    git(&f.root, &["commit", "-qm", "one"]);
    f
}

fn text(f: &Fixture, args: &[&str]) -> String {
    let (code, out, err) = q(&f.root, args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    out
}

/// `path:line` of the sure and likely users of the first symbol with this name.
fn users(f: &Fixture, name: &str) -> Vec<String> {
    let r = Resolver::new(&f.store);
    let target = find::by_name(&r, name).unwrap().into_iter().next().unwrap_or_else(|| panic!("{name}: no symbol"));
    let mut out: Vec<String> = r.uses(&[target]).unwrap().lists.iter().flatten().map(|u| format!("{}:{}", u.file.path, u.site.line)).collect();
    out.sort();
    out
}

/// `name state` of every change, in the order of the answer.
fn changes(f: &Fixture) -> Vec<String> {
    let b = brief::changed::brief(&f.store, "HEAD").unwrap();
    list(&b["changes"]).iter().map(|c| format!("{} {}", c["name"].as_str().unwrap(), c["state"].as_str().unwrap())).collect()
}

/// A crate is imported by the name in its `Cargo.toml`, not by its folder.
#[test]
fn a_rust_crate_is_known_by_its_package_name() {
    let f = project(&[
        ("Cargo.toml", "[package]\nname = \"my-app\"\n"),
        ("src/lib.rs", "pub fn run_all(x: &str) {}\n\npub fn inner() {\n    run_all(\"i\");\n}\n"),
        ("src/main.rs", "use my_app::run_all;\n\nfn main() {\n    run_all(\"x\");\n    my_app::run_all(\"y\");\n}\n"),
        ("tests/a.rs", "use my_app::run_all;\n\n#[test]\nfn t() {\n    run_all(\"x\");\n}\n"),
    ]);
    assert_eq!(users(&f, "run_all"), ["src/lib.rs:4", "src/main.rs:4", "src/main.rs:5", "tests/a.rs:5"]);
    let f = project(&[
        ("crates/core/Cargo.toml", "[package]\nname = \"app-core\"\n"),
        ("crates/core/src/lib.rs", "pub fn load(x: &str) {}\n"),
        ("crates/web/Cargo.toml", "[package]\nname = \"app-web\"\n\n[dependencies]\nbase = { package = \"app-core\", path = \"../core\" }\n"),
        ("crates/web/src/lib.rs", "pub fn a() {\n    base::load(\"a\");\n}\n"),
        ("crates/cli/Cargo.toml", "[package]\nname = \"app-cli\"\n"),
        ("crates/cli/src/main.rs", "use app_core::load;\n\nfn main() {\n    load(\"x\");\n}\n"),
    ]);
    assert_eq!(users(&f, "load"), ["crates/cli/src/main.rs:4", "crates/web/src/lib.rs:2"]);
}

/// A type, a constant or a handler named in an attribute has no call that is followed: the words say where to look.
#[test]
fn a_changed_type_or_constant_names_the_files_that_hold_the_word() {
    let types = "pub struct OrderLine {\n    pub a: u8,\n}\n\npub const MAX_LINES: usize = 3;\n\npub enum Mode {\n    A,\n}\n\npub fn default_port() -> u8 {\n    1\n}\n";
    let user = "use crate::types;\n\n#[derive(Deserialize)]\npub struct Conf {\n    #[serde(default = \"crate::types::default_port\")]\n    pub port: u8,\n    pub mode: types::Mode,\n}\n\npub fn show(x: &types::OrderLine) -> usize {\n    types::MAX_LINES\n}\n";
    let f = committed(&[("src/lib.rs", "pub mod types;\npub mod conf;\n"), ("src/types.rs", types), ("src/conf.rs", user)]);
    f.write("src/types.rs", &types.replace("a: u8", "a: u16").replace("= 3", "= 4").replace("A,", "A,\n    B,").replace("    1\n", "    2\n"));
    f.update();
    let b = brief::changed::brief(&f.store, "HEAD").unwrap();
    assert_eq!(list(&b["changes"]).len(), 4, "{b:?}");
    let out = text(&f, &["brief", "--diff"]);
    for name in ["OrderLine", "MAX_LINES", "Mode", "default_port"] {
        let row = list(&b["changes"]).iter().find(|c| c["name"] == name).unwrap();
        let seen = row["used_by"]["files"].as_i64().unwrap_or(0) + row["named_in"]["files"].as_i64().unwrap_or(0);
        assert!(seen > 0, "{name}: {row:?}\n{out}");
    }
    assert!(out.contains("src/conf.rs"), "{out}");
}

/// The second byte of 表 in Shift_JIS is a backslash: read as UTF-8 it swallows the quote behind it.
#[test]
fn a_diff_reads_the_encodings_of_the_index() {
    let sj = |tail: &str| [b"const char* label() { return \"\x97\x5c\x92\xe8\x95\x5c\"; }\n\n".as_slice(), tail.as_bytes()].concat();
    let wide = |t: &str| [vec![0xff, 0xfe], t.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat();
    let f = project(&[("src/a.cpp", "int keep() { return 1; }\n")]);
    fs::write(f.root.join("src/sj.cpp"), sj("int total(int a) {\n    return a;\n}\n")).unwrap();
    fs::write(f.root.join("src/w.ps1"), wide("function Get-Order {\n    1\n}\n")).unwrap();
    fs::write(f.root.join("src/caller.ps1"), wide("function Show-Order {\n    $x = 'Get-Order'\n}\n")).unwrap();
    git(&f.root, &["init", "-q"]);
    git(&f.root, &["add", "-A"]);
    git(&f.root, &["commit", "-qm", "one"]);
    fs::write(f.root.join("src/sj.cpp"), sj("int total(int a, int b) {\n    return a;\n}\n")).unwrap();
    fs::write(f.root.join("src/w.ps1"), wide("function Get-Order {\n    2\n}\n")).unwrap();
    f.update();
    let mut found = changes(&f);
    found.sort();
    assert_eq!(found, ["Get-Order body", "total signature"]);
    let b = brief::changed::brief(&f.store, "HEAD").unwrap();
    let row = list(&b["changes"]).iter().find(|c| c["name"] == "Get-Order").unwrap();
    assert_eq!(row["named_in"]["list"][0]["path"], "src/caller.ps1", "{row:?}");
}

/// `import { openStore } from "shared"`: a package of the workspace, or a folder under `baseUrl`.
#[test]
fn a_bare_import_name_can_be_of_this_project() {
    let f = project(&[
        ("web/packages/shared/package.json", "{\"name\": \"shared\", \"main\": \"src/index.ts\"}"),
        ("web/packages/shared/src/index.ts", "export function openStore(name: string) {}\n"),
        ("web/app/page.ts", "import { openStore } from \"shared\";\n\nexport function page() {\n  openStore(\"a\");\n}\n"),
        ("web/src/utils/index.ts", "export function formatDate(d: Date) {}\n"),
        ("web/src/ui/row.tsx", "import { formatDate } from \"utils\";\n\nexport function Row() {\n  formatDate(new Date());\n}\n"),
        ("web/src/ui/lib.ts", "import { formatDate } from \"date-fns\";\n\nexport function lib() {\n  formatDate(new Date());\n}\n"),
    ]);
    assert_eq!(users(&f, "openStore"), ["web/app/page.ts:1", "web/app/page.ts:4"]);
    assert_eq!(users(&f, "formatDate"), ["web/src/ui/row.tsx:1", "web/src/ui/row.tsx:4"]);
}

/// Code inside `{…}` of an f-string and `${…}` of a template literal is code.
#[test]
fn a_call_inside_a_string_with_code_is_a_use() {
    let f = project(&[
        ("src/f.py", "def fmt3(x):\n    return x\n\n\ndef own():\n    return fmt3(1)\n"),
        ("src/g.py", "from f import fmt3\n\n\ndef page(p):\n    return f\"/a/{fmt3(p)}/{{fmt3(p)}}\"\n"),
        ("src/a.ts", "export function slug(x: string) {\n  return x;\n}\n"),
        ("src/b.ts", "import { slug } from \"./a\";\n\nexport function link(p: string) {\n  return `/x/${slug(p)}`;\n}\n"),
    ]);
    assert_eq!(users(&f, "fmt3"), ["src/f.py:6", "src/g.py:5"]);
    assert_eq!(users(&f, "slug"), ["src/b.ts:1", "src/b.ts:4"]);
}

/// Some users are shown: the files that hold the name in another way are named as well.
#[test]
fn files_that_only_hold_the_word_are_named_beside_the_users() {
    let f = project(&[
        ("src/a.py", "def save_row(x):\n    return x\n\n\ndef own():\n    return save_row(1)\n"),
        ("src/table.py", "HANDLERS = {'save': 'a.save_row'}\n"),
    ]);
    let out = text(&f, &["brief", "save_row"]);
    assert!(out.contains("src/a.py") && out.contains("also in 1 file(s)") && out.contains("src/table.py"), "{out}");
}

/// Templates are not in the index, but they use the functions of the project.
#[test]
fn a_component_file_counts_before_a_function_is_called_unused() {
    let price = "export function formatPrice(x: number) {\n  return x;\n}\n\nexport function other() {}\n";
    let cart = "<script setup lang=\"ts\">\nimport { formatPrice } from './price'\n</script>\n<template><b>{{ formatPrice(1) }}</b></template>\n";
    let f = committed(&[("src/price.ts", price), ("src/Cart.vue", cart)]);
    let out = text(&f, &["brief", "formatPrice"]);
    assert!(out.contains("src/Cart.vue"), "{out}");
    f.write("src/price.ts", "export function other() {}\n");
    f.update();
    let out = text(&f, &["brief", "--diff"]);
    assert!(out.contains("removed: formatPrice") && out.contains("src/Cart.vue"), "{out}");
}

/// A new file that no update has read yet still calls the function that is gone.
#[test]
fn a_new_file_that_names_a_removed_function_is_seen() {
    let f = committed(&[("src/price.ts", "export function formatPrice(x: number) {\n  return x;\n}\n\nexport function other() {}\n")]);
    f.write("src/price.ts", "export function other() {}\n");
    f.write("src/new.ts", "import { formatPrice } from './price';\n\nexport function show() {\n  formatPrice(1);\n}\n");
    let out = text(&f, &["brief", "--diff"]);
    assert!(out.contains("removed: formatPrice") && out.contains("src/new.ts"), "{out}");
    f.write("src/new.ts", "export function show() {}\n");
    let out = text(&f, &["brief", "--diff"]);
    assert!(!out.contains("nothing names it any more") && out.contains("not found in the"), "{out}");
}

/// `import store from "./s"`: the default export goes by any name.
#[test]
fn a_default_export_is_followed_under_the_name_of_the_import() {
    let s = "export default function openStore(x: number) {\n  return x;\n}\n";
    let f = committed(&[("src/s.ts", s), ("src/p.ts", "import store from \"./s\";\n\nexport function page() {\n  store(1);\n}\n")]);
    assert_eq!(users(&f, "openStore"), ["src/p.ts:4"]);
    fs::remove_file(f.root.join("src/s.ts")).unwrap();
    f.update();
    let out = text(&f, &["brief", "--diff"]);
    assert!(out.contains("removed: openStore") && out.contains("src/p.ts"), "{out}");
}

/// A form feed ends no line for git, a compiler or the index.
#[test]
fn a_form_feed_does_not_move_the_lines_of_a_diff() {
    let m = "def one():\n    return 1\n\x0c\n\x0c\n\x0c\ndef two():\n    return 2\n\n\ndef three():\n    return 3\n";
    let f = committed(&[("src/m.py", m)]);
    f.write("src/m.py", &m.replace("return 2", "return 22"));
    f.update();
    assert_eq!(changes(&f), ["two body"]);
}

/// Generated code: every message has the same method names, and each name is called thousands of times.
#[test]
fn a_diff_of_generated_code_is_quick() {
    let make = |extra: &str| {
        let one = |i: usize| format!("type M{i} struct{{}}\n\nfunc (x *M{i}) Reset() {{\n\t*x = M{i}{{}}{extra}\n}}\n\nfunc (x *M{i}) GetName() string {{\n\treturn x.String()\n}}\n\nfunc (x *M{i}) String() string {{\n\tx.Reset()\n\treturn x.GetName()\n}}\n\n");
        format!("package pb\n\n{}", (0..3600).map(one).collect::<String>())
    };
    let f = committed(&[("src/pb/api.pb.go", &make(""))]);
    f.write("src/pb/api.pb.go", &make("\n\t_ = 1"));
    f.update();
    let start = Instant::now();
    let b = brief::changed::brief(&f.store, "HEAD").unwrap();
    assert_eq!(b["count"]["body"], 3600);
    // a debug build is far slower than what users run; asking once for each function took minutes
    assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
}

/// `three.js` is a folder with a repository of its own, not a file of JavaScript.
#[test]
fn a_submodule_with_the_name_of_a_code_file_is_left_out() {
    let f = committed(&[("src/a.js", "export function a() {\n  return 1;\n}\n")]);
    let sub = f.root.join("src/three.js");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("x.js"), "function x() {}\n").unwrap();
    git(&sub, &["init", "-q"]);
    git(&sub, &["add", "-A"]);
    git(&sub, &["commit", "-qm", "one"]);
    git(&f.root, &["add", "-A"]);
    git(&f.root, &["commit", "-qm", "two"]);
    fs::write(sub.join("x.js"), "function x() { return 1; }\n").unwrap();
    git(&sub, &["commit", "-qam", "two"]);
    f.write("src/a.js", "export function a() {\n  return 2;\n}\n");
    f.update();
    assert_eq!(changes(&f), ["a body"]);
}

/// 320 files of a tool's folder that nobody ignored come after the change itself.
#[test]
fn many_new_files_do_not_push_out_the_change() {
    let f = committed(&[("src/z.py", "def total(a):\n    return a\n")]);
    fs::create_dir_all(f.root.join(".venv")).unwrap();
    for i in 0..320 {
        fs::write(f.root.join(format!(".venv/m{i}.py")), format!("def f{i}():\n    pass\n")).unwrap();
    }
    f.write("src/z.py", "def total(a, b):\n    return a\n");
    f.update();
    let b = brief::changed::brief(&f.store, "HEAD").unwrap();
    assert_eq!((&b["changes"][0]["name"], &b["left_out"]), (&Value::from("total"), &Value::from(21)));
}

/// An index of an earlier version has no code symbols: the list of folders without a page is not empty but unknown.
#[test]
fn pending_says_that_the_index_holds_no_code_yet() {
    let f = project(&[("src/a.py", "def a():\n    pass\n")]);
    assert!(!text(&f, &["pending"]).contains("no code symbols yet"));
    f.store.run("DELETE FROM meta WHERE key='code_format'", []).unwrap();
    assert!(code::old(&f.store).unwrap());
    let out = text(&f, &["pending"]);
    assert!(out.contains("no code symbols yet") && out.contains("qkb update"), "{out}");
}
