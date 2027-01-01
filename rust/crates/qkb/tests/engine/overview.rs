//! `q kb overview`: the parts of a project, who uses whom, the written texts and the page.

use crate::support::{Tmp, get, list, put, q, q_json};
use qkb::core::{Store, load_config};
use qkb::engine;
use qlib::obj;
use qlib::pyjson::{self, Value};

const FILES: &[(&str, &str)] = &[
    ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
    ("crates/web/Cargo.toml", "[package]\nname = \"shop-web\"\ndescription = \"Pages of the shop\"\n[dependencies]\nshop-core = { path = \"../core\" }\n"),
    ("crates/web/src/main.rs", "//! Starts the server of the shop.\nuse shop_core::price;\n\nfn main() {\n    price::total(1);\n}\n"),
    ("crates/web/src/cart.rs", "use shop_core::price;\n\npub fn sum() -> u32 {\n    price::total(2)\n}\n"),
    ("crates/core/Cargo.toml", "[package]\nname = \"shop-core\"\n"),
    ("crates/core/src/lib.rs", "pub mod price;\n"),
    ("crates/core/src/price.rs", "//! Rules for the price of an order.\n\n/// The total.\npub fn total(n: u32) -> u32 {\n    n\n}\n"),
    ("crates/core/tests/price.rs", "use shop_core::price;\n\n#[test]\nfn adds() {\n    assert_eq!(price::total(1), 1);\n}\n"),
    ("crates/spare/Cargo.toml", "[package]\nname = \"spare\"\n"),
    ("crates/spare/src/lib.rs", "pub fn nobody() {}\n"),
    ("docs/README.md", "# Guide\n\n[English](en.md) · **Tiếng Việt**\n\nThis guide says how the shop works in every part.\n\nSee [price](price.md).\n"),
    ("docs/price.md", "# Price </script><b>\n\nThe rules stand in `crates/core/src/price.rs`, and `crates/core/` holds them all.\n"),
];

fn project(files: &[(&str, &str)]) -> Tmp {
    let t = Tmp::files(files, &obj! {"knowledge_paths" => vec!["docs"], "source_paths" => vec!["crates", "app"]});
    update(&t);
    t
}

fn update(t: &Tmp) {
    let cfg = load_config(&t.0, true).unwrap();
    engine::update(&Store::open(&t.0, &cfg, true, false).unwrap(), false).unwrap();
}

/// The data of the page after a run.
fn data(t: &Tmp) -> Value {
    let (code, out) = q_json(&t.0, &["overview"]);
    assert_eq!(code, 0, "{out:?}");
    pyjson::loads(&get(&t.0, ".qkb/exports/overview.json")).unwrap()
}

fn part<'a>(data: &'a Value, id: &str) -> &'a Value {
    list(&data["parts"]).iter().find(|p| p["id"] == id).unwrap_or_else(|| panic!("{id}: {:?}", data["parts"]))
}

fn texts<'a>(v: &'a Value, key: &str) -> Vec<&'a str> {
    list(v).iter().map(|x| x[key].as_str().unwrap()).collect()
}

