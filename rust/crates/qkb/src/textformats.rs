//! Port of plugins/q-kb/engine/scripts/textformats.py @037655d1df75 (RS-09).
//!
//! Other text formats: JSON / YAML / TOML / TXT indexed as text, one section per top-level key. YAML and TOML are not
//! parsed: top-level keys are found by the shape of their line. JSON is checked by the JSON reader and its top-level keys
//! are located by a small scanner. The sections are those of `core::markdown_sections`.

use crate::core::{Boundary, Section, cut_sections, slug};
use crate::ident;
use crate::rx;
use qlib::pyjson::{self, Map, Value};
use qlib::re::StaticRe;
use qlib::re_static;
use qlib::text::{splitlines, strip};
use std::collections::HashMap;

// T-2: `(?:\s|$)` and `\s*` take the line end of a raw line.
re_static!(YAML_KEY, r"^([^\s#\-][^:#]*?)\s*:(?:\s|$)");
re_static!(TOML_TABLE, r"^\s*\[\[?\s*([^\]]+?)\s*\]\]?\s*(?:#.*)?$", qlib::re::flags::PY_DOLLAR);

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 2] {
    [&YAML_KEY, &TOML_TABLE]
}

/// `(key, line index)` of the top-level object keys (depth 1), or `None` when the text is not a JSON object.
fn json_keys(text: &str) -> Option<Vec<(String, usize)>> {
    if !pyjson::loads(text).ok()?.is_object() {
        return None;
    }
    let (mut keys, mut depth, mut line, mut expect_key) = (Vec::new(), 0i64, 0usize, false);
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\n' => line += 1,
            '"' => {
                let mut end = i + 1;
                while let Some((j, c)) = chars.next() {
                    end = j + c.len_utf8();
                    if c == '"' {
                        break;
                    }
                    if c == '\\' {
                        chars.next();
                    }
                }
                if depth == 1 && expect_key {
                    if let Some(Value::String(key)) = text.get(i..end).and_then(|t| pyjson::loads(t).ok()) {
                        keys.push((key, line));
                    }
                    expect_key = false;
                }
            }
            '{' | '[' => {
                depth += 1;
                expect_key = c == '{' && depth == 1;
            }
            '}' | ']' => depth -= 1,
            ',' if depth == 1 => expect_key = true,
            _ => {}
        }
    }
    Some(keys)
}

/// The format name and its keys; `None` = text that could not be read as its format.
fn starts(path: &str, text: &str, lines: &[&str]) -> (&'static str, Option<Vec<(String, usize)>>) {
    let by_shape = |re: &'static StaticRe| -> Vec<(String, usize)> {
        lines.iter().enumerate().filter_map(|(i, l)| Some((rx::start(re, l)?.group_str(1).to_owned(), i))).collect()
    };
    match rx::suffix_fold(path).as_str() {
        ".json" => ("json", json_keys(text)),
        ".yaml" | ".yml" => {
            let keys = by_shape(&YAML_KEY).into_iter();
            ("yaml", Some(keys.map(|(k, i)| (strip(&k).trim_matches(['"', '\'']).to_owned(), i)).collect()))
        }
        ".toml" => ("toml", Some(by_shape(&TOML_TABLE))),
        _ => ("txt", Some(Vec::new())),
    }
}

pub fn text_sections(path: &str, text: &str, chunk_lines: usize) -> (Map<String, Value>, Vec<Section>) {
    let lines = splitlines(text, true);
    let (format, keys) = starts(path, text, &lines);
    let mut meta = Map::new();
    meta.insert("format".into(), Value::from(format));
    if keys.is_none() {
        meta.insert("parse_status".into(), Value::from("TEXT_FALLBACK"));
    }
    let keys = keys.unwrap_or_default();
    let doc = ident!("doc", path);
    let mut boundaries = Vec::new();
    if keys.first().is_none_or(|k| k.1 > 0) {
        let whole = keys.is_empty();
        let heading = if whole { rx::name(path) } else { "(preamble)" }.to_owned();
        let hierarchy = if whole { vec![heading.clone()] } else { Vec::new() };
        boundaries.push(Boundary {
            start: 0,
            section_id: if whole { ident!("section", path, hierarchy.clone(), 0) } else { ident!("preamble", path) },
            anchor: if whole { slug(&heading) } else { String::new() },
            heading,
            hierarchy,
            parent: doc.clone(),
        });
    }
    let mut occurrences: HashMap<String, usize> = HashMap::new();
    let mut last = None;
    for (key, line) in keys {
        if last.replace(line) == Some(line) {
            continue; // several keys on one line (minified JSON): one section
        }
        let hierarchy = vec![key.clone()];
        let n = occurrences.entry(key.clone()).or_insert(0);
        boundaries.push(Boundary {
            start: line,
            section_id: ident!("section", path, hierarchy.clone(), *n),
            anchor: slug(&key),
            heading: key,
            hierarchy,
            parent: doc.clone(),
        });
        *n += 1;
    }
    (meta, cut_sections(&lines, boundaries, chunk_lines, true))
}
