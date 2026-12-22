//! Port of plugins/q-kb/engine/scripts/parser_cpp.py @bb036fe60a55 (RS-09).
//!
//! C / C++ / Qt parser. What it gives:
//! - `#include "..."` references: candidates in C order - the including file's folder, then each configured include path,
//!   then each source root. `<...>` includes are system headers: counted, never resolved.
//! - Declarations of namespaces, classes / structs / unions, enums and functions as CANDIDATES (coverage PARTIAL).
//!
//! What it does not do: no call graph, no relation guessed from names, no macro expansion, no template instantiation, no
//! preprocessor evaluation except skipping `#if 0` blocks. Comments and string literals are blanked before scanning.

use crate::parsers::{Options, Parsed, Reference, Symbol};
use crate::rx::{self, push_new, slashes};
use qlib::pyjson::{Map, Value};
use qlib::re::{StaticRe, flags};
use qlib::re_static;
use qlib::text::{lstrip, rstrip, splitlines, strip};

const KEYWORDS: [&str; 25] = [
    "if", "for", "while", "switch", "return", "catch", "sizeof", "alignof", "decltype", "static_assert", "else", "do", "case",
    "new", "delete", "throw", "typeid", "co_return", "co_await", "emit", "Q_EMIT", "foreach", "Q_FOREACH", "forever",
    "defined",
];
// T-2: every pattern below is matched on one line without its line end, so `$` is the end of the text.
re_static!(INCLUDE, r#"^\s*#\s*include\s*(?:"([^"\n]+)"|<([^>\n]+)>)"#);
re_static!(INCLUDE_WORD, r"^\s*#\s*include\b");
re_static!(IF_ZERO, r"^\s*#\s*if\s+(0|false)\b");
re_static!(IF_ANY, r"^\s*#\s*if(n?def)?\b");
re_static!(ENDIF, r"^\s*#\s*endif\b");
re_static!(ELSE, r"^\s*#\s*(else|elif)\b");
re_static!(DEFINE, r"^\s*#\s*define\s+([A-Za-z_]\w*)\(");
re_static!(NAMESPACE, r"^\s*(?:inline\s+)?namespace\s+([A-Za-z_]\w*(?:::\w+)*)\s*(\{|$)");
re_static!(
    TYPE,
    concat!(
        r"^\s*(?:template\s*<.*>\s*)?(?:typedef\s+)?(class|struct|union)\s+(?:[A-Z_][A-Z0-9_]*\s+)?",
        r"([A-Za-z_]\w*)\s*(?:final\s*)?(?::[^;{]*)?(\{|$)"
    )
);
re_static!(ENUM, r"^\s*enum\s+(?:class\s+|struct\s+)?([A-Za-z_]\w*)\s*(?::\s*[:\w\s]+)?(\{|$)");
re_static!(
    FUNCTION,
    concat!(
        r"^\s*(?:[\w:<>,\*&~\s\[\]]+?\s+[\*&]*)?((?:[A-Za-z_]\w*::)*~?[A-Za-z_]\w*)\s*\(([^;]*)\)",
        r"\s*(?:const\s*)?(?:noexcept\s*)?(?:override\s*)?(?:final\s*)?(?:=\s*\w+\s*)?(?::[^;{]*)?(;|\{|$)"
    )
);
re_static!(TOKENS, r#"//[^\n]*|/\*.*?(?:\*/|\Z)|"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?"#, flags::S);

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 12] {
    [
        &INCLUDE, &INCLUDE_WORD, &IF_ZERO, &IF_ANY, &ENDIF, &ELSE, &DEFINE, &NAMESPACE, &TYPE, &ENUM, &FUNCTION, &TOKENS,
    ]
}

fn spaces(s: &str) -> String {
    s.chars().map(|c| if c == '\n' { '\n' } else { ' ' }).collect()
}

/// Comments and string / char literals replaced by spaces (line structure kept). Literals keep their quotes.
pub fn blank(text: &str) -> String {
    let Some(re) = TOKENS.get() else { return text.to_owned() };
    re.sub_fn(text, 0, |m| {
        let piece = m.as_str();
        let Some(quote) = piece.chars().next().filter(|c| matches!(c, '"' | '\'')) else { return spaces(piece) };
        let body = piece.get(1..).unwrap_or("");
        match body.strip_suffix(quote) {
            Some(inner) => format!("{quote}{}{quote}", spaces(inner)),
            None => format!("{quote}{}", spaces(body)),
        }
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Branch {
    Zero,
    Other,
}

/// False for lines inside `#if 0` / `#if false` blocks (the `#else` branch stays active).
fn active_lines(lines: &[&str]) -> Vec<bool> {
    let mut stack: Vec<Branch> = Vec::new();
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        if rx::hit(&IF_ANY, line) {
            out.push(!stack.contains(&Branch::Zero));
            stack.push(if rx::hit(&IF_ZERO, line) { Branch::Zero } else { Branch::Other });
            continue;
        }
        if rx::hit(&ELSE, line) {
            if let Some(b) = stack.last_mut() {
                *b = Branch::Other;
            }
        } else if rx::hit(&ENDIF, line) {
            stack.pop();
        }
        out.push(!stack.contains(&Branch::Zero));
    }
    out
}

/// Index of the line with the brace that closes the first `{` at or after `start` (blanked text).
fn block_end(lines: &[&str], start: usize) -> Option<usize> {
    let mut depth = 0i64;
    let mut opened = false;
    for (j, line) in lines.iter().enumerate().skip(start) {
        for ch in line.chars() {
            match ch {
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' => {
                    depth -= 1;
                    if opened && depth == 0 {
                        return Some(j);
                    }
                }
                _ => {}
            }
        }
        if !opened && line.contains(';') {
            return None;
        }
    }
    None
}

/// A forward declaration (`class X;`) has no body on the line and ends with ';'.
fn not_forward(line: &str) -> bool {
    line.contains('{') || !rstrip(line).ends_with(';')
}

pub fn include_candidates(path: &str, written: &str, options: Options<'_>) -> Vec<String> {
    let written = slashes(written);
    let mut bases = vec![rx::dirname(path).to_owned()];
    bases.extend(options.include_paths.iter().chain(options.source_paths).map(|p| rx::bare(p)));
    let mut out = Vec::new();
    for base in bases {
        let joined = if base.is_empty() || written.starts_with('/') { written.clone() } else { format!("{base}/{written}") };
        let rel = rx::normpath(&joined);
        if !rel.starts_with("../") && rel != ".." {
            push_new(&mut out, rel);
        }
    }
    out
}

struct Found {
    kind: String,
    name: String,
    scoped: bool,
}

/// A namespace, type or enum that starts on `line`.
fn container(line: &str) -> Option<Found> {
    if let Some(m) = rx::start(&NAMESPACE, line) {
        return Some(Found { kind: "namespace".into(), name: m.group_str(1).into(), scoped: true });
    }
    if !not_forward(line) {
        return None;
    }
    if let Some(m) = rx::start(&TYPE, line) {
        return Some(Found { kind: m.group_str(1).into(), name: m.group_str(2).into(), scoped: true });
    }
    rx::start(&ENUM, line).map(|m| Found { kind: "enum".into(), name: m.group_str(1).into(), scoped: false })
}

/// The function that starts on line `i`: `(name, kind, last line, next line to look at)`.
fn function(lines: &[&str], i: usize, in_type: bool) -> Option<(String, &'static str, usize, usize)> {
    let mut joined = lines.get(i).copied().unwrap_or("").to_owned();
    let mut j = i;
    while joined.matches('(').count() > joined.matches(')').count() && j + 1 < lines.len() && j - i < 6 {
        j += 1;
        joined.push(' ');
        joined.push_str(strip(lines.get(j).copied().unwrap_or("")));
    }
    let m = rx::start(&FUNCTION, &joined)?;
    let name = m.group_str(1).to_owned();
    // Without a return type, only constructors / destructors (inside a type, or written Type::name) are declarations;
    // "NAME(args)" at namespace scope is a call or a macro use, not a declaration.
    let before = m.group_span(1).and_then(|(a, _)| joined.get(..a)).unwrap_or("");
    if strip(before).is_empty() && !in_type && !name.contains("::") {
        return None;
    }
    let last = name.rsplit("::").next().unwrap_or("").trim_start_matches('~');
    if KEYWORDS.contains(&last) || joined.split('(').next().unwrap_or("").contains('=') {
        return None;
    }
    let declared = match m.group_str(3) {
        "" => {
            let next = lines.iter().skip(j + 1).take(2).find(|l| !strip(l).is_empty());
            !next.is_some_and(|l| lstrip(l).starts_with(['{', ':']))
        }
        end => end == ";",
    };
    if declared {
        return Some((name, "declaration", j, j + 1));
    }
    let end = block_end(lines, j).unwrap_or(j);
    let kind = if name.contains("::") { "method" } else { "function" };
    Some((name, kind, end, end + 1))
}

pub fn parse(path: &str, text: &str, options: Options<'_>) -> Parsed {
    let raw = splitlines(text, false);
    let blanked = blank(text);
    let mut lines = splitlines(&blanked, false);
    lines.resize(lines.len().max(raw.len()), "");
    let active = active_lines(&lines);
    let is_active = |i: usize| active.get(i).copied().unwrap_or(false);
    let (mut system_includes, mut qt_classes) = (0, 0);
    let mut references = Vec::new();
    // Includes: the quoted name sits inside a literal, so it is read from the raw line (comment-free check on blanked).
    for (i, line) in lines.iter().enumerate() {
        if !is_active(i) || !rx::hit(&INCLUDE_WORD, line) {
            continue;
        }
        let raw_line = raw.get(i).copied().unwrap_or("");
        let Some(m) = rx::start(&INCLUDE, raw_line) else { continue };
        if m.group(2).is_some() {
            system_includes += 1;
            continue;
        }
        let written = strip(m.group_str(1)).to_owned();
        references.push(Reference {
            include: true,
            candidates: include_candidates(path, &written, options),
            start: i + 1,
            end: i + 1,
            evidence: strip(raw_line).to_owned(),
            written,
        });
    }
    // Declarations (candidates). A scope stack of (name, closing line, is a type) gives qualified names.
    let mut symbols = Vec::new();
    let mut scopes: Vec<(String, usize, bool)> = Vec::new();
    let mut i = 0;
    while let Some(line) = lines.get(i).copied() {
        while scopes.last().is_some_and(|s| i > s.1) {
            scopes.pop();
        }
        let prefix = scopes.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join("::");
        let parent = (!prefix.is_empty()).then(|| prefix.clone());
        let mut add = |name: String, kind: &str, end: usize| {
            symbols.push(Symbol { name, kind: kind.to_owned(), start: i + 1, end: end + 1, parent: parent.clone() });
        };
        let macro_name = if is_active(i) { rx::start(&DEFINE, line) } else { None };
        if let Some(m) = macro_name {
            add(m.group_str(1).to_owned(), "macro", i); // function-like macro (never expanded)
        }
        if !is_active(i) || lstrip(line).starts_with('#') || strip(line).is_empty() {
            i += 1;
            continue;
        }
        let Some(found) = container(line) else {
            let in_type = scopes.last().is_some_and(|s| s.2);
            i = match function(&lines, i, in_type) {
                Some((name, kind, end, next)) => {
                    let full = if name.contains("::") || prefix.is_empty() { name } else { format!("{prefix}::{name}") };
                    add(full, kind, end);
                    next
                }
                None => i + 1,
            };
            continue;
        };
        let end = block_end(&lines, i);
        let is_type = matches!(found.kind.as_str(), "class" | "struct" | "union");
        if let Some(e) = end.filter(|_| is_type)
            && lines.get(i..=e).is_some_and(|b| b.iter().any(|l| l.contains("Q_OBJECT")))
        {
            qt_classes += 1;
        }
        let full = if prefix.is_empty() { found.name.clone() } else { format!("{prefix}::{}", found.name) };
        add(full, &found.kind, end.unwrap_or(i));
        match end {
            Some(e) if found.scoped => scopes.push((found.name, e, is_type)),
            Some(e) if found.kind == "enum" => i = e,
            _ => {}
        }
        i += 1;
    }
    let mut meta = Map::new();
    meta.insert("calls".into(), Value::from("not extracted"));
    meta.insert("relations".into(), Value::from("static (text facts)"));
    meta.insert("system_includes".into(), Value::from(system_includes));
    meta.insert("qt_object_classes".into(), Value::from(qt_classes));
    Parsed { language: "cpp", coverage: "PARTIAL", parser: "cpp-stdlib", symbols, references, meta }
}
