//! Port of plugins/q-kb/engine/scripts/codelinks.py @78666ff85883.
//!
//! KB -> code references in Markdown text: pure text functions, no store.
//! - `code_refs`: code paths (with optional line spans) written inside backticks
//! - `alias_declarations`: `ALIAS` = `TARGET` pairs (directory or file aliases)
//! - `expand_aliases`: candidate written paths after alias replacement
//! - `line_state`: whether a written line span fits the current file

use crate::rx::{self, push_new, slashes};
use qlib::re::StaticRe;
use qlib::re_static;
use qlib::text::{casefold, char_col, py_int, strip};

const CODE_SUFFIXES: [&str; 32] = [
    ".c", ".cc", ".cjs", ".cpp", ".cs", ".cts", ".cxx", ".go", ".h", ".hh", ".hpp", ".hxx", ".inl", ".ipp", ".java", ".js",
    ".jsx", ".kt", ".kts", ".mjs", ".mts", ".php", ".ps1", ".psm1", ".py", ".pyw", ".qml", ".rs", ".sql", ".ts", ".tsx", ".ui",
];

re_static!(pub BACKTICK, r"`([^`\n]+)`");
// path: letters / digits / _ plus / \ . - ; no spaces or wildcard / markup characters.
// T-2: `$` is the end of the text; a backtick body holds no line end.
re_static!(REF, r"^([\w./\\-]+)(?::(\d+)(?:-(\d+))?((?:\s*,\s*\d+(?:-\d+)?)*))?$");
re_static!(EXTRA, r"\s*,\s*(\d+)(?:-(\d+))?");
re_static!(ALIAS, r"`([^`\n]+)`\s*(?:=>|=|→)\s*`([^`\n]+)`");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 4] {
    [&BACKTICK, &REF, &EXTRA, &ALIAS]
}

/// A code reference; `span` = first and last line, `column` = code points before the backtick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeRef {
    pub written: String,
    pub span: Option<(i64, i64)>,
    pub column: usize,
}

/// `(alias, target)` pairs in the order they were declared; a later pair replaces an earlier one.
pub type Aliases = Vec<(String, String)>;

/// `aliases[alias] = target`.
pub fn set_alias(list: &mut Aliases, alias: String, target: String) {
    match list.iter_mut().find(|(k, _)| *k == alias) {
        Some(entry) => entry.1 = target,
        None => list.push((alias, target)),
    }
}

/// True when the path ends with a known code suffix (case-insensitive).
pub fn is_code_path(path: &str) -> bool {
    let p = casefold(path);
    CODE_SUFFIXES.iter().any(|s| p.ends_with(s))
}

/// References to code inside backticks of one Markdown line (fences are skipped by the caller).
///
/// `a.cpp` -> no span; `a.cpp:10` -> 10-10; `a.cpp:10-12, 40-45` -> 2 references. A span N-M with M < N is skipped; the
/// other spans of the same backtick are kept.
pub fn code_refs(line: &str) -> Vec<CodeRef> {
    let mut out = Vec::new();
    for m in rx::all(&BACKTICK, line) {
        let Some(r) = rx::start(&REF, strip(m.group_str(1))) else { continue };
        let written = r.group_str(1).to_owned();
        if !is_code_path(&written) {
            continue;
        }
        let column = char_col(line, m.start());
        if r.group(2).is_none() {
            out.push(CodeRef { written, span: None, column });
            continue;
        }
        let mut spans = vec![(r.group(2), r.group(3))];
        let extra = rx::all(&EXTRA, r.group_str(4));
        spans.extend(extra.iter().map(|x| (x.group(1), x.group(2))));
        for (start, end) in spans {
            let Some(s) = start.and_then(py_int) else { continue };
            let e = end.map_or(Some(s), py_int);
            if let Some(e) = e.filter(|e| *e >= s) {
                out.push(CodeRef { written: written.clone(), span: Some((s, e)), column });
            }
        }
    }
    out
}

/// `ALIAS` = `TARGET` pairs (also `→` and `=>`); several per line. Valid only when both end with "/" (directory alias) or
/// both end with a code suffix (file alias).
pub fn alias_declarations(line: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for m in rx::all(&ALIAS, line) {
        let (alias, target) = (slashes(strip(m.group_str(1))), slashes(strip(m.group_str(2))));
        if alias.is_empty() || target.is_empty() || alias.contains(' ') || target.contains(' ') {
            continue;
        }
        if (alias.ends_with('/') && target.ends_with('/')) || (is_code_path(&alias) && is_code_path(&target)) {
            out.push((alias, target));
        }
    }
    out
}

/// Candidate written paths in order: exact file alias, longest directory-alias prefix, written itself.
pub fn expand_aliases(written: &str, file_aliases: &Aliases, dir_aliases: &Aliases) -> Vec<String> {
    let norm = |list: &Aliases| {
        let mut out = Aliases::new();
        for (k, v) in list {
            set_alias(&mut out, slashes(k), slashes(v));
        }
        out
    };
    let (files, dirs) = (norm(file_aliases), norm(dir_aliases));
    let in_files = |p: &str| files.iter().find(|(k, _)| k == p).map(|(_, v)| v.clone());
    let in_dirs = |p: &str| {
        let mut best: Option<(&str, &str)> = None;
        for (k, v) in &dirs {
            if !k.is_empty() && p.starts_with(k.as_str()) && best.is_none_or(|(b, _)| k.chars().count() > b.chars().count()) {
                best = Some((k, v));
            }
        }
        best.map(|(k, v)| format!("{v}{}", p.strip_prefix(k).unwrap_or("")))
    };
    let w = slashes(written);
    // Aliases may chain (`LB/` = `S/lib/`, `S/` = `src/`): expand the result again, at most 5 steps.
    let (mut current, mut chain) = (w.clone(), Vec::new());
    for _ in 0..5 {
        match in_files(&current).or_else(|| in_dirs(&current)) {
            Some(next) if next != current && !chain.contains(&next) => {
                chain.push(next.clone());
                current = next;
            }
            _ => break,
        }
    }
    let mut out = Vec::new();
    for value in chain.into_iter().rev().chain(in_files(&w)).chain(in_dirs(&w)) {
        push_new(&mut out, value); // the fully expanded form first, then the partial ones
    }
    push_new(&mut out, w);
    out
}

/// "OK" | "NO_LINES" | "LINE_OUT_OF_RANGE" for a written span against the current line count.
pub fn line_state(line_count: i64, start: Option<i64>, end: Option<i64>) -> &'static str {
    let Some(start) = start else { return "NO_LINES" };
    let e = end.unwrap_or(start);
    if start < 1 || e < start || e > line_count { "LINE_OUT_OF_RANGE" } else { "OK" }
}
