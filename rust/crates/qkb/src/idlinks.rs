//! Port of plugins/q-kb/engine/scripts/idlinks.py @37186ac0a2b8 (RS-09).
//!
//! Issue / ID links: IDs that the project declares by pattern, never guessed.
//! - Definition: a list item, a table row or a heading whose text starts with an ID, e.g. `| C-12 | ... |`. It becomes a
//!   node ISSUE (`issue_id_patterns`) or IDENTIFIER (`id_patterns`, kind in metadata); the status / source fields and a
//!   struck-through line (`~~...~~`) are kept in metadata.
//! - AFFECTS: file paths written in backticks or Markdown links on the definition line.
//! - MENTIONS: every other occurrence of an ID in a section; an ID without a definition is reported, not linked.

use crate::core::{Cfg, KErr, strs, texts};
use crate::rx::{self, push_new};
use qlib::pyjson::{Map, Value};
use qlib::re::{Re, StaticRe, escape};
use qlib::re_static;
use qlib::text::{casefold, strip};

re_static!(LIST_ITEM, r"^\s*(?:[-*+]|\d+[.)])\s+");
re_static!(HEADING, r"^\s{0,3}#{1,6}\s+");
re_static!(TABLE_ROW, r"^\s*\|\s*");
re_static!(DECOR, r"^(?:\*\*|__|~~|\*|_|`|\[)*");
re_static!(PATH_IN_TICKS, r"`([^`\s]+?\.[A-Za-z0-9]{1,6})(?::\d+(?:-\d+)?(?:,\s*\d+(?:-\d+)?)*)?`");
re_static!(PATH_IN_LINK, r"(?<!!)\[[^\]]*\]\((?:<([^>]+)>|([^\s)]+))\)");
re_static!(FIELD_SPLIT, r"\s+·\s+|\s+\|\s+|;\s+");
re_static!(BOLD, r"\*\*|__");
re_static!(pub SCHEME, r"^[a-zA-Z][\w+.-]*:");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 9] {
    [&LIST_ITEM, &HEADING, &TABLE_ROW, &DECOR, &PATH_IN_TICKS, &PATH_IN_LINK, &FIELD_SPLIT, &BOLD, &SCHEME]
}

/// `(kind, pattern)`; kind "issue" for `issue_id_patterns`, else the `id_patterns` key.
pub type Compiled = Vec<(String, Re)>;

pub fn compile_patterns(cfg: &Cfg) -> Result<Compiled, KErr> {
    let compile = |kind: &str, pattern: &str| match Re::new(&format!(r"(?<![\w-])({pattern})(?![\w-])"), 0) {
        Ok(re) => Ok((kind.to_owned(), re)),
        Err(e) => Err(KErr::q(format!("Invalid ID pattern: {}", e.msg))),
    };
    let mut out = Vec::new();
    for pattern in strs(cfg, "issue_id_patterns") {
        out.push(compile("issue", pattern)?);
    }
    let mut kinds: Vec<(&String, &Value)> = cfg.get("id_patterns").and_then(Value::as_object).into_iter().flatten().collect();
    kinds.sort_by_key(|(k, _)| *k);
    for (kind, patterns) in kinds {
        for pattern in texts(patterns) {
            out.push(compile(kind, pattern)?);
        }
    }
    Ok(out)
}

/// `(id, kind)` in line order; one kind per position (first pattern wins).
pub fn find_ids(line: &str, compiled: &Compiled) -> Vec<(String, String)> {
    let mut hits: Vec<(usize, String, String)> = Vec::new();
    for (kind, re) in compiled {
        for m in re.find_iter(line) {
            let at = m.group_span(1).map_or(0, |s| s.0);
            if !hits.iter().any(|h| h.0 == at) {
                hits.push((at, m.group_str(1).to_owned(), kind.clone()));
            }
        }
    }
    hits.sort_by_key(|h| h.0);
    hits.into_iter().map(|(_, id, kind)| (id, kind)).collect()
}

/// What follows the list mark, table bar or heading mark and the decoration of a line; `None` for any other line.
pub fn item_text(line: &str) -> Option<&str> {
    let m = [&LIST_ITEM, &TABLE_ROW, &HEADING].into_iter().find_map(|form| rx::start(form, line))?;
    let rest = line.get(m.end()..)?;
    let decor = rx::start(&DECOR, rest).map_or(0, |m| m.end());
    rest.get(decor..)
}

/// `(id, kind)` when the line defines an ID: list item / table row / heading whose text starts with it.
pub fn definition(line: &str, compiled: &Compiled) -> Option<(String, String)> {
    let rest = item_text(line)?;
    compiled.iter().find_map(|(kind, re)| re.match_start(rest).map(|m| (m.group_str(1).to_owned(), kind.clone())))
}

/// `{"status": ..., "source": ...}` from "Label: value" parts of a definition line.
pub fn fields(line: &str, labels: &Map<String, Value>) -> Map<String, Value> {
    let mut found = Map::new();
    let plain = rx::cut(&BOLD, "", line);
    for part in rx::split(&FIELD_SPLIT, &plain) {
        let Some((label, value)) = part.split_once(':') else { continue };
        let label = casefold(label.trim_matches([' ', '-', '*', '|', '`']));
        for (key, names) in labels {
            if texts(names).iter().any(|n| casefold(n) == label) && !found.contains_key(key) {
                found.insert(key.clone(), Value::from(value.trim_matches([' ', '|', '~', '*', '`', '_'])));
            }
        }
    }
    found
}

/// File paths on a definition line (backticks with a file suffix, Markdown links), in order, no duplicates.
pub fn affected_paths(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    for m in rx::all(&PATH_IN_TICKS, line) {
        push_new(&mut out, m.group_str(1).to_owned());
    }
    for m in rx::all(&PATH_IN_LINK, line) {
        let target = m.group(1).or(m.group(2)).unwrap_or("").split('#').next().unwrap_or("");
        if !target.is_empty() && !rx::hit(&SCHEME, target) {
            push_new(&mut out, target.to_owned());
        }
    }
    out
}

pub fn is_struck(line: &str, id: &str) -> bool {
    strip(line).starts_with("~~") || Re::new(&format!("~~[^~]*{}", escape(id)), 0).is_ok_and(|re| re.is_match(line))
}
