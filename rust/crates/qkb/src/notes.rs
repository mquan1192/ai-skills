//! Hidden notes that a page keeps for the engine, as HTML comments that no reader of the page sees:
//!
//! - `<!-- kb-ask: question | question -->` under a heading: questions that the section answers.
//! - `<!-- kb-words: word, word -->`: other words that people use for it.
//! - `<!-- kb-sources … -->` at the end: the state that each source had when the page was written (`sources`).
//!
//! Questions and words are only searched; no command returns them. The source block is neither searched nor returned.

use crate::rx;
use qlib::re::StaticRe;
use qlib::re_static;
use qlib::text::{splitlines, strip};
use std::borrow::Cow;

// T-2: every line is matched without its line end.
re_static!(NOTE, r"^\s*<!--\s*kb-(ask|words)\s*:(.*?)\s*-->\s*$");
re_static!(BLOCK, r"^\s*<!--\s*kb-sources\b");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 2] {
    [&NOTE, &BLOCK]
}

fn none(text: &str) -> bool {
    !text.contains("kb-")
}

fn bare(line: &str) -> &str {
    line.trim_end_matches(['\r', '\n'])
}

/// The questions or words of a line that is a hidden note.
pub fn note(line: &str) -> Option<(String, Vec<String>)> {
    let m = if none(line) { None } else { rx::start(&NOTE, bare(line)) }?;
    let kind = m.group_str(1).to_owned();
    let cut = |c: char| if kind == "ask" { c == '|' } else { matches!(c, ',' | '、' | '，' | '|') };
    let list = m.group_str(2).split(cut).map(|x| strip(x).to_owned()).filter(|x| !x.is_empty()).collect();
    Some((kind, list))
}

/// First and last line of the source block, counted from 0.
pub fn block(lines: &[&str]) -> Option<(usize, usize)> {
    let start = lines.iter().position(|l| !none(l) && rx::hit(&BLOCK, bare(l)))?;
    let length = lines.iter().skip(start).position(|l| l.contains("-->"))?;
    Some((start, start + length))
}

/// The page with an empty line for each line of its source block: the line numbers stay.
pub fn without_block(text: &str) -> Cow<'_, str> {
    if !text.contains("kb-sources") {
        return Cow::Borrowed(text);
    }
    let lines = splitlines(text, true);
    let Some((from, to)) = block(&lines) else { return Cow::Borrowed(text) };
    let keep = |(i, l): (usize, &&str)| if (from..=to).contains(&i) { l.get(bare(l).len()..).unwrap_or("").to_owned() } else { (*l).to_owned() };
    Cow::Owned(lines.iter().enumerate().map(keep).collect())
}

/// What a reader sees: no line of a hidden note.
pub fn visible(text: &str) -> Cow<'_, str> {
    if none(text) {
        return Cow::Borrowed(text);
    }
    let lines = splitlines(text, true);
    let hidden = block(&lines);
    let shown = |i: usize, l: &str| hidden.is_none_or(|(a, b)| !(a..=b).contains(&i)) && note(l).is_none();
    Cow::Owned(lines.iter().enumerate().filter(|(i, l)| shown(*i, l)).map(|x| *x.1).collect())
}

/// What the search tables hold: the questions and words without their markup.
pub fn searchable(text: &str) -> Cow<'_, str> {
    if none(text) {
        return Cow::Borrowed(text);
    }
    let plain = |l: &str| note(l).map_or_else(|| l.to_owned(), |n| n.1.join(" · ") + "\n");
    Cow::Owned(splitlines(text, true).into_iter().map(plain).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# Counting\n<!-- kb-ask: When do we count? | Who counts? -->\n<!-- kb-words: stocktake, 棚卸、count -->\nTwice a year.\n\n<!-- kb-sources 1\nsrc/a.rs 12ab\n-->\n";

    #[test]
    fn a_note_gives_its_parts() {
        let (kind, asks) = note("<!-- kb-ask: When? | Who, and how? -->").unwrap();
        assert_eq!((kind.as_str(), asks), ("ask", vec!["When?".to_owned(), "Who, and how?".to_owned()]));
        assert_eq!(note("<!-- kb-words: stocktake, 棚卸、count -->\n").unwrap().1, ["stocktake", "棚卸", "count"]);
        assert_eq!(note("text <!-- kb-ask: When? -->"), None); // a note stands on its own line
        assert_eq!(note("<!-- ask: When? -->"), None);
    }

    #[test]
    fn readers_never_see_a_note_and_search_sees_its_words_only() {
        assert_eq!(visible(PAGE), "# Counting\nTwice a year.\n\n");
        let blank = without_block(PAGE);
        assert_eq!(splitlines(&blank, false).len(), splitlines(PAGE, false).len());
        assert!(!blank.contains("12ab"));
        assert!(searchable(&blank).starts_with("# Counting\nWhen do we count? · Who counts?\nstocktake · 棚卸 · count\n"));
    }

    #[test]
    fn a_page_without_notes_is_not_copied() {
        assert!(matches!(visible("# A\n<!-- todo -->\n"), Cow::Borrowed(_)));
        assert!(matches!(searchable("text"), Cow::Borrowed(_)));
        assert!(matches!(without_block("kb-sources in prose\n"), Cow::Borrowed(_)));
    }
}
