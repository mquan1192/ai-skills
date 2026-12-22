//! Port of plugins/q-kb/engine/scripts/reports.py @231bb6ccd046 (RS-09).
//!
//! Read-only reports on the index store, used by `verify --links`, `status` and `hubs`. Item lists are capped by `top`.

use crate::codelinks::{is_code_path, line_state};
use crate::core::{Res, Row, Store, int, line_no, owned, s, strs, val};
use crate::context::metadata;
use crate::rx::{bare, basename};
use qlib::obj;
use qlib::pyjson::{Map, Value};
use qlib::text::{lstrip, splitlines};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const COVERAGE: [&str; 3] = ["FULL", "PARTIAL", "FILE_ONLY"];
const LISTING_PAGES: [&str; 2] = ["readme.md", "index.md"];

/// A counter as a JSON object, by key.
pub fn counts(c: &BTreeMap<String, usize>) -> Value {
    Value::Object(c.iter().map(|(k, n)| (k.clone(), Value::from(*n))).collect())
}

/// Add one.
pub fn count(c: &mut BTreeMap<String, usize>, key: &str) {
    *c.entry(key.to_owned()).or_insert(0) += 1;
}

/// The first `top` items.
pub fn first(items: &[Value], top: usize) -> Vec<Value> {
    items.iter().take(top).cloned().collect()
}

/// `text`, or `default` when it is empty.
fn or<'a>(text: &'a str, default: &'a str) -> &'a str {
    if text.is_empty() { default } else { text }
}

/// Path part of a written reference: without `#anchor` and `:line`.
fn written_path(written: &str) -> &str {
    let w = written.split('#').next().unwrap_or("");
    match w.rsplit_once(':') {
        Some((head, tail)) => {
            let line = |c: char| c.is_ascii_digit() || "-, ".contains(c);
            if tail.contains(|c: char| c.is_ascii_digit()) && tail.chars().all(line) { head } else { w }
        }
        None => w,
    }
}

pub fn parser_coverage(store: &Store) -> Res<Value> {
    let mut languages: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for row in store.rows("SELECT metadata FROM files WHERE category='code'", [])? {
        let meta = metadata(&row);
        let entry = languages.entry(or(s(&meta, "language"), "other").to_owned()).or_insert_with(|| {
            ["files"].iter().chain(&COVERAGE).map(|k| ((*k).to_owned(), Value::from(0))).collect()
        });
        for key in ["files"].iter().chain(COVERAGE.iter().filter(|c| **c == s(&meta, "coverage"))) {
            let n = int(entry, key).unwrap_or(0) + 1;
            entry.insert((*key).to_owned(), Value::from(n));
        }
    }
    let symbols = store.row("SELECT COUNT(*) AS n FROM nodes WHERE type='CODE_SYMBOL'", [])?.map_or(Value::Null, |r| val(&r, "n"));
    let languages: Map<String, Value> = languages.into_iter().map(|(k, v)| (k, Value::Object(v))).collect();
    Ok(obj! {"languages" => languages, "symbols" => symbols})
}

