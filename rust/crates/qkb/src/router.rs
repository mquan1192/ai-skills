//! Port of plugins/q-kb/engine/scripts/router.py @db38c6f011ad (RS-09).
//!
//! `query`: deterministic routing of one question to an existing command. No model is called. The keyword lists come from
//! the configuration (`query_routes`, per route and language); the output always names the route and the reason, so that
//! the caller can run another command when the route is not the one it wanted.

use crate::core::{Cfg, KErr, Res, Row, Store, fold, owned, s, texts};
use crate::engine::{self, Search, Walk};
use crate::retrieval::{self, CJK};
use crate::rx::{self, slashes};
use qlib::obj;
use qlib::pyjson::Value;
use qlib::re::{Match, Re, StaticRe, escape, flags};
use qlib::re_static;
use qlib::text::{char_col, len, slice, split_ws, strip};
use std::cmp::Reverse;

// T-2: matched against single words. In order: path with a slash; file name with a suffix; a::b; camelCase / CamelCase;
// snake_case; Class.method; codes such as ABC-123; codes with several parts such as REQ-USER-01.
re_static!(
    IDENTIFIER,
    r"^(?:[\w.-]*/[\w./-]+|[\w-]+\.[A-Za-z0-9]{1,5}|[A-Za-z_]\w*::\w+(?:::\w+)*|[a-z]+[A-Z]\w*|[A-Z][a-z0-9]+[A-Z]\w*|[A-Za-z]\w*_\w+|[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)+|[A-Z]{2,}[A-Z0-9]*-?\d+[A-Z0-9]*|(?=[A-Z0-9-]*\d)[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)+)$"
);
re_static!(ARROW, r"(.+?)\s*(?:->|→|⇒)\s*(.+)");
re_static!(OBJECT_WORD, r#"[^\s"'`?,;()]+"#);

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 3] {
    [&IDENTIFIER, &ARROW, &OBJECT_WORD]
}

/// A configured keyword; `*` marks an object slot (used by the path route).
fn keyword_regex(phrase: &str) -> Option<Re> {
    let word = |p: &str| if rx::hit(&CJK, p) { escape(p) } else { format!(r"(?<!\w){}(?!\w)", escape(p)) };
    let phrase = fold(phrase);
    let mut parts = phrase.split('*').map(strip).peekable();
    let mut regex = parts.next().filter(|p| !p.is_empty()).map(word).unwrap_or_default();
    while let Some(part) = parts.next() {
        match (part.is_empty(), parts.peek()) {
            (false, _) => regex.push_str(&format!(r"\s*(.+?)\s*{}", word(part))),
            (true, None) => regex.push_str(r"\s*(.+)$"),
            (true, Some(_)) => regex.push_str(r"\s*(.+?)\s*"),
        }
    }
    Re::new(&regex, flags::PY_DOLLAR).ok()
}

/// A configured keyword found in the question.
struct Hit {
    word: String,
    language: String,
    /// Character span in the folded question.
    span: (usize, usize),
    /// The two objects of a path question.
    objects: Option<(String, String)>,
}

impl Hit {
    fn reason(&self) -> String {
        format!("keyword '{}' ({})", self.word, self.language)
    }
}

/// Every configured keyword of a route found in the folded question, in configuration order.
fn keywords(cfg: &Cfg, route: &str, text: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    let languages = cfg.get("query_routes").and_then(|r| r.get(route)).and_then(Value::as_object);
    for (language, words) in languages.into_iter().flatten() {
        for word in texts(words) {
            let re = keyword_regex(word);
            if let Some(m) = re.as_ref().and_then(|re| re.search(text)) {
                let both = |m: &Match<'_>| Some((m.group(1)?.to_owned(), m.group(2)?.to_owned()));
                hits.push(Hit {
                    word: word.to_owned(),
                    language: language.clone(),
                    span: (char_col(text, m.start()), char_col(text, m.end())),
                    objects: both(&m),
                });
            }
        }
    }
    hits
}

/// A graph node for a written object: node ID, exact path or label, or a unique file name / path tail.
fn node_for(store: &Store, phrase: &str) -> Res<Option<Row>> {
    let phrase = phrase.trim_matches([' ', '\t', '"', '\'', '`', '?', '.', ',', ':', ';', '(', ')', '[', ']']);
    if phrase.is_empty() {
        return Ok(None);
    }
    match engine::resolve_node(store, phrase, false) {
        Ok(node) => return Ok(Some(node)),
        Err(KErr::Q(_) | KErr::Lookup(_)) => {}
        Err(e) => return Err(e),
    }
    let mut files = engine::files_by_tail(store, &slashes(phrase))?;
    Ok(if files.len() == 1 { files.pop() } else { None })
}