#[test]
fn packages_their_links_tests_and_pages() {
    let t = project(FILES);
    let data = data(&t);
    let (web, core, spare) = (part(&data, "crates/web"), part(&data, "crates/core"), part(&data, "crates/spare"));
    assert_eq!((&web["name"], &web["about"], &web["about_from"]), (&Value::from("shop-web"), &Value::from("Pages of the shop"), &Value::from("crates/web/Cargo.toml")));
    assert_eq!(list(&web["uses"]).len(), 1);
    let link = &web["uses"][0];
    assert_eq!((&link["id"], &link["files"], &link["declared"], &link["sure"]), (&Value::from("crates/core"), &Value::from(2), &Value::Bool(true), &Value::Bool(true)));
    assert_eq!((&web["row"], &core["row"], &spare["row"]), (&Value::from(0), &Value::from(1), &Value::Null));
    assert_eq!((&core["files"], &core["tests"], &spare["tests"]), (&Value::from(2), &Value::from(1), &Value::from(0)));
    assert_eq!((&core["used"][0]["name"], &core["used"][0]["files"]), (&Value::from("total"), &Value::from(2)));
    assert_eq!(texts(&core["pages"], "path"), ["docs/price.md"]);
    let main = list(&core["main"]).iter().find(|f| f["path"] == "crates/core/src/price.rs").unwrap();
    assert_eq!(main["about"], "Rules for the price of an order.");
    // the documents: where to begin, what they are about, without the line that switches the language
    let docs = part(&data, "docs/");
    assert_eq!(docs["about"], "This guide says how the shop works in every part.");
    assert_eq!(texts(&docs["main"], "path"), ["docs/README.md", "docs/price.md"]);
    assert_eq!(texts(&docs["covers"], "id"), ["crates/core"]);
    assert_eq!((&data["gaps"]["folders"], &data["gaps"]["open"]), (&Value::from(3), &Value::from(2)));
}

#[test]
fn the_same_answer_every_time() {
    let mut files = FILES.to_vec();
    files.push(("crates/core/src/price/tests.rs", "use super::total;\n\n#[test]\nfn more() {\n    total(3);\n}\n"));
    let t = project(&files);
    let parts = |t: &Tmp| data(t)["parts"].clone();
    let first = parts(&t);
    for _ in 0..8 {
        assert_eq!(parts(&t), first);
    }
    assert_eq!(part(&data(&t), "crates/web")["uses"][0]["files"], 2);
}

#[test]
fn a_project_of_one_folder_is_divided_by_its_folders() {
    let t = project(&[
        ("app/main/orders/a.py", "from app.main.stock.a import take\n\ndef order():\n    take()\n"),
        ("app/main/orders/b.py", "def b():\n    pass\n"),
        ("app/main/stock/a.py", "def take():\n    pass\n"),
        ("app/main/stock/b.py", "def c():\n    pass\n"),
        ("app/main/run.py", "def run():\n    pass\n"),
        ("docs/plan.md", "# Plan\n\nRead every rule before you begin. It is about `app/main/orders/`.\n"),
        ("docs/stock.md", "# Goods\n\nThe stock is counted every night, see `app/main/stock/`.\n"),
    ]);
    let data = data(&t);
    assert_eq!(texts(&data["parts"], "id"), ["app/main/orders", "app/main/stock", "app/main", "docs/"]);
    assert_eq!(texts(&part(&data, "app/main/orders")["uses"], "id"), ["app/main/stock"]);
    // a page that names the folder says what it is only when its sentence speaks of it
    assert_eq!(part(&data, "app/main/orders")["about"], "");
    assert!(part(&data, "app/main/stock")["about"].as_str().unwrap().starts_with("The stock is counted every night"));
}

#[test]
fn documents_alone_have_a_map_and_nothing_at_all_is_an_error() {
    let t = project(&[("docs/a/x.md", "# X\n\nText [y](../b/y.md).\n"), ("docs/a/z.md", "# Z\n\nText.\n"), ("docs/b/y.md", "# Y\n\nText.\n"), ("docs/b/w.md", "# W\n\nText.\n")]);
    let data = data(&t);
    assert_eq!(texts(&data["parts"], "id"), ["docs/a/", "docs/b/"]);
    assert_eq!(texts(&part(&data, "docs/a/")["uses"], "id"), ["docs/b/"]);
    let none = project(&[]);
    let (code, out) = q_json(&none.0, &["overview"]);
    assert_eq!(code, 2);
    assert!(out["error"].as_str().unwrap().contains("source_paths"), "{out:?}");
    // tests alone are no part of a map
    let tests = project(&[("app/tests/test_a.py", "def test_x():\n    assert 1\n")]);
    assert_eq!(q_json(&tests.0, &["overview"]).0, 2);
}

/// Looks like a token, and is none.
fn token() -> String {
    format!("ghp_{}", "A1b2C3d4E5".repeat(4))
}

