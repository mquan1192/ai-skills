//! Port of plugins/q-kb/engine/scripts/engine.py @ecc26d20aae4.
//!
//! Transactional indexing, bounded retrieval, and directed graph operations.

use crate::context::{self, metadata};
use crate::core::{
    CODE_EXT, Cfg, Edge, KErr, LookupFailed, Node, Res, Row, Store, TEXT_AT, UNREADABLE, config_text, digest, extract_code, extract_markdown, fold,
    int, is_link, json_text, link_mark, now, object, owned, s, safe_path, span, strs, texts, val,
};
use crate::retrieval::{self, mtime_ns, whole_or_float};
use crate::rx::{self, bare, push_new, slashes};
use crate::{brief, code, gist, ident, kbchecks, notes, packs, reports, secrets, semantic, sources, vectors};
use qlib::pyjson::{self, Map, Value};
use qlib::re::StaticRe;
use qlib::text::{casefold, code_lines, len, py_str_f64, slice, splitlines, strip};
use qlib::{diff, num, obj, re_static};
use rusqlite::params;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::time::Instant;

const DEPENDENCIES: [&str; 6] = ["DEPENDS_ON", "CALLS", "IMPORTS", "USES", "REQUIRES", "IMPLEMENTS"];
const RESOLVED_RULES: [&str; 6] = ["relative", "root", "ancestor", "source_root", "unique_name", "unique_code_name"];
const DATABASE: &str = crate::core::INDEX;
const NO_FTS: &str = "FTS5 unavailable or disabled: normalized local search may be slower";
const SLOW: &str = "FTS5 disabled/unavailable; local fallback may be slower";
/// Settings that only steer a report: they never change what is indexed, so they stay out of the configuration hash.
/// Without this, a key added by a new version would mark every index STALE and read every file again.
pub const REPORT_ONLY: [&str; 1] = ["page_frontmatter"];
const CANDIDATES: usize = 10;
/// Code symbols beside the results of a search.
const CODE_HITS: usize = 5;

// KB -> code reference: "L", "L12", "L12-30". T-2: an anchor holds no line end.
re_static!(CODE_ANCHOR, r"^L(?:(\d+)(?:-(\d+))?)?$");
re_static!(TERM, r"[\w./-]+");
re_static!(WORD, r"\w+");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 3] {
    [&CODE_ANCHOR, &TERM, &WORD]
}

/// `path == tail or path.endswith("/" + tail)`, without case; `tail` is case-folded.
fn path_tail(path: &str, tail: &str) -> bool {
    let path = casefold(path);
    path.strip_suffix(tail).is_some_and(|head| head.is_empty() || head.ends_with('/'))
}

fn is_file_node(node: &Row) -> bool {
    matches!(s(node, "type"), "DOCUMENT" | "CODE_FILE")
}

// ---------------------------------------------------------------- resolver

/// Where a written reference leads: the file, the rule that found it, the files to choose from.
struct Resolution {
    target: Option<String>,
    rule: &'static str,
    candidates: Vec<String>,
}

/// Ordered path resolver. A candidate counts only when it is a file of the index: relative to the page, from the root,
/// from the ancestors up to the knowledge root, from the source roots; last, a unique file name inside the same project
/// (files without a project only among themselves). Several equal names -> AMBIGUOUS (no edge); nothing is guessed.
struct Resolver<'a> {
    store: &'a Store,
    files: HashSet<String>,
    roots: Vec<String>,
    exists: HashMap<String, bool>,
    by_name: HashMap<String, Vec<String>>,
}

