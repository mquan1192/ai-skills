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
re_static!(BLOCK, r"^ {0,3}<!--\s*kb-sources\b(?!.*-->)");
re_static!(SOURCE, r"^\s*[0-9a-f]{16} \S");
re_static!(ITEM, r"^ *(?:[-*+]|\d{1,9}[.)]) +");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 4] {
    [&NOTE, &BLOCK, &SOURCE, &ITEM]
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

/// Which lines stand inside a code fence, the fences included: a page may show what a note looks like.
pub fn fenced(lines: &[&str]) -> Vec<bool> {
    let mut open: Option<(char, usize)> = None;
    // Column where the text of the list item above starts: four spaces further in, three backticks are plain code.
    let mut item = 0;
    let indent = |line: &str| line.len() - line.trim_start_matches(' ').len();
    let mark = |line: &str, item: usize| {
        let text = line.trim_start_matches([' ', '>']);
        if indent(line) >= item + 4 {
            return None;
        }
        let sign = text.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let count = text.chars().take_while(|c| *c == sign).count();
        let rest = text.get(count..).unwrap_or("");
        // a line of code in three backticks is no fence
        (count >= 3 && !(sign == '`' && rest.contains('`'))).then(|| (sign, count, strip(rest).is_empty()))
    };
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let was = open;
        let line = bare(line);
        if open.is_none() && !strip(line).is_empty() {
            item = rx::start(&ITEM, line).map_or(if indent(line) == 0 { 0 } else { item }, |m| m.group_str(0).len());
        }
        match (open, mark(line, item)) {
            (None, Some((sign, count, _))) => open = Some((sign, count)),
            (Some((sign, count)), Some((s, n, true))) if s == sign && n >= count => open = None,
            _ => {}
        }
        out.push(was.is_some() || open.is_some());
    }
    out
}

/// First and last line of every source block, counted from 0: outside code, with nothing but sources between its marks.
/// So a mark that lost its end never takes the text below it along.
pub fn blocks(lines: &[&str]) -> Vec<(usize, usize)> {
    if lines.iter().all(|l| none(l)) {
        return Vec::new();
    }
    let code = fenced(lines);
    let starts = lines.iter().enumerate().filter(|(i, l)| code.get(*i) == Some(&false) && rx::hit(&BLOCK, bare(l))).map(|x| x.0);
    let end = |from: usize| {
        let count = lines.iter().skip(from + 1).take_while(|l| rx::hit(&SOURCE, bare(l))).count();
        let last = from + 1 + count;
        lines.get(last).filter(|l| strip(l) == "-->").map(|_| (from, last))
    };
    starts.filter_map(end).collect()
}

/// A source block that was begun, but is not one: its end is lost or other text stands in it.
pub fn broken(lines: &[&str]) -> Option<usize> {
    let (code, whole) = (fenced(lines), blocks(lines));
    lines.iter().enumerate().find(|(i, l)| code.get(*i) == Some(&false) && rx::hit(&BLOCK, bare(l)) && !whole.iter().any(|b| b.0 == *i)).map(|x| x.0)
}

fn within(blocks: &[(usize, usize)], i: usize) -> bool {
    blocks.iter().any(|(a, b)| (*a..=*b).contains(&i))
}

/// The page with an empty line for each line of its source block: the line numbers stay.
pub fn without_block(text: &str) -> Cow<'_, str> {
    if !text.contains("kb-sources") {
        return Cow::Borrowed(text);
    }
    let lines = splitlines(text, true);
    let hidden = blocks(&lines);
    if hidden.is_empty() {
        return Cow::Borrowed(text);
    }
    let keep = |(i, l): (usize, &&str)| if within(&hidden, i) { l.get(bare(l).len()..).unwrap_or("").to_owned() } else { (*l).to_owned() };
    Cow::Owned(lines.iter().enumerate().map(keep).collect())
}

/// What a reader sees: no line of a hidden note.
pub fn visible(text: &str) -> Cow<'_, str> {
    if none(text) {
        return Cow::Borrowed(text);
    }
    let lines = splitlines(text, true);
    let (hidden, code) = (blocks(&lines), fenced(&lines));
    let shown = |i: usize, l: &str| !within(&hidden, i) && (code.get(i) == Some(&true) || note(l).is_none());
    Cow::Owned(lines.iter().enumerate().filter(|(i, l)| shown(*i, l)).map(|x| *x.1).collect())
}

/// What the search tables hold: the questions and words without their markup.
pub fn searchable(text: &str) -> Cow<'_, str> {
    if none(text) {
        return Cow::Borrowed(text);
    }
    let lines = splitlines(text, true);
    let code = fenced(&lines);
    let plain = |(i, l): (usize, &&str)| note(l).filter(|_| code.get(i) == Some(&false)).map_or_else(|| (*l).to_owned(), |n| n.1.join(" · ") + "\n");
    Cow::Owned(lines.iter().enumerate().map(plain).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# Counting\n<!-- kb-ask: When do we count? | Who counts? -->\n<!-- kb-words: stocktake, 棚卸、count -->\nTwice a year.\n\n<!-- kb-sources 1\n12ab34cd56ef7890 src/a.rs\n-->\n";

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
    fn a_page_that_shows_a_note_keeps_it() {
        let shown = "# How\n```md\n<!-- kb-ask: When? -->\n<!-- kb-sources 1\n12ab34cd56ef7890 src/a.rs\n-->\n```\nend\n";
        assert_eq!(visible(shown), shown);
        assert_eq!(without_block(shown), shown);
        assert_eq!(searchable(shown), shown);
        assert_eq!(broken(&splitlines(shown, true)), None);
    }

    #[test]
    fn a_block_without_its_end_hides_no_text() {
        let lost = "# A\n<!-- kb-sources 1\n12ab34cd56ef7890 src/a.rs\n\n## Rules\ntext\n<!-- note -->\n";
        assert_eq!(visible(lost), lost);
        let lines = splitlines(lost, true);
        assert_eq!((blocks(&lines), broken(&lines)), (Vec::new(), Some(1)));
    }

    #[test]
    fn fences_close_with_their_own_sign_and_length() {
        assert_eq!(fenced(&["````", "```", "~~~", "````", "x", "```a```", "~~~ py", "~~~"]), [true, true, true, true, false, false, true, true]);
    }

    #[test]
    fn backticks_deep_in_plain_code_open_no_fence() {
        assert_eq!(fenced(&["text", "", "    ```", "", "end"]), [false; 5]);
        assert_eq!(fenced(&["1. step", "", "    ```sh", "    ls", "    ```", "end"]), [false, false, true, true, true, false]);
        assert_eq!(fenced(&["- a", "  - b", "", "      ```", "      x", "      ```"]), [false, false, false, true, true, true]);
        assert_eq!(fenced(&["- a", "", "end", "", "    ```"]), [false; 5]);
    }

    #[test]
    fn a_page_without_notes_is_not_copied() {
        assert!(matches!(visible("# A\n<!-- todo -->\n"), Cow::Borrowed(_)));
        assert!(matches!(searchable("text"), Cow::Borrowed(_)));
        assert!(matches!(without_block("kb-sources in prose\n"), Cow::Borrowed(_)));
    }
}
