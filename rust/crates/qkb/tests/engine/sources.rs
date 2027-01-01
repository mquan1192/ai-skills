//! Hidden notes in pages (`kb-ask`, `kb-words`, `kb-sources`), `q kb stamp` and the `sources` part of `verify`.

use crate::support::{Fixture, get, list, paths, put, q};
use qkb::{engine, sources};
use qlib::pyjson::{self, Value};

const CONFIG: &str = r#"{"knowledge_paths": ["kb"], "source_paths": ["src"]}"#;
const CODE: &str = "def total(lines):\n    return sum(lines)\n\n\ndef rate():\n    return 1\n\n\nLIMIT = 50\nDAYS = 7\n";
const PAGE: &str = "# Order\n- Source: `docs/rules.md` · `docs/plan.pdf`\n\n## Sum\nAdds the lines (`src/order.py:2`), then the rate (`src/order.py:5-6`).\nLimits: `src/order.py:9-10`.\n\n> \"An order has at most 50 lines.\" — `docs/rules.md`\n";
const RULES: &str = "# Rules\nAn order has at most\n50 lines.\n";

fn project() -> Fixture {
    let files = [("src/order.py", CODE), ("kb/order.md", PAGE), ("docs/rules.md", RULES), ("docs/plan.pdf", "%PDF-1.4 x")];
    Fixture::files(&files, &pyjson::loads(CONFIG).unwrap())
}

fn stamped() -> Fixture {
    let f = project();
    sources::stamp(&f.store, &["kb/order.md".to_owned()], true).unwrap();
    f.write("kb/order.md", &get(&f.root, "kb/order.md"));
    f.update();
    f
}

fn check(f: &Fixture) -> Value {
    f.store.hash_cache.borrow_mut().clear();
    sources::check(&f.store, 10).unwrap()
}

/// `state source` of the first page to look at again.
fn changes(v: &Value) -> Vec<String> {
    let Some(page) = list(&v["rewrite"]).first() else { return Vec::new() };
    list(&page["changes"]).iter().map(|c| format!("{} {}", c["state"].as_str().unwrap(), c["source"].as_str().unwrap())).collect()
}

#[test]
fn a_stamp_holds_functions_lines_and_files() {
    let f = project();
    let dry = sources::stamp(&f.store, &["kb/order.md".to_owned()], false).unwrap();
    assert_eq!((&dry["dry_run"], &dry["pages"][0]["written"]), (&Value::Bool(true), &Value::Bool(false)));
    assert_eq!(get(&f.root, "kb/order.md"), PAGE);
    let f = stamped();
    let page = get(&f.root, "kb/order.md");
    let stamp = sources::read_stamp(&page).unwrap();
    let told: Vec<_> = stamp.sources.into_iter().map(|x| (x.path, x.lines, x.symbol)).collect();
    let code = |lines, name: Option<&str>| ("src/order.py".to_owned(), Some(lines), name.map(str::to_owned));
    let want = [code((1, 2), Some("total")), code((5, 6), Some("rate")), code((9, 10), None), ("docs/rules.md".into(), None, None), ("docs/plan.pdf".into(), None, None)];
    assert_eq!(told, want);
    // nothing changed: the same stamp is not written again
    let again = sources::stamp(&f.store, &["kb/order.md".to_owned()], true).unwrap();
    assert_eq!(again["changed"], 0);
}

#[test]
fn verify_tells_moved_changed_and_gone() {
    let f = stamped();
    let now = check(&f);
    assert_eq!((&now["pages"], &now["current"], &now["rewrite_count"]), (&Value::from(1), &Value::from(5), &Value::from(0)));
    f.write("src/order.py", &format!("import os\n\n\n{}", CODE.replace("return 1", "return 2")));
    f.write("docs/plan.pdf", "%PDF-1.4 y");
    f.update();
    let now = check(&f);
    assert_eq!(changes(&now), ["moved src/order.py:1-2", "changed src/order.py:5-6", "moved src/order.py:9-10", "changed docs/plan.pdf"]);
    assert_eq!((&now["rewrite"][0]["changes"][0]["now"], &now["rewrite"][0]["changes"][2]["now"]), (&Value::from("src/order.py:4-5"), &Value::from("src/order.py:12-13")));
    // a report only: `ok` and the exit code stay
    assert_eq!(engine::verify(&f.store, false, 10).unwrap()["ok"], true);
    f.write("src/order.py", "def rate():\n    return 1\n");
    f.write("src/sums.py", "def total(lines):\n    return sum(lines)\n");
    std::fs::remove_file(f.root.join("docs/rules.md")).unwrap();
    f.update();
    let now = check(&f);
    assert_eq!(changes(&now), ["moved src/order.py:1-2", "moved src/order.py:5-6", "changed src/order.py:9-10", "gone docs/rules.md", "changed docs/plan.pdf"]);
    assert_eq!(now["rewrite"][0]["changes"][0]["now"], "src/sums.py:1-2");
}