/// KB -> code references (REFERENCES to a code file) and the state of their line spans.
pub fn code_link_report(store: &Store, top: usize) -> Res<Value> {
    let files = store.rows("SELECT path FROM files WHERE category='code'", [])?;
    let files: HashSet<&str> = files.iter().map(|r| s(r, "path")).collect();
    let sql = "SELECT id, path, start, written, target_path, anchor, resolution FROM refs \
               WHERE relation='REFERENCES' ORDER BY path, start";
    let mut refs = store.rows(sql, [])?;
    refs.retain(|r| files.contains(s(r, "target_path")) || is_code_path(written_path(s(r, "written"))));
    let mut by_resolution = BTreeMap::new();
    for r in &refs {
        count(&mut by_resolution, or(s(r, "resolution"), "same_file"));
    }
    let mut spans: HashMap<String, Row> = HashMap::new();
    if store.row("SELECT name FROM sqlite_master WHERE type='table' AND name='code_spans'", [])?.is_some() {
        for span in store.rows("SELECT ref_id, target_path, start, \"end\", target_hash FROM code_spans", [])? {
            spans.insert(owned(&span, "ref_id"), span);
        }
    }
    let mut cache: HashMap<String, Option<(i64, String)>> = HashMap::new();
    let (mut states, mut items, mut with_lines) = (BTreeMap::new(), Vec::new(), 0usize);
    // Line spans are stored as anchor "L<start>[-<end>]"; anchor "L" = code reference without a line.
    for r in refs.iter().filter(|r| s(r, "anchor").strip_prefix('L').is_some_and(|a| a.starts_with(|c: char| c.is_ascii_digit()))) {
        with_lines += 1;
        let state = match spans.get(s(r, "id")) {
            None => "UNRESOLVED",
            Some(span) => {
                let current = cache.entry(owned(span, "target_path")).or_insert_with_key(|path| {
                    store.scope.read(path).ok().map(|(text, hash, _)| (line_no(splitlines(&text, false).len()), hash))
                });
                match current {
                    None => "MISSING",
                    Some((n, _)) if line_state(*n, int(span, "start"), int(span, "end")) != "OK" => "LINE_OUT_OF_RANGE",
                    Some((_, hash)) if hash != s(span, "target_hash") => "STALE",
                    Some(_) => "CURRENT",
                }
            }
        };
        count(&mut states, state);
        if state != "CURRENT" {
            items.push(obj! {"path" => val(r, "path"), "line" => val(r, "start"), "written" => val(r, "written"), "state" => state});
        }
    }
    let n = |state: &str| states.get(state).copied().unwrap_or(0);
    Ok(obj! {"total" => refs.len(), "by_resolution" => counts(&by_resolution), "with_lines" => with_lines,
        "lines_current" => n("CURRENT"), "lines_stale" => n("STALE"), "lines_out_of_range" => n("LINE_OUT_OF_RANGE"),
        "missing" => n("MISSING"), "lines_unresolved" => n("UNRESOLVED"), "items" => first(&items, top),
        "items_total" => items.len()})
}

/// C++ `#include` sites (one site = one directive; the index keeps one row per candidate path). resolved = an IMPORTS edge
/// exists for that file and line.
pub fn include_report(store: &Store, top: usize) -> Res<Value> {
    let place = |r: &Row| (owned(r, "path"), int(r, "start"));
    let linked = store.rows("SELECT path, start FROM edges WHERE relation='IMPORTS'", [])?;
    let linked: HashSet<_> = linked.iter().map(place).collect();
    let mut seen = HashSet::new();
    let mut unresolved = Vec::new();
    for r in store.rows("SELECT path, start, written, evidence FROM refs WHERE relation='IMPORTS' ORDER BY path, start", [])? {
        let key = place(&r);
        if !lstrip(s(&r, "evidence")).starts_with("#include") || seen.contains(&key) {
            continue;
        }
        if !linked.contains(&key) {
            unresolved.push(obj! {"path" => val(&r, "path"), "line" => val(&r, "start"), "written" => val(&r, "written")});
        }
        seen.insert(key);
    }
    Ok(obj! {"sites" => seen.len(), "resolved" => seen.len() - unresolved.len(), "unresolved" => unresolved.len(),
             "unresolved_items" => first(&unresolved, top)})
}

/// Issue IDs: defined nodes, AFFECTS / MENTIONS edges, IDs mentioned but never defined.
pub fn issue_report(store: &Store, top: usize) -> Res<Value> {
    let nodes = store.rows("SELECT label, metadata FROM nodes WHERE type='ISSUE'", [])?;
    let others = store.rows("SELECT label, metadata FROM nodes WHERE type='IDENTIFIER'", [])?;
    let defined: HashSet<&str> = nodes.iter().chain(&others).map(|n| s(n, "label")).collect();
    let (mut by_status, mut by_kind, mut edges) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for n in &nodes {
        count(&mut by_status, or(s(&metadata(n), "status"), "UNKNOWN"));
    }
    for n in &others {
        count(&mut by_kind, or(s(&metadata(n), "kind"), "id"));
    }
    for r in store.rows("SELECT relation FROM edges WHERE relation IN ('AFFECTS','MENTIONS')", [])? {
        count(&mut edges, s(&r, "relation"));
    }
    let mut undefined: Vec<(String, usize, Row)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for r in store.rows("SELECT path, start, written FROM refs WHERE relation='MENTIONS' ORDER BY path, start", [])? {
        let key = owned(&r, "written");
        if key.is_empty() || defined.contains(key.as_str()) {
            continue;
        }
        let at = *index.entry(key.clone()).or_insert(undefined.len());
        match undefined.get_mut(at) {
            Some(entry) => entry.1 += 1,
            None => undefined.push((key, 1, r)),
        }
    }
    let item = |(id, n, r): &(String, usize, Row)| {
        obj! {"id" => id.as_str(), "mentions" => *n, "path" => val(r, "path"), "line" => val(r, "start")}
    };
    let items: Vec<Value> = undefined.iter().take(top).map(item).collect();
    let n = |relation: &str| edges.get(relation).copied().unwrap_or(0);
    Ok(obj! {"issues" => nodes.len(), "other_ids" => counts(&by_kind), "by_status" => counts(&by_status),
             "affects" => n("AFFECTS"), "mentions" => n("MENTIONS"),
             "undefined_ids" => obj! {"count" => undefined.len(), "items" => items}})
}

