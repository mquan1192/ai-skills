//! Names on an axis: do they fit side by side, on several lines, or only every second one? And the last look at a
//! finished chart: does one text lie over another, or outside the picture?

use super::wrap_mm;
use crate::diagram::text_w;
use qlib::{re_static, text};

/// More lines than this under an axis are no longer read as one name.
const MAX_LINES: usize = 3;

re_static!(
    TIME,
    concat!(
        r"(?:(?:19|20)\d\d(?:[-/.]?\d\d(?:[-/.]?\d\d)?|[-/.]\d{1,2}(?:[-/.]\d{1,2})?)?(?:[ t]\d{1,2}:\d\d(?::\d\d)?)?",
        r"|\d{1,2}[-/.]\d{1,2}(?:[-/.](?:19|20)?\d\d)?|\d{1,2}[-/.](?:19|20)\d\d|\d{1,2}:\d\d",
        r"|(?:(?:19|20)\d\d年)?(?:\d{1,2}月)?(?:\d{1,2}日)?",
        r"|(?:tháng|tuần|ngày|quý|năm|week|month|day|year|[tqwd]) ?\d{1,4}(?:[-/ ]\d{2,4})?",
        r"|(?:\d{1,2} )?(?:jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?",
        r"|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)\.?(?:[ -]\d{2,4})?)"
    )
);

#[cfg(test)]
pub(super) fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&TIME]
}

/// Points in time: the reader can fill in the ones that carry no name.
pub(super) fn is_time(labels: &[String]) -> bool {
    let hit = |l: &String| {
        let l = text::strip(l).to_lowercase();
        !l.is_empty() && TIME.get().is_some_and(|r| r.fullmatch(&l).is_some())
    };
    labels.iter().all(hit)
}

/// The names under an axis: the lines of each, and a name for every `step`-th place only.
pub(super) struct Axis {
    pub lines: Vec<Vec<String>>,
    pub step: usize,
}

impl Axis {
    pub fn rows(&self) -> usize {
        self.lines.iter().step_by(self.step).map(Vec::len).max().unwrap_or(1)
    }
}

/// The widest piece that must stay on one line: a word, or a single wide character.
fn widest_word(s: &str, size: f64) -> f64 {
    s.split(|c: char| text::is_space(c) || text::east_asian_wide(c)).map(|w| text_w(w, size)).fold(0.0, f64::max)
}

/// Names on up to `max` lines of `width` mm, words whole; `None` when one does not fit.
fn wrapped(labels: &[String], size: f64, width: f64, max: usize) -> Option<Vec<Vec<String>>> {
    let japanese = |l: &str| l.chars().any(text::east_asian_wide);
    labels
        .iter()
        .map(|l| {
            let lines = wrap_mm(l, size, width);
            // fewer than four wide characters on a line is a column of text
            let ok = lines.len() == 1
                || (lines.len() <= max && widest_word(l, size) <= width && (!japanese(l) || width >= size * 4.2));
            ok.then_some(lines)
        })
        .collect()
}

/// How to write `labels` with `band` mm for each. `ordered` = a time axis or a line, where names may be left out.
/// `None` = the names do not fit upright.
pub(super) fn axis(labels: &[String], size: f64, band: f64, ordered: bool) -> Option<Axis> {
    let gap = size * 0.6;
    if let Some(lines) = wrapped(labels, size, band - gap, if is_time(labels) { 2 } else { MAX_LINES }) {
        return Some(Axis { lines, step: 1 });
    }
    if !ordered {
        return None;
    }
    (2..=labels.len().max(2)).find_map(|step| {
        let shown: Vec<String> = labels.iter().step_by(step).cloned().collect();
        let max = if is_time(labels) { 1 } else { MAX_LINES };
        wrapped(&shown, size, band * step as f64 - gap, max)?;
        let lines = labels.iter().map(|l| wrap_mm(l, size, band * step as f64 - gap)).collect();
        Some(Axis { lines, step })
    })
}

