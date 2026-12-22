//! `test_d_vn.py`: Vietnamese and number search, `--project` lists, cheap `status --quick`.

use crate::support::{Fixture, error, paths, put, q_json, results};
use qkb::core::load_config;
use qkb::{engine, retrieval, vntext};
use qlib::obj;
use qlib::pyjson::{self, Opts, Value};
use std::collections::BTreeSet;

const KB: [(&str, &str); 5] = [
    (
        "kb/demo/thu-vien.md",
        "# Thư viện\n## Thời hạn mượn\nThẻ hạng Bạc được mượn tối đa 5 cuốn trong 14 ngày.\n\
         ## Phí trễ hạn\nPhí trễ hạn là 2.000 đồng mỗi ngày, tối đa 1.234,5 nghìn đồng.\n\
         ## Hòa giải\nQuy trình hoà giải khi tranh chấp.\n",
    ),
    (
        "kb/demo/he-thong.md",
        "# Hệ thống\n## Bộ nhớ đệm\nDữ liệu phiên lưu trong cache 30 phút (TTL).\n\
         ## Phiên bản\nBản phát hành v2.1 ngày 17/11/2026, tăng hiệu năng 5 %.\n\
         ## Đường dẫn\nĐường dẫn đầu vào được kiểm tra.\n",
    ),
    ("kb/demo/en.md", "# Engine\n## Version history\nRelease 2.1 shipped on 2026-11-17 with 1,234.5 MB of data.\n"),
    ("kb/shared/common.md", "# Common\n## Đường dẫn\nĐường dẫn means path.\n"),
    ("kb/other/x.md", "# Other\n## Đường dẫn\nđường dẫn ở project khác.\n"),
];

fn config() -> Value {
    obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"]}
}

fn library() -> Fixture {
    Fixture::files(&KB, &config())
}

/// Path and heading of the first hit.
fn first(f: &Fixture, query: &str) -> (String, String) {
    let found = f.search5(query);
    let hit = &results(&found)[0];
    (hit["path"].as_str().unwrap().to_owned(), hit["heading"].as_str().unwrap().to_owned())
}

fn at(path: &str, heading: &str) -> (String, String) {
    (path.to_owned(), heading.to_owned())
}

// ---- tone marks and numbers

#[test]
fn a1_tone_positions() {
    let pairs = [("hoà", "hòa"), ("thuỷ", "thủy"), ("khoẻ", "khỏe"), ("Hoà Bình", "Hòa Bình"), ("quý", "qúy")];
    for (old, new) in pairs {
        assert_eq!(vntext::light(old), vntext::light(new));
    }
    assert_ne!(vntext::light("bán"), vntext::light("bản"));
    assert_eq!(vntext::tone("Engine 2.1"), "Engine 2.1"); // ASCII untouched
    assert_eq!(vntext::light("ĐƯỜNG"), "đường");
}

#[test]
fn a5_canonical_tokens() {
    for (text, expected) in [
        ("1.234,5 kg", &["1234.5", "1234.5kg"][..]),
        ("1,234.5", &["1234.5"]),
        ("17/11/2026", &["2026-11-17"]),
        ("2026-11-17", &["2026-11-17"]),
        ("2,5 triệu", &["2500000"]),
        ("v2.1", &["v2.1"]),
        ("phiên bản 2.1", &["v2.1"]),
        ("5 %", &["5%"]),
        ("5 mm", &["5mm"]),
        ("18.450", &["18450", "18.450"]),
    ] {
        let found = vntext::numbers(text);
        assert!(expected.iter().all(|t| found.contains(*t)), "{text}: {found:?}");
    }
}

#[test]
fn names_with_numbers_are_not_amounts() {
    assert!(vntext::number_spans("rs-485").is_empty());
    assert!(vntext::number_spans("qt 6.9.1").is_empty());
    assert!(vntext::numbers("abc1.2.3").is_empty());
}

// ---- search

#[test]
fn a2_no_diacritics_finds_accented() {
    let f = library();
    assert_eq!(first(&f, "phi tre han"), at("kb/demo/thu-vien.md", "Phí trễ hạn"));
    assert_eq!(first(&f, "duong dan dau vao"), at("kb/demo/he-thong.md", "Đường dẫn"));
}

