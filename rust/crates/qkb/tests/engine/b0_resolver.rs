//! `test_b0_resolver.py`: ordered path resolver, non-path strings, history_paths.

use crate::support::{Fixture, files, list, results};
use qkb::core::{Row, object};
use qkb::engine;
use qlib::obj;
use qlib::pyjson::{self, Value};

const TOPIC: &str = "kb/alpha/sub/topics/a.md";

const CORPUS: [(&str, &str); 11] = [
    (
        TOPIC,
        "# A\n\
         Same folder: `b.md`.\n\
         Root: `kb/alpha/sub/docs/c.md`.\n\
         Sub-project root: `docs/c.md`.\n\
         Project root: `shared/s.md`.\n\
         Bare unique: `deep.md`.\n\
         Bare ambiguous: `twin.md`.\n\
         Missing: `nothing-here.md`.\n\
         Outside index: `notes/outside.md`.\n\
         Pattern: `*.md`, placeholder `<name>.md`, prose `a b.md`.\n\
         Code: `tool.py`.\n",
    ),
    ("kb/alpha/sub/topics/b.md", "# B\n"),
    ("kb/alpha/sub/docs/c.md", "# C\n"),
    ("kb/alpha/shared/s.md", "# S\n"),
    ("kb/alpha/sub/very/deep/deep.md", "# Deep\n"),
    ("kb/alpha/sub/x/twin.md", "# Twin X\n"),
    ("kb/alpha/sub/y/twin.md", "# Twin Y\n"),
    ("kb/beta/deep.md", "# Other project's deep\n"), // same name in another project: ignored by the unique name rule
    ("kb/CHANGELOG.md", "# Changelog\n## 2026-11-17\nAdded `alpha/sub/topics/a.md` and `missing-old.md`.\n"),
    ("notes/outside.md", "# Outside\n"),
    ("src/tool.py", "def run():\n    return 1\n"),
];

fn build(history: &[&str]) -> Fixture {
    let config =
        obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"], "history_paths" => history.to_vec()};
    Fixture::of(&files(&CORPUS), &config)
}

fn target_path(f: &Fixture, edge: &Row) -> String {
    let sql = format!("SELECT path FROM nodes WHERE id='{}'", edge["target"].as_str().unwrap());
    f.rows(&sql)[0]["path"].as_str().unwrap().to_owned()
}

#[test]
fn ordered_resolution_rules() {
    let f = build(&[]);
    let (refs, edges) = (f.refs(TOPIC), f.edges());
    for (written, rule, target) in [
        ("b.md", "relative", "kb/alpha/sub/topics/b.md"),
        ("kb/alpha/sub/docs/c.md", "root", "kb/alpha/sub/docs/c.md"),
        ("docs/c.md", "ancestor", "kb/alpha/sub/docs/c.md"),
        ("shared/s.md", "ancestor", "kb/alpha/shared/s.md"),
        ("deep.md", "unique_name", "kb/alpha/sub/very/deep/deep.md"),
        ("tool.py", "source_root", "src/tool.py"),
    ] {
        let found = &refs[written];
        assert_eq!(found["resolution"], rule, "{written}");
        let here = |e: &&Row| e["relation"] == "REFERENCES" && e["path"] == TOPIC && e["start"] == found["start"];
        let edge = edges.iter().rfind(here).unwrap();
        assert_eq!(edge["state"], "CURRENT", "{written}");
        assert_eq!(target_path(&f, edge), target, "{written}");
    }
}

#[test]
fn ambiguous_is_never_guessed() {
    let f = build(&[]);
    let refs = f.refs(TOPIC);
    let found = &refs["twin.md"];
    assert_eq!(found["resolution"], "AMBIGUOUS");
    let twins = ["kb/alpha/sub/x/twin.md", "kb/alpha/sub/y/twin.md"];
    let candidates = pyjson::loads(found["candidates"].as_str().unwrap()).unwrap();
    let mut candidates: Vec<&str> = list(&candidates).iter().map(|c| c.as_str().unwrap()).collect();
    candidates.sort_unstable();
    assert_eq!(candidates, twins);
    for edge in f.edges().iter().filter(|e| e["path"] == TOPIC && e["start"] == found["start"]) {
        assert!(!twins.contains(&target_path(&f, edge).as_str()));
    }
}