#[test]
fn a_quotation_is_compared_with_its_source() {
    let f = project();
    let quotes = check(&f)["quotes"].clone();
    assert_eq!((&quotes["right"], &quotes["wrong"]), (&Value::from(1), &Value::from(0)));
    f.write("docs/rules.md", &RULES.replace("50", "60"));
    let quotes = check(&f)["quotes"].clone();
    assert_eq!((&quotes["wrong"], &quotes["list"][0]["line"]), (&Value::from(1), &Value::from(8)));
    f.write("kb/order.md", &PAGE.replace("lines.\" — `docs/rules.md`", "lines.\" — `docs/plan.pdf`"));
    f.update();
    assert_eq!(check(&f)["quotes"]["not_checked"], 1);
}

#[test]
fn a_stamp_needs_a_current_index_and_a_page() {
    let f = project();
    let stamp = |page: &str| {
        f.store.hash_cache.borrow_mut().clear();
        sources::stamp(&f.store, &[page.to_owned()], true).unwrap_err().text().to_owned()
    };
    assert!(stamp("kb/none.md").contains("Not a page of the index"));
    assert!(stamp("src/order.py").contains("Not a page of the index"));
    assert!(stamp("../x.md").contains("Not a page of the index"));
    f.write("src/order.py", &format!("{CODE}\n"));
    assert!(stamp("kb/order.md").contains("older than src/order.py"));
    f.write("kb/order.md", &format!("{PAGE}\n"));
    assert!(stamp("kb/order.md").contains("older than kb/order.md"));
}

#[test]
fn no_source_outside_the_project_or_in_a_closed_folder_is_read() {
    let f = project();
    put(&f.root, "secrets/a.pdf", "x");
    f.write("kb/order.md", "# A\n- Source: `../../../etc/hosts.pdf` · `secrets/a.pdf` · [b](https://example.com/b.pdf) · `docs/plan.pdf`\n");
    f.update();
    let out = sources::stamp(&f.store, &["kb/order.md".to_owned()], false).unwrap();
    let list = pyjson::dumps(&out["pages"][0]["sources"], qlib::pyjson::Opts::utf8());
    assert!(list.contains("docs/plan.pdf") && !list.contains("hosts") && !list.contains("secrets") && !list.contains("b.pdf"), "{list}");
}

#[test]
fn notes_are_found_and_never_shown() {
    let page = "# Stock\n\n## Counting\n<!-- kb-ask: How often do we do the big inventory? -->\n<!-- kb-words: stocktake, 棚卸 -->\nTwice a year, in March and September.\n";
    let f = Fixture::files(&[("kb/stock.md", page), ("kb/b.md", "# Paint\nThe walls are white.\n")], &pyjson::loads(CONFIG).unwrap());
    for question in ["how often big inventory", "stocktake", "棚卸"] {
        let hits = f.search(question);
        assert_eq!(paths(&hits).first(), Some(&"kb/stock.md"), "{question}");
        assert!(!pyjson::dumps(&hits["results"], qlib::pyjson::Opts::utf8()).contains("kb-"), "{question}");
        let id = hits["results"][0]["section_id"].as_str().unwrap();
        for extra in [&[][..], &["--expand", "1"][..]] {
            let (code, out, _) = q(&f.root, &[&["read", id], extra].concat());
            assert!(code == 0 && out.contains("Twice a year") && !out.contains("inventory") && !out.contains("stocktake"), "{out}");
        }
    }
}

#[test]
fn the_source_block_is_neither_searched_nor_shown() {
    let f = stamped();
    let hash = sources::read_stamp(&get(&f.root, "kb/order.md")).unwrap().sources[0].hash.clone();
    assert_eq!(f.number(&format!("SELECT count(*) FROM sections WHERE content LIKE '%{hash}%'")), 0);
    let id = f.search("Order")["results"][0]["section_id"].as_str().unwrap().to_owned();
    assert!(!q(&f.root, &["read", &id]).1.contains("kb-sources"));
}

