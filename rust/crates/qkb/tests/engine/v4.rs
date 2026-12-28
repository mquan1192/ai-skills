//! What 4.0 adds to the engine of 3.x: file encodings, kana marks, Japanese questions, heading paths, warnings, measures.

use crate::support::{Fixture, Tmp, get, json, list, paths, put, q, q_json, results, strings};
use qkb::core::{Row, fold};
use qkb::{benchmark, engine, kbchecks};
use qlib::obj;
use qlib::pyjson::Value;

fn project(files: &[(&str, &str)]) -> Fixture {
    Fixture::files(files, &obj! {})
}

fn headings(r: &Row) -> Vec<&str> {
    results(r).iter().map(|h| h["heading"].as_str().unwrap()).collect()
}

fn terms(r: &Row) -> Vec<&str> {
    strings(&r["query_terms"])
}

/// The warnings of one check.
fn warnings(f: &Fixture, check: &str) -> Vec<Value> {
    let all = kbchecks::structure_warnings(&f.store, 50).unwrap();
    list(&all["warnings"]).iter().filter(|w| w["check"] == check).cloned().collect()
}

// ---------------------------------------------------------------- files that are not UTF-8 (KB-E1)

/// Bytes that are no text in any encoding the kit reads.
const BROKEN: &[u8] = b"# Page\n\xff\xfe\xfd\x80\x81\xa0 \xff\n";

fn with_broken() -> Tmp {
    let t = Tmp::files(&[("docs/a.md", "# Alpha\nThe first page.\n"), ("docs/b.md", "# Beta\nThe second page.\n")], &obj! {});
    put(&t.0, "docs/bad.md", BROKEN);
    t
}

fn skipped(v: &Value) -> Vec<&str> {
    list(&v["skipped"]).iter().map(|s| s["path"].as_str().unwrap()).collect()
}

#[test]
fn unreadable_file_is_named_and_the_rest_indexed() {
    let t = with_broken();
    let (code, built) = q_json(&t.0, &["build"]);
    assert_eq!((code, skipped(&built)), (0, vec!["docs/bad.md"]));
    assert!(list(&built["skipped"])[0]["reason"].as_str().unwrap().contains("encoding"));
    for word in ["first", "second"] {
        assert_eq!(list(&q_json(&t.0, &["search", word]).1["results"]).len(), 1);
    }
    // Known and unchanged: not a reason to update again.
    for command in ["status", "changes"] {
        let (code, state) = q_json(&t.0, &[command]);
        assert_eq!((code, state["state"].as_str(), skipped(&state)), (0, Some("CURRENT"), vec!["docs/bad.md"]), "{command}");
        assert!(q(&t.0, &[command]).1.contains("docs/bad.md"), "{command}");
    }
    let (code, text, _) = q(&t.0, &["update"]);
    assert!(code == 0 && text.contains("docs/bad.md"), "{text}");
}

#[test]
fn repaired_file_is_indexed_and_a_broken_one_loses_its_old_text() {
    let t = with_broken();
    q(&t.0, &["build"]);
    put(&t.0, "docs/bad.md", "# Gamma\nThe repaired page.\n");
    assert_eq!(q_json(&t.0, &["status"]).1["state"], "STALE");
    let (code, done) = q_json(&t.0, &["update"]);
    assert!(code == 0 && done.get("skipped").is_none(), "{}", json(&done));
    assert_eq!(list(&q_json(&t.0, &["search", "repaired"]).1["results"]).len(), 1);

    put(&t.0, "docs/a.md", BROKEN);
    assert_eq!(skipped(&q_json(&t.0, &["update"]).1), ["docs/a.md"]);
    assert_eq!(list(&q_json(&t.0, &["search", "first"]).1["results"]).len(), 0);
    assert_eq!(q_json(&t.0, &["status"]).1["state"], "CURRENT");
}

