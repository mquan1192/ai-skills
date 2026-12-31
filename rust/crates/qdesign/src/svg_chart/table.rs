//! The CSV file behind a chart: its separator, its numbers and its total row. Nothing is guessed in silence: every
//! reading that is not the plain one (comma between cells, digits with a decimal point) leaves a note.

use super::{InputError, csv_rows, read_csv_text, say_encoding};
use qlib::{re_static, text};

/// Bad cells named in one run.
const MAX_BAD: usize = 30;

re_static!(
    TOTAL,
    r"(?:tổng(?: cộng| số| kết)?|cộng|(?:grand |sub ?)?totals?|sum|合計|総計|総合計|計|小計)\s*[:：]?"
);

pub(crate) struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// File line of each data row (blank rows skipped).
    pub rowno: Vec<usize>,
    path: String,
    separator: char,
}

/// The numbers of one column, and the same as plain text: digits with a decimal point, no thousands separator.
pub(crate) struct Column {
    pub values: Vec<Option<f64>>,
    pub texts: Vec<String>,
}

/// The two ways to write a number: `1,234.5` and `1.234,5`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Marks {
    Point,
    Comma,
}

fn sep_name(c: char) -> &'static str {
    match c {
        ';' => "semicolons",
        '\t' => "tabs",
        _ => "commas",
    }
}

impl Table {
    /// Read `path`. The separator is the one that gives a header with every column of `wanted`: comma, semicolon
    /// (Excel where the comma is the decimal mark) or tab.
    pub fn read(path: &str, wanted: &[&str], notes: &mut Vec<String>) -> Result<Table, InputError> {
        let (src, enc) = read_csv_text(path)?;
        say_encoding(path, enc);
        let src = src.strip_prefix('\u{feff}').unwrap_or(&src);
        let mut best: Option<(usize, usize, Table)> = None;
        for separator in [',', ';', '\t'] {
            let rows: Vec<(usize, Vec<String>)> = csv_rows(src, separator)
                .into_iter()
                .filter(|(_, r)| r.iter().any(|c| !text::strip(c).is_empty()))
                .collect();
            let mut it = rows.into_iter();
            let Some((_, head)) = it.next() else { return Err(format!("{path} is empty")) };
            let header: Vec<String> = head.iter().map(|c| text::strip(c).to_owned()).collect();
            let found = wanted.iter().filter(|w| header.iter().any(|h| h == *w)).count();
            let (rowno, rows) = it.unzip();
            let width = header.len();
            let table = Table { header, rows, rowno, path: path.to_owned(), separator };
            if best.as_ref().is_none_or(|(f, w, _)| (found, width) > (*f, *w)) {
                best = Some((found, width, table));
            }
        }
        let Some((_, _, table)) = best else { return Err(format!("{path} is empty")) };
        if table.separator != ',' {
            notes.push(format!("{path} is separated by {}", sep_name(table.separator)));
        }
        table.long_rows()?;
        table.split_numbers(wanted, notes);
        Ok(table)
    }

    pub fn rowno(&self, k: usize) -> usize {
        self.rowno.get(k).copied().unwrap_or(k + 2)
    }

    /// A row with more cells than the header: `1,240` without quotes would be read as 1.
    fn long_rows(&self) -> Result<(), InputError> {
        let n = self.header.len();
        let long = |r: &Vec<String>| r.get(n..).is_some_and(|x| x.iter().any(|c| !text::strip(c).is_empty()));
        let bad: Vec<String> =
            self.rows.iter().enumerate().filter(|(_, r)| long(r)).map(|(k, _)| self.rowno(k).to_string()).collect();
        if bad.is_empty() {
            return Ok(());
        }
        Err(format!(
            "row {}: more cells than the header has ({n}); a number with a comma in it needs quotes in this file",
            bad.join(", ")
        ))
    }

