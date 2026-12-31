//! Quotes that swallow rows. A CSV reader takes everything after an opening quote, also whole rows, until the next
//! quote; with one sign missing the rows in between are gone without a word. A quote inside a cell (`15" screen`) is a
//! plain character and no fault.

use super::{Order, blank, date};
use qlib::text;

/// One quoted cell of a file.
struct Quoted {
    /// Line of the opening and of the closing quote; 0 = never closed.
    lines: (usize, usize),
    /// Where the text after the closing quote starts in its line.
    after: usize,
    inside: String,
    /// The number of the cell in its row.
    cell: usize,
    /// Text stands between the closing quote and the next delimiter.
    tail: bool,
}

/// The quoted cells, read the way `qlib::csv` does.
fn quoted(lines: &[&str], delim: char) -> Vec<Quoted> {
    let mut out: Vec<Quoted> = Vec::new();
    let mut open = false;
    let mut cell = 0;
    for (at, line) in lines.iter().enumerate() {
        let mut fresh = !open;
        if fresh {
            cell = 0;
        }
        let mut chars = line.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            if open {
                if c != '"' {
                    if let Some(q) = out.last_mut() {
                        q.inside.push(c);
                    }
                } else if chars.next_if(|x| x.1 == '"').is_none() {
                    open = false;
                    let rest = line.get(i + 1..).unwrap_or("");
                    if let Some(q) = out.last_mut() {
                        q.lines.1 = at + 1;
                        q.after = i + 1;
                        q.tail = rest.split(delim).next().is_some_and(|t| !text::strip(t).is_empty());
                    }
                }
            } else if c == delim {
                cell += 1;
                fresh = true;
                continue;
            } else if c == '"' && fresh {
                open = true;
                out.push(Quoted { lines: (at + 1, 0), after: 0, inside: String::new(), cell, tail: false });
            }
            fresh = false;
        }
        if open && let Some(q) = out.last_mut() {
            q.inside.push('\n');
        }
    }
    out
}

/// Whether a delimiter stands in the text the way it does between cells: no space after it, not inside a number.
fn glued(t: &str, delim: char) -> bool {
    let c: Vec<char> = t.chars().collect();
    c.iter().enumerate().any(|(i, x)| {
        let next = c.get(i + 1);
        let digits = i > 0 && c.get(i - 1).is_some_and(char::is_ascii_digit) && next.is_some_and(char::is_ascii_digit);
        *x == delim && !digits && next.is_some_and(|n| *n == delim || !n.is_whitespace())
    })
}

/// `K-12` and `A3.1` without the numbers themselves: rows of one table have ids of one form.
fn form(id: &str) -> String {
    let mut out = String::new();
    for c in text::strip(id).chars() {
        let c = if c.is_numeric() { '9' } else { c };
        if !(c == '9' && out.ends_with('9')) {
            out.push(c);
        }
    }
    while out.contains("9.9") {
        out = out.replace("9.9", "9");
    }
    out
}

/// Why the table cannot be read, with the line where the quote starts. `width` = cells of the header.
pub fn fault(t: &str, delim: char, width: Option<usize>) -> Option<String> {
    let t = t.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = t.split('\n').collect();
    let cells = |line: &str| -> Vec<String> {
        qlib::csv::records(line, delim).ok().and_then(|r| r.into_iter().next()).map_or(Vec::new(), |r| r.1)
    };
    for q in quoted(&lines, delim) {
        let (from, to) = q.lines;
        if to == 0 {
            return Some(format!(
                "line {from}: a quote (\") opens here and is never closed, so every row after it is lost; close it, or write \"\" for a quote inside the text"
            ));
        }
        let several = from != to;
        // `"màn hình 15` … `"ghi chú"`: the next quoted cell closed it
        let ran_on = q.tail && (several || glued(&q.inside, delim));
        let row_like = |n: usize| -> bool {
            let (Some(width), Some(line)) = (width.filter(|w| *w > 1), lines.get(n - 1)) else { return false };
            let row = cells(line);
            let own = if n == to { line.get(..q.after).unwrap_or("") } else { line };
            let cell = |i: usize| row.get(i).map_or("", |c| text::strip(c));
            if row.len() != width || !glued(own, delim) || blank(cell(0)) {
                return false;
            }
            let dated = row.iter().any(|c| date(c, Order::Dmy).is_some());
            if !(dated || (width > 3 && row.iter().any(|c| text::strip(c).is_empty()))) {
                return false;
            }
            // the last line also ends a true cell of several lines: a whole row before the quote or an id of the same form
            // tells them apart
            let first = lines.get(from - 1).map(|l| cells(l)).unwrap_or_default();
            let first = first.first().map_or("", String::as_str);
            let rest = cells(line.get(q.after..).unwrap_or("")).len();
            let whole = cells(own.strip_suffix('"').unwrap_or(own)).len() == width;
            n != to || (whole && q.cell > 0) || q.cell + rest.max(1) != width || (q.cell > 0 && first.contains(char::is_numeric) && form(first) == form(cell(0)))
        };
        if ran_on || (several && (from + 1..=to).any(row_like)) {
            let end = if several { format!("only in line {to}, with rows in between") } else { "only by the quote of another cell".into() };
            return Some(format!(
                "line {from}, cell {}: a quote (\") opens here and is closed {end}; close it, or write \"\" for a quote inside the text",
                q.cell + 1
            ));
        }
    }
    None
}