/// `# 在庫` + `在庫の締め日は毎月25日。` in Shift_JIS, and `# 倉庫` + `倉庫は北側。` in UTF-16.
#[test]
fn files_in_other_encodings_are_indexed() {
    const STOCK: &[u8] = b"# \x8d\xdd\x8c\xc9\r\n\x8d\xdd\x8c\xc9\x82\xcc\x92\xf7\x82\xdf\x93\xfa\x82\xcd\x96\x88\x8c\x8e25\x93\xfa\x81\x42\r\n";
    let t = Tmp::files(&[("docs/a.md", "# Alpha\nThe first page.\n"), ("docs/b.md", "# Beta\nThe second page.\n")], &obj! {});
    let wide: Vec<u8> = "\u{feff}# 倉庫\n倉庫は北側。\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
    put(&t.0, "docs/stock.md", STOCK);
    put(&t.0, "docs/wide.md", &wide);
    let (code, built) = q_json(&t.0, &["build"]);
    assert!(code == 0 && built.get("skipped").is_none(), "{}", json(&built));
    for (word, path) in [("first", "docs/a.md"), ("second", "docs/b.md"), ("締め日はいつですか", "docs/stock.md"), ("倉庫", "docs/wide.md")] {
        let found = q_json(&t.0, &["search", word]).1;
        assert_eq!(list(&found["results"])[0]["path"], path, "{word}");
        assert_eq!(list(&found["results"])[0]["source_status"], "CURRENT", "{word}");
    }
    assert_eq!(q_json(&t.0, &["verify"]).1["ok"], true);
    assert_eq!(std::fs::read(t.0.join("docs/stock.md")).unwrap(), STOCK); // never written in another encoding
}

#[test]
fn init_names_unreadable_files() {
    for args in [&["init", "--dry-run"][..], &["init"]] {
        let t = with_broken();
        std::fs::remove_dir_all(t.0.join(".qkb")).unwrap();
        let (code, done) = q_json(&t.0, args);
        assert_eq!((code, skipped(&done)), (0, vec!["docs/bad.md"]), "{args:?}");
        assert_eq!(std::fs::read(t.0.join("docs/bad.md")).unwrap(), BROKEN); // never rewritten
    }
}

// ---------------------------------------------------------------- kana marks (KB-E2)

#[test]
fn fold_keeps_kana_marks_and_drops_the_others() {
    for (text, folded) in [
        ("ガード", "ガード"), ("カード", "カード"), ("ｶﾞｰﾄﾞ", "ガード"), ("カ\u{3099}ード", "ガード"), ("パス", "パス"),
        ("Bản vẽ", "ban ve"), ("Đ", "d"), ("Café", "cafe"),
    ] {
        assert_eq!(fold(text), folded, "{text}");
    }
    assert!(fold("バス") != fold("ハス") && fold("パ") != fold("ハ") && fold("パ") != fold("バ"));
}

const GUARD: &str = "# 設備\n\n## カードの登録\nカードは総務で登録する。\n\n## ガードの設定\nガードは回転部を覆う。\n";

#[test]
fn guard_is_not_card() {
    let f = project(&[("docs/a.md", GUARD)]);
    let found = f.search("ガード");
    assert_eq!((headings(&found)[0], terms(&found)), ("ガードの設定", vec!["ガード"]));
    assert_eq!(headings(&f.search("カード"))[0], "カードの登録");
}

/// The index as version 3.x writes it: no kana marks in the folded text, a heading without its parents.
fn as_version_3(f: &Fixture) {
    let plain = |t: &str| {
        let pairs = ["ガカ", "ドト", "バハ", "パハ", "ビヒ", "ズス", "ジシ", "デテ", "ダタ", "ブフ", "プフ", "グク", "ゲケ", "ゴコ"];
        pairs.iter().fold(t.to_owned(), |t, p| {
            let mut c = p.chars();
            t.replace(c.next().unwrap(), &c.next().unwrap().to_string())
        })
    };
    for table in ["search_fts", "search_tri"] {
        f.store.run(&format!("DELETE FROM {table}"), []).unwrap();
    }
    for sec in f.rows("SELECT * FROM sections") {
        let [id, heading, content] = ["id", "heading", "content"].map(|k| sec[k].as_str().unwrap());
        let folded = plain(&fold(content));
        f.store.run("UPDATE sections SET normalized=? WHERE id=?", [&folded, id]).unwrap();
        f.store.run("INSERT INTO search_fts VALUES (?,?,?)", [id, heading, content]).unwrap();
        f.store.run("INSERT INTO search_tri VALUES (?,?,?)", [id, &plain(&fold(heading)), &folded]).unwrap();
    }
    f.store.run("DELETE FROM meta WHERE key IN ('text_format','qkb_glossary')", []).unwrap();
    f.store.setmeta("trigram_format", "2").unwrap();
}

