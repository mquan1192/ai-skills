//! What the KB says about a piece of code: sections that cite its lines or its file, issues that affect it, and sections
//! that name it. Decisions come first, replaced ones last, always with their state.

use crate::context::metadata;
use crate::core::{Res, Row, Store, int, owned, s, val};
use crate::ident;
use crate::retrieval::fts_phrase;
use crate::rx::{self, is_word};
use qlib::obj;
use qlib::pyjson::truthy;
use qlib::re::{StaticRe, flags};
use qlib::re_static;
use rusqlite::params;
use std::collections::HashMap;

re_static!(RISK, qlib::kbcfg::RISK_HEADING, flags::I);

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 1] {
    [&RISK]
}

/// Lines of a code file; no lines = the whole file.
pub struct Place {
    pub path: String,
    pub lines: Vec<(i64, i64)>,
}

/// Why a section is shown, the strongest reason first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    Lines,
    Issue,
    Name,
    File,
}

impl Why {
    fn text(self) -> &'static str {
        match self {
            Why::Lines => "cites these lines",
            Why::Issue => "affects it",
            Why::Name => "names it",
            Why::File => "cites the file",
        }
    }
}

/// Sections about the code, and how many pages the KB has.
pub struct Told {
    pub list: Vec<Row>,
    pub pages: i64,
}

fn note(found: &mut HashMap<String, Why>, id: String, why: Why) {
    found.entry(id).and_modify(|w| *w = why.min(*w)).or_insert(why);
}

pub fn about(store: &Store, places: &[Place], names: &[String]) -> Res<Told> {
    let mut found: HashMap<String, Why> = HashMap::new();
    for place in places {
        let sql = "SELECT source,relation FROM edges WHERE target=? AND relation IN ('REFERENCES','AFFECTS') AND state='CURRENT'";
        for edge in store.rows(sql, params![ident!("doc", place.path.as_str())])? {
            note(&mut found, owned(&edge, "source"), if s(&edge, "relation") == "AFFECTS" { Why::Issue } else { Why::File });
        }
        let sql = "SELECT r.source AS source, c.start AS start, c.end AS end FROM code_spans c JOIN refs r ON r.id=c.ref_id WHERE c.target_path=?";
        for span in store.rows(sql, params![place.path])? {
            let (from, to) = (int(&span, "start").unwrap_or(0), int(&span, "end").unwrap_or(0));
            if place.lines.iter().any(|(a, b)| from <= *b && to >= *a) {
                note(&mut found, owned(&span, "source"), Why::Lines);
            }
        }
    }
    for name in names {
        for id in naming(store, name)? {
            note(&mut found, id, Why::Name);
        }
    }
    let mut list = Vec::new();
    for (id, why) in found {
        list.extend(present(store, &id, why)?);
    }
    let rank = |r: &Row| {
        let decision = s(r, "type") == "decision";
        let old = matches!(s(r, "status"), "replaced" | "dropped" | "superseded" | "deprecated" | "rejected") || r.get("history").is_some_and(truthy);
        let reason = [Why::Lines, Why::Issue, Why::Name, Why::File].iter().position(|w| w.text() == s(r, "why")).unwrap_or(4);
        let weight = reason * 2 + usize::from(!decision) * 3 + usize::from(!r.get("risk").is_some_and(truthy)) * 2;
        (old, weight, owned(r, "path"), int(r, "start"))
    };
    list.sort_by_cached_key(rank);
    // One line for each page and reason: the best section of it.
    let mut seen: Vec<(String, String)> = Vec::new();
    list.retain(|r| {
        let key = (owned(r, "path"), owned(r, "why"));
        let new = !seen.contains(&key) || r.get("risk").is_some_and(truthy);
        seen.push(key);
        new
    });
    let pages = store.row("SELECT count(*) AS n FROM files WHERE category='markdown'", [])?.and_then(|r| int(&r, "n")).unwrap_or(0);
    Ok(Told { list, pages })
}

/// A name that no sentence holds by accident: `parse_args`, `parseArgs`, `ParseArgs2`.
fn distinct(name: &str) -> bool {
    let humps = name.chars().zip(name.chars().skip(1)).filter(|(a, b)| (a.is_lowercase() || a.is_ascii_digit()) && b.is_uppercase()).count();
    name.len() >= 5 && (name.trim_matches('_').contains('_') || humps > 0)
}