/// Only a block that `stamp` wrote is replaced: an example in a code fence stays, and a damaged block is not guessed at.
#[test]
fn a_stamp_removes_nothing_that_a_person_wrote() {
    let example = "```\n<!-- kb-sources 1 2026-01-01 aaaaaaaaaa\n0123456789abcdef src/a.py:1-2\n-->\n```\n";
    let f = project();
    f.write("kb/order.md", &format!("{PAGE}\n{example}"));
    f.update();
    sources::stamp(&f.store, &["kb/order.md".to_owned()], true).unwrap();
    let page = get(&f.root, "kb/order.md");
    assert!(page.contains(example) && page.matches("<!-- kb-sources").count() == 2, "{page}");
    assert_eq!(sources::read_stamp(&page).unwrap().sources.len(), 5);
    let broken = format!("{PAGE}\n<!-- kb-sources 1 2026-01-01 aaaaaaaaaa\n0123456789abcdef src/order.py:1-2\n\n## Kept\nText of a person.\n-->\n");
    f.write("kb/order.md", &broken);
    f.update();
    f.store.hash_cache.borrow_mut().clear();
    let refused = sources::stamp(&f.store, &["kb/order.md".to_owned()], true).unwrap_err().text().to_owned();
    assert!(refused.contains("kb-sources comment") && refused.contains("kb/order.md:10"), "{refused}");
    assert_eq!(get(&f.root, "kb/order.md"), broken);
}

#[test]
fn a_source_without_a_hash_is_told() {
    let f = project();
    f.write("kb/order.md", "# A\n- Source: `docs/plan.pdf` · `docs/gone.pdf`\nSee `src/none.py:3`.\n");
    f.update();
    let out = sources::stamp(&f.store, &["kb/order.md".to_owned()], false).unwrap();
    let missing = pyjson::dumps(&out["pages"][0]["not_hashed"], qlib::pyjson::Opts::utf8());
    assert!(missing.contains("docs/gone.pdf") && missing.contains("src/none.py") && !missing.contains("plan.pdf"), "{missing}");
}

fn stamp(f: &Fixture, apply: bool) -> Result<Value, String> {
    f.store.hash_cache.borrow_mut().clear();
    sources::stamp(&f.store, &["kb/order.md".to_owned()], apply).map(Value::Object).map_err(|e| format!("{e:?}"))
}

#[test]
fn a_stamp_never_goes_into_an_open_code_fence() {
    let f = project();
    f.write("kb/order.md", &format!("{PAGE}\n```sh\nls\n"));
    f.update();
    let err = stamp(&f, true).unwrap_err();
    assert!(err.contains("code fence") && err.contains("kb/order.md"), "{err}");
    assert!(!get(&f.root, "kb/order.md").contains("kb-sources"));
    // three backticks in plain code open no fence: one block, also after a second stamp
    f.write("kb/order.md", &format!("{PAGE}\nPlain:\n\n    ```\n"));
    for _ in 0..2 {
        f.update();
        stamp(&f, true).unwrap();
    }
    assert_eq!(get(&f.root, "kb/order.md").matches("kb-sources").count(), 1);
}

#[test]
fn line_ends_of_a_checkout_change_no_source() {
    let f = stamped();
    f.write("docs/rules.md", &RULES.replace('\n', "\r\n"));
    f.write("src/order.py", &CODE.replace('\n', "\r\n"));
    f.update();
    let now = check(&f);
    assert_eq!((&now["current"], &now["rewrite_count"]), (&Value::from(5), &Value::from(0)), "{now:?}");
}

#[test]
fn a_form_feed_moves_no_line() {
    let f = project();
    f.write("src/order.py", &CODE.replace("\n\n\ndef rate", "\n\x0c\n\ndef rate"));
    f.update();
    let id = f.store.row("SELECT uid FROM code_symbols WHERE name='rate'", []).unwrap().unwrap();
    let (code, out, err) = q(&f.root, &["read", id["uid"].as_str().unwrap()]);
    assert!(code == 0 && out.contains("return 1") && !out.contains("sum(lines)"), "{out}{err}");
}

#[test]
fn what_cannot_be_hashed_is_named_and_nothing_else() {
    let f = project();
    f.write("src/two words/a.py", "X = 1\n");
    f.write("kb/order.md", &format!("{PAGE}\nSee [rate](../src/order.py#L5), `src/two words/a.py:1` and `python src/order.py`.\n"));
    f.update();
    let told = stamp(&f, false).unwrap();
    assert_eq!(told["pages"][0]["not_hashed"], pyjson::loads(r#"["src/two words/a.py:1"]"#).unwrap());
}

#[cfg(unix)]
#[test]
fn a_stamp_keeps_who_may_read_the_page() {
    use std::os::unix::fs::PermissionsExt;
    let f = project();
    let file = f.root.join("kb/order.md");
    let mode = |m: u32| std::fs::set_permissions(&file, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o444);
    assert!(stamp(&f, true).unwrap_err().contains("read-only"));
    assert_eq!(get(&f.root, "kb/order.md"), PAGE);
    mode(0o664);
    stamp(&f, true).unwrap();
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o664);
}