#[test]
fn index_of_version_3_is_brought_up_to_date_once() {
    let f = project(&[("docs/a.md", GUARD)]);
    let new = f.rows("SELECT * FROM search_tri ORDER BY id");
    let sections = f.rows("SELECT * FROM sections ORDER BY id");
    as_version_3(&f);
    let f = f.reopen();
    for state in [engine::status(&f.store, false).unwrap(), engine::quick_status(&f.store).unwrap()] {
        assert_eq!((&state["state"], &state["text_format_old"]), (&Value::from("STALE"), &Value::Bool(true)));
    }
    assert_eq!(headings(&f.search("登録"))[0], "カードの登録"); // it still answers what has no kana mark

    let (code, done) = q_json(&f.root, &["update"]); // no file changed
    assert_eq!((code, &done["added"], &done["modified"]), (0, &Value::from(0), &Value::from(0)), "{}", json(&done));
    assert_eq!(f.rows("SELECT * FROM search_tri ORDER BY id"), new);
    assert_eq!(f.rows("SELECT * FROM sections ORDER BY id"), sections);
    let state = engine::status(&f.store, false).unwrap();
    assert!(state["state"] == "CURRENT" && !state.contains_key("text_format_old"));
    assert_eq!(headings(&f.search("ガード"))[0], "ガードの設定");
}

#[test]
fn update_by_version_3_is_noticed_without_the_trigram_table() {
    let f = Fixture::files(&[("docs/a.md", GUARD)], &obj! {"trigram_enabled" => false});
    assert_eq!(engine::status(&f.store, false).unwrap()["state"], "CURRENT");
    f.store.setmeta("last_indexed", "2026-01-01T00:00:00+00:00").unwrap(); // all that version 3 leaves behind
    assert_eq!(engine::status(&f.store, false).unwrap()["state"], "STALE");
    f.update();
    assert_eq!(engine::status(&f.store, false).unwrap()["state"], "CURRENT");
}

// ---------------------------------------------------------------- Japanese questions

#[test]
fn japanese_questions_find_their_section_first() {
    let f = project(&[
        ("docs/stock.md", "# 在庫\n\n## 在庫の締め日\n在庫の締め日は毎月25日です。締め処理は倉庫担当者が行います。\n\n\
                           ## 棚卸の手順\n棚卸は年に2回、3月と9月に実施する。\n"),
        ("docs/guard.md", "# 設備\n\n## ガードの設定\nガードは回転部を覆う。カバーを外すと停止する。\n\n\
                           ## カードの登録\nカードは総務で登録する。\n"),
    ]);
    for (question, heading) in [
        ("在庫の締め日はいつですか", "在庫の締め日"),
        ("締め日はいつ", "在庫の締め日"),
        ("締め処理は誰が行いますか", "在庫の締め日"),
        ("棚卸はいつ実施しますか", "棚卸の手順"),
        ("棚卸の実施時期を教えてください", "棚卸の手順"),
        ("ガードを外すとどうなりますか", "ガードの設定"),
        ("ガード", "ガードの設定"),
        ("カード", "カードの登録"),
        ("カードはどこで登録しますか", "カードの登録"),
    ] {
        let found = f.search(question);
        assert_eq!(headings(&found).first(), Some(&heading), "{question}: {:?}", terms(&found));
    }
}

#[test]
fn japanese_words_keep_what_belongs_to_them() {
    let f = project(&[
        ("docs/office.md", "# 総務\n\n## おやつの時間\nおやつは15時に配る。\n\n## ごみの出し方\nごみは月曜日に出す。\n\n## 掲示板\n\
                            お知らせは食堂の掲示板に貼る。\n\n## 通知と知識\n通知は知識の更新を知らせる。\n\n## 物品の落下\n物が落下した場合。\n"),
        ("docs/it.md", "# IT\n\n## VPN\nVPN接続が必須。設定は情報システム部に頼む。\n\n## 第2工場\n入口は北側。\n\n## 第3工場\n入口は南側。\n"),
    ]);
    for (question, words, heading) in [
        ("お知らせ", vec!["お知らせ"], Some("掲示板")),
        ("落とし物", vec!["落とし物"], None),
        ("らーめん", vec!["らーめん"], None),
        ("おやつはいつですか", vec!["おやつ"], Some("おやつの時間")),
        ("ごみについて教えてください", vec!["ごみ"], Some("ごみの出し方")),
        ("ごみを出す曜日", vec!["ごみ", "出す", "曜日"], Some("ごみの出し方")),
        ("VPNの設定", vec!["vpn", "設定"], Some("VPN")),
        ("VPNはどこで設定しますか", vec!["vpn", "設定"], Some("VPN")),
        ("第3工場の入口", vec!["第3工場", "入口"], Some("第3工場")),
    ] {
        let found = f.search(question);
        assert_eq!((terms(&found), headings(&found).first().copied()), (words, heading), "{question}");
    }
}

