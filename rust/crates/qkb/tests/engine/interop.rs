//! New in 4.0: an index made by the Python engine is read as it is, without a new build.

use crate::support::{Fixture, Tmp, put, results};
use qkb::core::{metadata, object, s};
use qlib::obj;
use qlib::pyjson::Value;

#[test]
fn bare_words_in_stored_metadata() {
    // Python stores `title: Infinity` of a page as the bare word; nothing else of the page may get lost.
    let stored = object(r#"{"a": NaN, "b": [-Infinity, 1], "t": "x \" NaN \\", "u": "Infinity", "status": "active"}"#);
    let read = obj! {"a" => "NaN", "b" => vec![Value::from("-Infinity"), 1.into()], "t" => "x \" NaN \\",
                     "u" => "Infinity", "status" => "active"};
    assert_eq!(Value::Object(stored), read);
    assert!(object("{\"a\": Nope}").is_empty());

    let t = Tmp::project("{}", &obj! {});
    put(&t.0, "docs/a.md", "---\ntitle: Infinity\nstatus: active\n---\n# Page\nword\n");
    let f = Fixture::open(t);
    f.update();
    f.store.run("UPDATE files SET metadata=replace(metadata, '\"Infinity\"', 'Infinity')", []).unwrap();
    assert!(s(&f.rows("SELECT metadata FROM files")[0], "metadata").contains("\"title\": Infinity"));
    let found = f.search("word");
    let hit = results(&found)[0].as_object().unwrap();
    assert_eq!((s(hit, "title"), s(hit, "document_status")), ("Infinity", "active"));
}

#[test]
fn long_numbers_of_a_page_keep_their_digits() {
    let lines = ["---", "id: 123456789012345678901234567890", "n: -12", "x: 1.50", "---"];
    let (meta, end) = metadata(&lines);
    assert_eq!(end, 5);
    assert_eq!(meta["id"], "123456789012345678901234567890");
    assert_eq!((&meta["n"], &meta["x"]), (&(-12).into(), &1.5.into()));
}

#[test]
fn classic_ranking_is_named_without_terms() {
    let f = Fixture::of("{\"docs/a.md\": \"# A\\n\"}", &obj! {"ranking" => "classic"});
    for question in ["()", "A"] {
        assert_eq!(f.search(question)["ranking_mode"], "classic", "{question}");
    }
}

#[test]
fn near_names_count_only_the_listed_ones() {
    let page = (1..=12).map(|i| format!("- REQ-00{} text\n", i % 10)).collect::<String>();
    let files = obj! {"docs/a.md" => format!("# A\n{page}"), "docs/b.md" => format!("# B\n{page}")};
    let ids = obj! {"id_patterns" => obj! {"requirement" => vec!["REQ-\\d{3}"]}};
    let f = Fixture::of(&qkb::core::json_text(&files), &ids);
    let (code, data) = crate::support::q_json(&f.root, &["related", "REQ-100"]);
    assert_eq!((code, &data["candidate_count"]), (4, &10.into()));
    assert_eq!(data["candidates"].as_array().unwrap().len(), 10);
}
