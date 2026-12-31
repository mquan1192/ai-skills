//! Code symbols that a question names: by name, by a part of a name, by signature and by the comment above.

use super::resolve::{Resolver, Symbol};
use super::words_of;
use crate::core::{Res, Row, Store, fold};
use crate::retrieval::{Analysis, fts_phrase};
use crate::rx::{self, unique};
use qlib::obj;
use qlib::pyjson::Value;
use qlib::text::strip;
use rusqlite::{Connection, params};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const CANDIDATES: i64 = 150;
/// Symbols whose exact score is worked out, at least.
const SCORED: usize = 1500;
/// Symbols that a sentence names, at most: the rest of the sentence is asked for as well.
const NAMED: usize = 3;
/// Words of a question about code that say nothing about which code.
const ABOUT_CODE: [&str; 10] = ["defined", "declared", "implemented", "definition", "declaration", "implementation", "function", "method", "where", "which"];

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
    // `tokenizer.New`, `hash::sha256`: the package or the module of the file stands in front
    if out.is_empty()
        && let Some((front, _)) = want.rsplit_once('.')
    {
        let holds = |s: &&Rc<Symbol>| {
            let module = format!(".{}.{}", s.file.dir, rx::stem(&s.file.path)).replace('/', ".").to_lowercase();
            let front = format!(".{front}");
            module.ends_with(&front) || format!(".{}", s.file.dir).replace('/', ".").to_lowercase().ends_with(&front)
        };
        out.extend(r.named(last)?.iter().filter(|s| s.container().is_empty()).filter(holds).cloned());
    }
    let exact = |s: &Rc<Symbol>| s.name == name || s.short() == name;
    out.sort_by_key(|s| (!exact(s), s.kind == "impl", s.test, s.kind == "decl", s.file.path.clone(), s.start));
    Ok(out)
}

/// The names of code in a sentence: `where is parseHeader defined`, `who calls Store::open`.
fn names_in(question: &str) -> impl Iterator<Item = &str> {
    question.split(|c: char| c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | ')' | ',' | ';' | '?' | '!')).map(|w| w.trim_matches(['.', ':'])).filter(|w| {
        let inner = |c: char| matches!(c, '_' | '.') || c.is_uppercase();
        w.len() > 2 && as_name(w).is_some() && (w.contains("::") || w.chars().skip(1).any(inner) && w.chars().any(char::is_lowercase))
    })
}

/// What the search index says about the words of a question. It needs no `Store`, so that it runs beside the search of
/// the sections.
pub struct Probe {
    /// One group per concept: its words, and those of its translations.
    groups: Vec<Vec<String>>,
    /// Row and score, best first.
    ranked: Vec<(i64, f64)>,
    /// Which symbols hold each group in their lines: those words are not kept, so only the index can say it.
    holding: Vec<HashSet<i64>>,
}

impl Probe {
    pub fn new(question: &str, analysis: &Analysis) -> Probe {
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
        let telling = |g: &Vec<String>| !g.iter().any(|w| ABOUT_CODE.contains(&w.as_str()));
        if groups.iter().any(telling) {
            groups.retain(telling);
        }
        Probe { groups, ranked: Vec::new(), holding: Vec::new() }
    }