    /// Rows with empty cells after the last column. `a,1,240,` under `k,v,note` may be the number 1,240 without quotes,
    /// so it is said; a file that ends every row with a separator is not, unless a number looks split in all of them.
    fn split_numbers(&self, wanted: &[&str], notes: &mut Vec<String>) {
        let n = self.header.len();
        let long: Vec<usize> = (0..self.rows.len()).filter(|k| self.rows.get(*k).is_some_and(|r| r.len() > n)).collect();
        let digits = |c: Option<&String>, len: std::ops::RangeInclusive<usize>| {
            c.is_some_and(|c| len.contains(&text::strip(c).len()) && text::strip(c).bytes().all(|b| b.is_ascii_digit()))
        };
        let split = |r: &Vec<String>| {
            (0..n).any(|i| self.header.get(i).is_some_and(|h| wanted.contains(&h.as_str())) && digits(r.get(i), 1..=3) && digits(r.get(i + 1), 3..=3))
        };
        let habit = long.len() == self.rows.len() && long.len() > 1;
        if long.is_empty() || (habit && !(self.separator == ',' && self.rows.iter().all(split))) {
            return;
        }
        let mut names: Vec<String> = long.iter().take(5).map(|k| self.rowno(*k).to_string()).collect();
        if long.len() > 5 {
            names.push(format!("and {} more", long.len() - 5));
        }
        notes.push(format!(
            "row {}: more cells than the header has ({n}), the last ones empty; look at the values: a number with a comma in it needs quotes in this file",
            names.join(", ")
        ));
    }

    /// The cells of one column; `None` where a short row has no such cell.
    pub fn column(&self, name: &str) -> Result<Vec<Option<&str>>, InputError> {
        let Some(i) = self.header.iter().position(|h| h == name) else {
            return Err(format!("column \"{name}\" not found (columns: {})", self.header.join(", ")));
        };
        let n = self.header.iter().filter(|h| *h == name).count();
        if n > 1 {
            return Err(format!("column \"{name}\" appears {n} times in the header of {}: rename one", self.path));
        }
        Ok(self.rows.iter().map(|r| r.get(i).map(String::as_str)).collect())
    }

    /// Rows whose name in column `x` says "total". Drawn, it is one more bar that dwarfs the others. With `drop` the
    /// rows go and their names come back; without it a note says so.
    pub fn totals(&mut self, x: &str, drop: bool, notes: &mut Vec<String>) -> Result<Vec<String>, InputError> {
        let is_total = |c: &str| TOTAL.get().is_some_and(|r| r.fullmatch(&text::nfc(text::strip(c)).to_lowercase()).is_some());
        let hits: Vec<(usize, String)> = self
            .column(x)?
            .iter()
            .enumerate()
            .filter_map(|(k, c)| c.filter(|c| is_total(c)).map(|c| (k, text::strip(c).to_owned())))
            .collect();
        // a file of totals only is no table with a total row
        if hits.is_empty() || hits.len() == self.rows.len() {
            if drop {
                notes.push(format!(
                    "--drop-total found no total row in column \"{x}\", every row is drawn; a total row is named Total, Sum, Tổng, Tổng cộng, 合計 or 計 and nothing else: name it so, or delete it, in a copy of the file"
                ));
            }
            return Ok(Vec::new());
        }
        if !drop {
            for (k, name) in &hits {
                notes.push(format!(
                    "row {} \"{name}\" looks like a total and is drawn like the other rows; --drop-total leaves it out",
                    self.rowno(*k)
                ));
            }
            return Ok(Vec::new());
        }
        for (k, _) in hits.iter().rev() {
            self.rows.remove(*k);
            if *k < self.rowno.len() {
                self.rowno.remove(*k);
            }
        }
        Ok(hits.into_iter().map(|h| h.1).collect())
    }

