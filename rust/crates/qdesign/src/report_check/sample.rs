//! H21: a sentence of `templates/report.html` or `one-page.html` that nobody replaced. Whole texts only, letter by letter:
//! the words of a real report never match by chance. Keep in step with the templates.

const SENTENCES: &[&str] = &[
    "Report title: the main message in one line",
    "Conclusion first, in two to four sentences a reader can use without the rest of the report: what was found, what it means, what is asked of the reader.",
    "Why the report exists, what it covers and what it leaves out.",
    "Where the numbers come from, the period, and how they were checked.",
    "One lead-in sentence that says what the table shows.",
    "Source: name of the data file or system, date taken.",
    "Conclusion that follows from the results above.",
    "Next step, owner, date.",
    "Terms, units and the full data table when it is long.",
    "One-page report: the decision or problem in one line",
    "Why this matters now, in two or three lines.",
    "One measurable goal with a date.",
    "Main cause, with the evidence.",
    "Second cause.",
    "Action · owner · date.",
    "When and how the result will be checked.",
];
/// Parts of the line under the title, which `·` separates.
const PARTS: &[&str] = &["Author or team", "Scope of the report"];
/// The header of every page but the first.
const HEADER: &str = "content: \"Report title\"";

/// The template texts that one text of the page is, or holds between its `·`.
pub(super) fn of(text: &str) -> Vec<&'static str> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let whole = SENTENCES.iter().filter(|s| **s == text);
    whole.chain(PARTS.iter().filter(|p| text.split('·').any(|t| t.trim() == **p))).copied().collect()
}

/// The page header of the template in the CSS.
pub(super) fn header(css: &str) -> Option<&'static str> {
    css.contains(HEADER).then_some("Report title (page header, @top-left)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sentence_is_in_a_template() {
        let page = [
            include_str!("../../../../../plugins/q-design/skills/print/templates/report.html"),
            include_str!("../../../../../plugins/q-design/skills/print/templates/one-page.html"),
        ]
        .concat();
        let page = page.split_whitespace().collect::<Vec<_>>().join(" ");
        for s in SENTENCES {
            assert!(page.contains(&format!(">{s}<")), "{s}");
        }
        assert!(PARTS.iter().all(|p| page.contains(&format!(" · {p}"))) && header(&page).is_some());
    }
}