/// Does a text name the symbol? A common word counts only when it is written as code.
fn names(text: &str, short: &str, full: &str) -> bool {
    if full != short && (text.contains(full) || text.contains(&full.replace("::", "."))) {
        return true;
    }
    rx::places(short, text).any(|at| {
        let before = text.get(..at).and_then(|t| t.chars().next_back());
        let after = text.get(at + short.len()..).unwrap_or("");
        if before.is_some_and(is_word) || after.chars().next().is_some_and(is_word) {
            return false;
        }
        let code = before == Some('`') && after.starts_with('(') || after.starts_with("()`");
        let kind = before == Some('`') && after.starts_with('`') && short.starts_with(|c: char| c.is_ascii_uppercase());
        // `open` alone may be any word; a method also needs its type
        distinct(short) || full == short && (code || kind)
    })
}

fn naming(store: &Store, full: &str) -> Res<Vec<String>> {
    let short = crate::codemap::calls::short(full);
    if short.len() < 3 || !store.has_fts {
        return Ok(Vec::new());
    }
    let sql = "SELECT s.section_id AS id, s.content AS content FROM (SELECT id FROM search_fts WHERE search_fts MATCH ? LIMIT 400) f \
               JOIN sections s ON s.id=f.id";
    let rows = store.rows(sql, params![fts_phrase(short)])?;
    Ok(rows.iter().filter(|r| names(s(r, "content"), short, full)).map(|r| owned(r, "id")).collect())
}

/// One section, page or issue as a line of the answer.
fn present(store: &Store, id: &str, why: Why) -> Res<Option<Row>> {
    let Some(node) = store.node_row(id)? else { return Ok(None) };
    let path = s(&node, "path");
    let Some(file) = store.row("SELECT metadata, category FROM files WHERE path=?", params![path])? else { return Ok(None) };
    if s(&file, "category") != "markdown" {
        return Ok(None);
    }
    let meta = metadata(&file);
    let issue = matches!(s(&node, "type"), "ISSUE" | "IDENTIFIER");
    let folder = rx::parent(path).to_lowercase();
    let kind = if issue {
        "issue"
    } else if s(&meta, "type").is_empty() && folder.split('/').any(|p| matches!(p, "decisions" | "adr" | "adrs")) {
        "decision"
    } else {
        s(&meta, "type")
    };
    let issue_state = metadata(&node);
    let status = if issue { s(&issue_state, "status") } else { s(&meta, "status") };
    let heading = s(&node, if issue { "heading" } else { "label" });
    let marked = || Ok::<bool, crate::core::KErr>(store.row("SELECT 1 AS x FROM sections WHERE section_id=? AND content LIKE '%⚠%' LIMIT 1", params![id])?.is_some());
    let risk = !issue && (rx::hit(&RISK, heading) || matches!(kind, "risk") || marked()?);
    let title = store.row("SELECT label FROM nodes WHERE id=?", params![ident!("doc", path)])?;
    Ok(Some(super::row(obj! {"id" => id, "path" => path, "start" => val(&node, "start"),
        "heading" => heading, "title" => title.map(|t| owned(&t, "label")), "type" => kind, "status" => status, "why" => why.text(),
        "risk" => risk, "history" => meta.get("qkb_history").is_some_and(truthy)})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_common_word_counts_only_as_code() {
        assert!(names("call `fold(x)` first", "fold", "fold"));
        assert!(names("call `fold()` first", "fold", "fold"));
        assert!(names("a `Store` holds it", "Store", "Store"));
        assert!(!names("the mark `open`", "open", "open"));
        assert!(!names("call `open()` first", "open", "Store::open"));
        assert!(names("see Store::open here", "open", "Store::open"));
        assert!(names("see Store.open here", "open", "Store::open"));
        assert!(!names("the shop is open today", "open", "Store::open"));
        assert!(!names("`reopen`", "open", "Store::open"));
    }

    #[test]
    fn a_distinct_name_counts_as_a_word() {
        assert!(names("then parse_args runs", "parse_args", "parse_args"));
        assert!(names("then parseArgs runs", "parseArgs", "parseArgs"));
        assert!(!names("then parse_args_all runs", "parse_args", "parse_args"));
        assert!(!distinct("Parse") && !distinct("parse") && !distinct("_main") && distinct("getUser"));
    }
}