#[test]
fn japanese_question_without_a_noun_is_kept() {
    let f = project(&[("docs/a.md", "# ご案内\nどうすればよいか、ここにまとめる。\n")]);
    assert_eq!(paths(&f.search("どうすれば")), ["docs/a.md"]);
}

// ---------------------------------------------------------------- heading path

const DEVICES: [(&str, &str); 2] = [
    ("docs/printer.md", "# Printer\nIn the hall.\n\n## Restart\nHold the power button for ten seconds.\n\n## Paper\nUse A4.\n"),
    ("docs/router.md", "# Router\nIn the cellar.\n\n## Restart\nPull the plug, wait, and put it back.\n\n## Cables\nBlue ones.\n"),
];

#[test]
fn section_is_found_by_the_heading_above_it() {
    let f = project(&DEVICES);
    for (question, path) in [("restart the printer", "docs/printer.md"), ("restart the router", "docs/router.md")] {
        let found = f.search(question);
        assert_eq!((paths(&found)[0], headings(&found)[0]), (path, "Restart"), "{question}");
    }
    // The page itself stays the best answer to its own name.
    assert_eq!(headings(&f.search("printer"))[0], "Printer");
}

// ---------------------------------------------------------------- secrets

const SECRET: &str = "Zq8vX2mT7pLw4Rk9";

