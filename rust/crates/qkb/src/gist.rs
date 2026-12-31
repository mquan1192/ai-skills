//! Port of plugins/q-kb/engine/scripts/gist.py @73bc6b3fc813.
//!
//! One-sentence gist per search result, computed at search time: nothing is stored. The sentence is quoted from the page,
//! never written by the engine: the one that holds most words of the question, else the first sentence of the section.
//! Headings, code blocks, table rulers and page-history lines ("Last update: …", "Source: …", "<commit> (<date>) …") are
//! skipped; in a section that holds only such lines the same choice is made among them.

use crate::core::{Res, Row, Store, fold, int, s, shorten_line};
use crate::{retrieval, rx};
use qlib::pyjson::Value;
use qlib::re::{StaticRe, flags};
use qlib::re_static;
use qlib::text::{lstrip, split_ws, splitlines, strip};
use rusqlite::params;

pub const WIDTH: usize = 160;

re_static!(FENCE, r"^\s*(```|~~~)");
// T-2: a line without its line end.
re_static!(RULER, r"^[\s|:=+*_-]+$");
re_static!(PREFIX, r"^\s*(?:>\s*)*(?:[-*+]\s+|\d+[.)]\s+)?(?:\[[ xX]\]\s+)?");
re_static!(HEADING, r"^\s{0,3}#{1,6}\s");
re_static!(FRONT_KEY, r"[\w-]+\s*:");
re_static!(COMMENT, r"<!--.*?-->");
re_static!(LINK, r"!?\[([^\]]*)\]\([^)]*\)");
re_static!(MARKUP, r"\*\*|__|`");
// Dates are written out three times: `re_static!` takes one literal. After the keyword only a few fixed words, a date, a
// commit or a bracket may stand before the colon: "Last updated on 2026-12-10:" is page history, "Before you run the
// command:" is prose. T-2: the sentence is stripped.
re_static!(
    HISTORY,
    r"^(?:(?:last\s+)?updated?|last\s+(?:change|modified)|history|change\s*log|revision|before|sources?|code\s+refs?|aliases|cập\s+nhật(?:\s+lần\s+cuối)?|lịch\s+sử|nguồn|更新(?:日|履歴)?|改訂(?:履歴)?|出典)\b(?:\s+(?:on|at|by|date|log|list|files?|docs?|documents?|chính|gốc|tài\s+liệu|ngày|lúc))*(?:\s+(?:(?:\d{4}[-/]\d{1,2}[-/]\d{1,2}|\d{1,2}/\d{1,2}/\d{4})(?:\s+\d{1,2}:\d{2})?|[0-9a-f]{7,40}))?(?:\s*…)?(?:\s*\([^()]{0,40}\))?\s*[:：]|^(?:v?\d+(?:\.\d+)+|[0-9a-f]{7,40})\s*\((?:\d{4}[-/]\d{1,2}[-/]\d{1,2}|\d{1,2}/\d{1,2}/\d{4})|^\[?(?:\d{4}[-/]\d{1,2}[-/]\d{1,2}|\d{1,2}/\d{1,2}/\d{4})\]?(?:\s|$|[:：,·—-])",
    flags::I
);
re_static!(SENTENCE, r"(?<=[.!?])\s+(?=\S)|(?<=[。！？])");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 10] {
    [&FENCE, &RULER, &PREFIX, &HEADING, &FRONT_KEY, &COMMENT, &LINK, &MARKUP, &HISTORY, &SENTENCE]
}