impl<'a> Resolver<'a> {
    fn new(store: &'a Store) -> Res<Resolver<'a>> {
        let mut paths: Vec<String> = store.rows("SELECT path FROM files", [])?.iter().map(|r| owned(r, "path")).collect();
        paths.sort();
        let mut by_name: HashMap<String, Vec<String>> = HashMap::new();
        for f in &paths {
            by_name.entry(casefold(rx::name(f))).or_default().push(f.clone());
        }
        let roots = strs(&store.cfg, "knowledge_paths").into_iter().map(bare).collect();
        Ok(Resolver { store, files: paths.into_iter().collect(), roots, exists: HashMap::new(), by_name })
    }

    fn norm(base: &str, written: &str) -> Option<String> {
        let joined = if base.is_empty() || base == "." || written.starts_with('/') { written.into() } else { format!("{base}/{written}") };
        let rel = rx::normpath(&joined);
        (!rel.starts_with("../") && rel != ".." && rel != "." && !rel.starts_with('/')).then_some(rel)
    }

    /// Every rule before the unique name, as (rule, path); pure string work, no file system access.
    fn ordered(&self, path: &str, written: &str) -> Vec<(&'static str, String)> {
        let mut parent = rx::dirname(path);
        let mut steps = vec![("relative", Self::norm(parent, written)), ("root", Self::norm("", written))];
        let inside = |r: &&String| path.strip_prefix(r.as_str()).is_some_and(|rest| rest.starts_with('/'));
        if let Some(root) = self.roots.iter().find(inside) {
            while !parent.is_empty() && parent != root {
                parent = rx::dirname(parent);
                steps.push(("ancestor", Self::norm(parent, written)));
            }
        }
        steps.extend(strs(&self.store.cfg, "source_paths").into_iter().map(|src| ("source_root", Self::norm(&bare(src), written))));
        steps.into_iter().filter_map(|(rule, rel)| Some((rule, rel?))).collect()
    }

    fn resolve(&mut self, path: &str, written: &str) -> Resolution {
        let written = slashes(written);
        let one = |target: String, rule| Resolution { target: Some(target), rule, candidates: Vec::new() };
        for (rule, candidate) in self.ordered(path, &written) {
            if self.files.contains(&candidate) {
                return one(candidate, rule);
            }
        }
        // Partial paths must match the end of the file path; never across projects.
        let scope = &self.store.scope;
        let (tail, project) = (casefold(written.trim_matches('/')), scope.project(path));
        let named = self.by_name.get(&casefold(rx::name(&written))).map_or(&[][..], Vec::as_slice);
        let matching: Vec<&String> = named.iter().filter(|f| path_tail(f, &tail)).collect();
        let mut same: Vec<&String> = matching.iter().copied().filter(|f| scope.project(f) == project).collect();
        if same.is_empty() && CODE_EXT.contains(&rx::suffix_fold(&written).as_str()) {
            // A KB page cites code that lives under the source roots, usually outside every project root (no project). A
            // code name may then match such files, but never code of ANOTHER project: that needs a code_aliases entry.
            same = matching.into_iter().filter(|f| scope.category(f) == Some("code") && scope.project(f).is_none()).collect();
            if let [only] = same.as_slice() {
                return one((*only).clone(), "unique_code_name");
            }
        }
        match same.as_slice() {
            [] => {}
            [only] => return one((*only).clone(), "unique_name"),
            many => {
                let candidates = many.iter().take(10).map(|f| (*f).clone()).collect();
                return Resolution { target: None, rule: "AMBIGUOUS", candidates };
            }
        }
        // An existing file outside the index (raw source, workspace file, excluded path) is not a broken link: it is
        // reported, but gets no graph edge. Existence only, no read.
        for variant in self.outside_variants(path, &written) {
            let root = &self.store.root;
            if *self.exists.entry(variant.clone()).or_insert_with(|| root.join(&variant).is_file()) {
                return Resolution { target: None, rule: "OUTSIDE_INDEX", candidates: vec![variant] };
            }
        }
        Resolution { target: None, rule: "NOT_FOUND", candidates: Vec::new() }
    }

    fn outside_variants(&self, path: &str, written: &str) -> Vec<String> {
        let mut out = Vec::new();
        if written.contains(':') || written.starts_with('/') {
            return out;
        }
        let mut parent = rx::dirname(path);
        let mut bases = vec![parent.to_owned(), String::new()];
        while !parent.is_empty() {
            parent = rx::dirname(parent);
            bases.push(parent.to_owned());
        }
        bases.extend(strs(&self.store.cfg, "source_paths").into_iter().map(bare));
        for rel in bases.iter().filter_map(|base| Self::norm(base, written)) {
            push_new(&mut out, rel);
        }
        out
    }
}

/// True when the page belongs to an imported data pack whose expected source roots are not on this machine (none of them
/// exists, or the pack names none).
fn source_missing(store: &Store, path: &str) -> bool {
    let project = store.scope.project(path);
    *store.source_missing.borrow_mut().entry(project).or_insert_with_key(|project| {
        packs::of_project(&store.cfg, project.as_deref()).is_some_and(|pack| {
            let safe = |r: &&String| !r.is_empty() && !r.split('/').any(|c| c == "..");
            !pack.source_roots_expected.iter().filter(safe).any(|r| store.root.join(r).is_dir())
        })
    })
}

fn set_resolution(store: &Store, id: &str, resolution: &str) -> Res<()> {
    store.run("UPDATE refs SET resolution=? WHERE id=?", params![resolution, id]).map(|_| ())
}

/// The reference was written as a link, not only named in backticks. Read from the line kept with it, so that the
/// references of an older index are told apart as well.
fn link_row(r: &Row) -> bool {
    is_link(s(r, "evidence"), s(r, "path"), s(r, "written"), s(r, "anchor"))
}

/// The edge of one resolved reference.
fn ref_edge(store: &Store, r: &Row, target: &str, heading: &str, state: &str, target_hash: Option<&str>) -> Res<()> {
    store.edge(&Edge {
        source: s(r, "source"),
        target,
        relation: s(r, "relation"),
        path: s(r, "path"),
        heading,
        start: int(r, "start").unwrap_or(0),
        end: int(r, "end").unwrap_or(0),
        evidence: s(r, "evidence"),
        hash: s(r, "hash"),
        state,
        target_hash,
    })
}

pub fn resolve_refs(store: &Store) -> Res<()> {
    store.run("DELETE FROM code_spans", [])?;
    let mut resolver = Resolver::new(store)?;
    // `module.py` and `module/__init__.py` of one import are alternatives.
    let mut groups: Vec<Vec<Row>> = Vec::new();
    let mut index: HashMap<(String, Option<i64>, String), usize> = HashMap::new();
    for r in store.rows("SELECT * FROM refs ORDER BY id", [])? {
        if s(&r, "relation") == "IMPORTS" {
            let key = (owned(&r, "source"), int(&r, "start"), owned(&r, "evidence"));
            let at = *index.entry(key).or_insert(groups.len());
            if let Some(group) = groups.get_mut(at) {
                group.push(r);
                continue;
            }
        }
        groups.push(vec![r]);
    }
    let mut definitions: HashMap<String, Vec<Row>> = HashMap::new();
    for node in store.rows("SELECT id,label,hash FROM nodes WHERE type IN ('ISSUE','IDENTIFIER')", [])? {
        definitions.entry(owned(&node, "label")).or_default().push(node);
    }
    let mut anchors: HashMap<String, HashMap<String, String>> = HashMap::new();
    for mut group in groups {
        let Some(first) = group.first_mut() else { continue };
        let (id, relation) = (owned(first, "id"), owned(first, "relation"));
        if relation == "MENTIONS" {
            // An ID mention links to every definition of that ID; an undefined ID gets no edge.
            let targets = definitions.get(s(first, "written")).map_or(&[][..], Vec::as_slice);
            set_resolution(store, &id, if targets.is_empty() { "UNDEFINED" } else { "DEFINED" })?;
            for node in targets {
                ref_edge(store, first, s(node, "id"), "mention", "CURRENT", Some(s(node, "hash")))?;
            }
            continue;
        }
        let code_ref = if relation == "REFERENCES" { code_anchor(s(first, "anchor")) } else { None };
        // A path in backticks names a file and promises nothing: it gives an edge when the file is there, never a BROKEN one.
        let mention = relation == "REFERENCES" && code_ref.is_none() && !link_row(first);
        if matches!(relation.as_str(), "REFERENCES" | "AFFECTS") && !s(first, "written").is_empty() {
            let found = resolver.resolve(s(first, "path"), s(first, "written"));
            let mut rule = found.rule;
            if found.target.is_none() && code_ref.is_some() && rule == "NOT_FOUND" && source_missing(store, s(first, "path")) {
                rule = "SOURCE_NOT_ON_MACHINE"; // code of an imported pack that is not here: not a broken link
            }
            let candidates = Some(found.candidates).filter(|c| !c.is_empty()).map(|c| json_text(&Value::from(c)));
            store.run("UPDATE refs SET resolution=?, candidates=? WHERE id=?", params![rule, candidates, id])?;
            match found.target {
                Some(target) => {
                    first.insert("target_path".into(), Value::from(target));
                }
                // No edge for an ambiguous name either: verify --links lists it with its candidates.
                None if rule != "NOT_FOUND" || code_ref.is_some() || mention || relation == "AFFECTS" => continue,
                None => {}
            }
        }
        let mut valid: Vec<&Row> = group.iter().filter(|r| resolver.files.contains(s(r, "target_path"))).collect();
        if relation == "IMPORTS" {
            // `#include "..."`: C search order (including folder, include paths, source roots); first indexed file only.
            let order = group.first().and_then(|r| pyjson::loads(s(r, "candidates")).ok()).unwrap_or_default();
            let order = texts(&order);
            if !order.is_empty() {
                valid.sort_by_key(|r| order.iter().position(|o| *o == s(r, "target_path")).unwrap_or(order.len()));
                valid.truncate(1);
            }
            if valid.is_empty() {
                continue; // may be a standard, external or dynamic module: kept unresolved, no target is invented
            }
        } else if valid.is_empty() {
            valid.extend(group.first());
        }
        for r in valid {
            link_reference(store, r, code_ref, mention, &mut anchors)?;
        }
    }
    Ok(())
}

/// `None` = no code reference; `Some(None)` = "L"; else the written lines.
fn code_anchor(anchor: &str) -> Option<Option<(i64, i64)>> {
    let m = rx::start(&CODE_ANCHOR, anchor)?;
    let line = |i: usize| m.group(i).and_then(|n| n.parse::<i64>().ok());
    Some(line(1).map(|start| (start, line(2).unwrap_or(start))))
}

fn link_reference(
    store: &Store,
    r: &Row,
    code_ref: Option<Option<(i64, i64)>>,
    mention: bool,
    anchors: &mut HashMap<String, HashMap<String, String>>,
) -> Res<()> {
    let path = s(r, "target_path");
    let mut target = ident!("doc", path);
    let Some(node) = store.node_row(&target)? else {
        store.node(&Node {
            id: &target,
            kind: if path.ends_with(".md") { "DOCUMENT" } else { "CODE_FILE" },
            label: path,
            path,
            span: None,
            heading: "",
            hash: "",
            meta: obj! {"unresolved" => true},
            confirmed: false,
        })?;
        return ref_edge(store, r, &target, "reference", "BROKEN", None);
    };
    let (hash, anchor) = (s(&node, "hash"), s(r, "anchor"));
    let mut state = "CURRENT";
    if let Some(lines) = code_ref {
        if let Some((start, end)) = lines {
            // The line span written in the KB, kept with the hash the code file has now.
            let values = params![s(r, "id"), s(r, "path"), path, start, end, hash];
            store.run("INSERT INTO code_spans VALUES (?,?,?,?,?,?)", values)?;
        }
    } else if !anchor.is_empty() {
        if !anchors.contains_key(path) {
            let mut known = HashMap::new();
            for n in store.rows("SELECT * FROM nodes WHERE path=? AND type='SECTION'", params![path])? {
                known.entry(owned(&metadata(&n), "anchor")).or_insert_with(|| owned(&n, "id"));
            }
            anchors.insert(path.to_owned(), known);
        }
        match anchors.get(path).and_then(|known| known.get(anchor)) {
            Some(section) => target.clone_from(section),
            None => {
                // A mention still leads to the file.
                state = if mention { "CURRENT" } else { "BROKEN" };
                if matches!(s(r, "relation"), "REFERENCES" | "AFFECTS") {
                    set_resolution(store, s(r, "id"), "ANCHOR_NOT_FOUND")?;
                }
            }
        }
    }
    ref_edge(store, r, &target, "reference", state, Some(hash))
}

// ---------------------------------------------------------------- update and status

pub fn config_digest(cfg: &Cfg) -> String {
    digest(&config_text(cfg, &REPORT_ONLY))
}

fn seconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64()
}

/// `st_mtime_ns` of a path, null when it is missing.
fn mtime_of(path: &std::path::Path) -> Value {
    std::fs::metadata(path).map_or(Value::Null, |m| Value::from(mtime_ns(&m)))
}