    /// The numbers of `names`. The marks are those that read the most cells of all these columns; every bad cell is
    /// named in one error.
    pub fn numbers(
        &self, names: &[String], decimal_comma: bool, allow_gaps: bool, notes: &mut Vec<String>,
    ) -> Result<Vec<Column>, InputError> {
        let columns: Vec<Vec<&str>> =
            names.iter().map(|n| Ok(self.column(n)?.into_iter().map(|c| text::strip(c.unwrap_or(""))).collect())).collect::<Result<_, InputError>>()?;
        let cells: Vec<&str> = columns.iter().flatten().copied().filter(|c| !c.is_empty()).collect();
        let marks = self.marks(&cells, decimal_comma, notes);
        let mut bad = Vec::new();
        let mut out = Vec::new();
        for (name, cells) in names.iter().zip(&columns) {
            let mut col = Column { values: Vec::new(), texts: Vec::new() };
            for (k, cell) in cells.iter().enumerate() {
                let whr = || format!("column \"{name}\", row {}", self.rowno(k));
                if cell.is_empty() {
                    if !allow_gaps {
                        bad.push(format!("{}: empty cell (the tool never fills a value; fix the file or use --allow-gaps)", whr()));
                    }
                    col.values.push(None);
                    col.texts.push("-".into());
                    continue;
                }
                let plain = plain(cell, marks);
                let value = plain.as_deref().and_then(text::py_float).filter(|v| v.is_finite());
                if value.is_none() {
                    bad.push(format!("{}: not a number ({})", whr(), text::repr(cell)));
                }
                col.values.push(value);
                col.texts.push(plain.unwrap_or_default());
            }
            out.push(col);
        }
        match bad.len() {
            0 => Ok(out),
            1 => Err(bad.concat()),
            n => {
                let more = if n > MAX_BAD { format!("\n  and {} more", n - MAX_BAD) } else { String::new() };
                bad.truncate(MAX_BAD);
                Err(format!("{n} cells cannot be drawn\n  {}{more}", bad.join("\n  ")))
            }
        }
    }

    fn marks(&self, cells: &[&str], decimal_comma: bool, notes: &mut Vec<String>) -> Marks {
        if decimal_comma {
            return Marks::Comma;
        }
        let fails = |m| cells.iter().filter(|c| plain(c, m).is_none()).count();
        let (point, comma) = (fails(Marks::Point), fails(Marks::Comma));
        // both fit: a file with semicolons comes from a place that writes a decimal comma
        let by_file = if self.separator == ';' { Marks::Comma } else { Marks::Point };
        let marks = match point.cmp(&comma) {
            std::cmp::Ordering::Less => Marks::Point,
            std::cmp::Ordering::Greater => Marks::Comma,
            std::cmp::Ordering::Equal => by_file,
        };
        let read = |c: &str, m| plain(c, m).unwrap_or_default();
        let other = if marks == Marks::Point { Marks::Comma } else { Marks::Point };
        // said whatever the other cells are: 1.240 beside 12.5 may still be a thousand
        let unsure = |mark: char| {
            cells.iter().find(|c| {
                let (a, b) = (read(c, marks), read(c, other));
                c.contains(mark) && !a.is_empty() && !b.is_empty() && a != b
            })
        };
        let found: Vec<(&str, &&str)> =
            [("comma", ','), ("point", '.')].into_iter().filter_map(|(name, c)| Some((name, unsure(c)?))).collect();
        for (mark, c) in &found {
            let mark = *mark;
            let (now, not) = match (marks, mark) {
                (Marks::Point, "comma") | (Marks::Comma, "point") => ("separates thousands", "is the decimal mark"),
                _ => ("is the decimal mark", "separates thousands"),
            };
            let fix = match (marks, mark) {
                (Marks::Point, _) if comma == 0 => "add --decimal-comma",
                (Marks::Point, "comma") => "write a point there in a copy of the file",
                (Marks::Comma, "point") => "write a comma there in a copy of the file",
                _ => "remove it in a copy of the file",
            };
            notes.push(format!(
                "\"{c}\" was read as {} (assumed: the {mark} {now}); if the {mark} {not}, {fix} and run again",
                read(c, marks)
            ));
        }
        let changed = cells.iter().find(|c| !read(c, marks).is_empty() && read(c, marks) != c.replace('−', "-"));
        if let Some(c) = changed.filter(|_| found.is_empty()) {
            notes.push(format!("numbers like \"{c}\" were read as {}", read(c, marks)));
        }
        marks
    }
}

