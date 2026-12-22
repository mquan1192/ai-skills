//! `test_c_engine.py`.

use crate::support::{self, CODE, CODE_CONFIG, Fixture, Tmp, names, put, q_json, results};
use qkb::core::{self, Row, defaults, load_config, owned, s};
use qkb::engine::{self, Walk};
use qkb::parsers::{self, Options};
use qkb::{codelinks, ops, parser_cpp, reports};
use qlib::obj;
use qlib::pyjson::{self, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Barrier;
use std::time::{Duration, SystemTime};

fn links(f: &Fixture, top: usize) -> Value {
    engine::verify(&f.store, true, top).unwrap()["links"].clone()
}

fn meta(row: &Row) -> Row {
    core::object(s(row, "metadata"))
}

/// The only node with this label and type.
fn node(f: &Fixture, label: &str, kind: &str) -> Row {
    let rows = f.rows(&format!("SELECT * FROM nodes WHERE label='{label}' AND type='{kind}'"));
    assert_eq!(rows.len(), 1, "{label} {kind} {rows:?}");
    rows[0].clone()
}

fn walk(f: &Fixture, start: &str, depth: usize, impact: bool) -> qkb::core::Res<Row> {
    engine::traverse(&f.store, start, &Walk { depth, direction: "in", impact, top: 30, project: None })
}

fn nodes(r: &Row) -> Vec<&Row> {
    r["nodes"].as_array().unwrap().iter().map(|n| n.as_object().unwrap()).collect()
}

/// `page#heading` of every section that cites a code file.
fn citing(f: &Fixture, path: &str) -> Vec<String> {
    let impact = walk(f, path, 1, true).unwrap();
    let sections = nodes(&impact).into_iter().filter(|n| s(n, "type") == "SECTION");
    let mut out: Vec<String> =
        sections.map(|n| format!("{}#{}", s(n, "path").rsplit('/').next().unwrap(), s(n, "heading"))).collect();
    out.sort();
    out
}

/// The sample app with changed settings.
fn code_with(changes: &Value) -> Fixture {
    let mut config = core::object(CODE_CONFIG);
    config.extend(changes.as_object().unwrap().clone());
    Fixture::of(CODE, &Value::Object(config))
}

// ---------------------------------------------------------------- parsers

#[test]
fn coverage_per_language() {
    let f = Fixture::code();
    let rows = f.rows("SELECT path, metadata FROM files WHERE category='code'");
    let coverage: BTreeMap<String, Row> = rows.iter().map(|r| (owned(r, "path"), meta(r))).collect();
    assert_eq!(coverage["src/app/tool.py"]["coverage"], "FULL");
    assert_eq!(coverage["src/app/web/app.ts"]["coverage"], "FILE_ONLY");
    let cpp: Vec<&Row> = coverage.values().filter(|m| m["language"] == "cpp").collect();
    assert_eq!(cpp.len(), 10);
    assert!(cpp.iter().all(|m| m["coverage"] == "PARTIAL"));
    let expected = obj! {"files" => 10, "FULL" => 0, "PARTIAL" => 10, "FILE_ONLY" => 0};
    assert_eq!(links(&f, 30)["parsers"]["languages"]["cpp"], expected);
    assert!(engine::status(&f.store, false).unwrap().contains_key("parsers"));
}

#[test]
fn interface_shape() {
    // Python also checks that the six keys exist: in Rust they are the fields of `Parsed`.
    let texts = [
        ("a.py", "def f():\n    pass\n", "python", "FULL"),
        ("a.cpp", "int main() { return 0; }\n", "cpp", "PARTIAL"),
        ("a.ts", "export const x = 1;\n", "typescript", "FILE_ONLY"),
    ];
    for (path, text, language, coverage) in texts {
        let result = parsers::parse(path, text, Options::default());
        assert_eq!((result.language, result.coverage), (language, coverage));
        assert!(!result.parser.is_empty() && result.references.is_empty());
    }
}

#[test]
fn cpp_declarations_are_candidates() {
    let f = Fixture::code();
    let rows = f.rows("SELECT path, label, start, status, metadata FROM nodes WHERE type='CODE_SYMBOL'");
    let found: BTreeSet<(String, String, String, i64)> = rows
        .iter()
        .map(|r| (owned(r, "path"), owned(r, "label"), owned(&meta(r), "kind"), core::int(r, "start").unwrap()))
        .collect();
    for (path, label, kind, start) in [
        ("src/app/core/engine.h", "app::Engine", "class", 20),
        ("src/app/core/engine.h", "app::Config", "struct", 9),
        ("src/app/core/engine.h", "app::State", "enum", 7),
        ("src/app/core/engine.h", "app::Buffer", "class", 15),
        ("src/app/core/engine.h", "app::computeScore", "declaration", 29),
        ("src/app/core/engine.cpp", "app::computeScore", "function", 20),
        ("src/app/inventory/stock.cpp", "Stock::setCount", "method", 8),
        ("src/app/main.cpp", "main", "function", 6),
        ("src/app/core/util.h", "MAKE_ADDER", "macro", 10),
        ("src/app/legacy/old.c", "legacy_sum", "function", 7),
        ("src/app/ui/mainwindow.h", "MainWindow", "class", 4),
    ] {
        assert!(found.contains(&(path.into(), label.into(), kind.into(), start)), "{path} {label}: {found:?}");
    }
    for r in rows.iter().filter(|r| [".cpp", ".h", ".c"].iter().any(|e| s(r, "path").ends_with(e))) {
        assert_eq!(s(r, "status"), "CANDIDATE");
        assert_eq!(meta(r)["coverage"], "PARTIAL");
    }
    // The use of a macro is not a declaration.
    assert!(rows.iter().all(|r| s(r, "label").rsplit("::").next() != Some("addTwo")));
    let python = rows.iter().filter(|r| s(r, "path").ends_with(".py"));
    let python: BTreeSet<(&str, &str)> = python.map(|r| (s(r, "label"), s(r, "status"))).collect();
    assert_eq!(python, BTreeSet::from([("parse", "CONFIRMED"), ("Runner", "CONFIRMED"), ("Runner.run", "CONFIRMED")]));
}

#[test]
fn no_call_edges() {
    let f = Fixture::code();
    let relations = f.rows("SELECT DISTINCT relation FROM edges");
    assert!(!relations.is_empty() && relations.iter().all(|r| s(r, "relation") != "CALLS"));
    assert_eq!(f.number("SELECT count(*) FROM edges WHERE origin != 'EXTRACTED'"), 0);
}

// ---------------------------------------------------------------- includes

#[test]
fn include_graph() {
    let f = Fixture::code();
    let report = &links(&f, 30)["includes"];
    assert_eq!((&report["sites"], &report["resolved"], &report["unresolved"]), (&11.into(), &10.into(), &1.into()));
    let missing = obj! {"path" => "src/app/main.cpp", "line" => 4, "written" => "missing.h"};
    assert_eq!(report["unresolved_items"], Value::from(vec![missing]));
    let into = |path: &str| -> Vec<String> {
        let target = owned(&node(&f, path, "CODE_FILE"), "id");
        let sql = format!(
            "SELECT n.path FROM edges e JOIN nodes n ON n.id = e.source WHERE e.relation='IMPORTS' AND e.target='{target}'"
        );
        let mut out: Vec<String> = f.rows(&sql).iter().map(|r| s(r, "path").replace("src/app/", "")).collect();
        out.sort();
        out
    };
    assert_eq!(into("src/app/core/engine.h"), ["core/engine.cpp", "main.cpp", "ui/mainwindow.cpp"]);
    assert_eq!(into("src/app/core/util.h"), ["core/engine.h", "inventory/stock.cpp"]);
    assert_eq!(into("src/app/inventory/util.h"), ["inventory/stock.h"]); // same folder first
    let system = f.rows("SELECT metadata FROM files");
    assert_eq!(system.iter().filter_map(|r| core::int(&meta(r), "system_includes")).sum::<i64>(), 5);
    for ignored in ["commented_line.h", "commented_block.h", "disabled.h"] {
        assert_eq!(f.number(&format!("SELECT count(*) FROM refs WHERE evidence LIKE '%{ignored}%'")), 0);
    }
}

#[test]
fn include_path_only_variant() {
    let f = code_with(&obj! {"cpp_include_paths" => Vec::<Value>::new()});
    let report = reports::include_report(&f.store, 30).unwrap();
    // Order: including folder, cpp_include_paths, source_paths. The include path of the sample equals its source root, so
    // "core/engine.h" from ui/ still resolves through the source root.
    assert_eq!((&report["resolved"], &report["unresolved"]), (&10.into(), &1.into()));
    let options = Options { include_paths: &["inc"], source_paths: &["src/app"] };
    let candidates = parser_cpp::include_candidates("src/app/ui/mainwindow.cpp", "core/engine.h", options);
    assert_eq!(candidates, ["src/app/ui/core/engine.h", "inc/core/engine.h", "src/app/core/engine.h"]);
}

#[test]
fn impact_follows_includes() {
    let f = Fixture::code();
    let impact = walk(&f, "src/app/inventory/util.h", 2, true).unwrap();
    assert!(nodes(&impact).iter().any(|n| s(n, "path") == "src/app/inventory/stock.h"));
}

// ---------------------------------------------------------------- pages that cite code

#[test]
fn reference_states() {
    let f = Fixture::code();
    let links = links(&f, 30);
    let code = &links["code"];
    let by = code["by_resolution"].as_object().unwrap();
    assert_eq!(code["total"], 22);
    assert_eq!((&by["AMBIGUOUS"], &by["NOT_FOUND"]), (&2.into(), &2.into()));
    assert_eq!(by.values().map(|n| n.as_i64().unwrap()).sum::<i64>(), 18 + 4);
    assert_eq!(code["lines_out_of_range"], 1);
    let out = |i: &Value| i["written"] == "ui/mainwindow.cpp" && i["state"] == "LINE_OUT_OF_RANGE";
    assert!(code["items"].as_array().unwrap().iter().any(out));
    let references = f.number("SELECT count(*) FROM refs WHERE relation='REFERENCES' AND anchor NOT LIKE 'L%'");
    assert_eq!(links["references"], references);
}

#[test]
fn aliases() {
    let f = Fixture::code();
    let rows = f.rows("SELECT written, anchor, resolution FROM refs WHERE path='kb/demo/design-en.md' AND start=20");
    let rows: BTreeSet<_> = rows.iter().map(|r| (s(r, "written"), s(r, "anchor"), s(r, "resolution"))).collect();
    let expected = [("inventory/stock.h", "L1-3", "source_root"), ("core/engine.cpp", "L7", "source_root")];
    assert_eq!(rows, BTreeSet::from(expected));
    let declarations = "SELECT count(*) FROM refs WHERE path='kb/demo/design-en.md' AND start IN (16, 17) \
                        AND relation='REFERENCES'";
    assert_eq!(f.number(declarations), 0);
}

#[test]
fn impact_lists_citing_sections() {
    let f = Fixture::code();
    let expected = [
        "design-en.md#Alias use",
        "design-en.md#Overview",
        "open-points.md#Open points",
        "sekkei-ja.md#OP-003 起動時の確認",
        "sekkei-ja.md#概要",
        "thiet-ke-vi.md#Mục còn mở",
        "thiet-ke-vi.md#Tổng quan",
    ];
    assert_eq!(citing(&f, "src/app/core/engine.cpp"), expected);
    let expected =
        ["design-en.md#Stock and window", "sekkei-ja.md#概要", "thiet-ke-vi.md#Mục còn mở", "thiet-ke-vi.md#Tổng quan"];
    assert_eq!(citing(&f, "src/app/inventory/stock.cpp"), expected);
    assert_eq!(citing(&f, "src/app/inventory/util.h"), ["thiet-ke-vi.md#Hàm tiện ích"]);
    assert!(citing(&f, "src/app/core/util.h").is_empty()); // a bare util.h is ambiguous
    assert!(citing(&f, "src/app/tool.py").is_empty());
}

#[test]
fn stale_and_out_of_range_after_code_change() {
    let f = Fixture::code();
    let path = "src/app/core/engine.cpp";
    let original = support::get(&f.root, path);
    f.write(path, &original.split_inclusive('\n').take(10).collect::<String>());
    let code = links(&f, 100)["code"].clone();
    let items = code["items"].as_array().unwrap();
    for (page, line, state) in [
        ("kb/demo/design-en.md", 7, "LINE_OUT_OF_RANGE"),
        ("kb/demo/sekkei-ja.md", 7, "LINE_OUT_OF_RANGE"),
        ("kb/demo/open-points.md", 8, "STALE"),
    ] {
        let expected = obj! {"path" => page, "line" => line, "written" => "engine.cpp", "state" => state};
        assert!(items.contains(&expected), "{items:?}");
    }
    f.write(path, &original);
    f.update();
    assert_eq!(links(&f, 100)["code"]["lines_stale"], 0);
}

// ---------------------------------------------------------------- issues and IDs

#[test]
fn issue_nodes() {
    let f = Fixture::code();
    let rows = f.rows("SELECT label, metadata FROM nodes WHERE type='ISSUE'");
    let issues: BTreeMap<&str, Row> = rows.iter().map(|r| (s(r, "label"), meta(r))).collect();
    assert_eq!(issues.keys().copied().collect::<Vec<_>>(), ["C-01", "C-02", "OP-001", "OP-002", "OP-003"]);
    assert_eq!((s(&issues["OP-001"], "status"), s(&issues["OP-002"], "status")), ("mở", "đã đóng"));
    assert_eq!(issues["OP-001"]["source"], "REQ-010");
    assert_eq!(s(&node(&f, "REQ-010", "IDENTIFIER"), "path"), "kb/demo/open-points.md");
    assert!(f.rows("SELECT * FROM nodes WHERE label IN ('OP-099','T-100')").is_empty());
}

#[test]
fn affects_and_mentions() {
    let f = Fixture::code();
    let report = &links(&f, 30)["issues"];
    assert_eq!((&report["issues"], &report["affects"], &report["mentions"]), (&5.into(), &4.into(), &4.into()));
    let undefined = report["undefined_ids"]["items"].as_array().unwrap();
    let undefined: BTreeSet<&str> = undefined.iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(undefined, BTreeSet::from(["OP-099", "T-100"]));
    let sql = "SELECT a.label, b.path FROM edges e JOIN nodes a ON a.id=e.source JOIN nodes b ON b.id=e.target \
               WHERE e.relation='AFFECTS'";
    let affects = f.rows(sql);
    let affects: BTreeSet<(&str, &str)> = affects.iter().map(|r| (s(r, "label"), s(r, "path"))).collect();
    let expected = [
        ("OP-001", "src/app/core/engine.cpp"),
        ("OP-001", "kb/demo/design-en.md"),
        ("OP-002", "src/app/inventory/stock.cpp"),
        ("C-02", "src/app/core/engine.cpp"),
    ];
    assert_eq!(affects, BTreeSet::from(expected));
    let sql = "SELECT written FROM refs WHERE relation='MENTIONS' AND path='kb/demo/sekkei-ja.md' AND start=11 \
               ORDER BY written";
    assert_eq!(names(&f.rows(sql), "written"), ["OP-001", "OP-099", "T-100"]);
}

#[test]
fn impact_and_search_by_id() {
    let f = Fixture::code();
    let impact = walk(&f, "src/app/inventory/stock.cpp", 1, true).unwrap();
    assert!(nodes(&impact).iter().any(|n| s(n, "type") == "ISSUE" && s(n, "label") == "OP-002"));
    let found = f.search_with("OP-001", 5, None);
    let hit = &results(&found)[0];
    assert_eq!((&hit["type"], &hit["label"]), (&"ISSUE".into(), &"OP-001".into()));
    let related = walk(&f, &owned(&node(&f, "C-01", "ISSUE"), "id"), 1, false).unwrap();
    let pages: BTreeSet<&str> =
        nodes(&related).into_iter().filter(|n| s(n, "type") == "SECTION").map(|n| s(n, "path")).collect();
    let expected = ["kb/demo/design-en.md", "kb/demo/thiet-ke-vi.md", "kb/demo/open-points.md"];
    assert_eq!(pages, BTreeSet::from(expected));
}

#[test]
fn no_patterns_no_ids() {
    let f = code_with(&obj! {"issue_id_patterns" => Vec::<Value>::new(), "id_patterns" => obj! {}});
    assert!(f.rows("SELECT * FROM nodes WHERE type IN ('ISSUE','IDENTIFIER')").is_empty());
    assert!(f.rows("SELECT * FROM refs WHERE relation IN ('MENTIONS','AFFECTS')").is_empty());
}

// ---------------------------------------------------------------- configuration

#[test]
fn defaults_hold_no_workspace_convention() {
    let d = defaults();
    for key in ["cpp_include_paths", "issue_id_patterns"] {
        assert_eq!(d[key], Value::from(Vec::<Value>::new()));
    }
    assert_eq!((&d["id_patterns"], &d["code_aliases"]), (&obj! {}, &obj! {}));
}

#[test]
fn invalid_values() {
    let t = Tmp::new();
    for bad in [
        r#"{"issue_id_patterns": ["("]}"#,
        r#"{"issue_id_patterns": ["x*"]}"#,
        r#"{"id_patterns": {"req": "REQ"}}"#,
        r#"{"code_aliases": {"A/": "b.cpp"}}"#,
        r#"{"cpp_include_paths": ["../out"]}"#,
        r#"{"issue_fields": {"status": "x"}}"#,
    ] {
        t.configure(&pyjson::loads(bad).unwrap());
        let refused = load_config(&t.0, true);
        assert!(refused.as_ref().is_err_and(support::is_refusal), "{bad}");
    }
}

#[test]
fn config_aliases() {
    let mut files = core::object(CODE);
    files.insert("kb/demo/alias.md".into(), Value::from("# A\nSee `X/stock.cpp:1` and `mw.cpp`.\n"));
    let mut config = core::object(CODE_CONFIG);
    config.insert("code_aliases".into(), obj! {"X/" => "inventory/", "mw.cpp" => "ui/mainwindow.cpp"});
    let f = Fixture::of(&core::json_text(&Value::Object(files)), &Value::Object(config));
    let rows = f.rows("SELECT written, resolution FROM refs WHERE path='kb/demo/alias.md'");
    let rows: BTreeSet<(&str, &str)> = rows.iter().map(|r| (s(r, "written"), s(r, "resolution"))).collect();
    let expected = [("inventory/stock.cpp", "source_root"), ("ui/mainwindow.cpp", "source_root")];
    assert_eq!(rows, BTreeSet::from(expected));
}

// ---------------------------------------------------------------- code of another project

/// A bare code name never links to code of another project; `code_aliases` can still name it. Returns the resolution of
/// every written reference and the code files with a link.
fn cross_project(aliases: Value) -> (BTreeMap<String, String>, BTreeSet<String>) {
    let files = r##"{"kb/alpha/main/a.md": "# A\nSee `foo.cpp:1` and `bar.cpp`.\n",
                     "projects/beta/main/src/foo.cpp": "int foo() { return 1; }\n",
                     "projects/alpha/main/src/bar.cpp": "int bar() { return 2; }\n"}"##;
    let roots = vec!["kb", "projects"];
    let config = obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["projects"], "project_roots" => roots,
                       "code_aliases" => aliases};
    let f = Fixture::of(files, &config);
    let sql = "SELECT n.path FROM edges e JOIN nodes n ON n.id = e.target \
               WHERE e.relation='REFERENCES' AND n.type='CODE_FILE'";
    let linked = f.rows(sql).iter().map(|r| owned(r, "path")).collect();
    let refs = f.rows("SELECT * FROM refs WHERE relation='REFERENCES'");
    (refs.iter().map(|r| (owned(r, "written"), owned(r, "resolution"))).collect(), linked)
}