pub fn update(store: &Store, force: bool) -> Res<Value> {
    const LINKS: &str = "relation IN ('REFERENCES','SUPERSEDES','IMPORTS','AFFECTS','MENTIONS')";
    let started = Instant::now();
    let scan = store.scope.scan()?;
    let rows = store.rows("SELECT * FROM files", [])?;
    let old: BTreeMap<String, Row> = rows.into_iter().map(|r| (owned(&r, "path"), r)).collect();
    // Hash every file in scope: times alone cannot establish freshness.
    let mut current: HashMap<&str, (String, String, usize)> = HashMap::new();
    let mut skipped = Skipped::new();
    let all_files: Vec<String> = scan.keys().cloned().collect();
    for path in &all_files {
        let source = store.scope.load(path)?;
        match source.text {
            Some(text) => {
                current.insert(path, (text, source.hash, source.size));
            }
            None => {
                skipped.insert(path.clone(), source.hash);
            }
        }
    }
    // One file that cannot be read must not stop the others (KB-E1). It is as if it were not there: old text of it leaves
    // the index.
    let mut scan = scan;
    scan.retain(|p, _| !skipped.contains_key(p));
    let scan = scan;
    let hash_of = |path: &str| current.get(path).map_or("", |c| c.1.as_str());
    let config_hash = config_digest(&store.cfg);
    let masked = store.scope.masked;
    // Turned on for an index that holds values, or found by older rules: read all again, then clean what is kept.
    let clean = masked && store.getmeta(MASKED)?.as_deref() != Some(secrets::RULES);
    let all = force || clean || store.getmeta("config_hash")?.as_deref() != Some(&config_hash);
    let is_new = |p: &str| !old.contains_key(p);
    let differs = |p: &&String| all || old.get(*p).is_none_or(|r| s(r, "hash") != hash_of(p));
    let changed: Vec<&String> = scan.keys().filter(differs).collect();
    let deleted: Vec<&String> = old.keys().filter(|p| !scan.contains_key(*p)).collect();
    let mut renamed = Vec::new();
    for from in &deleted {
        let hash = old.get(*from).map_or("", |r| s(r, "hash"));
        let same = changed.iter().filter(|to| is_new(to) && hash_of(to) == hash);
        renamed.extend(same.map(|to| obj! {"from" => from.as_str(), "to" => to.as_str()}));
    }
    let (stale, elapsed) = store.tx(|| {
        store.ensure_indexes()?;
        store.ensure_text_format()?;
        // Keep the resolved links to compare them after rewiring. Parsing and search rows are limited to changed files.
        let old_links = store.rows(&format!("SELECT * FROM edges WHERE {LINKS}"), [])?;
        store.run(&format!("DELETE FROM edges WHERE {LINKS}"), [])?;
        for path in &deleted {
            store.remove_file(path, "deleted")?;
        }
        for path in changed.iter().filter(|p| !is_new(p)) {
            store.remove_file(path, "modified")?;
        }
        for path in &changed {
            let (Some((text, hash, size)), Some(category)) = (current.get(path.as_str()), scan.get(*path)) else { continue };
            let extract = if *category == "markdown" { extract_markdown } else { extract_code };
            let (plain, hidden) = if masked { secrets::mask(text) } else { (String::new(), Vec::new()) };
            let text = if masked { &plain } else { text };
            store.hidden.set(0);
            let mut meta = extract(store, path, text, hash, &hidden)?;
            if store.hidden.get() > 0 {
                meta.insert("qkb_hidden".into(), Value::from(store.hidden.get()));
            }
            meta.insert("qkb_mtime".into(), mtime_of(&safe_path(&store.root, path)?)); // status --quick
            let values = params![path, hash, crate::core::line_no(*size), category, json_text(&Value::Object(meta)), now()];
            store.run("INSERT INTO files VALUES (?,?,?,?,?,?)", values)?;
        }
        if code::wanted(store) {
            code::ensure(store)?;
            let every = all || !code::ready(store)?;
            if every {
                code::clear(store)?;
            } else {
                for path in deleted.iter().chain(&changed) {
                    code::remove(store, path)?;
                }
            }
            let picked: Vec<&String> = if every { scan.keys().collect() } else { changed.clone() };
            let picked = picked.into_iter().filter(|p| code::lang_of(p).is_some());
            let texts: Vec<(&str, String)> = picked
                .filter_map(|p| current.get(p.as_str()).map(|c| (p.as_str(), if masked { secrets::mask(&c.0).0 } else { c.0.clone() })))
                .collect();
            let jobs: Vec<code::Job<'_>> = texts.iter().map(|(path, text)| code::Job { path, text }).collect();
            code::write(store, &jobs)?;
        } else {
            code::drop_all(store)?;
        }
        // Unchanged content with a new modification time: refresh the stored time so that status --quick stays cheap.
        let touched: HashSet<&String> = changed.iter().copied().collect();
        for (path, row) in old.iter().filter(|(p, _)| scan.contains_key(*p) && !touched.contains(p)) {
            let (mut meta, mtime) = (metadata(row), mtime_of(&safe_path(&store.root, path)?));
            if meta.get("qkb_mtime") != Some(&mtime) {
                meta.insert("qkb_mtime".into(), mtime);
                store.run("UPDATE files SET metadata=? WHERE path=?", params![json_text(&Value::Object(meta)), path])?;
            }
        }
        // Unresolved placeholders are made again against the current files.
        store.run("DELETE FROM nodes WHERE hash='' AND status='CANDIDATE'", [])?;
        resolve_refs(store)?;
        let links = store.rows(&format!("SELECT * FROM edges WHERE {LINKS}"), [])?;
        let links: HashMap<&str, &Row> = links.iter().map(|r| (s(r, "id"), r)).collect();
        for row in old_links {
            let keys = ["source", "target", "state", "hash", "target_hash", "evidence"];
            if !links.get(s(&row, "id")).is_some_and(|after| keys.iter().all(|k| row.get(*k) == after.get(*k))) {
                store.add_history("reference invalidated", &owned(&row, "path"), &Value::Object(row))?;
            }
        }
        // No approval silently survives changed evidence or endpoints.
        let stale = semantic::refresh(store)?;
        if clean {
            clean_kept(store)?;
        }
        if masked || store.getmeta(MASKED)?.is_some() {
            store.setmeta(MASKED, if masked { secrets::RULES } else { "" })?;
        }
        let elapsed = seconds(started);
        retrieval::refresh_glossary(store)?;
        store.setmeta("config_hash", &config_hash)?;
        let at = now();
        store.setmeta("last_indexed", &at)?;
        store.setmeta("link_rules", &link_mark(&at))?;
        if code::wanted(store) {
            store.setmeta("code_format", &code::mark(&at))?;
        }
        store.setmeta(TEXT_AT, &at)?; // an update by the Python engine changes only the first of the two
        store.setmeta("last_update_seconds", &py_str_f64(elapsed))?;
        if force || store.getmeta("last_build_seconds")?.is_none_or(|v| v.is_empty()) {
            store.setmeta("last_build_seconds", &py_str_f64(elapsed))?;
        }
        if !skipped.is_empty() || store.getmeta(SKIPPED)?.is_some() {
            store.setmeta(SKIPPED, &json_text(&Value::Object(skipped.iter().map(|(p, h)| (p.clone(), Value::from(h.as_str()))).collect())))?;
        }
        store.setmeta("last_scan_files", &scan.len().to_string())?;
        store.setmeta("qkb_folder_mtimes", &json_text(&Value::Object(folder_mtimes(store, scan.keys()))))?;
        Ok((stale, elapsed))
    })?;
    if clean {
        store.db.execute_batch("VACUUM")?; // free pages still hold the deleted rows
    }
    store.hash_cache.borrow_mut().clear();
    let added = changed.iter().filter(|p| is_new(p)).count();
    let mut result = as_row(obj! {"added" => added, "modified" => changed.len() - added, "deleted" => deleted.len(),
        "unchanged" => scan.len() - changed.len(), "renamed" => renamed, "semantic_stale" => stale,
        "seconds" => num::round_n(elapsed, 6), "fts5" => store.fts,
        "note" => "Changed files parsed; explicit references reconciled across the graph"});
    if masked {
        result.insert("hidden_sections".into(), Value::from(store.hidden_sections()?)); // skip_secrets: not searchable
    }
    show_skipped(&skipped, &mut result);
    Ok(Value::Object(result))
}

/// The rules that the values of this index were masked by; empty or missing = not masked.
const MASKED: &str = "qkb_masked";

/// Mask what an update keeps from before: history snapshots and proposals. The word lists of the search tables are written
/// again, because a deleted row leaves its words behind.
fn clean_kept(store: &Store) -> Res<()> {
    for (table, column) in [("history", "snapshot"), ("proposals", "payload"), ("proposals", "validation")] {
        for row in store.rows(&format!("SELECT id, {column} AS kept FROM {table}"), [])? {
            let Ok(mut kept) = pyjson::loads(s(&row, "kept")) else { continue };
            if secrets::mask_json(&mut kept) {
                let id = row.get("id").map_or_else(String::new, |v| v.as_str().map_or_else(|| v.to_string(), str::to_owned));
                store.run(&format!("UPDATE {table} SET {column}=? WHERE id=?"), params![json_text(&kept), id])?;
            }
        }
    }
    for (table, present) in [("search_fts", store.has_fts), ("search_tri", store.has_tri.get())] {
        if present {
            store.run(&format!("INSERT INTO {table}({table}) VALUES ('rebuild')"), [])?;
        }
    }
    Ok(())
}

/// Files in scope whose text could not be read, with the hash they had then (`meta`, no schema change).
type Skipped = BTreeMap<String, String>;
const SKIPPED: &str = "qkb_skipped";

/// `skipped: [{path, reason}]`, only when there is one.
fn show_skipped(skipped: &Skipped, result: &mut Row) {
    if !skipped.is_empty() {
        let line = |p: &String| obj! {"path" => p.as_str(), "reason" => UNREADABLE};
        result.insert("skipped".into(), Value::from(skipped.keys().map(line).collect::<Vec<_>>()));
    }
}

/// The skipped files of the last update that are still the same: nothing to do about them. One that changed counts as a
/// new file, so that the next update tries it again.
fn still_skipped(store: &Store) -> Res<(Skipped, Vec<String>)> {
    let (mut same, mut changed) = (Skipped::new(), Vec::new());
    for (path, hash) in store.getmeta(SKIPPED)?.map(|t| object(&t)).unwrap_or_default() {
        match store.current_hash(&path) {
            Some(now) if Some(now.as_str()) == hash.as_str() => {
                same.insert(path, now);
            }
            Some(_) => changed.push(path),
            None => {}
        }
    }
    Ok((same, changed))
}

/// Modification times of the folders that hold indexed files, and of their parents up to the scope roots.
fn folder_mtimes<'a>(store: &Store, paths: impl Iterator<Item = &'a String>) -> Map<String, Value> {
    let configured = strs(&store.cfg, "knowledge_paths").into_iter().chain(strs(&store.cfg, "source_paths"));
    let roots: BTreeSet<String> = configured.map(bare).filter(|r| !r.is_empty()).collect();
    let mut folders: BTreeSet<String> = BTreeSet::new();
    for path in paths {
        let mut parent = rx::parent(path);
        while parent != "." && folders.insert(parent.clone()) && !roots.contains(&parent) {
            parent = rx::parent(&parent);
        }
    }
    folders.extend(roots);
    folders.into_iter().map(|f| (f.clone(), mtime_of(&store.root.join(&f)))).collect()
}

/// Size and time are those of the last update: the file needs no new hash.
fn untouched(row: &Row, meta: &std::fs::Metadata) -> bool {
    int(row, "bytes") == i64::try_from(meta.len()).ok() && metadata(row).get("qkb_mtime") == Some(&Value::from(mtime_ns(meta)))
}

fn table_counts(store: &Store, result: &mut Row) -> Res<()> {
    for table in ["files", "sections", "nodes", "edges", "proposals", "history"] {
        result.insert(table.into(), Value::from(store.count(table)?));
    }
    Ok(())
}

/// The last part of both status forms.
fn status_tail(store: &Store, result: &mut Row) -> Res<()> {
    if !store.fts {
        result.insert("warning".into(), Value::from(NO_FTS));
    }
    result.insert("parsers".into(), reports::parser_coverage(store)?);
    result.insert("packs".into(), packs::summary(&store.cfg));
    result.insert("embedding".into(), vectors::status(store)?);
    Ok(())
}

