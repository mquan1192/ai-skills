//! `test_c_reports.py`: the reports on hand-made rows.

use crate::support::{Fixture, Tmp, put};
use qkb::reports;
use qlib::obj;
use qlib::pyjson::{Value, dumps};
use rusqlite::{params_from_iter, types::Value as Sql};

/// An empty index with `src/a.cpp` (20 lines) and `src/b.cpp` (3 lines) on disk.
fn store() -> Fixture {
    let t = Tmp::project("{}", &obj! {});
    put(&t.0, "src/a.cpp", (1..=20).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n"));
    put(&t.0, "src/b.cpp", "x\ny\nz");
    let f = Fixture::open(t);
    f.store.ensure_indexes().unwrap();
    f
}

/// One row; the other columns that may not be null are empty.
fn add(f: &Fixture, table: &str, values: Value) {
    let mut row = values.as_object().unwrap().clone();
    for c in f.rows(&format!("PRAGMA table_info({table})")) {
        if c["notnull"] == 1 {
            row.entry(c["name"].as_str().unwrap()).or_insert(Value::from(""));
        }
    }
    let marks = vec!["?"; row.len()].join(",");
    let names = row.keys().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(",");
    let cells = row.values().map(|v| match v {
        Value::Null => Sql::Null,
        Value::Number(n) => Sql::Integer(n.as_i64().unwrap()),
        Value::String(t) => Sql::Text(t.clone()),
        other => Sql::Text(dumps(other, qlib::pyjson::Opts::utf8())),
    });
    f.store.run(&format!("INSERT INTO {table}({names}) VALUES ({marks})"), params_from_iter(cells)).unwrap();
}

fn file(f: &Fixture, path: &str, category: &str, metadata: Value) {
    add(f, "files", obj! {"path" => path, "category" => category, "metadata" => metadata});
}

#[test]
fn languages_and_symbols() {
    let f = store();
    file(&f, "src/a.cpp", "code", obj! {"language" => "cpp", "coverage" => "PARTIAL"});
    file(&f, "src/b.cpp", "code", obj! {"language" => "cpp", "coverage" => "FILE_ONLY"});
    file(&f, "t.py", "code", obj! {"language" => "python", "coverage" => "FULL"});
    file(&f, "x.qml", "code", obj! {});
    file(&f, "kb/n.md", "markdown", obj! {});
    for i in 0..3 {
        let (id, label) = (format!("s{i}"), format!("f{i}"));
        add(&f, "nodes", obj! {"id" => id, "type" => "CODE_SYMBOL", "label" => label, "path" => "t.py", "metadata" => "{}"});
    }
    add(&f, "nodes", obj! {"id" => "f", "type" => "CODE_FILE", "label" => "t.py", "path" => "t.py", "metadata" => "{}"});
    let r = reports::parser_coverage(&f.store).unwrap();
    assert_eq!(r["symbols"], 3);
    assert_eq!(r["languages"]["cpp"], obj! {"files" => 2, "FULL" => 0, "PARTIAL" => 1, "FILE_ONLY" => 1});
    assert_eq!(r["languages"]["python"]["FULL"], 1);
    assert_eq!(r["languages"]["other"]["files"], 1);
    assert!(r["languages"].get("markdown").is_none());
}

/// Seven references with one state each.
fn fill() -> Fixture {
    let f = store();
    for path in ["src/a.cpp", "src/b.cpp", "src/gone.cpp"] {
        file(&f, path, "code", obj! {});
    }
    let a = f.store.scope.read("src/a.cpp").unwrap().1;
    // line, written, target, anchor, resolution, span with the hash of the code file at that time
    type Line<'a> = (i64, &'a str, Option<&'a str>, &'a str, &'a str, Option<(i64, i64, &'a str)>);
    let rows: [Line<'_>; 7] = [
        (1, "a.cpp:2-4", Some("src/a.cpp"), "L2-4", "RESOLVED", Some((2, 4, &a))),        // current
        (2, "a.cpp:19-25", Some("src/a.cpp"), "L19-25", "RESOLVED", Some((19, 25, &a))),  // out of range
        (3, "b.cpp:1", Some("src/b.cpp"), "L1", "RESOLVED", Some((1, 1, "H_B_OLD"))),     // stale
        (4, "gone.cpp:1", Some("src/gone.cpp"), "L1", "RESOLVED", Some((1, 1, "H_G"))),   // unreadable
        (5, "nowhere.h:3", None, "L3", "NOT_FOUND", None),                                // lines, no span
        (6, "a.cpp", Some("src/a.cpp"), "", "RESOLVED", None),                            // no lines
        (7, "other.md", Some("kb/other.md"), "", "RESOLVED", None),                       // not code
    ];
    for (line, written, target, anchor, resolution, span) in rows {
        let id = format!("r{line}");
        add(&f, "refs", obj! {"id" => id.as_str(), "path" => "kb/p.md", "start" => line, "written" => written,
            "target_path" => target, "anchor" => anchor, "relation" => "REFERENCES", "resolution" => resolution});
        if let Some((start, end, hash)) = span {
            add(&f, "code_spans", obj! {"ref_id" => id, "source_path" => "kb/p.md", "target_path" => target,
                "start" => start, "end" => end, "target_hash" => hash});
        }
    }
    add(&f, "refs", obj! {"id" => "i1", "path" => "src/a.cpp", "start" => 1, "written" => "b.h", "relation" => "IMPORTS",
        "evidence" => "#include"});
    f
}