#[test]
fn nothing_that_looks_like_a_secret_or_was_left_out_reaches_the_page() {
    let token = token();
    let files = [
        ("app/a/package.json", format!("{{\"name\": \"a\", \"description\": \"Uses {token} as its key\"}}")),
        ("app/a/i.ts", format!("// The key {token} is the one here\nexport function x() {{}}\n")),
        ("app/b/package.json", "{\"name\": \"b-hidden\", \"description\": \"Hidden words\"}".to_owned()),
        ("app/b/i.ts", "export function y() {}\n".to_owned()),
        ("top/package.json", "{\"name\": \"top\", \"description\": \"Words above the scope\"}".to_owned()),
        ("top/in/i.ts", "export function z() {}\n".to_owned()),
        ("docs/README.md", format!("# Title {token}\n\nThe token {token} stands in this page.\n")),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (*p, t.as_str())).collect();
    for skip in [false, true] {
        let t = Tmp::files(&files, &obj! {"knowledge_paths" => vec!["docs"], "source_paths" => vec!["app", "top/in"], "exclude_patterns" => vec!["app/b/package.json"], "skip_secrets" => skip});
        update(&t);
        let data = data(&t);
        let page = get(&t.0, ".qkb/exports/overview.html") + &get(&t.0, ".qkb/exports/overview.json");
        for word in [token.as_str(), "ghp_", "Hidden words", "b-hidden", "Words above"] {
            assert!(!page.contains(word), "{word}, skip_secrets {skip}");
        }
        assert_eq!(part(&data, "app/a")["about"], "Uses [MASKED] as its key");
        assert_eq!(part(&data, "docs/")["about"], "The token [MASKED] stands in this page.");
    }
}

#[test]
fn a_link_that_the_manifest_does_not_name_is_shown() {
    let python = [
        ("app/api/pyproject.toml", "[project]\nname = \"api\"\ndependencies = [\n  \"core>=1\",\n]\n"),
        ("app/api/api/main.py", "from core.price import total\n\ndef run():\n    total()\n"),
        ("app/core/pyproject.toml", "[project]\nname = \"core\"\n"),
        ("app/core/core/price.py", "def total():\n    pass\n"),
    ];
    let link = |files: &[(&str, &str)]| {
        let d = data(&project(files));
        let l = part(&d, "app/api")["uses"][0].clone();
        assert_eq!(l["id"], "app/core", "{:?}", d["parts"]);
        (l["declared"].as_bool().unwrap(), l["files"].as_i64().unwrap())
    };
    assert_eq!(link(&python), (true, 1));
    let mut silent = python;
    silent[0].1 = "[project]\nname = \"api\"\ndynamic = [\"dependencies\"]\n";
    assert_eq!(link(&silent), (false, 1));
}

/// The places that use the symbol of a line, by file.
fn users(t: &Tmp, target: &str) -> Vec<String> {
    let (code, out) = q_json(&t.0, &["brief", target]);
    assert_eq!(code, 0, "{out:?}");
    let used = &out["used_by"];
    let mut all: Vec<String> = texts(&used["list"], "path").into_iter().map(str::to_owned).collect();
    all.extend(list(&used["tests"]).iter().map(|x| x.as_str().unwrap().to_owned()));
    all.sort();
    all.dedup();
    all
}