fn as_row(v: Value) -> Row {
    match v {
        Value::Object(m) => m,
        _ => Row::new(),
    }
}

fn state_name(current: bool) -> &'static str {
    if current { "CURRENT" } else { "STALE" }
}

/// What differs from the last update, without a folder walk: a file is hashed only when its size or time changed, and an
/// added or removed file shows as a changed folder.
pub struct Drift {
    pub changed: Vec<String>,
    pub deleted: Vec<String>,
    pub folders: Vec<String>,
    hashed: usize,
}

pub fn drift(store: &Store) -> Res<Drift> {
    let rows = store.rows("SELECT path,hash,bytes,json_extract(metadata,'$.qkb_mtime') AS mtime FROM files ORDER BY path", [])?;
    let root = store.root.as_path();
    // asking the system about thousands of files is most of the work
    let look = |row: &Row| match std::fs::metadata(root.join(s(row, "path"))) {
        Err(_) => Some(true),
        Ok(meta) if int(row, "bytes") == i64::try_from(meta.len()).ok() && row.get("mtime") == Some(&Value::from(mtime_ns(&meta))) => None,
        Ok(_) => Some(false),
    };
    let size = rows.len().div_ceil(8).max(200);
    let states: Vec<Option<bool>> = std::thread::scope(|scope| {
        let parts: Vec<_> = rows.chunks(size).map(|part| scope.spawn(move || part.iter().map(look).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    let (mut changed, mut deleted, mut hashed) = (Vec::new(), Vec::new(), 0);
    for (row, gone) in rows.iter().zip(states).filter_map(|(r, x)| Some((r, x?))) {
        let path = s(row, "path");
        if gone {
            deleted.push(path.to_owned());
            continue;
        }
        hashed += 1;
        if store.source_status(path, s(row, "hash")) != "CURRENT" {
            changed.push(path.to_owned());
        }
    }
    let folders = match store.getmeta("qkb_folder_mtimes")? {
        None => vec!["(no folder record yet: run update once)".into()],
        Some(recorded) => {
            let moved = |(folder, mtime): &(String, Value)| mtime_of(&store.root.join(folder)) != *mtime;
            object(&recorded).into_iter().filter(moved).map(|f| f.0).collect()
        }
    };
    Ok(Drift { changed, deleted, folders, hashed })
}

/// `status --quick`: no folder walk and no hashing of unchanged files. Each indexed file is hashed only when its size or
/// modification time changed; added or removed files show up as a changed folder time. Meant for hooks (target: 1 s).
pub fn quick_status(store: &Store) -> Res<Row> {
    let Drift { mut changed, mut deleted, mut folders, hashed } = drift(store)?;
    let (skipped, retry) = still_skipped(store)?;
    changed.extend(retry);
    let old_text = store.old_text()?;
    changed.sort();
    deleted.sort();
    folders.sort();
    let config_changed = store.getmeta("config_hash")?.as_deref() != Some(&config_digest(&store.cfg));
    let old_links = store.old_links()?;
    let old_code = code::old(store)?;
    let current = changed.is_empty() && deleted.is_empty() && folders.is_empty() && !config_changed && !old_text && !old_links && !old_code;
    folders.truncate(30);
    let mut result = as_row(obj! {"state" => state_name(current), "changed" => changed, "deleted" => deleted,
        "config_changed" => config_changed, "folders_changed" => folders, "fts5" => store.fts,
        "last_indexed" => store.getmeta("last_indexed")?, "database" => DATABASE, "quick" => true, "hashed" => hashed,
        "deep" => false,
        "note" => "Quick check: changed folders may hold added or removed files; run status or update to see them"});
    if old_text {
        result.insert("text_format_old".into(), Value::Bool(true));
    }
    if old_links {
        result.insert("link_rules_old".into(), Value::Bool(true));
    }
    if old_code {
        result.insert("code_index_old".into(), Value::Bool(true)); // no code symbols yet: run update once
    }
    show_skipped(&skipped, &mut result);
    table_counts(store, &mut result)?;
    result.insert("unresolved_import_sites".into(), Value::Null); // full status only
    status_tail(store, &mut result)?;
    Ok(result)
}

/// Walks the scope (finds added / removed files); hashes only files whose size or modification time changed since the last
/// update. `deep` hashes every file in scope.
pub fn status(store: &Store, deep: bool) -> Res<Row> {
    let scan = store.scope.scan()?;
    let rows = store.rows("SELECT path,hash,bytes,metadata FROM files", [])?;
    let old: BTreeMap<&str, &Row> = rows.iter().map(|r| (s(r, "path"), r)).collect();
    let (skipped, _) = still_skipped(store)?;
    let (mut changed, mut hashed) = (Vec::new(), 0);
    for path in scan.keys() {
        let Some(row) = old.get(path.as_str()) else {
            if !skipped.contains_key(path) {
                changed.push(path.clone());
            }
            continue;
        };
        // The scan has just checked the path; the metadata of a link itself is never that of the file it replaced.
        if !deep && std::fs::symlink_metadata(store.root.join(path)).is_ok_and(|m| untouched(row, &m)) {
            continue;
        }
        hashed += 1;
        if store.source_status(path, s(row, "hash")) != "CURRENT" {
            changed.push(path.clone());
        }
    }
    let deleted: Vec<&str> = old.keys().copied().filter(|p| !scan.contains_key(*p)).collect();
    let config_changed = store.getmeta("config_hash")?.as_deref() != Some(&config_digest(&store.cfg));
    let old_text = store.old_text()?;
    let old_links = store.old_links()?;
    let old_code = code::old(store)?;
    let current = changed.is_empty() && deleted.is_empty() && !config_changed && !old_text && !old_links && !old_code;
    let mut result = as_row(obj! {"state" => state_name(current), "changed" => changed, "deleted" => deleted,
        "config_changed" => config_changed, "fts5" => store.fts, "last_indexed" => store.getmeta("last_indexed")?,
        "database" => DATABASE});
    if old_text {
        result.insert("text_format_old".into(), Value::Bool(true)); // written by 3.x: run update once
    }
    if old_links {
        result.insert("link_rules_old".into(), Value::Bool(true)); // written before 4.3: run update once
    }
    if old_code {
        result.insert("code_index_old".into(), Value::Bool(true)); // no code symbols yet: run update once
    }
    show_skipped(&skipped, &mut result);
    table_counts(store, &mut result)?;
    let sql = "SELECT count(*) AS n FROM (SELECT source,start,evidence FROM refs WHERE relation='IMPORTS' \
               GROUP BY source,start,evidence HAVING max(target_path IN (SELECT path FROM files))=0)";
    result.insert("unresolved_import_sites".into(), store.row(sql, [])?.map_or(Value::Null, |r| val(&r, "n")));
    status_tail(store, &mut result)?;
    result.insert("hashed".into(), Value::from(hashed));
    result.insert("deep".into(), Value::from(deep));
    Ok(result)
}

/// List-only view of the file hashes kept in the index. new = file in scope that is not in the index; changed = indexed
/// file whose hash differs; deleted = indexed, gone.
pub fn changes(store: &Store, deep: bool) -> Res<Value> {
    let st = status(store, deep)?;
    let rows = store.rows("SELECT path FROM files", [])?;
    let known: HashSet<&str> = rows.iter().map(|r| s(r, "path")).collect();
    let listed = val(&st, "changed");
    let mut listed = texts(&listed);
    listed.sort_unstable();
    let (changed, new): (Vec<&str>, Vec<&str>) = listed.into_iter().partition(|p| known.contains(p));
    let deleted = val(&st, "deleted");
    let count = new.len() + changed.len() + deleted.as_array().map_or(0, Vec::len);
    let mut out = as_row(obj! {"state" => val(&st, "state"), "new" => new, "changed" => changed, "deleted" => deleted,
        "config_changed" => val(&st, "config_changed"), "count" => count, "deep" => deep, "hashed" => val(&st, "hashed"),
        "last_indexed" => val(&st, "last_indexed")});
    for key in ["text_format_old", "link_rules_old", "code_index_old", "skipped"] {
        out.extend(st.get(key).map(|v| (key.to_owned(), v.clone())));
    }
    Ok(Value::Object(out))
}

// ---------------------------------------------------------------- search

/// One section as a search result; `score` is already rounded.
pub fn section_result(store: &Store, sec: &Row, score: Value, snippet: bool) -> Res<Row> {
    let path = s(sec, "path");
    let file = store.row("SELECT * FROM files WHERE path=?", params![path])?;
    let state = file.as_ref().map_or("BROKEN", |f| store.source_status(path, s(f, "hash")));
    let meta = file.as_ref().map(metadata).unwrap_or_default();
    let current = state == "CURRENT";
    let shown = |key: &str| if current { val(sec, key) } else { Value::Null };
    let field = |key: &str, default: &str| meta.get(key).cloned().unwrap_or_else(|| Value::from(default));
    let snippet = (current && snippet).then(|| slice(&notes::visible(s(sec, "content")), 0, Some(300)).to_owned());
    let hierarchy = pyjson::loads(s(sec, "hierarchy"))?;
    Ok(as_row(obj! {"id" => val(sec, "id"), "section_id" => val(sec, "section_id"), "title" => field("title", rx::stem(path)),
        "module" => field("module", &rx::parent(path)), "domain" => field("domain", "unknown"), "path" => path,
        "heading" => val(sec, "heading"), "hierarchy" => hierarchy, "start" => shown("start"), "end" => shown("end"),
        "score" => score, "source_status" => state, "hash" => file.map(|f| val(&f, "hash")),
        "document_status" => field("status", "unknown"), "authority" => field("authority", "unknown"), "snippet" => snippet,
        "relation" => Value::Null, "project" => store.scope.project(path),
        "history" => meta.get("qkb_history").is_some_and(pyjson::truthy)}))
}

/// Paths flagged by history_paths; empty (no query) when the key is not configured.
fn history_files(store: &Store) -> Res<HashSet<String>> {
    if strs(&store.cfg, "history_paths").is_empty() {
        return Ok(HashSet::new());
    }
    let rows = store.rows("SELECT path,metadata FROM files", [])?;
    let flagged = rows.iter().filter(|r| metadata(r).get("qkb_history").is_some_and(pyjson::truthy));
    Ok(flagged.map(|r| owned(r, "path")).collect())
}

/// Code symbols and files whose label is or holds the question.
fn symbols(store: &Store, question: &str, top: usize) -> Res<Vec<Row>> {
    let sql = "SELECT * FROM nodes WHERE type IN ('CODE_SYMBOL','CODE_FILE') AND (label=? COLLATE NOCASE OR label LIKE ?) \
               ORDER BY label,id LIMIT ?";
    store.rows(sql, params![question, format!("%{question}%"), crate::core::line_no(top)])
}

/// A code symbol or ID node as a search result.
fn symbol_result(store: &Store, symbol: &Row, exact: bool) -> Row {
    let mut node = present_node(store, symbol);
    node.insert("score".into(), Value::from(if exact { 120 } else { 45 }));
    node.insert("title".into(), val(symbol, "label"));
    node.insert("module".into(), Value::from(rx::parent(s(symbol, "path"))));
    node.insert("domain".into(), Value::from("unknown"));
    node.insert("relation".into(), Value::Null);
    node.insert("snippet".into(), Value::from("Source file/symbol; use read with this ID for exact current source"));
    node
}

fn is_history(r: &Row) -> bool {
    r.get("history") == Some(&Value::Bool(true))
}

/// Ranking of 2.1.0-b0, kept behind `"ranking": "classic"`.
fn search_classic(store: &Store, question: &str, top: usize, project: Option<&str>) -> Res<Row> {
    let q = fold(question);
    let tokens: Vec<&str> = rx::all(&TERM, &q).iter().map(|m| m.as_str()).collect();
    if tokens.is_empty() {
        return Ok(no_terms());
    }
    // The word table gives bounded candidates; substring matching supplements it, since it does not segment Japanese.
    let mut candidates: BTreeMap<String, Row> = BTreeMap::new();
    let mut fts_scores: HashMap<String, f64> = HashMap::new();
    let words: Vec<String> = rx::all(&WORD, question).iter().map(|m| retrieval::fts_phrase(m.as_str())).collect();
    if store.fts && !words.is_empty() {
        let sql = "SELECT s.*, f.rank_ FROM (SELECT id, bm25(search_fts,0,4,1) AS rank_ FROM search_fts \
                   WHERE search_fts MATCH ? ORDER BY rank_ LIMIT 400) f JOIN sections s ON s.id = f.id";
        match store.rows(sql, params![words.join(" OR ")]) {
            Ok(rows) => {
                for mut sec in rows {
                    let rank = sec.shift_remove("rank_").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    fts_scores.insert(owned(&sec, "id"), (-rank).min(8.0));
                    candidates.insert(owned(&sec, "id"), sec);
                }
            }
            Err(e) if e.operational() => {}
            Err(e) => return Err(e),
        }
    }
    // Works with Vietnamese accents, literal paths and CJK; bounded to 400 rows per term.
    for token in tokens.iter().take(16) {
        let pattern = retrieval::like_pattern(token);
        let sql = "SELECT * FROM sections WHERE normalized LIKE ? ESCAPE '\\' OR lower(path) LIKE ? ESCAPE '\\' \
                   OR lower(heading) LIKE ? ESCAPE '\\' LIMIT 400";
        for sec in store.rows(sql, params![pattern, pattern, pattern])? {
            candidates.insert(owned(&sec, "id"), sec);
        }
    }
    candidates.retain(|_, sec| store.scope.in_project(s(sec, "path"), project));
    let history = history_files(store)?;
    let count = candidates.len();
    let mut ranked: Vec<(f64, Row, usize, bool)> = Vec::new();
    for (id, sec) in candidates {
        let (heading, path, content) = (fold(s(&sec, "heading")), fold(s(&sec, "path")), s(&sec, "normalized"));
        let context = fold(&texts(&pyjson::loads(s(&sec, "hierarchy"))?).join(" "));
        let matched = tokens.iter().filter(|t| content.contains(**t) || path.contains(**t) || context.contains(**t)).count();
        if matched == 0 {
            continue;
        }
        let part = |text: &str, equal: usize, within: usize| if q == text { equal } else if text.contains(&q) { within } else { 0 };
        let in_heading = tokens.iter().filter(|t| heading.contains(**t)).count();
        let all = if matched == tokens.len() { 12 } else { 0 };
        let score = part(&path, 100, 50) + part(&heading, 80, 30) + matched * 4 + in_heading * 6 + all;
        let bonus = fts_scores.get(&id).copied();
        ranked.push((score as f64 + bonus.unwrap_or(0.0), sec, matched, bonus.is_some()));
    }
    // Broad OR hits waste context when a precise heading / path or a hit of all terms exists.
    let is_exact = |r: &(f64, Row, usize, bool)| q == fold(s(&r.1, "path")) || q == fold(s(&r.1, "heading"));
    let mode = if ranked.iter().any(is_exact) {
        ranked.retain(is_exact);
        "exact_heading_or_path"
    } else if ranked.iter().any(|r| r.2 == tokens.len()) {
        ranked.retain(|r| r.2 == tokens.len());
        "all_terms"
    } else {
        "partial_terms"
    };
    ranked.sort_by(|a, b| {
        let (ha, hb) = (history.contains(s(&a.1, "path")), history.contains(s(&b.1, "path")));
        let place = |r: &Row| (owned(r, "path"), int(r, "start"));
        ha.cmp(&hb).then(b.0.total_cmp(&a.0)).then_with(|| place(&a.1).cmp(&place(&b.1)))
    });
    let mut results: Vec<Row> = Vec::new();
    for (score, sec, _, float) in ranked.iter().take(top) {
        results.push(section_result(store, sec, whole_or_float(*score, *float), true)?);
    }
    for symbol in symbols(store, question, top)?.iter().filter(|x| store.scope.in_project(s(x, "path"), project)) {
        results.push(symbol_result(store, symbol, fold(s(symbol, "label")) == q));
    }
    let score = |r: &Row| r.get("score").and_then(Value::as_f64).unwrap_or(0.0);
    results.sort_by(|a, b| is_history(a).cmp(&is_history(b)).then(score(b).total_cmp(&score(a))));
    results.truncate(top);
    let mut out = as_row(obj! {"results" => results, "candidates" => count, "fts5" => store.fts, "match_mode" => mode,
        "ranking" => "exact path/symbol > heading > all terms > partial FTS/keyword fallback; inspect graph with related",
        "warning" => (!store.fts).then_some(SLOW)});
    if let Some(p) = project {
        out.insert("project".into(), Value::from(p));
    }
    Ok(out)
}

fn no_terms() -> Row {
    as_row(obj! {"results" => Vec::<Value>::new(), "note" => "No searchable terms"})
}

/// What a search may be told.
#[derive(Clone, Copy)]
pub struct Search<'a> {
    pub top: usize,
    pub project: Option<&'a str>,
    /// `--semantic`.
    pub semantic: Option<&'a str>,
}

/// Ranked search; every result carries `gist`, one sentence of its section chosen now (nothing stored).
pub fn search(store: &Store, question: &str, opts: Search<'_>) -> Res<Row> {
    let classic = s(&store.cfg, "ranking") == "classic";
    let mut out = if classic {
        let mut out = search_classic(store, question, opts.top, opts.project)?;
        out.insert("ranking_mode".into(), Value::from("classic")); // also when the question holds no term
        out
    } else {
        search_fused(store, question, opts)?
    };
    gist::annotate(store, question, &mut out)?;
    Ok(out)
}

fn search_fused(store: &Store, question: &str, opts: Search<'_>) -> Res<Row> {
    let analysis = retrieval::analyse(store, question)?;
    if analysis.groups.is_empty() {
        return Ok(no_terms());
    }
    let probe = (code::wanted(store) && code::ready(store)?).then(|| code::find::Probe::new(question, &analysis));
    // Code is looked up beside the sections, with a connection of its own: a search waits for the slower one only.
    let index = store.path.as_path();
    std::thread::scope(|scope| {
        let probe = probe.map(|p| scope.spawn(move || p.run(&crate::core::connect_readonly(index)?)));
        sections_and_code(store, question, opts, &analysis, probe)
    })
}

type Beside<'a> = std::thread::ScopedJoinHandle<'a, Res<code::find::Probe>>;

fn sections_and_code(store: &Store, question: &str, opts: Search<'_>, analysis: &retrieval::Analysis, probe: Option<Beside<'_>>) -> Res<Row> {
    let Search { top, project, semantic } = opts;
    let history = history_files(store)?;
    let ranking = retrieval::rank(store, question, analysis, project, &history)?;
    // Chunks of one section are merged into one result, so that the top places hold different sections.
    let mut sections = Vec::new();
    for r in ranking.ranked.iter().take(top * 4) {
        sections.push(section_result(store, &r.sec, whole_or_float(r.score, true), true)?);
    }
    let mut sections = context::compact(sections);
    sections.truncate(top);
    // A question that is an ID returns its definitions first.
    let sql = "SELECT * FROM nodes WHERE type IN ('ISSUE','IDENTIFIER') AND label=? ORDER BY path,id LIMIT ?";
    let mut nodes = store.rows(sql, params![strip(question), crate::core::line_no(top)])?;
    nodes.extend(symbols(store, question, top)?);
    let (q, trimmed) = (fold(question), fold(strip(question)));
    let (mut results, mut partial) = (Vec::new(), Vec::new());
    for symbol in nodes.iter().filter(|x| store.scope.in_project(s(x, "path"), project)) {
        let label = fold(s(symbol, "label"));
        let exact = label == trimmed || label == q;
        let node = symbol_result(store, symbol, exact);
        // Candidate symbols (partial parsers, e.g. C++ declarations) never push KB sections down.
        if exact && s(symbol, "status") != "CANDIDATE" { results.push(node) } else { partial.push(node) }
    }
    results.extend(sections);
    results.extend(partial);
    results.sort_by_key(is_history);
    results.truncate(top);
    let terms: Vec<&str> = analysis.groups.iter().map(|g| g.text.as_str()).collect();
    let phrases: Vec<&str> = analysis.phrases.iter().map(|p| p.folded.as_str()).collect();
    let best = ranking.ranked.iter().map(|r| r.matched).max().unwrap_or(0);
    let mut out = as_row(obj! {"results" => results, "candidates" => ranking.candidates, "fts5" => store.fts,
        "match_mode" => ranking.mode,
        "ranking" => "concept groups matched > rank fusion of word FTS, trigram FTS and exact heading/path evidence; history last",
        "ranking_mode" => "rrf", "trigram" => store.trigram.get(), "query_terms" => terms, "expanded" => analysis.expanded.clone(),
        "phrases" => phrases, "coverage" => obj! {"best" => best, "concepts" => analysis.groups.len()},
        "warning" => (!store.fts).then_some(SLOW)});
    if let Some(p) = project {
        out.insert("project".into(), Value::from(p));
    }
    vectors::apply(store, question, &mut out, top, semantic);
    let probe = probe.map(|p| p.join().map_err(|_| KErr::q("The search of the code failed"))).transpose()?.transpose()?;
    let found = probe.map(|p| code_hits(store, question, &p, top, project, &out)).transpose()?.unwrap_or_default();
    if !found.is_empty() {
        out.insert("code".into(), Value::from(found));
    }
    Ok(out)
}

/// Functions and types that fit the question, beside the ranked sections: they never push a section down.
fn code_hits(store: &Store, question: &str, probe: &code::find::Probe, top: usize, project: Option<&str>, out: &Row) -> Res<Vec<Row>> {
    let shown = val(out, "results");
    let known: HashSet<&str> = shown.as_array().into_iter().flatten().filter_map(|r| r.get("id").and_then(Value::as_str)).collect();
    let mut rows = Vec::new();
    for hit in code::find::find(store, question, probe, top.min(CODE_HITS), project)? {
        if !known.contains(hit.symbol.uid.as_str()) {
            let mut row = code::find::present(store, &hit.symbol)?;
            row.insert("score".into(), Value::from(num::round_n(hit.score, 1)));
            row.insert("exact".into(), Value::from(hit.exact));
            rows.push(row);
        }
    }
    Ok(rows)
}

pub fn read_section(store: &Store, id: &str) -> Res<Value> {
    let rows = store.rows("SELECT * FROM sections WHERE id=? OR section_id=? ORDER BY ordering", params![id, id])?;
    let mut sections = Vec::new();
    for sec in &rows {
        let mut result = section_result(store, sec, Value::from(0), false)?;
        if s(&result, "source_status") != "CURRENT" {
            let state = s(&result, "source_status");
            return Err(KErr::q(format!("Source is {state}; update before retrieving line spans")));
        }
        let (text, hash, _) = store.scope.read(s(sec, "path"))?;
        if hash != s(&result, "hash") {
            return Err(KErr::q("Source changed during retrieval; update and retry"));
        }
        let content = span(&splitlines(&text, true), int(sec, "start").unwrap_or(1), int(sec, "end").unwrap_or(0), "");
        result.insert("content".into(), Value::from(&*notes::visible(&content)));
        sections.push(result);
    }
    if sections.is_empty() {
        let Some(node) = store.node_row(id)? else {
            if let Some(found) = read_symbol(store, id)? {
                return Ok(obj! {"sections" => vec![found]});
            }
            return Err(not_found(store, id, "Unknown section/chunk/node ID; search first")?);
        };
        let (text, hash, _) = store.scope.read(s(&node, "path"))?;
        if hash != s(&node, "hash") {
            return Err(KErr::q("Source is STALE; update before retrieving line spans"));
        }
        let content = match (int(&node, "start"), int(&node, "end")) {
            (Some(start), Some(end)) if start > 0 => {
                let lines = if s(&node, "type") == "CODE_SYMBOL" { code_lines(&text, true) } else { splitlines(&text, true) };
                span(&lines, start, end, "")
            }
            _ => String::new(),
        };
        let mut result = present_node(store, &node);
        result.insert("content".into(), Value::from(content));
        sections.push(result);
    }
    Ok(obj! {"sections" => sections})
}

/// The code of a symbol of the code tables.
fn read_symbol(store: &Store, id: &str) -> Res<Option<Row>> {
    if !code::wanted(store) || !code::ready(store)? {
        return Ok(None);
    }
    let Some(symbol) = code::resolve::Resolver::new(store).by_uid(id)? else { return Ok(None) };
    let (text, hash, _) = store.scope.read(&symbol.file.path)?;
    let mut row = code::find::present(store, &symbol)?;
    if hash != s(&row, "hash") {
        return Err(KErr::q("Source is STALE; update before retrieving line spans"));
    }
    row.insert("content".into(), Value::from(span(&code_lines(&text, true), symbol.start, symbol.end, "")));
    Ok(Some(row))
}

// ---------------------------------------------------------------- nodes

pub fn present_node(store: &Store, node: &Row) -> Row {
    let (path, hash) = (s(node, "path"), s(node, "hash"));
    let state = if hash.is_empty() { "BROKEN" } else { store.source_status(path, hash) };
    let shown = |key: &str| if state == "CURRENT" { val(node, key) } else { Value::Null };
    as_row(obj! {"id" => val(node, "id"), "type" => val(node, "type"), "label" => val(node, "label"), "path" => path,
        "heading" => val(node, "heading"), "start" => shown("start"), "end" => shown("end"), "source_status" => state,
        "status" => val(node, "status"), "hash" => hash, "metadata" => metadata(node),
        "project" => store.scope.project(path)})
}

fn lookup(store: &Store, kind: &'static str, message: String, name: &str, rows: &[Row]) -> KErr {
    let entry = |row: &Row| {
        let node = present_node(store, row);
        let keys = ["id", "type", "label", "path", "start"];
        Value::Object(keys.iter().map(|k| ((*k).to_owned(), val(&node, k))).collect())
    };
    let candidates = rows.iter().take(CANDIDATES).map(entry).collect();
    KErr::Lookup(Box::new(LookupFailed { kind, message, name: name.to_owned(), candidates, total: rows.len() }))
}

/// NOT_FOUND with near names: the name inside a label or path, else a similar spelling.
pub fn not_found(store: &Store, value: &str, message: &str) -> Res<KErr> {
    let name = slashes(value);
    let name = strip(&name).trim_matches('/');
    let tail = rx::basename(name);
    let mut rows = Vec::new();
    if len(tail) >= 3 {
        let like = retrieval::like_pattern(tail);
        let sql = "SELECT * FROM nodes WHERE hash != '' AND (label LIKE ? ESCAPE '\\' OR path LIKE ? ESCAPE '\\') \
                   ORDER BY type='SECTION', length(label), path, id LIMIT ?";
        rows = store.rows(sql, params![like, like, crate::core::line_no(CANDIDATES)])?;
    }
    if rows.is_empty() && len(tail) >= 3 {
        rows = similar(store, &casefold(tail))?;
    }
    // functions of most languages are no nodes of the graph
    let code = code::wanted(store) && code::ready(store)? && !code::find::by_name(&code::resolve::Resolver::new(store), strip(value))?.is_empty();
    let hint = if code { format!("{message}. It is a function or type in the code: qkb brief \"{}\"", brief::text::clean(value, 80)) } else { message.to_owned() };
    Ok(lookup(store, "NOT_FOUND", hint, value, &rows))
}

/// Nodes whose label or file name is spelled like `tail`.
fn similar(store: &Store, tail: &str) -> Res<Vec<Row>> {
    let nodes = store.rows("SELECT * FROM nodes WHERE hash != '' AND type != 'SECTION' ORDER BY path,id LIMIT 20000", [])?;
    let mut names: HashMap<String, Vec<&Row>> = HashMap::new();
    for row in &nodes {
        names.entry(casefold(s(row, "label"))).or_default().push(row);
        names.entry(casefold(rx::basename(s(row, "path")))).or_default().push(row);
    }
    // 2 * shorter / (both lengths) is the best ratio two names can reach.
    let n = len(tail) as f64;
    let near = |name: &&str| 2.0 * n.min(len(name) as f64) >= 0.7 * (n + len(name) as f64);
    let spelled: Vec<&str> = names.keys().map(String::as_str).filter(near).collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for close in diff::close_matches(tail, &spelled, CANDIDATES, 0.7) {
        let mut rows = names.get(close).cloned().unwrap_or_default();
        rows.sort_by_key(|r| !is_file_node(r));
        out.extend(rows.into_iter().filter(|r| seen.insert(s(r, "id"))).cloned());
    }
    out.truncate(CANDIDATES); // near names are a proposal: only the listed ones are counted
    Ok(out)
}

/// Files whose path is `value` or ends with it, without case.
pub fn files_by_tail(store: &Store, value: &str) -> Res<Vec<Row>> {
    let tail = casefold(value);
    if tail.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows = store.rows("SELECT * FROM nodes WHERE type IN ('DOCUMENT','CODE_FILE') AND hash != ''", [])?;
    rows.retain(|r| path_tail(s(r, "path"), &tail));
    Ok(rows)
}

/// The one node a name stands for. `suggest` = false skips the search for near names (router probes).
pub fn resolve_node(store: &Store, value: &str, suggest: bool) -> Res<Row> {
    let mut rows: Vec<Row> = store.node_row(value)?.into_iter().collect();
    if rows.is_empty() {
        rows = store.rows("SELECT * FROM nodes WHERE label=? COLLATE NOCASE OR path=?", params![value, value])?;
        let is_file = |r: &Row| is_file_node(r) && s(r, "path") == value;
        if rows.iter().any(is_file) {
            rows.retain(is_file);
        }
    }
    if rows.is_empty() {
        // A unique file name or path tail ("main.cpp", "app/main.cpp") names its file, as in query.
        rows = files_by_tail(store, &bare(value))?;
        if rows.len() > 1 {
            rows.sort_by_key(|r| owned(r, "path"));
            let paths: Vec<&str> = rows.iter().take(CANDIDATES).map(|r| s(r, "path")).collect();
            let message = format!("Ambiguous file name; candidates: {}", paths.join(", "));
            return Err(lookup(store, "AMBIGUOUS", message, value, &rows));
        }
    }
    if rows.is_empty() {
        let message = "Node not found. Search or map first, then use a node ID";
        return Err(if suggest { not_found(store, value, message)? } else { lookup(store, "NOT_FOUND", message.into(), value, &[]) });
    }
    if rows.len() > 1 {
        rows.sort_by_key(|r| (owned(r, "path"), int(r, "start").unwrap_or(0), owned(r, "id")));
        let message = "Ambiguous node label; choose an ID from map/search or scope by exact file path";
        return Err(lookup(store, "AMBIGUOUS", message.into(), value, &rows));
    }
    Ok(rows.remove(0))
}

// ---------------------------------------------------------------- graph

fn edge_state(store: &Store, edge: &Row, nodes: &HashMap<String, (String, String)>) -> String {
    let state = store.source_status(s(edge, "path"), s(edge, "hash"));
    if state != "CURRENT" {
        return state.to_owned();
    }
    for endpoint in ["source", "target"] {
        let Some((path, hash)) = nodes.get(s(edge, endpoint)).filter(|n| !n.1.is_empty()) else { return "BROKEN".into() };
        let state = store.source_status(path, hash);
        if state != "CURRENT" {
            return state.to_owned();
        }
    }
    owned(edge, "state")
}

/// Every edge with its present state, then the approved proposals.
pub fn graph_edges(store: &Store) -> Res<Vec<Row>> {
    let nodes = store.rows("SELECT id,path,hash FROM nodes", [])?;
    let nodes: HashMap<String, (String, String)> =
        nodes.iter().map(|n| (owned(n, "id"), (owned(n, "path"), owned(n, "hash")))).collect();
    let mut edges = store.rows("SELECT * FROM edges ORDER BY id", [])?;
    for edge in &mut edges {
        let state = edge_state(store, edge, &nodes);
        if state == "CURRENT" {
            let evidence = slice(s(edge, "evidence"), 0, Some(350)).to_owned();
            edge.insert("evidence".into(), Value::from(evidence));
        } else {
            for key in ["start", "end", "evidence"] {
                edge.insert(key.into(), Value::Null);
            }
        }
        edge.insert("state".into(), Value::from(state));
    }
    for proposal in store.rows("SELECT * FROM proposals WHERE decision='APPROVED' ORDER BY id", [])? {
        let data = pyjson::loads(s(&proposal, "payload"))?;
        let current = semantic::valid(&semantic::validate(store, &data)?) && s(&proposal, "validation") == "VALID";
        let data = as_row(data);
        let evidence = val(&data, "evidence");
        let first = evidence.get(0).and_then(Value::as_object).cloned().unwrap_or_default();
        let shown = |v: Value| if current { v } else { Value::Null };
        edges.push(as_row(obj! {"id" => val(&proposal, "id"), "source" => val(&data, "source"),
            "target" => val(&data, "target"), "relation" => val(&data, "relation"), "origin" => "INFERRED",
            "state" => state_name(current), "decision" => val(&proposal, "decision"), "rationale" => val(&data, "rationale"),
            "path" => val(&first, "path"), "start" => shown(val(&first, "start")), "end" => shown(val(&first, "end")),
            "evidence" => shown(evidence)}));
    }
    Ok(edges)
}

/// Neighbours of each node: (other node, edge number, walked against its direction).
type Adjacency<'a> = HashMap<&'a str, Vec<(&'a str, usize, bool)>>;

fn adjacency<'a>(edges: &'a [Row], direction: &str, keep: impl Fn(&Row) -> bool) -> Adjacency<'a> {
    let mut out = Adjacency::new();
    for (i, edge) in edges.iter().enumerate().filter(|(_, e)| s(e, "state") == "CURRENT" && keep(e)) {
        let (source, target) = (s(edge, "source"), s(edge, "target"));
        if direction != "in" {
            out.entry(source).or_default().push((target, i, false));
        }
        if direction != "out" {
            out.entry(target).or_default().push((source, i, true));
        }
    }
    out
}

/// How far and where to walk.
pub struct Walk<'a> {
    pub depth: usize,
    /// "in", "out" or "both".
    pub direction: &'a str,
    /// Only dependencies, issues that affect the node and KB sections that cite code.
    pub impact: bool,
    pub top: usize,
    pub project: Option<&'a str>,
}

fn node_ids(store: &Store, sql: &str, keep: impl Fn(&Row) -> bool) -> Res<HashSet<String>> {
    Ok(store.rows(sql, [])?.iter().filter(|r| keep(r)).map(|r| owned(r, "id")).collect())
}

pub fn traverse(store: &Store, start: &str, walk: &Walk<'_>) -> Res<Row> {
    let root = owned(&resolve_node(store, start, true)?, "id");
    let edges = graph_edges(store)?;
    let inside = match walk.project {
        None => None,
        Some(_) => {
            let mut ids = node_ids(store, "SELECT id,path FROM nodes", |r| store.scope.in_project(s(r, "path"), walk.project))?;
            ids.insert(root.clone());
            Some(ids)
        }
    };
    let code = match walk.impact {
        true => node_ids(store, "SELECT id FROM nodes WHERE type IN ('CODE_FILE','CODE_SYMBOL')", |_| true)?,
        false => HashSet::new(),
    };
    let neighbours = adjacency(&edges, walk.direction, |e| {
        let relation = s(e, "relation");
        let affects = relation == "AFFECTS" || (relation == "REFERENCES" && code.contains(s(e, "target")));
        let within = |ids: &HashSet<String>| ids.contains(s(e, "source")) && ids.contains(s(e, "target"));
        (!walk.impact || affects || DEPENDENCIES.contains(&relation)) && inside.as_ref().is_none_or(within)
    });
    let mut queue = VecDeque::from([(root.as_str(), 0)]);
    let mut seen: BTreeSet<&str> = BTreeSet::from([root.as_str()]);
    let (mut selected, mut chosen): (Vec<usize>, HashSet<usize>) = Default::default();
    while seen.len() <= walk.top
        && let Some((node, distance)) = queue.pop_front()
    {
        if distance >= walk.depth {
            continue;
        }
        for (other, edge, _) in neighbours.get(node).into_iter().flatten() {
            if seen.len() < walk.top && seen.insert(other) {
                queue.push_back((other, distance + 1));
            }
            if seen.contains(other) && chosen.insert(*edge) {
                selected.push(*edge);
            }
        }
    }
    let mut nodes = Vec::new();
    for id in seen {
        nodes.extend(store.node_row(id)?.map(|n| present_node(store, &n)));
    }
    let selected: Vec<Row> = selected.into_iter().take(walk.top * 3).filter_map(|i| edges.get(i).cloned()).collect();
    let note = if walk.impact {
        "Incoming dependencies, issues that affect it and KB sections citing code; conservative known impact, not a complete runtime blast radius"
    } else {
        "Direction shown on each edge; co-reference does not establish dependency"
    };
    let mut out = Row::new();
    if let Some(p) = walk.project {
        out.insert("project".into(), Value::from(p));
    }
    out.extend(as_row(obj! {"nodes" => nodes, "edges" => selected, "direction" => walk.direction, "depth" => walk.depth,
                            "note" => note}));
    Ok(out)
}

pub fn find_path(store: &Store, source: &str, target: &str, depth: usize, direction: &str) -> Res<Row> {
    let (src, dst) = (resolve_node(store, source, true)?, resolve_node(store, target, true)?);
    let (src, dst) = (s(&src, "id"), s(&dst, "id"));
    let edges = graph_edges(store)?;
    let neighbours = adjacency(&edges, direction, |_| true);
    let mut queue: VecDeque<(&str, Vec<(usize, bool)>)> = VecDeque::from([(src, Vec::new())]);
    let mut seen = HashSet::from([src]);
    while let Some((node, steps)) = queue.pop_front() {
        if node == dst {
            let step = |(i, reverse): &(usize, bool)| {
                let mut edge = edges.get(*i).cloned().unwrap_or_default();
                edge.insert("traversed_reverse".into(), Value::from(*reverse));
                edge
            };
            let steps: Vec<Row> = steps.iter().map(step).collect();
            let inferred = steps.iter().any(|e| s(e, "origin") == "INFERRED");
            return Ok(as_row(obj! {"found" => true, "source" => src, "target" => dst, "steps" => steps,
                "confidence" => if inferred { "INFERRED" } else { "EXTRACTED" }, "direction" => direction}));
        }
        if steps.len() >= depth {
            continue;
        }
        for (other, edge, reverse) in neighbours.get(node).into_iter().flatten() {
            if seen.insert(other) {
                let mut steps = steps.clone();
                steps.push((*edge, *reverse));
                queue.push_back((other, steps));
            }
        }
        if seen.len() > 10_000 {
            return Err(KErr::q("Path exploration exceeded 10000 nodes; narrow the query"));
        }
    }
    let note = "No current approved path within depth; this does not prove absence of a relationship";
    Ok(as_row(obj! {"found" => false, "depth" => depth, "direction" => direction, "note" => note}))
}

pub fn knowledge_map(store: &Store, top: usize, project: Option<&str>) -> Res<Value> {
    let sql = "SELECT * FROM nodes WHERE type NOT IN ('SECTION','CODE_SYMBOL') ORDER BY path,type,label";
    let mut nodes = store.rows(sql, [])?;
    nodes.retain(|n| store.scope.in_project(s(n, "path"), project));
    nodes.truncate(top);
    let nodes: Vec<Row> = nodes.iter().map(|n| present_node(store, n)).collect();
    let (mut categories, mut projects): (BTreeMap<String, usize>, BTreeMap<(bool, String), usize>) = Default::default();
    for file in store.rows("SELECT path,category FROM files", [])? {
        if store.scope.in_project(s(&file, "path"), project) {
            reports::count(&mut categories, s(&file, "category"));
        }
        let name = store.scope.project(s(&file, "path"));
        *projects.entry((name.is_none(), name.unwrap_or_default())).or_insert(0) += 1;
    }
    let groups: Vec<Value> = categories.iter().map(|(k, n)| obj! {"category" => k.as_str(), "files" => *n}).collect();
    let project_entry = |((none, name), n): (&(bool, String), &usize)| {
        obj! {"project" => (!none).then_some(name.as_str()), "files" => *n}
    };
    let projects: Vec<Value> = projects.iter().map(project_entry).collect();
    let mut out = Row::new();
    if let Some(p) = project {
        out.insert("project".into(), Value::from(p));
    }
    out.extend(as_row(obj! {"nodes" => nodes, "groups" => groups, "projects" => projects,
                            "note" => "Directory-based subsystems are candidates, not discovered business domains"}));
    Ok(Value::Object(out))
}

pub fn explore(store: &Store, question: &str, opts: Search<'_>, depth: usize) -> Res<Row> {
    let mut result = search(store, question, opts)?;
    let (mut nodes, mut edges): (Row, Row) = Default::default();
    let hits = val(&result, "results");
    for hit in hits.as_array().into_iter().flatten().take(3).filter_map(Value::as_object) {
        if s(hit, "source_status") != "CURRENT" {
            continue;
        }
        let id = if s(hit, "section_id").is_empty() { s(hit, "id") } else { s(hit, "section_id") };
        let walk = Walk { depth, direction: "both", impact: false, top: opts.top * 3, project: opts.project };
        let mut graph = traverse(store, id, &walk)?;
        for (kind, all) in [("nodes", &mut nodes), ("edges", &mut edges)] {
            let items = graph.get_mut(kind).map(Value::take);
            for item in items.as_ref().and_then(Value::as_array).into_iter().flatten() {
                all.insert(item.get("id").and_then(Value::as_str).unwrap_or("").to_owned(), item.clone());
            }
        }
    }
    let first = |all: Row, n: usize| Value::from(all.into_iter().take(n).map(|x| x.1).collect::<Vec<_>>());
    result.insert("nodes".into(), first(nodes, opts.top * 3));
    result.insert("edges".into(), first(edges, opts.top * 4));
    let note = "Bounded search + graph orientation. Read exact sections and current code before editing";
    result.insert("note".into(), Value::from(note));
    Ok(result)
}

// ---------------------------------------------------------------- verify

const CAUSES: [&str; 3] = ["AMBIGUOUS", "NOT_FOUND", "ANCHOR_NOT_FOUND"];

/// `verify --links`: every extracted reference grouped by how it resolved at the last update, broken links with file and
/// line. A path in backticks that finds nothing is listed apart (`backtick_paths`): information, not a broken link.
fn link_report(store: &Store, top: usize) -> Res<Value> {
    let sql = "SELECT path,start,evidence,written,anchor,resolution,candidates FROM refs WHERE relation='REFERENCES' \
               ORDER BY path,start";
    let mut rows = store.rows(sql, [])?;
    // KB -> code references are reported apart ("code"), so that the numbers of document links stay comparable.
    rows.retain(|r| code_anchor(s(r, "anchor")).is_none());
    let mut by = BTreeMap::new();
    for r in &rows {
        let resolution = s(r, "resolution");
        reports::count(&mut by, if resolution.is_empty() { "same_file" } else { resolution });
    }
    let n = |rule: &str| by.get(rule).copied().unwrap_or(0);
    let unresolved = rows.iter().filter(|r| CAUSES.contains(&s(r, "resolution")));
    let (links, mentions): (Vec<&Row>, Vec<&Row>) = unresolved.partition(|r| link_row(r));
    let mut groups = Map::new();
    let item = |r: &Row| obj! {"path" => val(r, "path"), "line" => val(r, "start"), "written" => val(r, "written")};
    for cause in CAUSES {
        let mut items = Vec::new();
        let found: Vec<&Row> = links.iter().copied().filter(|r| s(r, "resolution") == cause).collect();
        for r in found.iter().take(top) {
            let mut entry = as_row(item(r));
            if !s(r, "candidates").is_empty() {
                entry.insert("candidates".into(), pyjson::loads(s(r, "candidates"))?);
            }
            if cause == "ANCHOR_NOT_FOUND" {
                entry.insert("anchor".into(), val(r, "anchor"));
            }
            items.push(entry);
        }
        groups.insert(cause.into(), obj! {"count" => found.len(), "items" => items});
    }
    let mut mention_causes = BTreeMap::new();
    mentions.iter().for_each(|r| reports::count(&mut mention_causes, s(r, "resolution")));
    let mention_items: Vec<Value> = mentions.iter().take(top).map(|r| {
        let mut entry = as_row(item(r));
        entry.insert("cause".into(), val(r, "resolution"));
        Value::Object(entry)
    }).collect();
    let outside: Vec<Value> = rows.iter().filter(|r| s(r, "resolution") == "OUTSIDE_INDEX").take(top).map(item).collect();
    let files = store.rows("SELECT path,metadata FROM files", [])?;
    let (mut skipped, mut history) = (0, Vec::new());
    for f in &files {
        let meta = metadata(f);
        skipped += int(&meta, "qkb_skipped_refs").unwrap_or(0);
        if meta.get("qkb_history").is_some_and(pyjson::truthy) {
            history.push(s(f, "path"));
        }
    }
    history.sort_unstable();
    history.truncate(top);
    let resolved = RESOLVED_RULES.iter().map(|r| n(r)).sum::<usize>() + n("same_file");
    Ok(obj! {"references" => rows.len(), "resolved" => resolved, "by_resolution" => reports::counts(&by),
        "broken" => links.len(), "broken_by_cause" => groups,
        "backtick_paths" => obj! {"count" => mentions.len(), "by_cause" => reports::counts(&mention_causes),
            "note" => "file names in backticks that lead to no single file: no edge, not a broken link",
            "items" => mention_items},
        "outside_index" => obj! {"count" => n("OUTSIDE_INDEX"),
            "note" => "existing files the index does not hold; no edge created", "items" => outside},
        "skipped_not_a_path" => skipped, "history_files_without_edges" => history,
        "code" => reports::code_link_report(store, top)?, "includes" => reports::include_report(store, top)?,
        "packs" => packs::summary(&store.cfg), "issues" => reports::issue_report(store, top)?,
        "parsers" => reports::parser_coverage(store)?,
        "note" => "AMBIGUOUS = several files of the same name in the project; write the path. NOT_FOUND = no indexed file \
                   matches. Only links count as broken. code: KB references to code files (no edge when unresolved); line \
                   spans checked against the code file hash of the last KB update (STALE) and its current length (LINE_OUT_OF_RANGE)."})
}

/// `PRAGMA integrity_check`, first row.
pub fn integrity(store: &Store) -> Res<String> {
    Ok(store.row("PRAGMA integrity_check", [])?.map_or_else(String::new, |r| owned(&r, "integrity_check")))
}

pub fn verify(store: &Store, links: bool, top: usize) -> Res<Row> {
    let integrity = integrity(store)?;
    let mut result = status(store, true)?;
    let broken = graph_edges(store)?;
    let broken = broken.iter().filter(|e| s(e, "state") != "CURRENT");
    let mut problems: Vec<Value> =
        broken.map(|e| obj! {"id" => val(e, "id"), "state" => val(e, "state"), "path" => val(e, "path")}).collect();
    for f in store.rows("SELECT path,metadata FROM files", [])? {
        if s(&metadata(&f), "parse_status") == "BROKEN" {
            let reason = "Python syntax could not be parsed";
            problems.push(obj! {"path" => val(&f, "path"), "state" => "BROKEN", "reason" => reason});
        }
    }
    let ok = integrity == "ok" && s(&result, "state") == "CURRENT" && problems.is_empty();
    result.insert("sqlite_integrity".into(), Value::from(integrity));
    result.insert("problems".into(), Value::from(problems));
    result.insert("ok".into(), Value::from(ok));
    if links {
        result.insert("links".into(), link_report(store, top)?);
    }
    result.insert("sources".into(), sources::check(store, top)?); // a report as well: a page to look at again is no error
    result.extend(kbchecks::structure_warnings(store, top)?); // warnings only; "ok" above is unchanged
    Ok(result)
}