/// `kb/beta/deep.md` (another project) is not a tie.
#[test]
fn unique_name_stays_inside_the_project() {
    let f = build(&[]);
    assert_eq!(f.refs(TOPIC)["deep.md"]["resolution"], "unique_name");
}

#[test]
fn not_found_and_outside_index() {
    let f = build(&[]);
    let refs = f.refs(TOPIC);
    assert_eq!(refs["nothing-here.md"]["resolution"], "NOT_FOUND");
    let outside = &refs["notes/outside.md"];
    assert_eq!(outside["resolution"], "OUTSIDE_INDEX");
    assert!(!f.edges().iter().any(|e| e["path"] == TOPIC && e["start"] == outside["start"]));
}

#[test]
fn non_path_strings_are_skipped() {
    let f = build(&[]);
    let written = f.refs(TOPIC);
    for text in ["*.md", "<name>.md", "a b.md"] {
        assert!(!written.contains_key(text), "{text}");
    }
    let row = &f.rows(&format!("SELECT metadata FROM files WHERE path='{TOPIC}'"))[0];
    assert_eq!(object(row["metadata"].as_str().unwrap())["qkb_skipped_refs"], 3);
}

#[test]
fn history_paths_searchable_without_edges_and_ranked_last() {
    let f = build(&["**/CHANGELOG.md", "CHANGELOG.md"]);
    assert!(f.refs("kb/CHANGELOG.md").is_empty());
    assert!(!f.edges().iter().any(|e| e["path"] == "kb/CHANGELOG.md" && e["relation"] == "REFERENCES"));
    let hits = f.search_with("Changelog", 5, None);
    assert!(results(&hits).iter().any(|h| h["path"] == "kb/CHANGELOG.md" && h["history"] == true));
    let mixed = f.search_with("deep", 10, None);
    let flags = results(&mixed).iter().map(|h| h.get("history").and_then(Value::as_bool).unwrap_or(false));
    assert!(flags.is_sorted()); // non-history first
}

#[test]
fn without_history_paths_changelog_links_like_2_0_0() {
    let f = build(&[]);
    let refs = f.refs("kb/CHANGELOG.md");
    assert_eq!(refs["alpha/sub/topics/a.md"]["resolution"], "relative");
    assert_eq!(refs["missing-old.md"]["resolution"], "NOT_FOUND");
}

#[test]
fn verify_links_groups_causes() {
    let f = build(&[]);
    let result = engine::verify(&f.store, true, 30).unwrap();
    let links = &result["links"];
    // Every path of the corpus stands in backticks: named, listed with file and line, and never a broken link.
    assert_eq!(links["broken"], 0);
    let named = &links["backtick_paths"];
    assert_eq!(named["by_cause"], obj! {"AMBIGUOUS" => 1, "NOT_FOUND" => 2});
    assert_eq!(links["outside_index"]["count"], 1);
    let items = list(&named["items"]);
    let item = items.iter().find(|i| i["path"] == TOPIC && i["cause"] == "NOT_FOUND").unwrap();
    assert_eq!(item["written"], "nothing-here.md");
    assert_eq!(item["line"], 8);
    assert!(result["ok"] == true && list(&result["problems"]).is_empty());
    assert!(!engine::verify(&f.store, false, 30).unwrap().contains_key("links")); // plain verify unchanged
}