/// The object of a related / impact question: words shaped like identifiers first, then the rest of the sentence.
fn object(store: &Store, question: &str, keyword: Option<(usize, usize)>) -> Res<Option<Row>> {
    let at = |n: usize| isize::try_from(n).unwrap_or(isize::MAX);
    let rest = keyword.map_or_else(
        || question.to_owned(),
        |(a, b)| format!("{} {}", slice(question, 0, Some(at(a))), slice(question, at(b), None)),
    );
    let words = rx::all(&OBJECT_WORD, &rest);
    let mut words: Vec<&str> = words.iter().map(|m| m.as_str()).filter(|w| rx::hit(&IDENTIFIER, w.trim_matches('.'))).collect();
    words.sort_by_key(|w| Reverse(len(w)));
    for word in words {
        if let Some(node) = node_for(store, word.trim_matches('.'))? {
            return Ok(Some(node));
        }
    }
    node_for(store, &rest)
}

/// The name of a node as an argument of another command.
fn argument(node: &Row) -> &str {
    if matches!(s(node, "type"), "DOCUMENT" | "CODE_FILE") { s(node, "path") } else { s(node, "id") }
}

fn done(route: &str, reason: String, arguments: Option<Value>, result: Row) -> Row {
    let mut out = Row::new();
    out.insert("route".into(), Value::from(route));
    out.insert("reason".into(), Value::from(reason));
    if let Some(a) = arguments {
        out.insert("arguments".into(), a);
    }
    out.extend(result);
    out
}

pub fn query(store: &Store, question: &str, opts: Search<'_>, depth: usize) -> Res<Row> {
    if strip(question).is_empty() {
        return Err(KErr::q("Empty question"));
    }
    let (text, cfg) = (fold(question), &store.cfg);
    // 1. path: "from A to B" / "A -> B" with two known nodes.
    let mut pairs: Vec<(String, String, String)> = Vec::new();
    if let Some(m) = rx::search(&ARROW, question) {
        pairs.push((m.group_str(1).to_owned(), m.group_str(2).to_owned(), "arrow".into()));
    }
    for hit in keywords(cfg, "path", &text) {
        let why = hit.reason();
        pairs.extend(hit.objects.map(|(a, b)| (a, b, why)));
    }
    for (left, right, why) in pairs {
        let (Some(src), Some(dst)) = (object(store, &left, None)?, object(store, &right, None)?) else { continue };
        let found = engine::find_path(store, s(&src, "id"), s(&dst, "id"), depth, "out")?;
        let arguments = obj! {"source" => argument(&src), "target" => argument(&dst)};
        return Ok(done("path", format!("{why} with two known nodes"), Some(arguments), found));
    }
    // 2. impact and 3. related: a keyword and one known node.
    for route in ["impact", "related"] {
        let Some(hit) = keywords(cfg, route, &text).into_iter().next() else { continue };
        // Keyword offsets are on the folded text; folding keeps the length of Latin and kana text.
        let source = if len(&text) == len(question) { question } else { &text };
        let Some(node) = object(store, source, Some(hit.span))? else { continue };
        let impact = route == "impact";
        let direction = if impact { "in" } else { "both" };
        let walk = Walk { depth, direction, impact, top: opts.top * 6, project: opts.project };
        let result = engine::traverse(store, s(&node, "id"), &walk)?;
        let reason = format!("{} and known node '{}'", hit.reason(), owned(&node, "label"));
        return Ok(done(route, reason, Some(obj! {"node" => argument(&node)}), result));
    }
    // 4. explore: "how does / như thế nào / 仕組み".
    if let Some(hit) = keywords(cfg, "explore", &text).into_iter().next() {
        let reason = format!("{}: search plus graph context", hit.reason());
        return Ok(done("explore", reason, None, engine::explore(store, question, opts, depth)?));
    }
    // 5. exact: the whole question is one identifier, file name, path or code.
    let words = split_ws(question);
    if words.len() <= 2 && words.iter().all(|w| rx::hit(&IDENTIFIER, w)) {
        let reason = "identifier, file name, path or code: exact search and symbols";
        return Ok(done("exact", reason.into(), None, engine::search(store, question, opts)?));
    }
    // 6. Text search with the glossary bridge.
    let expanded = !retrieval::analyse(store, question)?.expanded.is_empty();
    let reason = if expanded { "text search with glossary expansion" } else { "text search" };
    Ok(done("text", reason.into(), None, engine::search(store, question, opts)?))
}
