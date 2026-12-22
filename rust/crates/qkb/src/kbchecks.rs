//! Port of plugins/q-kb/engine/scripts/kbchecks.py @a6fd96a5ac54 (RS-09).
//!
//! KB structure checks of `verify`, reported as warnings, never as errors.
//! - unlisted: a Markdown page that the README.md of its folder (else its INDEX.md) does not name.
//! - duplicate_id: one ID defined (ISSUE / IDENTIFIER node) in more than one file.
//! - undeclared_id_prefix: a definition line (list item, table row, heading) starts with an ID-shaped word (`ABC-12`,
//!   `KB-REQ-2026-1`) that no `issue_id_patterns` / `id_patterns` entry matches; one warning per prefix.
//! - secret_like: a line that seems to hold a password, key or token (path and line, never the value).
//! - review_overdue: a page whose frontmatter `review_by` is a day in the past.
//! - glossary_empty: a glossary file without a table whose column names are known.
//! - glossary_column: a column of a glossary file that names a language in a way that is not configured (`JP`).
//! - frontmatter: a page whose frontmatter `type` is a key of `page_frontmatter` lacks one of the keys listed for it.

use crate::context::metadata;
use crate::core::{Res, Row, Store, int, owned, relative, s, texts};
use crate::reports::first;
use crate::{idlinks, retrieval, rx, secrets};
use qlib::obj;
use qlib::pyjson::Value;
use qlib::re::StaticRe;
use qlib::re_static;
use qlib::time::Clock;
use qlib::text::{casefold, splitlines, strip};
use rusqlite::params;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

re_static!(ID_WORD, r"([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*-\d+)(?![\w-])");
re_static!(PREFIX, r"^([A-Z][A-Z0-9-]*?)(?=-\d)");
re_static!(DAY, r"^\d{4}-\d\d-\d\d$"); // T-2: no line end in a frontmatter value
re_static!(FENCE, r"^\s{0,3}(```|~~~)");
const LISTING: [&str; 2] = ["README.md", "INDEX.md"];

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 4] {
    [&DAY, &ID_WORD, &PREFIX, &FENCE]
}

/// Indexed Markdown pages, by path.
fn pages(store: &Store) -> Res<Vec<String>> {
    let rows = store.rows("SELECT path FROM files WHERE category='markdown' ORDER BY path", params![])?;
    Ok(rows.iter().map(|r| owned(r, "path")).filter(|p| p.to_lowercase().ends_with(".md")).collect())
}

fn text(store: &Store, path: &str) -> Option<String> {
    store.scope.read(path).ok().map(|r| r.0)
}

fn unlisted(store: &Store) -> Res<Vec<Value>> {
    let mut folders: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for path in pages(store)? {
        let names = folders.entry(rx::dirname(&path).to_owned()).or_default();
        names.insert(rx::basename(&path).to_owned(), path);
    }
    let mut out = Vec::new();
    for names in folders.values() {
        let Some((listing, page)) = LISTING.iter().find_map(|n| names.get_key_value(*n)) else { continue };
        let listed = casefold(&text(store, page).unwrap_or_default());
        for (name, path) in names {
            if !LISTING.contains(&name.as_str()) && !listed.contains(&casefold(name)) {
                let detail = format!("not named in {listing}");
                out.push(obj! {"check" => "unlisted", "path" => path.as_str(), "detail" => detail});
            }
        }
    }
    Ok(out)
}

fn duplicate_ids(store: &Store) -> Res<Vec<Value>> {
    let sql = "SELECT label, path, start FROM nodes WHERE type IN ('ISSUE','IDENTIFIER') ORDER BY label, path, start";
    let rows = store.rows(sql, [])?;
    let mut seen: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for r in &rows {
        seen.entry(s(r, "label")).or_default().push(r);
    }
    let mut out = Vec::new();
    for (label, places) in seen {
        let files = places.iter().map(|r| s(r, "path")).collect::<BTreeSet<_>>().len();
        if files > 1 {
            let place = |r: &&Row| format!("{}:{}", s(r, "path"), int(r, "start").unwrap_or(0));
            let shown: Vec<String> = places.iter().take(5).map(place).collect();
            let detail = format!("defined in {files} files: {}", shown.join(", "));
            out.push(obj! {"check" => "duplicate_id", "id" => label, "path" => shown.first().cloned(), "detail" => detail});
        }
    }
    Ok(out)
}