#[test]
fn a1_a2_accented_exact_first() {
    assert_eq!(first(&library(), "hòa giải"), at("kb/demo/thu-vien.md", "Hòa giải")); // written "hoà" in the text
}

#[test]
fn a3_phrases_found() {
    let result = library().search5("đường dẫn đầu vào");
    // "đầu vào" is a common-glossary term (input).
    assert!(result["phrases"].as_array().unwrap().contains(&"duong dan".into()), "{}", result["phrases"]);
    assert_eq!(results(&result)[0]["heading"], "Đường dẫn");
}

#[test]
fn a4_question_words_dropped() {
    let f = library();
    let question = "Thẻ hạng Bạc được mượn tối đa bao nhiêu cuốn?";
    let groups = retrieval::analyse(&f.store, question).unwrap().groups;
    assert!(!groups.iter().any(|g| g.text == "bao" || g.text == "được"));
    assert_eq!(first(&f, question), at("kb/demo/thu-vien.md", "Thời hạn mượn"));
}

#[test]
fn a5_number_variants_match() {
    let f = library();
    assert_eq!(first(&f, "phí 1234,5 nghìn"), at("kb/demo/thu-vien.md", "Phí trễ hạn"));
    assert_eq!(first(&f, "phát hành 2026-11-17"), at("kb/demo/he-thong.md", "Phiên bản"));
    let found = f.search5("2026-11-17");
    let two: BTreeSet<&str> = paths(&found).into_iter().take(2).collect();
    assert_eq!(two, BTreeSet::from(["kb/demo/he-thong.md", "kb/demo/en.md"])); // dd/mm/yyyy and ISO
    assert_eq!(first(&f, "1234.5 MB"), at("kb/demo/en.md", "Version history"));
    assert_eq!(first(&f, "phiên bản 2.1").0, "kb/demo/he-thong.md");
}

#[test]
fn a6_common_words() {
    assert_eq!(first(&library(), "cache tồn tại bao lâu").1, "Bộ nhớ đệm");
}

#[test]
fn trigram_rows_carry_number_tokens() {
    let f = library();
    let rows = f.rows("SELECT content FROM search_tri");
    let both = |t: &str| t.contains("2026-11-17") && t.contains("17/11/2026");
    assert!(rows.iter().any(|r| both(r["content"].as_str().unwrap())));
    assert_eq!(f.store.getmeta("trigram_format").unwrap().as_deref(), Some("3"));
}

#[test]
fn old_trigram_rows_refilled_once() {
    let f = library();
    f.store.setmeta("trigram_format", "1").unwrap();
    f.store.run("DELETE FROM search_tri", []).unwrap();
    f.update();
    assert_eq!(f.store.getmeta("trigram_format").unwrap().as_deref(), Some("3"));
    assert_eq!(f.store.count("search_tri").unwrap(), f.store.count("sections").unwrap());
}

// ---- language of the KB content

#[test]
fn b2_kb_content() {
    let mut f = library();
    let write = |f: &Fixture, languages: Value| {
        let mut cfg = config();
        cfg["languages"] = languages;
        f.configure(&cfg);
    };
    for value in ["vi", "en", "ja", "mixed"] {
        write(&f, obj! {"kb_content" => value});
        assert_eq!(load_config(&f.root, true).unwrap()["languages"]["kb_content"], value);
    }
    for bad in [obj! {"kb_content" => "fr"}, obj! {"other" => "x"}, "vi".into()] {
        write(&f, bad);
        error(load_config(&f.root, true));
    }
    let mut phrases = |language: &str| {
        f.store.cfg.insert("languages".into(), obj! {"kb_content" => language});
        f.search5("đường dẫn đầu vào")["phrases"].as_array().unwrap().len()
    };
    assert_eq!(phrases("ja"), 0); // no Latin phrases for JA
    assert!(phrases("vi") > 0);
}

// ---- project lists