#[test]
fn a_module_of_tests_takes_no_name_from_a_package() {
    let asks = "[dependencies]\nrouter = { path = \"../http-router\" }\n";
    let (app, web) = (format!("[package]\nname = \"app\"\n{asks}"), format!("[package]\nname = \"web\"\n{asks}"));
    let t = project(&[
        ("crates/app/Cargo.toml", &app),
        ("crates/app/src/lib.rs", "pub mod router;\n"),
        ("crates/app/src/router/mod.rs", "pub fn m() {}\n#[cfg(test)]\nmod tests;\n"),
        ("crates/app/src/router/tests/deep.rs", "use crate::router::m;\n\n#[test]\nfn x() {\n    m();\n}\n"),
        ("crates/web/Cargo.toml", &web),
        ("crates/web/src/lib.rs", "use router::price::total;\n\npub fn a() {\n    total(1);\n}\n"),
        ("crates/http-router/Cargo.toml", "[package]\nname = \"router\"\n"),
        ("crates/http-router/src/lib.rs", "pub mod price;\n"),
        ("crates/http-router/src/price.rs", "pub fn total(n: u32) -> u32 {\n    n\n}\n"),
    ]);
    assert_eq!(users(&t, "crates/http-router/src/price.rs:1"), ["crates/web/src/lib.rs"]);
    assert_eq!(users(&t, "crates/app/src/router/mod.rs:1"), ["crates/app/src/router/tests/deep.rs"]);
    assert_eq!(texts(&part(&data(&t), "crates/web")["uses"], "id"), ["crates/http-router"]);
}

#[test]
fn a_folder_of_tests_with_a_main_file_is_a_program_of_its_own() {
    let t = project(&[
        ("crates/app/Cargo.toml", "[package]\nname = \"app\"\n"),
        ("crates/app/src/lib.rs", "pub mod map;\n"),
        ("crates/app/src/map.rs", "pub fn run() {\n    crate::map::go();\n}\n\npub fn go() {}\n\n#[cfg(test)]\nmod tests;\n"),
        ("crates/app/src/map/tests.rs", "fn put() {}\n\nfn go() {}\n\n#[test]\nfn x() {\n    put();\n    go();\n}\n"),
        ("crates/app/tests/engine/main.rs", "mod one;\nmod support;\n"),
        ("crates/app/tests/engine/support.rs", "pub fn put() {}\n"),
        ("crates/app/tests/engine/one.rs", "use crate::support::put;\n\n#[test]\nfn a() {\n    put();\n}\n"),
    ]);
    assert_eq!(users(&t, "crates/app/tests/engine/support.rs:1"), ["crates/app/tests/engine/one.rs"]);
    assert_eq!(users(&t, "crates/app/src/map/tests.rs:1"), ["crates/app/src/map/tests.rs"]);
}

#[test]
fn a_use_that_is_only_a_guess_says_so() {
    // C# was never measured against a compiler: every answer is a guess
    let user = |n: usize| (format!("app/Shop/F{n}.cs"), format!("class F{n} {{\n    void Go() {{\n        Store.AppendRow({n});\n    }}\n}}\n"));
    let more: Vec<(String, String)> = (0..4).map(user).collect();
    let mut files = vec![("app/Data/Store.cs", "class Store {\n    public static void AppendRow(int a) {\n    }\n}\n"), ("app/Data/A.cs", "class A {\n}\n"), ("app/Data/B.cs", "class B {\n}\n")];
    files.extend(more.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    let data = data(&project(&files));
    let used = list(&part(&data, "app/Data")["used"]);
    assert_eq!((&used[0]["path"], &used[0]["files"], &used[0]["sure"]), (&Value::from("app/Data/Store.cs"), &Value::from(4), &Value::Bool(false)), "{used:?}");
}

const WRITTEN: &str = r#"{"title": "The shop", "intro": "",
 "parts": {"crates/core": {"name": "Core", "summary": "Counts."}, "crates/old": {"summary": "Gone."}},
 "flows": [{"title": "Buy", "steps": [
   {"title": "Sum", "text": "Adds.", "file": "crates/core/src/price.rs", "symbol": "total"},
   {"title": "Pay", "file": "crates/web/src/cart.rs", "symbol": "pay"},
   {"title": "Think"}]}],
 "route": [{"file": "docs/README.md", "why": "First"}, {"file": "docs/none.md", "why": "Gone"}]}"#;