fn with_secret() -> [(&'static str, String); 2] {
    [
        ("docs/db.md", format!("# Database\nThe host is db1.\npassword = {SECRET}\n")),
        ("docs/ok.md", "# Form\npassword = [MASKED]\nAsk the owner for the password.\n".to_owned()),
    ]
}

fn secret_project(config: &Value) -> Fixture {
    let files = with_secret();
    Fixture::files(&files.each_ref().map(|(p, t)| (*p, t.as_str())), config)
}

#[test]
fn secret_is_reported_by_place_never_by_value() {
    let f = secret_project(&obj! {});
    let found = warnings(&f, "secret_like");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((&found[0]["path"], &found[0]["line"]), (&Value::from("docs/db.md"), &Value::from(3)));
    for args in [&["verify"][..], &["verify", "--format", "json"]] {
        let (code, stdout, stderr) = q(&f.root, args);
        assert_eq!(code, 0, "{stdout}{stderr}"); // a warning changes no exit code
        assert!(stdout.contains("secret_like") && !stdout.contains(SECRET) && !stderr.contains(SECRET), "{stdout}");
    }
}

#[test]
fn secret_can_be_left_out_of_the_index() {
    let f = secret_project(&obj! {"skip_secrets" => true});
    let (_, stdout, stderr) = q(&f.root, &["search", "database host"]);
    assert!(!stdout.contains(SECRET) && !stderr.contains(SECRET), "{stdout}");
    assert!(results(&f.search(SECRET)).is_empty());
    for table in ["sections", "search_fts", "search_tri", "nodes", "edges", "refs"] {
        for row in f.rows(&format!("SELECT * FROM {table}")) {
            let row = json(&Value::Object(row));
            assert!(!row.to_lowercase().contains(&SECRET.to_lowercase()), "{table}: {row}");
        }
    }
    assert_eq!(engine::status(&f.store, true).unwrap()["state"], "CURRENT");
    assert!(get(&f.root, "docs/db.md").contains(SECRET)); // the page itself is not touched
}

#[test]
fn turning_the_option_on_leaves_no_value_behind() {
    let page = format!("# A\n\nSee [the db page](b.md) with password: {SECRET}\n\n## Sub\n\nDepends on [b](b.md#beta) token={SECRET}\n");
    let mut f = Fixture::files(&[("docs/a.md", page.as_str()), ("docs/b.md", "# B\n\n## Beta\n\nbeta text\n")], &obj! {});
    let stored = |f: &Fixture| {
        let raw = std::fs::read(&f.store.path).unwrap();
        String::from_utf8_lossy(&raw).to_lowercase().contains(&SECRET.to_lowercase())
    };
    assert!(stored(&f));
    f.configure(&obj! {"skip_secrets" => true});
    f = f.reopen();
    let done = f.update();
    assert_eq!(done["hidden_sections"], 2);
    assert!(!stored(&f)); // not in history, not in the word lists, not in free pages
    assert_eq!(engine::status(&f.store, true).unwrap()["state"], "CURRENT");
    assert_eq!(f.update()["modified"], 0);
    f.configure(&obj! {});
    f = f.reopen();
    assert!(f.update().get("hidden_sections").is_none());
    assert!(!results(&f.search(SECRET)).is_empty());
}

// ---------------------------------------------------------------- Vietnamese accents (KB-E4)

#[test]
fn accents_decide_when_the_language_is_not_set() {
    let pages = [("docs/a.md", "# Kho\n\n## Bán hàng\nBán hàng theo đơn.\n\n## Bản vẽ\nBản vẽ lưu ở phòng kỹ thuật.\n")];
    for config in [obj! {}, obj! {"languages" => obj! {"kb_content" => "vi"}}, obj! {"languages" => obj! {"kb_content" => "mixed"}}] {
        let f = Fixture::files(&pages, &config);
        assert_eq!(headings(&f.search("bản"))[0], "Bản vẽ", "{}", json(&config));
        assert_eq!(headings(&f.search("bán"))[0], "Bán hàng", "{}", json(&config));
    }
}

// ---------------------------------------------------------------- how much of the question was matched

#[test]
fn text_output_says_how_many_terms_matched() {
    let f = project(&DEVICES);
    for command in ["search", "query"] {
        let (code, text, _) = q(&f.root, &[command, "printer warranty invoice supplier"]);
        assert!(code == 0 && text.contains("match: 1 of 4 terms"), "{command}: {text}");
        let (code, text, stderr) = q(&f.root, &[command, "zebra"]);
        assert!(code == 0 && stderr.is_empty(), "{command}: {text}{stderr}");
    }
}

// ---------------------------------------------------------------- glossary of the KB skills

const TERMS: &str = "# Terms\n\n| vi | ja | en |\n|---|---|---|\n| kiểm tra chốt | 締め確認 | closing check |\n";
const CLOSING: (&str, &str) = ("docs/ja.md", "# 月次\n締め確認は経理が行う。\n");

#[test]
fn glossary_files_of_the_skills_are_used() {
    let shared = r#"{"glossary_files": ["kb/terms.md"]}"#;
    let files = [("kb/terms.md", TERMS), CLOSING, ("kb.config.json", shared)];
    let f = project(&files); // kb/ is no knowledge path: only the page answers
    assert_eq!(paths(&f.search("kiểm tra chốt")), ["docs/ja.md"]);

    let both = obj! {"glossary_paths" => vec![Value::from("kb/terms.md")]};
    let f = Fixture::files(&files, &both);
    let found = f.search("kiểm tra chốt");
    assert_eq!(paths(&found), ["docs/ja.md"]);
    assert_eq!(qkb::retrieval::glossary(&f.store).unwrap().iter().filter(|e| e.iter().any(|v| v.folded == "締め確認")).count(), 1);
    assert!(warnings(&f, "glossary_empty").is_empty());
}

#[test]
fn glossary_without_known_columns_is_a_warning() {
    let odd = TERMS.replace("| vi | ja | en |", "| Column 1 | ja | Column 3 |");
    let shared = r#"{"glossary_files": ["kb/terms.md", "../outside.md", "kb/none.md"]}"#;
    let f = project(&[("kb/terms.md", &odd), CLOSING, ("kb.config.json", shared)]);
    let found = warnings(&f, "glossary_empty");
    assert_eq!(found.iter().map(|w| w["path"].as_str().unwrap()).collect::<Vec<_>>(), ["kb/terms.md"]);
    assert_eq!(q(&f.root, &["verify"]).0, 0);
}

#[test]
fn glossary_column_that_is_not_read_is_a_warning() {
    let odd = TERMS.replace("| vi | ja | en |", "| Tiếng Việt | JP | English |");
    let f = project(&[("kb/terms.md", &odd), CLOSING, ("kb.config.json", r#"{"glossary_files": ["kb/terms.md"]}"#)]);
    let found = warnings(&f, "glossary_column");
    assert_eq!((found.len(), &found[0]["path"], &found[0]["line"]), (1, &Value::from("kb/terms.md"), &Value::from(3)));
    assert!(found[0]["detail"].as_str().unwrap().contains("JP"));
    assert_eq!(q(&f.root, &["verify"]).0, 0);
    // A column that names no language is nobody's mistake, and neither is a name the project has configured.
    let noted = TERMS.replace("| vi | ja | en |", "| vi | ja | Note |");
    f.write("kb/terms.md", &noted);
    assert!(warnings(&f, "glossary_column").is_empty());
}

#[test]
fn a_vietnamese_column_named_vn_is_read() {
    let named = TERMS.replace("| vi | ja | en |", "| VN | ja | note |");
    let f = project(&[("kb/terms.md", &named), CLOSING, ("kb.config.json", r#"{"glossary_files": ["kb/terms.md"]}"#)]);
    assert!(warnings(&f, "glossary_empty").is_empty() && warnings(&f, "glossary_column").is_empty());
    assert_eq!(paths(&f.search("kiểm tra chốt")), ["docs/ja.md"]);
}

// ---------------------------------------------------------------- pages to look at again

#[test]
fn page_past_its_review_day_is_a_warning() {
    let page = |day: &str| format!("---\ntype: rule\nreview_by: {day}\n---\n# Page\nText.\n");
    let texts = ["2026-01-31", "2026-02-01", "2027-01-01", "soon", ""].map(page);
    let names = ["docs/past.md", "docs/today.md", "docs/later.md", "docs/word.md", "docs/none.md"];
    let files: Vec<(&str, &str)> = names.into_iter().zip(texts.iter().map(String::as_str)).collect();
    let f = project(&files);
    let found = kbchecks::overdue(&f.store, "2026-02-01").unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["path"], "docs/past.md");
    assert!(found[0]["detail"].as_str().unwrap().contains("2026-01-31"));
}

// ---------------------------------------------------------------- measures

fn measure(f: &Fixture, questions: &Value) -> Value {
    put(&f.root, "ask.json", json(questions));
    benchmark::run(&f.store, "ask.json").unwrap()
}

fn question(query: &str, category: &str, (path, heading): (&str, &str)) -> Value {
    obj! {"query" => query, "category" => category, "relevant" => vec![obj! {"path" => path, "heading" => heading}]}
}

#[test]
fn mean_reciprocal_rank() {
    let f = project(&DEVICES);
    let found = f.search5("restart");
    let place = |i: usize| (paths(&found)[i], headings(&found)[i]);
    // Rank 1, rank 2 and a miss.
    let asked = vec![
        question("restart", "a", place(0)),
        question("restart", "a", place(1)),
        question("cellar", "b", ("docs/printer.md", "Paper")),
    ];
    let r = measure(&f, &Value::from(asked));
    assert_eq!(r["mrr_at_5"], 0.5);
    assert_eq!((&r["by_category"]["a"]["mrr_at_5"], &r["by_category"]["b"]["mrr_at_5"]), (&Value::from(0.75), &Value::from(0.0)));
}

#[test]
fn question_without_an_answer_is_measured_apart() {
    let f = project(&DEVICES);
    let none = obj! {"query" => "thưởng tết", "relevant" => Vec::<Value>::new()};
    put(&f.root, "ask.json", json(&Value::from(vec![none.clone()])));
    let (code, alone) = q_json(&f.root, &["benchmark", "ask.json"]);
    assert_eq!((code, &alone["mrr_at_5"], &alone["no_answer"]["questions"]), (0, &Value::Null, &Value::from(1)));

    let known = question("printer", "a", ("docs/printer.md", "Printer"));
    let (one, two) = (measure(&f, &Value::from(vec![known.clone()])), measure(&f, &Value::from(vec![known, none])));
    for key in ["recall_at_5", "mrr_at_5", "precision_at_5", "relevant_section_precision", "by_category"] {
        assert_eq!(one[key], two[key], "{key}");
    }
    put(&f.root, "ask.json", r#"[{"query": "printer"}]"#); // the key itself is still needed
    assert_eq!(q(&f.root, &["benchmark", "ask.json"]).0, 2);
}