#[test]
fn other_project_code_not_linked() {
    let (refs, linked) = cross_project(obj! {});
    assert_eq!(refs["foo.cpp"], "NOT_FOUND"); // only in project beta
    assert_eq!(refs["bar.cpp"], "unique_name"); // same project (alpha)
    assert_eq!(linked, BTreeSet::from(["projects/alpha/main/src/bar.cpp".to_owned()]));
}

#[test]
fn alias_names_other_project_code() {
    let (refs, linked) = cross_project(obj! {"foo.cpp" => "projects/beta/main/src/foo.cpp"});
    assert_eq!(refs["projects/beta/main/src/foo.cpp"], "root");
    assert!(linked.contains("projects/beta/main/src/foo.cpp"));
}

#[test]
fn unique_tail() {
    let f = Fixture::code();
    let ids = |r: &Row| -> BTreeSet<String> { nodes(r).into_iter().map(|n| owned(n, "id")).collect() };
    let by_name = walk(&f, "stock.cpp", 1, true).unwrap();
    let by_path = walk(&f, "src/app/inventory/stock.cpp", 1, true).unwrap();
    assert_eq!(ids(&by_name), ids(&by_path));
    assert!(!nodes(&walk(&f, "core/engine.cpp", 1, true).unwrap()).is_empty());
    assert!(matches!(walk(&f, "util.h", 1, true), Err(core::KErr::Lookup(l)) if l.exit_code() == 3)); // two files
    assert!(matches!(walk(&f, "nothing.cpp", 1, true), Err(core::KErr::Lookup(l)) if l.exit_code() == 4));
}