/// `hubs`: hub pages (most other pages link to them) and orphan pages (no other page links to them). Counts are distinct
/// linking files over current REFERENCES edges between indexed Markdown pages. README.md / INDEX.md pages and glossary
/// pages are not ranked as hubs, and a link from a README / INDEX page does not count towards a hub; it does make a page
/// reachable. History pages and README / INDEX pages are never reported as orphans. `project` limits the pages reported,
/// not the links counted.
pub fn hub_report(store: &Store, top: usize, project: Option<&str>) -> Res<Value> {
    let rows = store.rows("SELECT path, metadata FROM files WHERE category='markdown'", [])?;
    let pages = rows.iter().filter(|r| s(r, "path").to_lowercase().ends_with(".md"));
    let files: BTreeMap<&str, Map<String, Value>> = pages.map(|r| (s(r, "path"), metadata(r))).collect();
    let glossary: Vec<String> = strs(&store.cfg, "glossary_paths").into_iter().map(bare).collect();
    let listing = |p: &str| LISTING_PAGES.contains(&basename(p).to_lowercase().as_str());
    let is_glossary = |p: &str| {
        let below = |g: &String| p.strip_prefix(g.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
        basename(p).to_lowercase().contains("glossary") || glossary.iter().any(below)
    };
    let links = store.rows(
        "SELECT e.path AS src, n.path AS dst FROM edges e JOIN nodes n ON n.id = e.target \
         WHERE e.relation='REFERENCES' AND e.state='CURRENT'",
        [],
    )?;
    type Links<'a> = HashMap<&'a str, BTreeSet<&'a str>>;
    let (mut inbound, mut ranked, mut outbound): (Links<'_>, Links<'_>, Links<'_>) = Default::default();
    for (src, dst) in links.iter().map(|r| (s(r, "src"), s(r, "dst"))) {
        if src == dst || !files.contains_key(src) || !files.contains_key(dst) {
            continue;
        }
        inbound.entry(dst).or_default().insert(src);
        outbound.entry(src).or_default().insert(dst);
        if !listing(src) {
            ranked.entry(dst).or_default().insert(src);
        }
    }
    let n = |links: &Links<'_>, p: &str| links.get(p).map_or(0, BTreeSet::len);
    let pages: Vec<&str> = files.keys().copied().filter(|p| store.scope.in_project(p, project)).collect();
    let mut hubs: Vec<(usize, usize, &str)> = Vec::new();
    for p in pages.iter().filter(|p| n(&ranked, p) > 0 && !listing(p) && !is_glossary(p)) {
        hubs.push((n(&ranked, p), n(&outbound, p), p));
    }
    hubs.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(b.2)));
    let history = |p: &str| files.get(p).and_then(|m| m.get("qkb_history")).is_some_and(qlib::pyjson::truthy);
    let orphans: Vec<&str> = pages.iter().copied().filter(|p| n(&inbound, p) == 0 && !listing(p) && !history(p)).collect();
    let hub = |(i, o, p): &(usize, usize, &str)| obj! {"path" => *p, "inbound" => *i, "outbound" => *o};
    let mut out = Map::new();
    if let Some(p) = project {
        out.insert("project".into(), Value::from(p));
    }
    out.insert("pages".into(), Value::from(pages.len()));
    out.insert("hub_count".into(), Value::from(hubs.len()));
    out.insert("hubs".into(), Value::from(hubs.iter().take(top).map(hub).collect::<Vec<_>>()));
    out.insert("orphan_count".into(), Value::from(orphans.len()));
    out.insert("orphans".into(), Value::from(orphans.iter().take(top).copied().collect::<Vec<_>>()));
    let note = "hub = linked from the most other pages (README / INDEX links and glossary pages left out of the ranking); \
                orphan = no other page links to it: add it to its folder README / INDEX or link it from a related page";
    out.insert("note".into(), Value::from(note));
    Ok(Value::Object(out))
}