#[test]
fn written_texts_are_used_and_checked_against_the_project() {
    let t = project(FILES);
    put(&t.0, ".qkb/overview.json", WRITTEN);
    let (code, out) = q_json(&t.0, &["overview"]);
    assert_eq!(code, 0);
    let problems: Vec<&str> = list(&out["problems"]).iter().map(|p| p.as_str().unwrap()).collect();
    assert_eq!(problems, ["flows[0].steps[1]: pay in crates/web/src/cart.rs is not there", "route[1]: docs/none.md is not there", "parts.crates/old: no part has this folder now"]);
    let data = pyjson::loads(&get(&t.0, ".qkb/exports/overview.json")).unwrap();
    assert_eq!((&data["title"], &part(&data, "crates/core")["name"], &part(&data, "crates/core")["about"]), (&Value::from("The shop"), &Value::from("Core"), &Value::from("Counts.")));
    let steps = list(&data["flows"][0]["steps"]);
    assert_eq!((&steps[0]["line"], &steps[0]["part"], &steps[0]["missing"]), (&Value::from(4), &Value::from("crates/core"), &Value::Bool(false)));
    assert_eq!((&steps[1]["missing"], &steps[2]["missing"], &steps[2]["part"]), (&Value::Bool(true), &Value::Bool(false), &Value::Null));
    assert_eq!((&data["route"][0]["part"], &data["route"][1]["missing"]), (&Value::from("docs/"), &Value::Bool(true)));
}

#[test]
fn a_worksheet_adds_parts_and_keeps_what_is_written() {
    let t = project(FILES);
    put(&t.0, ".qkb/overview.json", WRITTEN);
    let (code, out) = q_json(&t.0, &["overview", "--worksheet"]);
    assert_eq!((code, &out["worksheet_added"]), (0, &Value::from(3)));
    let file = pyjson::loads(&get(&t.0, ".qkb/overview.json")).unwrap();
    let before = pyjson::loads(WRITTEN).unwrap();
    assert_eq!((&file["flows"], &file["parts"]["crates/core"]), (&before["flows"], &before["parts"]["crates/core"]));
    assert_eq!(file["parts"]["crates/web"], obj! {"name" => "", "summary" => ""});
    let text = get(&t.0, ".qkb/overview.json");
    assert_eq!(q_json(&t.0, &["overview", "--worksheet"]).1["worksheet_added"], 0);
    assert_eq!(get(&t.0, ".qkb/overview.json"), text);
    // an empty field changes nothing on the page
    assert_eq!(part(&data(&t), "crates/web")["about"], "Pages of the shop");
}

