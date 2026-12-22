//! `path:line` → the symbol that holds the line.

use super::index::{Index, containing};
use super::pages::plain;
use qlib::pyjson::{Map, Value};
use qlib::re_static;
use qlib::text::{len, strip};
use std::cmp::Reverse;
use std::collections::HashMap;

re_static!(pub REF, r"^\s*`?(?P<path>[^`:]+?(?:\.[\w]+)?)(?::(?P<l1>\d+)(?:\s*[-–]\s*(?P<l2>\d+))?)?`?\s*$");

/// An index with its files by base name.
pub struct Loaded {
    pub ix: Index,
    by_name: HashMap<String, Vec<String>>,
}

impl Loaded {
    pub fn new(ix: Index) -> Loaded {
        let mut by_name: HashMap<String, Vec<String>> = HashMap::new();
        for (k, f) in ix.files.iter() {
            by_name.entry(base(&f.rel).to_owned()).or_default().push(k.to_owned());
        }
        Loaded { ix, by_name }
    }
}

fn base(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// A reference to look up.
#[derive(Debug, Clone, Default)]
pub struct Query {
    pub path: Option<String>,
    pub line: Option<i64>,
    pub line2: Option<i64>,
    /// `X/` = `path/`, on top of the aliases of the index.
    pub aliases: Vec<(String, String)>,
    /// Parts of a path that narrow an ambiguous match.
    pub hints: Vec<String>,
    /// Prefixes that the page declares for its bare references.
    pub base: Vec<String>,
}

impl Query {
    /// `"src/a.cpp:12-20"`, with or without backticks.
    pub fn parse(text: &str) -> Query {
        let Some(m) = REF.get().and_then(|r| r.match_start(text)) else { return Query::default() };
        let line = |k: &str| m.name(k).and_then(qlib::text::py_int);
        Query {
            path: m.name("path").map(|p| strip(p).to_owned()),
            line: line("l1"),
            line2: line("l2"),
            ..Query::default()
        }
    }
}

/// Replace the longest alias, at most four times.
fn expand(path: &str, aliases: &[(String, String)]) -> String {
    let mut p = path.to_owned();
    for _ in 0..4 {
        let hit = aliases.iter().find_map(|(k, v)| {
            if k.ends_with('/') { p.strip_prefix(k.as_str()).map(|rest| format!("{v}{rest}")) } else { (p == *k).then(|| v.clone()) }
        });
        let Some(next) = hit else { break };
        p = next;
    }
    p
}

/// Aliases of the index, then those of the query; longest first.
fn all_aliases(ix: &Index, q: &Query) -> Vec<(String, String)> {
    let mut all: Map<String, Value> = ix.aliases.clone();
    for (k, v) in &q.aliases {
        all.insert(k.clone(), v.as_str().into());
    }
    let mut list: Vec<(String, String)> = all.iter().map(|(k, v)| (k.clone(), plain(v))).collect();
    list.sort_by_key(|(k, _)| Reverse(len(k)));
    list
}

/// The keys that a path may mean; `None` = a path in the KB that belongs to another source tree.
fn candidates(l: &Loaded, q: &Query, path: &str) -> Option<Vec<String>> {
    let ix = &l.ix;
    let mut p = path.replace('\\', "/");
    p = strip(&p).to_owned();
    while let Some(rest) = p.strip_prefix("./") {
        p = rest.to_owned();
    }
    let prefix = ix.strip_prefixes.iter().filter_map(Value::as_str).find(|x| !x.is_empty() && p.starts_with(x));
    if let Some(rest) = prefix.and_then(|x| p.strip_prefix(x)) {
        p = rest.to_owned();
    }
    let aliases = all_aliases(ix, q);
    p = expand(&p, &aliases);
    // a path in the KB copy of a tree → the key of the file
    let from_kb = |p: &str| {
        let t = ix.trees.iter().find(|t| !t.kb_path.is_empty() && p.starts_with(&t.kb_path))?;
        Some(format!("{}{}", t.alias, p.strip_prefix(t.kb_path.as_str())?))
    };
    let kb_root = |kb: &str| format!("{}/", kb.split('/').next().unwrap_or(kb));
    if ix.trees.iter().any(|t| !t.kb_path.is_empty() && p.starts_with(&kb_root(&t.kb_path))) {
        let key = from_kb(&p)?;
        return Some(if ix.files.get(&key).is_some() { vec![key] } else { Vec::new() });
    }
    for b in &q.base {
        let mut k = expand(&format!("{}{p}", b.replace('\\', "/")), &aliases);
        if k.starts_with("src/") {
            k = from_kb(&k).unwrap_or(k);
        }
        if ix.files.get(&k).is_some() {
            return Some(vec![k]);
        }
    }
    let mut out: Vec<String> = Vec::new();
    for t in &ix.trees {
        let k = if !t.alias.is_empty() && p.starts_with(&t.alias) { p.clone() } else { format!("{}{p}", t.alias) };
        if ix.files.get(&k).is_some() && !out.contains(&k) {
            out.push(k);
        }
    }
    if ix.trees.len() == 1 && out.len() == 1 {
        return Some(out);
    }
    for k in l.by_name.get(base(&p)).into_iter().flatten() {
        let Some(f) = ix.files.get(k) else { continue };
        let full = f.path();
        if (full.ends_with(&format!("/{p}")) || f.rel == p || full == p) && !out.contains(k) {
            out.push(k.clone());
        }
    }
    Some(out)
}

/// The result as JSON; `status`: found, no-symbol, unsupported, not-code, not-parsed, line-out-of-range, no-file,
/// ambiguous, other-tree, bad-ref, no-line.
pub fn resolve(l: &Loaded, q: &Query) -> Map<String, Value> {
    let mut res = Map::new();
    res.insert("status".into(), "bad-ref".into());
    res.insert("ref_path".into(), q.path.as_deref().into());
    res.insert("line".into(), q.line.into());
    res.insert("line2".into(), q.line2.into());
    let status = status(l, q, &mut res);
    res.insert("status".into(), status.into());
    res
}

fn status(l: &Loaded, q: &Query, res: &mut Map<String, Value>) -> &'static str {
    let ix = &l.ix;
    let mut put = |k: &str, v: Value| {
        res.insert(k.to_owned(), v);
    };
    let Some(path) = q.path.as_deref().filter(|p| !p.is_empty()) else { return "bad-ref" };
    let Some(mut keys) = candidates(l, q, path) else { return "other-tree" };
    if keys.len() > 1 {
        let hint = |k: &String| q.hints.iter().any(|h| k.contains(h.replace('\\', "/").trim_matches('/')));
        let narrowed: Vec<String> = keys.iter().filter(|k| hint(k)).cloned().collect();
        if !narrowed.is_empty() {
            keys = narrowed;
        }
    }
    let (key, f) = match keys.as_slice() {
        [] => return "no-file",
        [one] => match ix.files.get(one) {
            Some(f) => (one, f),
            None => return "no-file",
        },
        _ => {
            keys.sort();
            put("candidates", keys.into());
            return "ambiguous";
        }
    };
    let label = ix.trees.iter().find(|t| t.alias == f.tree).map_or("", |t| t.label.as_str());
    put("file", key.as_str().into());
    put("tree", f.tree.as_str().into());
    put("tree_label", label.into());
    if f.status != "other" {
        put("page", f.page.as_str().into());
        put("anchor", f.anchor.as_str().into());
        put("link", format!("code-map/{}#{}", f.page, f.anchor).into());
    }
    match f.status.as_str() {
        "unsupported" => return "unsupported",
        "other" => return "not-code",
        "large" | "binary" => return "not-parsed",
        _ => {}
    }
    let Some(line) = q.line else { return "no-line" };
    if line < 1 || usize::try_from(line).map_or(true, |n| n > f.lines.max(1)) {
        return "line-out-of-range";
    }
    let at = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    let mut hit = containing(f, line);
    let mut via = "contains";
    if hit.and_then(|k| f.symbols.get(k)).is_some_and(|s| line < at(s.begin)) {
        via = "doc-comment";
    }
    if let (None, Some(line2)) = (hit, q.line2.filter(|x| *x > line)) {
        let later = f.symbols.iter().enumerate().filter(|(_, s)| line < at(s.first_line()) && at(s.first_line()) <= line2);
        hit = later.min_by_key(|(_, s)| (s.first_line(), Reverse(s.end))).map(|x| x.0);
        if hit.is_some() {
            via = "range-start";
        }
    }
    let Some(s) = hit.and_then(|k| f.symbols.get(k)) else { return "no-symbol" };
    put("via", via.into());
    put("symbol", s.name.as_str().into());
    put("kind", (&*s.kind).into());
    put("sym_line", s.line.into());
    put("sym_begin", s.begin.into());
    put("sym_end", s.end.into());
    if let Some(line2) = q.line2 {
        let second = containing(f, line2);
        put("same_symbol_for_range", (second == hit).into());
        if let Some(s2) = second.filter(|_| second != hit).and_then(|k| f.symbols.get(k)) {
            put("symbol2", s2.name.as_str().into());
        }
    }
    put("suggested", format!("`{}` → `{}` (line {line}, src {label})", base(&f.rel), s.name).into());
    "found"
}