#[test]
fn project_list() {
    let f = library();
    let found = |project: &str| -> BTreeSet<String> {
        paths(&f.search_with("đường dẫn", 10, Some(project))).into_iter().map(str::to_owned).collect()
    };
    let set = |list: &[&str]| -> BTreeSet<String> { list.iter().map(|p| (*p).to_owned()).collect() };
    assert_eq!(found("demo"), set(&["kb/demo/he-thong.md"]));
    assert_eq!(found("demo,shared"), set(&["kb/demo/he-thong.md", "kb/shared/common.md"]));
    assert_eq!(found("demo, shared ,"), set(&["kb/demo/he-thong.md", "kb/shared/common.md"]));
    assert!(!found("demo,shared").contains("kb/other/x.md"));
    assert_eq!(found("demo/sub"), set(&[])); // path below a project root
    assert!(f.store.scope.in_project("kb/demo/a/b.md", Some("demo/a")));
    assert!(!f.store.scope.in_project("kb/demo/ab.md", Some("demo/a")));
    assert!(f.store.scope.in_project("kb/demo/x.md", None));
    assert!(!f.store.scope.in_project("kb/root.md", Some("demo")));
}

#[test]
fn cli_project_list() {
    let f = library();
    let (code, data) = q_json(&f.root, &["search", "đường dẫn", "--project", "demo,shared"]);
    assert_eq!(code, 0, "{data}");
    let found: BTreeSet<&str> =
        data["results"].as_array().unwrap().iter().map(|h| h["path"].as_str().unwrap()).collect();
    assert_eq!(found, BTreeSet::from(["kb/demo/he-thong.md", "kb/shared/common.md"]));
    for command in [&["map"][..], &["explore", "đường dẫn"], &["query", "đường dẫn"]] {
        let (code, data) = q_json(&f.root, &[command, &["--project", "demo,shared"]].concat());
        assert_eq!(code, 0, "{data}");
    }
}

// ---- status --quick

fn quick(f: &Fixture) -> Value {
    Value::Object(engine::quick_status(&f.store).unwrap())
}

fn holds(list: &Value, item: &str) -> bool {
    list.as_array().unwrap().iter().any(|v| v == item)
}

#[test]
fn quick_detects_added_removed_and_changed() {
    let f = Fixture::new();
    let status = quick(&f);
    assert_eq!((&status["state"], &status["hashed"]), (&"CURRENT".into(), &0.into()));
    assert_eq!(status["folders_changed"], Value::Array(vec![]));
    f.write("docs/new.md", "# New\n");
    let status = quick(&f);
    assert_eq!(status["state"], "STALE");
    assert!(holds(&status["folders_changed"], "docs"), "{status}");
    f.update();
    assert_eq!(quick(&f)["state"], "CURRENT");
    std::fs::remove_file(f.root.join("docs/new.md")).unwrap();
    let status = quick(&f);
    assert_eq!(status["state"], "STALE");
    assert!(holds(&status["deleted"], "docs/new.md"), "{status}");
}

/// Python counts the calls of `Scope.scan`. Here: with the folder left out of the record, only a walk can see the new
/// file; the full status sees it, the quick one does not.
#[test]
fn quick_does_not_walk_folders() {
    let f = Fixture::new();
    put(&f.root, "docs/new.md", "# New\n");
    let mut record = pyjson::loads(&f.store.getmeta("qkb_folder_mtimes").unwrap().unwrap()).unwrap();
    assert!(record.as_object_mut().unwrap().shift_remove("docs").is_some());
    f.store.setmeta("qkb_folder_mtimes", &pyjson::dumps(&record, Opts::utf8())).unwrap();
    assert_eq!(quick(&f)["state"], "CURRENT");
    assert_eq!(engine::status(&f.store, false).unwrap()["changed"], Value::from(vec!["docs/new.md"]));
}

#[test]
fn quick_without_folder_record() {
    let f = Fixture::new();
    f.store.run("DELETE FROM meta WHERE key='qkb_folder_mtimes'", []).unwrap();
    let status = quick(&f);
    assert_eq!(status["state"], "STALE");
    assert!(!status["folders_changed"].as_array().unwrap().is_empty());
}