#[test]
fn chained_and_cyclic_aliases() {
    let pairs = |list: &[(&str, &str)]| list.iter().map(|(a, t)| ((*a).to_owned(), (*t).to_owned())).collect::<Vec<_>>();
    let dirs = pairs(&[("LB/", "S/lib/"), ("S/", "src/")]);
    assert_eq!(codelinks::expand_aliases("LB/m.cpp", &pairs(&[]), &dirs)[0], "src/lib/m.cpp");
    assert_eq!(codelinks::expand_aliases("x.cpp", &pairs(&[("x.cpp", "S/x.cpp")]), &dirs)[0], "src/x.cpp");
    let cyclic = codelinks::expand_aliases("a/x.cpp", &pairs(&[]), &pairs(&[("a/", "b/"), ("b/", "a/")]));
    // Stops: no endless loop.
    assert_eq!(cyclic.iter().map(String::as_str).collect::<BTreeSet<_>>(), BTreeSet::from(["a/x.cpp", "b/x.cpp"]));
}

// ---------------------------------------------------------------- C++ text

#[test]
fn blank_keeps_lines_and_ignores_literals() {
    let text = "a; // c \"x\"\n/* b\n c */ s = \"{ // }\"; ch = '}';\n";
    let out = parser_cpp::blank(text);
    assert_eq!(out.matches('\n').count(), text.matches('\n').count());
    assert!(!out.contains("//"));
    assert_eq!(out.matches('{').count(), 0);
}