/// `text` on one line: control characters, marks that turn the direction of a text and line separators are spaces, spaces
/// are single.
pub fn one_line(text: &str) -> String {
    let control = |c: char| matches!(c, '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let text: String = text.chars().map(|c| if control(c) { ' ' } else { c }).collect();
    split_ws(&text).join(" ")
}

/// Text of one Markdown line: list / quote prefix, link targets and emphasis removed, table cells joined.
fn plain(line: &str) -> String {
    let line = line.get(rx::start(&PREFIX, line).map_or(0, |m| m.end())..).unwrap_or("");
    let line = if lstrip(line).starts_with('|') {
        let cells = strip(line).trim_matches('|').split('|').map(strip).filter(|c| !c.is_empty());
        cells.collect::<Vec<_>>().join(" · ")
    } else {
        line.to_owned()
    };
    let line = rx::cut(&COMMENT, " ", &line);
    let line = LINK.get().map_or_else(|| line.clone(), |re| re.sub_fn(&line, 0, |m| m.group_str(1).to_owned()));
    one_line(&rx::cut(&MARKUP, "", &line))
}

/// `(normal sentences, history sentences)` of a section, in page order.
fn sentences(content: &str) -> (Vec<String>, Vec<String>) {
    let (mut normal, mut history): (Vec<String>, Vec<String>) = Default::default();
    let lines = splitlines(content.trim_start_matches('\u{feff}'), false);
    // Frontmatter: "---", a "key:" line, ..., a closing "---"; else it is a ruler.
    let mut end = 0;
    if let [first, second, _, ..] = lines.as_slice()
        && strip(first) == "---"
        && rx::start(&FRONT_KEY, second).is_some()
    {
        end = lines.iter().skip(1).position(|l| strip(l) == "---").map_or(0, |n| n + 2);
    }
    let (mut fenced, mut header): (bool, Option<String>) = (false, None);
    for raw in lines.into_iter().skip(end) {
        if rx::hit(&FENCE, raw) {
            fenced = !fenced;
            continue;
        }
        let ruler = rx::hit(&RULER, raw);
        // The row above a table ruler holds column names only.
        if let Some(header) = header.take().filter(|_| ruler && !fenced && raw.contains('|'))
            && let Some(at) = normal.iter().position(|n| *n == header)
        {
            normal.remove(at);
        }
        if fenced || ruler || strip(raw).is_empty() || rx::hit(&HEADING, raw) {
            continue;
        }
        let text = plain(raw);
        for part in rx::split(&SENTENCE, &text).into_iter().map(strip).filter(|p| !p.is_empty()) {
            let list = if rx::hit(&HISTORY, part) { &mut history } else { &mut normal };
            list.push(part.to_owned());
        }
        if lstrip(raw).starts_with('|') && normal.last() == Some(&text) {
            header = Some(text);
        }
    }
    (normal, history)
}

/// The gist of a section text, or `None` when it has no prose. `groups`: alternatives (accent-folded) per concept.
pub fn sentence(content: &str, groups: &[Vec<String>]) -> Option<String> {
    let (normal, history) = sentences(content);
    let mut best: Option<(usize, String)> = None; // the first of equals: page order decides
    for text in if normal.is_empty() { history } else { normal } {
        let folded = fold(&text);
        let hits = groups.iter().filter(|g| g.iter().any(|a| !a.is_empty() && folded.contains(a.as_str()))).count();
        if best.as_ref().is_none_or(|b| hits > b.0) {
            best = Some((hits, text));
        }
    }
    best.map(|b| shorten_line(&b.1, WIDTH))
}

/// Add `gist` to every result; null when the source is not current or has no prose.
pub fn annotate(store: &Store, question: &str, result: &mut Row) -> Res<()> {
    let Some(items) = result.get_mut("results").and_then(Value::as_array_mut).filter(|r| !r.is_empty()) else { return Ok(()) };
    let groups: Vec<Vec<String>> = retrieval::analyse(store, question)?.groups.into_iter().map(|g| g.alternatives).collect();
    for item in items.iter_mut().filter_map(Value::as_object_mut) {
        let gist = match (s(item, "source_status"), s(item, "section_id"), int(item, "start")) {
            ("CURRENT", "", Some(line)) => {
                // Symbol or ID node: its definition line.
                let text = store.scope.read(s(item, "path")).ok().map(|r| r.0).unwrap_or_default();
                let at = usize::try_from(line - 1).ok();
                let line = at.and_then(|i| splitlines(&text, false).get(i).map(|l| plain(l.trim_start_matches(['#', ' ']))));
                line.map(|l| shorten_line(&l, WIDTH)).filter(|l| !l.is_empty())
            }
            ("CURRENT", section, _) if !section.is_empty() => {
                let row = store.row("SELECT content FROM sections WHERE id=?", params![s(item, "id")])?;
                row.and_then(|r| sentence(s(&r, "content"), &groups))
            }
            _ => None,
        };
        item.insert("gist".into(), Value::from(gist));
    }
    Ok(())
}