#[test]
fn a_wrong_file_of_texts_is_named_and_stays_as_it_is() {
    let t = project(FILES);
    for (text, want) in [
        ("[]", "not a JSON object"),
        ("{", "not valid JSON"),
        (r#"{"flow": []}"#, "unknown key flow"),
        (r#"{"parts": {"crates/core": {"sumary": "x"}}}"#, "unknown key parts.crates/core.sumary"),
        (r#"{"flows": [{"steps": [{"title": 5}]}]}"#, "flows[0].steps[0].title must be a text"),
        (r#"{"route": {"file": "x"}}"#, "route must be a list"),
    ] {
        put(&t.0, ".qkb/overview.json", text);
        for args in [&["overview"][..], &["overview", "--worksheet"]] {
            let (code, out) = q_json(&t.0, args);
            assert_eq!(code, 2, "{text}");
            assert!(out["error"].as_str().unwrap().contains(want), "{text}: {out:?}");
        }
    }
    assert!(!t.0.join(".qkb/exports/overview.html").exists());
}

/// The JSON inside `<script type="application/json" id="...">`.
fn block(html: &str, id: &str) -> Value {
    let (_, rest) = html.split_once(&format!("<script type=\"application/json\" id=\"{id}\">")).unwrap();
    pyjson::loads(rest.split_once("</script>").unwrap().0).unwrap()
}

#[test]
fn the_page_is_closed_to_the_outside_and_holds_every_text_it_asks_for() {
    let t = project(FILES);
    assert_eq!(data(&t)["counts"]["pages"], 2);
    let html = get(&t.0, ".qkb/exports/overview.html");
    for part in ["connect-src 'none'", "<meta name=\"darkreader-lock\">", "color-scheme: only light", "color-scheme: only dark", "value=\"auto\""] {
        assert!(html.contains(part), "{part}");
    }
    // the colours and sizes are those of q-design
    let tokens = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../plugins/q-design/skills/web/tokens/design-tokens.css")).unwrap();
    let css = html.split_once("<style>").unwrap().1.split_once("</style>").unwrap().0;
    for own in css.split([';', '{', '}']).map(str::trim).filter(|d| d.starts_with("--q-")) {
        assert!(tokens.contains(&format!("{own};")), "{own}");
    }
    assert_eq!(html.matches("</script>").count(), html.matches("<script").count());
    for left in ["{{", "__THEME__", "__BASE__", "__SWITCH__", "__TEXTS__", "__DATA__", "innerHTML", "http://", "https://"] {
        assert!(!html.replace("http://www.w3.org/2000/svg", "").contains(left), "{left}");
    }
    // no path of this machine
    assert!(!html.contains(&*t.0.to_string_lossy()));
    assert_eq!(part(&block(&html, "data"), "docs/")["main"][1]["title"], "Price </script><b>");
    // every `t('key')` has a text, in all three languages
    let script = html.rsplit_once("<script>").unwrap().1;
    let alone = |at: usize| !script[..at].ends_with(|c: char| c.is_ascii_alphanumeric());
    let keys: Vec<&str> = script.match_indices("t('").filter(|(at, _)| alone(*at)).filter_map(|(at, _)| script[at + 3..].split_once('\'')).map(|x| x.0).collect();
    assert!(keys.len() > 20, "{keys:?}");
    for lang in ["vi", "en", "ja"] {
        put(&t.0, "kb.config.json", format!("{{\"language\": \"{lang}\"}}"));
        data(&t);
        let html = get(&t.0, ".qkb/exports/overview.html");
        assert!(html.contains(&format!("<html lang=\"{lang}\"")));
        let texts = block(&html, "texts");
        for key in &keys {
            assert!(texts[*key].is_string(), "{lang}: {key}");
        }
        // and every text is used, so the three tables have the same keys
        let template = include_str!("../../src/data/overview.html").to_owned() + include_str!("../../src/data/page/switch.html");
        for key in texts.as_object().unwrap().keys() {
            // `files.1` and `files.n` are asked for as `files`
            let key = key.strip_suffix(".1").or_else(|| key.strip_suffix(".n")).unwrap_or(key);
            assert!(template.contains(&format!("'{key}'")) || template.contains(&format!("{{{{{key}}}}}")), "{lang}: {key} is not used");
        }
        let first = pyjson::loads(include_str!("../../src/data/overview/vi.json")).unwrap();
        assert_eq!(texts.as_object().unwrap().len(), first.as_object().unwrap().len(), "{lang}");
    }
}

#[test]
fn the_text_form_is_short_and_says_what_to_do_next() {
    let t = project(FILES);
    let (code, text, _) = q(&t.0, &["overview"]);
    assert_eq!(code, 0);
    assert!(text.starts_with("overview (beta): .qkb/exports/overview.html"), "{text}");
    assert!(text.contains("next: qkb overview --worksheet") && text.lines().count() <= 40, "{text}");
    put(&t.0, "crates/core/src/price.rs", "pub fn total(n: u32) -> u32 {\n    n + 1\n}\n");
    let (_, text, _) = q(&t.0, &["overview"]);
    assert!(text.contains("1 file(s) changed after indexing") && text.contains("next: qkb update"), "{text}");
    // a new file is no changed file: only its folder tells
    update(&t);
    std::thread::sleep(std::time::Duration::from_millis(20));
    put(&t.0, "crates/core/src/more.rs", "pub fn more() {}\n");
    let (_, text, _) = q(&t.0, &["overview"]);
    assert!(text.contains("1 folder(s) changed after indexing") && text.contains("next: qkb update"), "{text}");
}