    pub fn run(mut self, db: &Connection) -> Res<Probe> {
        if self.groups.is_empty() {
            return Ok(self);
        }
        let term = |w: &String| if w.len() >= 4 { format!("{}*", fts_phrase(w)) } else { fts_phrase(w) };
        let mut stmt = db.prepare("SELECT rowid FROM code_fts WHERE code_fts MATCH ?")?;
        for g in &self.groups {
            let ask = format!("text : ({})", g.iter().map(term).collect::<Vec<_>>().join(" OR "));
            self.holding.push(stmt.query_map(params![ask], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default());
        }
        // The exact score costs the most, and a long question touches half of the symbols: it is worked out for those that
        // hold the most groups.
        let mut count: HashMap<i64, usize> = HashMap::new();
        for id in self.holding.iter().flatten() {
            *count.entry(*id).or_default() += 1;
        }
        let least = (1..=self.groups.len()).rev().find(|n| count.values().filter(|c| *c >= n).count() >= SCORED).unwrap_or(1);
        let ids: Vec<String> = count.iter().filter(|(_, n)| **n >= least).map(|(id, _)| id.to_string()).collect();
        let only = if least > 1 { format!("AND +rowid IN ({})", ids.join(",")) } else { String::new() };
        let all = unique(self.groups.iter().flatten().map(term).collect()).join(" OR ");
        let mut stmt = db.prepare(&format!("SELECT rowid, bm25(code_fts, 6, 1, 3, 6, 0.5) FROM code_fts WHERE code_fts MATCH ? {only} ORDER BY 2 LIMIT ?"))?;
        if let Ok(rows) = stmt.query_map(params![all, CANDIDATES], |r| Ok((r.get(0)?, r.get(1)?))) {
            self.ranked = rows.collect::<Result<_, _>>()?;
        }
        Ok(self)
    }
}

/// The symbols that fit a question, with what `Probe::run` read for it.
pub fn find(store: &Store, question: &str, probe: &Probe, top: usize, project: Option<&str>) -> Res<Vec<Hit>> {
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
    } else {
        let names: Vec<&str> = names_in(question).collect();
        let mut named: Vec<Rc<Symbol>> = Vec::new();
        for name in &names {
            let list = by_name(&r, name)?;
            let as_written = |s: &Rc<Symbol>| s.name == *name || s.short() == *name;
            let written = list.iter().any(as_written);
            named.extend(list.into_iter().filter(|s| !written || as_written(s)));
        }
        // `DataSet upload_documents`: the method that both names fit comes first
        named.sort_by_key(|s| Reverse(names.iter().filter(|n| s.short() == **n || s.container() == **n).count()));
        for symbol in named {
            if out.len() < NAMED && store.scope.in_project(&symbol.file.path, project) && !out.iter().any(|h| h.symbol.same(&symbol)) {
                out.push(Hit { symbol, score: 100.0, exact: true });
            }
        }
    }
    let groups = &probe.groups;
    if groups.is_empty() {
        return Ok(out);
    }
    let asked: HashSet<String> = words_of(question).split_whitespace().map(fold).collect();
    let mut ranked = Vec::new();
    for (id, bm25) in &probe.ranked {
        let (id, bm25) = (*id, *bm25);
        let Some(symbol) = r.by_id(id)? else { continue };
        if symbol.kind == "impl" || !store.scope.in_project(&symbol.file.path, project) || out.iter().any(|h| h.symbol.id == id) {
            continue;
        }
        let (name, doc) = (words_of(&symbol.name), fold(&symbol.doc));
        let (sig, path) = (fold(&words_of(&symbol.sig)), words_of(&symbol.file.path));
        let holds = |text: &str, w: &str| text.split(|c: char| !c.is_alphanumeric()).any(|t| t == w || same_stem(t, w));
        let mut cover = 0.0;
        for (g, holding) in groups.iter().zip(&probe.holding) {
            let field = [(&name, 1.0), (&doc, 0.8), (&sig, 0.7), (&path, 0.9)];
            let body = if holding.contains(&id) { 1.0 } else { 0.0 };
            cover += field.into_iter().filter(|(text, _)| g.iter().any(|w| holds(text, w))).map(|x| x.1).fold(body, f64::max);
        }
        let cover = cover / groups.len() as f64;
        // The weights come from 132 questions about two projects.
        // `chat list sessions` is `Chat.list_sessions`, more than `ListChatSessionsRequest`
        let own: Vec<&str> = name.split_whitespace().collect();
        let of_name = own.iter().filter(|w| asked.contains(**w)).count() as f64 / own.len().max(1) as f64;
        let kind = if symbol.callable() { 1.0 } else if symbol.is_type() { 0.7 } else { 0.4 };
        let score = -bm25 * (0.15 + cover * cover) * (1.0 + 0.3 * of_name) * kind * if symbol.test { 0.6 } else { 1.0 };
        ranked.push(Hit { symbol, score, exact: false });
    }
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| (&a.symbol.file.path, a.symbol.start).cmp(&(&b.symbol.file.path, b.symbol.start))));
    // a declaration and its definition are one hit
    for hit in ranked {
        if out.len() >= top {
            break;
        }
        match out.iter_mut().find(|h| h.symbol.same(&hit.symbol)) {
            Some(known) if known.symbol.kind == "decl" && hit.symbol.kind != "decl" => known.symbol = hit.symbol,
            Some(_) => {}
            None => out.push(hit),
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

