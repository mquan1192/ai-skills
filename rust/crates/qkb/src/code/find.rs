//! Code symbols that a question names: by name, by a part of a name, by signature and by the comment above.

use super::resolve::{Resolver, Symbol};
use super::words_of;
use crate::core::{Res, Row, Store, fold};
use crate::retrieval::{Analysis, fts_phrase};
use crate::rx::unique;
use qlib::obj;
use qlib::pyjson::Value;
use qlib::text::strip;
use rusqlite::params;
use std::cmp::Reverse;
use std::rc::Rc;

const CANDIDATES: i64 = 300;

/// A symbol with its score; `exact`: the question is its name.
pub struct Hit {
    pub symbol: Rc<Symbol>,
    pub score: f64,
    pub exact: bool,
}

/// The question as one name: `Store::open`, `open`, `core.rs · fold` is not one.
fn as_name(question: &str) -> Option<&str> {
    let q = strip(question).trim_end_matches("()");
    (!q.is_empty() && q.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '-' | '~' | '$'))).then_some(q)
}

/// Symbols whose whole name, or its last parts, are `name`.
pub fn by_name(r: &Resolver<'_>, name: &str) -> Res<Vec<Rc<Symbol>>> {
    let last = name.rsplit([':', '.']).next().unwrap_or("");
    let want = name.replace("::", ".").to_lowercase();
    let mut out = Vec::new();
    for s in r.named(if last.is_empty() { name } else { last })?.iter() {
        let own = s.name.replace("::", ".").to_lowercase();
        if own == want || own.strip_suffix(&want).is_some_and(|b| b.ends_with('.')) {
            out.push(s.clone());
        }
    }
    let exact = |s: &Rc<Symbol>| s.name == name || s.short() == name;
    out.sort_by_key(|s| (!exact(s), s.kind == "impl", s.test, s.kind == "decl", s.file.path.clone(), s.start));
    Ok(out)
}

pub fn find(store: &Store, question: &str, analysis: &Analysis, top: usize, project: Option<&str>) -> Res<Vec<Hit>> {
    let r = Resolver::new(store);
    let mut out: Vec<Hit> = Vec::new();
    if let Some(name) = as_name(question) {
        for symbol in by_name(&r, name)? {
            if store.scope.in_project(&symbol.file.path, project) {
                out.push(Hit { symbol, score: 100.0, exact: true });
            }
        }
        if out.len() >= top {
            out.truncate(top);
            return Ok(out);
        }
    }
    // One group per concept: its words, and those of its translations.
    let mut groups: Vec<Vec<String>> = Vec::new();
    for g in &analysis.groups {
        let words = g.alternatives.iter().flat_map(|a| {
            let split = words_of(a);
            let words: Vec<String> = split.split_whitespace().map(fold).collect();
            words
        });
        let words: Vec<String> = unique(words.filter(|w| w.len() > 1).collect());
        if !words.is_empty() {
            groups.push(words);
        }
    }
    if let Some(name) = as_name(question).filter(|n| n.contains(|c: char| c.is_uppercase() || matches!(c, '_' | ':' | '.' | '-'))) {
        groups.extend(words_of(name).split_whitespace().filter(|w| w.len() > 1).map(|w| vec![fold(w)]));
    }
    groups.sort();
    groups.dedup();
    if groups.is_empty() {
        return Ok(out);
    }
    let term = |w: &String| if w.len() >= 4 { format!("{}*", fts_phrase(w)) } else { fts_phrase(w) };
    let all = unique(groups.iter().flatten().map(term).collect()).join(" OR ");
    let sql = "SELECT rowid, bm25(code_fts, 10, 1, 4, 2) FROM code_fts WHERE code_fts MATCH ? ORDER BY 2 LIMIT ?";
    let mut stmt = store.db.prepare_cached(sql)?;
    let Ok(rows) = stmt.query_map(params![all, CANDIDATES], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))) else { return Ok(out) };
    let mut ranked = Vec::new();
    for row in rows {
        let (id, bm25) = row?;
        let Some(symbol) = r.by_id(id)? else { continue };
        if symbol.kind == "impl" || !store.scope.in_project(&symbol.file.path, project) || out.iter().any(|h| h.symbol.id == id) {
            continue;
        }
        let (name, doc) = (words_of(&symbol.name), fold(&symbol.doc));
        let (sig, path) = (fold(&words_of(&symbol.sig)), words_of(&symbol.file.path));
        let holds = |text: &str, w: &str| text.split(|c: char| !c.is_alphanumeric()).any(|t| t == w || same_stem(t, w));
        let mut cover = 0.0;
        for g in &groups {
            let field = [(&name, 1.0), (&doc, 0.9), (&sig, 0.7), (&path, 0.6)];
            cover += field.into_iter().filter(|(text, _)| g.iter().any(|w| holds(text, w))).map(|x| x.1).fold(0.0, f64::max);
        }
        let cover = cover / groups.len() as f64;
        let kind = if symbol.callable() || symbol.is_type() { 1.0 } else { 0.8 };
        let score = -bm25 * (0.3 + cover) * kind * if symbol.test { 0.6 } else { 1.0 };
        ranked.push(Hit { symbol, score, exact: false });
    }
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| (&a.symbol.file.path, a.symbol.start).cmp(&(&b.symbol.file.path, b.symbol.start))));
    // a declaration and its definition are one hit
    for hit in ranked {
        if out.len() >= top {
            break;
        }
        if !out.iter().any(|h| h.symbol.same(&hit.symbol)) {
            out.push(hit);
        }
    }
    out.sort_by_key(|h| Reverse(h.exact));
    Ok(out)
}

/// `secrets` and `secret`, `parsing` and `parse`.
fn same_stem(a: &str, b: &str) -> bool {
    let n = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    n >= 4 && a.len().max(b.len()) - n <= 3
}

/// A symbol as a search result and as the answer of `read`.
pub fn present(store: &Store, s: &Symbol) -> Res<Row> {
    let hash = store.row("SELECT hash FROM files WHERE path=?", params![s.file.path])?.map(|r| crate::core::owned(&r, "hash")).unwrap_or_default();
    let state = store.source_status(&s.file.path, &hash);
    let shown = |n: i64| if state == "CURRENT" { Value::from(n) } else { Value::Null };
    let v = obj! {"id" => s.uid.as_str(), "type" => "CODE_SYMBOL", "label" => s.name.as_str(), "kind" => s.kind.as_str(),
        "path" => s.file.path.as_str(), "start" => shown(s.start), "end" => shown(s.end), "signature" => s.sig.as_str(),
        "comment" => s.doc.as_str(), "test" => s.test, "source_status" => state, "hash" => hash};
    Ok(match v {
        Value::Object(m) => m,
        _ => Row::new(),
    })
}
