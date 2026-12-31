//! H19: a total row whose number is not the sum of its column. The reading follows hint DS11 of `q review doc-scan`
//! (crate qreview, `doc_scan/checks.rs`): keep the patterns, the number styles and the rounding in step.

use qlib::re::StaticRe;
use qlib::re::flags::I;
use qlib::{re_static, text};

re_static!(TOTAL, r"^(?:grand\s+)?total$|^sum$|^tổng(?:\s+(?:cộng|số))?$|^cộng$|^合計$|^総計$|^総合計$|^計$", I);
re_static!(SUBTOTAL, r"sub-?\s?total|小計|tạm\s+tính|cộng\s+nhóm", I);
re_static!(GROUP, r"^(?:tổng|cộng|total)\s|\stotal$|計$", I);
// rows that are a part of the row above, or the opening value of a table of ins and outs: the column is no plain sum
re_static!(NO_SUM, r"^[-–•+*・\s(]*(?:trong\s+(?:số\s+)?đó|bao\s+gồm|of\s+which|thereof|including|incl\.|うち|内訳|内数)|đầu\s+kỳ|(?:tồn|dư)\s+(?:kho\s+)?đầu|^opening$|(?:opening|beginning)\s+(?:balance|stock|inventory)|brought\s+forward|期首|月初|前[年期月]残|繰越|繰り越し", I);
// a discount is often written without a minus sign
re_static!(DISCOUNT, r"giảm\s+(?:giá|trừ)|chiết\s+khấu|khấu\s+trừ|discount|rebate|refund|deduction|値引|割引|返金|返品|控除", I);
re_static!(MONEY, r"^[¥￥$€£₫\\]\s*|\s*(?:円|đ|₫|vnd|usd|jpy|eur)$", I);
re_static!(NUMBER, r"^\d+(?:[.,]\d+)*$");

pub(super) fn statics() -> Vec<&'static StaticRe> {
    vec![&TOTAL, &SUBTOTAL, &GROUP, &NO_SUM, &DISCOUNT, &MONEY, &NUMBER]
}

/// A row outside `<thead>`: the text of each cell and the number of columns it covers.
#[derive(Default)]
pub(super) struct Row {
    pub line: usize,
    pub cells: Vec<(String, usize)>,
}

impl Row {
    /// One text per column; a merged cell keeps its text in its first column.
    fn columns(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for (cell, span) in &self.cells {
            out.push(text::strip(cell));
            out.extend(std::iter::repeat_n("", span.saturating_sub(1)));
        }
        out
    }

    fn label(&self) -> &str {
        let mut texts = self.cells.iter().map(|c| text::strip(c.0.trim_matches([' ', ':', '：', '\n'])));
        texts.find(|c| !c.is_empty()).unwrap_or("")
    }

    /// Any cell of the row has such a name: the first one may be a number.
    fn says(&self, rx: &StaticRe) -> bool {
        self.cells.iter().any(|c| is_match(rx, text::strip(&c.0)))
    }
}

fn is_match(rx: &StaticRe, s: &str) -> bool {
    super::is_match(rx, &text::nfkc(s))
}

fn no_money(s: &str) -> String {
    MONEY.get().map_or_else(|| s.to_owned(), |r| r.sub_fn(s, 0, |_| String::new()))
}

/// A number and its decimals. `dot` = the thousands mark is a dot (1.234,5).
fn number(cell: &str, dot: bool) -> Option<(f64, i32)> {
    let s = no_money(&text::nfkc(cell).replace([' ', '\u{a0}'], "").replace('−', "-"));
    let (s, minus) = match s.strip_prefix(['-', '△', '▲']) {
        Some(rest) => (rest, true),
        None => match s.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
            Some(rest) => (rest, true),
            None => (s.as_str(), false),
        },
    };
    let s = no_money(s);
    if !super::is_match(&NUMBER, &s) {
        return None;
    }
    let (group, point) = if dot { ('.', ',') } else { (',', '.') };
    let (whole, part) = s.split_once(point).unwrap_or((&s, ""));
    let mut groups = whole.split(group);
    let first = groups.next().unwrap_or_default();
    // no group starts with a zero: 0.125 is a fraction in both styles
    let odd = first.len() > 3 || first.starts_with('0') || groups.any(|g| g.len() != 3);
    if part.contains([',', '.']) || whole.contains(group) && odd {
        return None;
    }
    let value = format!("{}.{part}0", whole.replace(group, "")).parse::<f64>().ok()?;
    Some((if minus { -value } else { value }, i32::try_from(part.len()).unwrap_or(0)))
}