fn undeclared_prefixes(store: &Store) -> Res<Vec<Value>> {
    let compiled = idlinks::compile_patterns(&store.cfg)?;
    let declared = |word: &str| compiled.iter().any(|(_, re)| re.match_start(word).is_some_and(|m| m.group_str(1) == word));
    let mut found: BTreeMap<String, (usize, String, String)> = BTreeMap::new();
    for path in pages(store)? {
        let Some(text) = text(store, &path) else { continue };
        let mut fenced = false;
        for (i, line) in splitlines(&text, false).into_iter().enumerate() {
            if rx::hit(&FENCE, line) {
                fenced = !fenced;
                continue;
            }
            let word = if fenced { None } else { idlinks::item_text(line).and_then(|rest| rx::start(&ID_WORD, rest)) };
            let Some(word) = word.map(|m| m.group_str(1)).filter(|w| !declared(w)) else { continue };
            if let Some(prefix) = rx::start(&PREFIX, word) {
                let new = || (0, format!("{path}:{}", i + 1), path.clone());
                found.entry(prefix.group_str(1).to_owned()).or_insert_with(new).0 += 1;
            }
        }
    }
    let warning = |(prefix, (n, first, path)): (String, (usize, String, String))| {
        let detail = format!("{n} definition line(s) start with {prefix}-…, no ID pattern declares it (first: {first})");
        obj! {"check" => "undeclared_id_prefix", "prefix" => prefix, "path" => path, "detail" => detail}
    };
    Ok(found.into_iter().map(warning).collect())
}

fn frontmatter(store: &Store) -> Res<Vec<Value>> {
    let mut out = Vec::new();
    let Some(rules) = store.cfg.get("page_frontmatter").and_then(Value::as_object).filter(|r| !r.is_empty()) else {
        return Ok(out);
    };
    for row in store.rows("SELECT path, metadata FROM files WHERE category='markdown' ORDER BY path", [])? {
        let meta = metadata(&row);
        let kind = s(&meta, "type");
        let Some(keys) = rules.get(kind) else { continue };
        let lacks = |k: &&str| match meta.get(*k) {
            None | Some(Value::Null) => true,
            Some(Value::String(t)) => t.is_empty(),
            Some(Value::Array(a)) => a.is_empty(),
            Some(_) => false,
        };
        let missing: Vec<&str> = texts(keys).into_iter().filter(lacks).collect();
        if !missing.is_empty() {
            let detail = format!("type {kind} lacks: {}", missing.join(", "));
            out.push(obj! {"check" => "frontmatter", "path" => s(&row, "path"), "detail" => detail});
        }
    }
    Ok(out)
}

fn secret_like(store: &Store) -> Res<Vec<Value>> {
    let mut out = Vec::new();
    for row in store.rows("SELECT path FROM files ORDER BY path", [])? {
        let path = s(&row, "path");
        let text = store.scope.load(path).ok().and_then(|source| source.text).unwrap_or_default();
        for line in secrets::mask(&text).1 {
            let detail = "looks like a password, key or token; the value is not shown";
            out.push(obj! {"check" => "secret_like", "path" => path, "line" => line, "detail" => detail});
        }
    }
    Ok(out)
}

/// Pages to look at again since their `review_by` day; `today` = `YYYY-MM-DD`.
pub fn overdue(store: &Store, today: &str) -> Res<Vec<Value>> {
    let mut out = Vec::new();
    for row in store.rows("SELECT path, metadata FROM files WHERE category='markdown' ORDER BY path", [])? {
        let meta = metadata(&row);
        let day = strip(s(&meta, "review_by"));
        if rx::hit(&DAY, day) && day < today {
            let detail = format!("review_by {day} is past");
            out.push(obj! {"check" => "review_overdue", "path" => s(&row, "path"), "detail" => detail});
        }
    }
    Ok(out)
}

fn glossary(store: &Store) -> Res<Vec<Value>> {
    let gaps = retrieval::glossary_gaps(store)?;
    let detail = "no term read: the table needs two column names listed in glossary_columns";
    let empty = |p: &PathBuf| obj! {"check" => "glossary_empty", "path" => relative(p, &store.root), "detail" => detail};
    let mut out: Vec<Value> = gaps.empty.iter().map(empty).collect();
    for (path, line, name) in &gaps.columns {
        let detail = format!("column \"{name}\" is not read: name it en, ja or vi, or add the name to glossary_columns");
        out.push(obj! {"check" => "glossary_column", "path" => relative(path, &store.root), "line" => *line, "detail" => detail});
    }
    Ok(out)
}

/// `{"warnings": [...] (at most top), "warning_count": n, "warning_checks": {check: n}}`.
pub fn structure_warnings(store: &Store, top: usize) -> Res<Row> {
    let mut items = unlisted(store)?;
    items.extend(duplicate_ids(store)?);
    items.extend(undeclared_prefixes(store)?);
    items.extend(frontmatter(store)?);
    items.extend(secret_like(store)?);
    items.extend(overdue(store, &Clock::system().today_iso())?);
    items.extend(glossary(store)?);
    let mut checks = Row::new();
    for item in &items {
        let check = item.get("check").and_then(Value::as_str).unwrap_or("");
        checks.insert(check.to_owned(), Value::from(int(&checks, check).unwrap_or(0) + 1));
    }
    let mut out = Row::new();
    out.insert("warnings".into(), Value::from(first(&items, top)));
    out.insert("warning_count".into(), Value::from(items.len()));
    out.insert("warning_checks".into(), Value::Object(checks));
    Ok(out)
}