/// One cell as plain text (`-1234.5`), or `None` when it is no number in these marks. Groups have three digits; a
/// space may stand between them too.
fn plain(cell: &str, marks: Marks) -> Option<String> {
    let raw = text::strip(cell).replace('−', "-").replace(['\u{a0}', '\u{202f}', '\u{2009}'], " ");
    let body = raw.trim_start_matches(['-', '+']);
    let sign = raw.strip_suffix(body).filter(|s| s.len() < 2)?;
    let (group, decimal) = if marks == Marks::Point { (',', '.') } else { ('.', ',') };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (mantissa, exp) = match body.split_once(['e', 'E']) {
        Some((m, e)) if digits(e.trim_start_matches(['-', '+'])) => (m, format!("e{e}")),
        Some(_) => return None,
        None => (body, String::new()),
    };
    let (int, frac) = match mantissa.split_once(decimal) {
        Some((i, f)) if f.is_empty() || digits(f) => (i, Some(f)),
        Some(_) => return None,
        None => (mantissa, None),
    };
    let int = match int.chars().find(|c| *c == group || *c == ' ') {
        Some(sep) => {
            let mut parts = int.split(sep);
            let first = parts.next().filter(|f| digits(f) && f.len() <= 3 && !f.starts_with('0'))?;
            let rest: Vec<&str> = parts.collect();
            if !exp.is_empty() || !rest.iter().all(|p| p.len() == 3 && digits(p)) {
                return None;
            }
            format!("{first}{}", rest.concat())
        }
        None if digits(int) || (int.is_empty() && frac.is_some_and(|f| !f.is_empty())) => int.to_owned(),
        None => return None,
    };
    Some(match frac {
        Some(f) if !f.is_empty() => format!("{sign}{int}.{f}{exp}"),
        _ => format!("{sign}{int}{exp}"),
    })
}

/// Every pattern of this module, for the `force_all` test (R-3).
#[cfg(test)]
pub(super) fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&TOTAL]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_both_marks() {
        for (cell, point, comma) in [
            ("1234.5", Some("1234.5"), None),
            ("1234,5", None, Some("1234.5")),
            ("1,240", Some("1240"), Some("1.240")),
            ("1.240", Some("1.240"), Some("1240")),
            ("0.240", Some("0.240"), None),
            ("1.240.500,75", None, Some("1240500.75")),
            ("1,240,500.75", Some("1240500.75"), None),
            ("1 240", Some("1240"), Some("1240")),
            ("−12", Some("-12"), Some("-12")),
            (".5", Some(".5"), None),
            ("1.5e6", Some("1.5e6"), None),
            ("12,34", None, Some("12.34")),
            ("1,24,000", None, None),
            ("n/a", None, None),
            ("12%", None, None),
            ("--5", None, None),
            ("nan", None, None),
        ] {
            assert_eq!(plain(cell, Marks::Point).as_deref(), point, "{cell}");
            assert_eq!(plain(cell, Marks::Comma).as_deref(), comma, "{cell}");
        }
    }

    #[test]
    fn total_names() {
        assert!(qlib::re::force_all(&statics()).is_empty());
        let is = |s: &str| TOTAL.get().unwrap().fullmatch(&s.to_lowercase()).is_some();
        for s in ["Tổng", "Tổng cộng", "TỔNG CỘNG:", "Total", "Grand total", "合計", "総計"] {
            assert!(is(s), "{s}");
        }
        for s in ["Tổng kho miền Nam", "Total quality", "合計額", "Sumida", "会計", "Tổng đài"] {
            assert!(!is(s), "{s}");
        }
    }
}