/// One reading of a column, with the dot or the comma as the thousands mark.
struct Sum {
    /// The total is the sum, or the mean, to the last digit.
    exact: bool,
    /// It is the sum of rounded values, or it may be a weighted average: between the smallest and the largest value.
    near: bool,
    sum: f64,
    /// The most decimals of a number.
    decimals: i32,
}

/// Do the rows (cell, label, is a discount) give the total? None = the column is not one of numbers.
fn adds_up(rows: &[(&str, &str, bool)], total: &str, dot: bool) -> Option<Sum> {
    let (want, decimals) = number(total, dot)?;
    let (mut all, mut plain, mut group, mut count, mut finest) = (0.0, 0.0, 0.0, 0, decimals);
    let (mut rows_left, mut off) = (0, 0.0);
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for (cell, label, discount) in rows {
        if ["", "-", "–", "—", "ー"].contains(cell) {
            continue;
        }
        let (v, d) = number(cell, dot)?;
        all += v;
        count += 1;
        finest = finest.max(d);
        // a row named like the total of a group ("Tổng nhóm A") is one only when it holds the sum of that group
        if is_match(&SUBTOTAL, label) || is_match(&GROUP, label) && (group - v).abs() < 1e-6 {
            group = 0.0;
            continue;
        }
        rows_left += 1;
        off += if *discount { v.max(0.0) } else { 0.0 };
        (plain, group, low, high) = (plain + v, group + v, low.min(v), high.max(v));
    }
    if count < 2 {
        return None;
    }
    // rounded values may differ from the rounded total by half a unit each
    let rounding = if finest > 0 { 0.5 * 10f64.powi(-decimals) * f64::from(count) } else { 0.0 };
    let within = |s: f64, d: f64| (s - want).abs() <= d + 1e-6;
    let mean = within(plain / f64::from(rows_left), 0.5 * 10f64.powi(-decimals)) && decimals > 0;
    // a discount without its minus sign is taken off, or it is a remark only
    let less = off > 0.0 && [off, 2.0 * off].iter().any(|d| within(plain - d, rounding));
    let near = less || within(all, rounding) || within(plain, rounding) || low <= want && want <= high;
    Some(Sum { exact: within(all, 0.0) || within(plain, 0.0) || mean, near, sum: plain, decimals: finest })
}

/// The sum of the rows when the total is wrong. In `1.240 / 980 / 2.320` both styles can be read; three digits after the
/// mark are thousands there, for as fractions the numbers would have three decimals or none. The other reading counts
/// only when it fits to the last digit.
fn wrong(read: [Option<Sum>; 2]) -> Option<f64> {
    let least = read.iter().flatten().map(|s| s.decimals).min()?;
    if read.iter().flatten().any(|s| s.exact || s.near && s.decimals == least) {
        return None;
    }
    read.into_iter().flatten().find(|s| s.decimals == least).map(|s| s.sum)
}

/// `(line, message)` for each total that is not the sum of the rows above it. A column with a `%`, a unit, a text or a
/// gap in its numbers is left out: its total row may hold a rate or an average.
pub(super) fn check(rows: &[Row]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut start = 0;
    for (at, row) in rows.iter().enumerate().filter(|(_, r)| is_match(&TOTAL, r.label())) {
        let section = rows.get(start..at).unwrap_or_default();
        start = at + 1;
        if section.iter().any(|r| r.says(&NO_SUM)) {
            continue;
        }
        let above: Vec<(Vec<&str>, &str, bool)> =
            section.iter().map(|r| (r.columns(), r.label(), r.says(&DISCOUNT))).collect();
        for (col, total) in row.columns().into_iter().enumerate() {
            let cells: Vec<(&str, &str, bool)> =
                above.iter().map(|(c, label, off)| (c.get(col).copied().unwrap_or(""), *label, *off)).collect();
            // everything above the first number is the head of the table
            let first = cells.iter().position(|(c, _, _)| number(c, false).or(number(c, true)).is_some());
            let body = first.and_then(|f| cells.get(f..)).unwrap_or_default();
            if let Some(sum) = wrong([adds_up(body, total, false), adds_up(body, total, true)]) {
                let shown = format!("{sum:.3}");
                let shown = shown.trim_end_matches('0').trim_end_matches('.');
                let label = text::repr(text::slice(row.label(), 0, Some(30)));
                let n = col + 1;
                found.push((row.line, format!("row {label}, column {n}: {total} is written, the rows above give {shown}")));
            }
        }
    }
    found
}