/// Texts of a finished SVG that lie over each other or run out of the picture, one line each. The widths are the
/// estimate the layout used, taken a little smaller: what is named here is seen by a reader.
pub(crate) fn trouble(svg: &str) -> Vec<String> {
    let Ok(doc) = roxmltree::Document::parse(svg) else { return Vec::new() };
    let num = |n: roxmltree::Node<'_, '_>, k: &str| n.attribute(k).and_then(text::py_float);
    let root = doc.root_element();
    let base = num(root, "font-size").unwrap_or(0.0);
    let page: Vec<f64> = root.attribute("viewBox").unwrap_or("").split(' ').filter_map(text::py_float).collect();
    let (width, height) = (page.get(2).copied().unwrap_or(0.0), page.get(3).copied().unwrap_or(0.0));
    let mut boxes: Vec<(String, [f64; 4])> = Vec::new();
    for n in root.descendants().filter(|n| n.has_tag_name("text")) {
        let size = num(n, "font-size").unwrap_or(base);
        let (x, y, words) = (num(n, "x").unwrap_or(0.0), num(n, "y").unwrap_or(0.0), n.text().unwrap_or(""));
        let w = text_w(words, size);
        let x0 = match n.attribute("text-anchor") {
            Some("middle") => x - w / 2.0,
            Some("end") => x - w,
            _ => x,
        };
        boxes.push((words.to_owned(), [x0 + w * 0.05, y - size * 0.7, x0 + w * 0.95, y]));
    }
    let mut out = Vec::new();
    for (k, (a, p)) in boxes.iter().enumerate() {
        if p[0] < 0.0 || p[1] < 0.0 || p[2] > width || p[3] > height {
            out.push(format!("\"{a}\" runs out of the picture"));
        }
        for (b, q) in boxes.iter().skip(k + 1) {
            if p[0] < q[2] && q[0] < p[2] && p[1] < q[3] && q[1] < p[3] {
                out.push(format!("\"{a}\" and \"{b}\" lie over each other"));
            }
        }
    }
    out
}

/// Print what `trouble` found, a few lines at most.
pub(super) fn say_trouble(svg: &str) {
    let found = trouble(svg);
    for t in found.iter().take(5) {
        qlib::out::line(&format!("CHECK: {t}; use a larger --size, or shorten the names in a copy of the file"));
    }
    if found.len() > 5 {
        qlib::out::line(&format!("CHECK: {} more texts of this kind", found.len() - 5));
    }
}

/// The notes of the data and of the layout, one `NOTE:` line each.
pub(super) fn say_notes(notes: &[String]) {
    for n in notes {
        qlib::out::line(&format!("NOTE: {n}"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::table;
    use super::*;

    fn v(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn time_axes() {
        assert!(qlib::re::force_all(&statics()).is_empty() && qlib::re::force_all(&table::statics()).is_empty());
        for l in [
            "2026-06-01", "2026/6/1", "20260601", "2026-06", "2026", "06/2026", "01/06", "01/06/2026", "2026年6月", "6月", "6月1日",
            "Tháng 7", "T7", "T7/2026", "Q3 2026", "Quý 3", "Tuần 12", "W12", "Jan", "Jan 2026", "3 Mar", "09:30", "2026-06-01 09:30",
        ] {
            assert!(is_time(&v(&[l])), "{l}");
        }
        for l in ["", "Khác", "1001", "Kho 3", "12-345", "May mặc", "在庫", "日本", "Marketing", "Decor", "Tổng"] {
            assert!(!is_time(&v(&[l])), "{l}");
        }
        assert!(!is_time(&v(&["2026", "Khác"])));
    }

    #[test]
    fn names_wrap_thin_out_or_do_not_fit() {
        let short = axis(&v(&["A", "B"]), 3.0, 20.0, false).map(|a| (a.rows(), a.step));
        assert_eq!(short, Some((1, 1)));
        let wrapped = axis(&v(&["Lỗi đồng bộ kho", "在庫引当処理"]), 3.0, 20.0, false).map(|a| (a.rows(), a.step));
        assert_eq!(wrapped, Some((2, 1)));
        // a word is never cut
        assert!(axis(&v(&["Authentication"]), 3.0, 15.0, false).is_none());
        // days: every second one, also when they come from a bar chart
        let days: Vec<String> = (1..=12).map(|d| format!("2026-06-{d:02}")).collect();
        assert_eq!(axis(&days, 3.175, 12.0, true).map(|a| (a.rows(), a.step)), Some((1, 2)));
    }

    #[test]
    fn overlap_is_seen() {
        let svg = |x: f64, w: &str| {
            format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 50' font-size='3'><text x='10' y='20'>Miền Bắc</text><text x='{x}' y='21'>{w}</text></svg>")
        };
        assert_eq!(trouble(&svg(15.0, "Miền Nam")).len(), 1);
        assert_eq!(trouble(&svg(40.0, "Miền Nam")), Vec::<String>::new());
        assert!(trouble(&svg(95.0, "在庫引当")).iter().all(|t| t.contains("out of the picture")));
    }
}