#[test]
fn counts() {
    let f = fill();
    let r = reports::code_link_report(&f.store, 30).unwrap();
    assert_eq!(r["total"], 6);
    assert_eq!(r["by_resolution"], obj! {"NOT_FOUND" => 1, "RESOLVED" => 5});
    assert_eq!(r["with_lines"], 5);
    for state in ["lines_current", "lines_stale", "lines_out_of_range", "missing", "lines_unresolved"] {
        assert_eq!(r[state], 1, "{state}");
    }
    let states: Vec<&Value> = r["items"].as_array().unwrap().iter().map(|i| &i["state"]).collect();
    assert_eq!(states, ["LINE_OUT_OF_RANGE", "STALE", "MISSING", "UNRESOLVED"]);
    let first = obj! {"path" => "kb/p.md", "line" => 2, "written" => "a.cpp:19-25", "state" => "LINE_OUT_OF_RANGE"};
    assert_eq!(r["items"][0], first);
}

#[test]
fn top_cap() {
    // Python also counts the reads of one file; the Rust scope has no such counter.
    let f = fill();
    let r = reports::code_link_report(&f.store, 2).unwrap();
    assert_eq!(r["items"].as_array().unwrap().len(), 2);
    assert_eq!(r["items_total"], 4);
}

#[test]
fn without_code_spans_table() {
    let f = store();
    f.store.run("DROP TABLE code_spans", []).unwrap();
    add(&f, "refs", obj! {"id" => "r1", "path" => "kb/p.md", "start" => 1, "written" => "a.cpp:2",
        "target_path" => "src/a.cpp", "anchor" => "L2", "relation" => "REFERENCES", "resolution" => "RESOLVED"});
    let r = reports::code_link_report(&f.store, 30).unwrap();
    assert_eq!((&r["with_lines"], &r["lines_unresolved"]), (&1.into(), &1.into()));
}

#[test]
fn include_sites() {
    let f = store();
    let import = |id: &str, path: &str, line: i64, written: &str, target: Option<&str>, evidence: String| {
        add(&f, "refs", obj! {"id" => id, "path" => path, "start" => line, "written" => written, "target_path" => target,
            "relation" => "IMPORTS", "evidence" => evidence});
    };
    // One row per candidate path; a site is resolved when an IMPORTS edge exists for its file and line.
    import("i1", "a.cpp", 1, "b.h", Some("b.h"), "#include \"b.h\"".into());
    import("i2", "a.cpp", 1, "b.h", Some("inc/b.h"), "#include \"b.h\"".into());
    add(&f, "edges", obj! {"id" => "ie1", "source" => "a", "target" => "b", "relation" => "IMPORTS", "origin" => "x",
        "path" => "a.cpp", "start" => 1});
    for n in 0..3 {
        let name = format!("x{n}.h");
        import(&format!("u{n}"), "a.cpp", 2 + n, &name, Some(&name), format!("  #include \"{name}\""));
    }
    import("p1", "m.py", 1, "os", None, "import os".into());
    let r = reports::include_report(&f.store, 2).unwrap();
    assert_eq!((&r["sites"], &r["resolved"], &r["unresolved"]), (&4.into(), &1.into(), &3.into()));
    let site = |line: i64, written: &str| obj! {"path" => "a.cpp", "line" => line, "written" => written};
    assert_eq!(r["unresolved_items"], Value::from(vec![site(2, "x0.h"), site(3, "x1.h")]));
}

#[test]
fn issues() {
    let f = store();
    for (id, label, metadata) in
        [("n1", "OP-1", obj! {"status" => "OPEN"}), ("n2", "OP-2", obj! {"status" => "CLOSED"}), ("n3", "OP-3", obj! {})]
    {
        add(&f, "nodes", obj! {"id" => id, "type" => "ISSUE", "label" => label, "path" => "kb/i.md", "metadata" => metadata});
    }
    add(&f, "edges", obj! {"id" => "e1", "source" => "n1", "target" => "f", "relation" => "AFFECTS", "origin" => "x",
        "path" => "kb/i.md"});
    for n in 0..3 {
        add(&f, "edges", obj! {"id" => format!("m{n}"), "source" => "s", "target" => "n1", "relation" => "MENTIONS",
            "origin" => "x", "path" => "kb/a.md"});
    }
    for (id, path, line, written) in
        [("k1", "kb/a.md", 5, "OP-1"), ("k2", "kb/a.md", 6, "OP-9"), ("k3", "kb/b.md", 1, "OP-9"), ("k4", "kb/b.md", 2, "OP-7")]
    {
        add(&f, "refs", obj! {"id" => id, "path" => path, "start" => line, "written" => written, "relation" => "MENTIONS"});
    }
    let r = reports::issue_report(&f.store, 1).unwrap();
    assert_eq!(r["issues"], 3);
    assert_eq!(r["by_status"], obj! {"CLOSED" => 1, "OPEN" => 1, "UNKNOWN" => 1});
    assert_eq!((&r["affects"], &r["mentions"]), (&1.into(), &3.into()));
    assert_eq!(r["undefined_ids"]["count"], 2);
    let first = obj! {"id" => "OP-9", "mentions" => 2, "path" => "kb/a.md", "line" => 6};
    assert_eq!(r["undefined_ids"]["items"], Value::from(vec![first]));
}