/// Backticks name a file, a link promises it: only the second can be broken.
#[test]
fn only_a_link_can_be_broken() {
    let page = "# P\n\
                Each skill has a `SKILL.md`, see `tools/x.md` and `docs/a/b.md#gone`.\n\
                [`gone.md`](gone.md)\n\
                [b](b.md#gone) and `b.md#gone`\n\
                As code: `[x](never.md)` and `` `a` [y](never.md) ``.\n\
                [a `tick](lost.md) and` b\n\
                [twin](twin.md)\n\
                See [`other.md`](./other.md).\n\
                [other](lost2.md) (`lost2.md`), [z](../a/lost3.md) and `lost3.md`\n\
                \\` text [w](lost4.md) \\`\n";
    let twin = "# Twin\n";
    let corpus = [("docs/a/p.md", page), ("docs/a/b.md", "# B\n"), ("docs/a/x/twin.md", twin), ("docs/a/y/twin.md", twin)];
    let f = Fixture::of(&files(&corpus), &obj! {});
    let state = |line: i64| -> Vec<String> {
        let edges = f.edges();
        let here = edges.iter().filter(|e| e["relation"] == "REFERENCES" && e["path"] == "docs/a/p.md");
        let sql = |id: &Value| f.rows(&format!("SELECT start FROM edges WHERE id='{}'", id.as_str().unwrap()))[0]["start"].clone();
        here.filter(|e| sql(&e["id"]) == line).map(|e| e["state"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(state(2), ["CURRENT"]); // docs/a/b.md is there, its heading is not: the edge leads to the file
    assert_eq!(state(3), ["BROKEN"]); // the same path in the link text changes nothing
    assert_eq!(state(4), ["BROKEN"]);
    assert_eq!(state(5), [""; 0]); // a link shown as code is no link
    assert_eq!(state(6), [""; 0]); // nor is one that code runs across
    assert_eq!(state(7), [""; 0]);
    assert_eq!(state(8), ["BROKEN"]); // the link is written in another way than the name in backticks
    assert_eq!(state(9), ["BROKEN", "BROKEN"]);
    assert_eq!(state(10), ["BROKEN"]); // an escaped backtick opens no code

    let result = engine::verify(&f.store, true, 30).unwrap();
    assert_eq!((&result["ok"], list(&result["problems"]).len()), (&Value::Bool(false), 6));
    let links = &result["links"];
    let causes = ["AMBIGUOUS", "NOT_FOUND", "ANCHOR_NOT_FOUND"].map(|c| links["broken_by_cause"][c]["count"].as_i64().unwrap());
    assert_eq!((causes, &links["broken"]), ([1, 5, 1], &Value::from(7)));
}

/// An index from before the rule: `status` asks for one update, which removes the false edges without a changed file.
#[test]
fn false_edges_of_an_older_index_heal() {
    let f = build(&[]);
    let page = f.rows(&format!("SELECT id FROM nodes WHERE path='{TOPIC}' AND type='DOCUMENT'"))[0]["id"].clone();
    let sql = "INSERT INTO edges VALUES ('old',?,'gone','REFERENCES','EXTRACTED',?,'reference',8,8,'','h',NULL,'BROKEN','','')";
    f.store.run(sql, [page.as_str().unwrap(), TOPIC]).unwrap();
    f.store.run("DELETE FROM meta WHERE key='link_rules'", []).unwrap();
    for state in [engine::status(&f.store, false).unwrap(), engine::quick_status(&f.store).unwrap()] {
        assert_eq!((&state["state"], &state["link_rules_old"]), (&Value::from("STALE"), &Value::Bool(true)));
    }
    assert_eq!(engine::verify(&f.store, false, 30).unwrap()["ok"], false);
    assert_eq!(f.update()["modified"], 0);
    let result = engine::verify(&f.store, false, 30).unwrap();
    assert!(result["ok"] == true && !result.contains_key("link_rules_old"));
    // 4.2.0 does not know the mark: its update draws the false edges again and moves only the time.
    f.store.setmeta("last_indexed", "2026-12-30T00:00:00+00:00").unwrap();
    f.store.setmeta("text_at", "2026-12-30T00:00:00+00:00").unwrap();
    assert_eq!(engine::status(&f.store, false).unwrap()["link_rules_old"], true);
    f.store.setmeta("code_format", &qkb::code::mark("2026-12-30T00:00:00+00:00")).unwrap(); // the code tables are not the subject here
    // An older index without a lost reference is not called stale.
    f.store.run("DELETE FROM meta WHERE key='link_rules'", []).unwrap();
    f.store.run("DELETE FROM refs WHERE resolution='NOT_FOUND'", []).unwrap();
    assert_eq!(engine::status(&f.store, false).unwrap()["state"], "CURRENT");
}