#[test]
fn if_zero_else_branch() {
    let src = "#if 0\n#include \"a.h\"\n#else\n#include \"b.h\"\n#endif\n#ifdef X\n#include \"c.h\"\n#endif\n";
    let refs = parser_cpp::parse("x.cpp", src, Options::default()).references;
    assert_eq!(refs.iter().map(|r| r.written.as_str()).collect::<Vec<_>>(), ["b.h", "c.h"]);
}

// ---------------------------------------------------------------- writer lock

#[test]
fn stale_takeover_is_atomic() {
    let t = Tmp::new();
    let lock = t.0.join(ops::LOCK);
    for writers in [6, 6, 6, 6, 6, 2, 2, 2, 2, 2] {
        put(&t.0, ops::LOCK, "{}");
        let file = std::fs::File::options().write(true).open(&lock).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
        drop(file);
        let gate = Barrier::new(writers);
        let take = || {
            gate.wait();
            ops::WriterLock::take(&t.0)
        };
        let done: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..writers).map(|_| scope.spawn(take)).collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let (holders, errors): (Vec<_>, Vec<_>) = done.into_iter().partition(Result::is_ok);
        assert_eq!((holders.len(), errors.len()), (1, writers - 1), "{errors:?}");
        assert!(errors.into_iter().all(|e| support::is_refusal(&e.unwrap_err())));
        assert!(lock.exists());
        drop(holders);
        assert!(!lock.exists());
        assert_eq!(std::fs::read_dir(lock.parent().unwrap()).unwrap().count(), 0);
    }
}

// ---------------------------------------------------------------- command line

#[test]
fn cli_verify_links_and_status() {
    let f = Fixture::code();
    let run = |args: &[&str]| q_json(&f.root, &[args, &["--max-chars", "200000"]].concat());
    let (code, data) = run(&["verify", "--links"]);
    assert!([0, 1].contains(&code));
    for key in ["code", "includes", "issues", "parsers"] {
        assert!(data["links"].get(key).is_some(), "{key}");
    }
    let (code, data) = run(&["status", "--quick"]);
    assert_eq!(code, 0, "{data:?}");
    assert!(data["parsers"]["languages"].get("cpp").is_some());
    let (code, data) = run(&["impact", "src/app/core/engine.cpp"]);
    assert_eq!(code, 0, "{data:?}");
    assert!(data["nodes"].as_array().unwrap().iter().any(|n| n["type"] == "SECTION"));
}
