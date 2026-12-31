//! The hints DS10 (dates), DS11 (totals) and DS12 (odd characters). New in 4.0.0, no Python source.

use super::{Grid, Hints, Item, Row, clip};
use crate::design_report::{cells, plain, re};
use qlib::err::QErr;
use qlib::re::{Match, StaticRe, flags};
use qlib::totals::{DISCOUNT, NO_SUM};
use qlib::{re_static, text};

// A weekday may stand before or after the date; the names are in `WEEKDAYS`.
re_static!(YMD, r"(?<![\d/.-])((?:19|20)\d{2})([-/])(\d{1,2})\2(\d{1,2})(?![\d/-])", 0);
re_static!(DMY, r"(?<![\d/.-])(\d{1,2})([-/])(\d{1,2})\2((?:19|20)\d{2})(?![\d/-])", 0);
re_static!(JA, r"((?:19|20)\d{2})年\s?(\d{1,2})月\s?(\d{1,2})日", 0);
re_static!(VI, r"ngày\s+(\d{1,2})\s+tháng\s+(\d{1,2})\s+năm\s+((?:19|20)\d{2})", flags::I);
re_static!(EN, r"\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\.?\s+(\d{1,2}),\s+((?:19|20)\d{2})\b", 0);
re_static!(DAY_AFTER, r"^\s*[,、]?\s*[(（]?\s*(?:(日|月|火|水|木|金|土)(?:曜日?)?\s*[)）]|(日|月|火|水|木|金|土)曜|((?-i:Mon|Tue|Wed|Thu|Fri|Sat|Sun))(?:[a-z]*day)?\b|(thứ\s+(?:hai|ba|tư|năm|sáu|bảy|[2-7])|chủ\s+nhật)\b)", flags::I);
re_static!(DAY_BEFORE, r"(?:\b((?-i:Mon|Tue|Wed|Thu|Fri|Sat|Sun))(?:[a-z]*day)?|\b(thứ\s+(?:hai|ba|tư|năm|sáu|bảy|[2-7])|chủ\s+nhật))\s*[,.]?\s*(?:ngày\s+)?[(（]?$", flags::I);
re_static!(TOTAL, r"^(?:grand\s+)?total$|^sum$|^tổng(?:\s+(?:cộng|số))?$|^cộng$|^合計$|^総計$|^総合計$|^計$", flags::I);
re_static!(SUBTOTAL, r"sub-?\s?total|小計|tạm\s+tính|cộng\s+nhóm", flags::I);
re_static!(MONEY, r"^[¥￥$€£₫\\]\s*|\s*(?:円|đ|₫|vnd|usd|jpy|eur)$", flags::I);
re_static!(NUMBER, r"^\d+(?:[.,]\d+)*$", 0);

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
/// Index = days after Sunday.
const WEEKDAYS: [&[&str]; 7] = [
    &["日", "sun", "chủ nhật"],
    &["月", "mon", "thứ hai", "thứ 2"],
    &["火", "tue", "thứ ba", "thứ 3"],
    &["水", "wed", "thứ tư", "thứ 4"],
    &["木", "thu", "thứ năm", "thứ 5"],
    &["金", "fri", "thứ sáu", "thứ 6"],
    &["土", "sat", "thứ bảy", "thứ 7"],
];
const DAY_NAMES: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Days after Sunday; None = no such day.
pub(super) fn weekday(y: i64, m: i64, d: i64) -> Option<usize> {
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=last).contains(&d) {
        return None;
    }
    // Zeller, with January and February as months 13 and 14 of the year before
    let (y, m) = if m < 3 { (y - 1, m + 12) } else { (y, m) };
    let from_saturday = (d + 13 * (m + 1) / 5 + y + y / 4 - y / 100 + y / 400) % 7;
    usize::try_from((from_saturday + 6) % 7).ok()
}

/// The weekday written next to the match.
fn written_day(s: &str, m: &Match<'_>) -> Result<Option<usize>, QErr> {
    let (before, after) = (s.get(..m.start()).unwrap_or_default(), s.get(m.end()..).unwrap_or_default());
    let found = |m: Option<Match<'_>>, groups: usize| {
        let m = m?;
        let word = (1..=groups).find_map(|g| m.group(g))?;
        let word = text::split_ws(&word.to_lowercase()).join(" ");
        WEEKDAYS.iter().position(|names| names.contains(&word.as_str()))
    };
    Ok(found(re(&DAY_AFTER)?.search(after), 4).or(found(re(&DAY_BEFORE)?.search(before), 2)))
}

/// DS10: a date that does not exist, or that is another weekday than the one written next to it.
pub(super) fn dates(items: &[Item], hints: &mut Hints) -> Result<(), QErr> {
    let num = |m: &Match<'_>, g: usize| text::py_int(m.group_str(g)).unwrap_or(0);
    let month = |m: &Match<'_>| {
        let name = m.group_str(1).to_lowercase();
        MONTHS.iter().position(|x| *x == name).and_then(|i| i64::try_from(i + 1).ok()).unwrap_or(0)
    };
    for item in items {
        // (pattern, the readings of a match as year, month, day)
        type Read<'a> = &'a dyn Fn(&Match<'_>) -> Vec<(i64, i64, i64)>;
        let forms: [(&StaticRe, Read<'_>); 5] = [
            (&YMD, &|m| vec![(num(m, 1), num(m, 3), num(m, 4))]),
            // 03/04/2026 is April in Vietnam and March in the United States
            (&DMY, &|m| vec![(num(m, 4), num(m, 3), num(m, 1)), (num(m, 4), num(m, 1), num(m, 3))]),
            (&JA, &|m| vec![(num(m, 1), num(m, 2), num(m, 3))]),
            (&VI, &|m| vec![(num(m, 3), num(m, 2), num(m, 1))]),
            (&EN, &|m| vec![(num(m, 3), month(m), num(m, 2))]),
        ];
        for (pattern, read) in forms {
            for m in re(pattern)?.find_iter(&item.text) {
                let days: Vec<usize> = read(&m).into_iter().filter_map(|(y, mo, d)| weekday(y, mo, d)).collect();
                let Some(first) = days.first() else {
                    hints.add("DS10", &item.loc, format!("no such date: {}", m.as_str()));
                    continue;
                };
                if let Some(day) = written_day(&item.text, &m)?.filter(|d| !days.contains(d)) {
                    let name = |d: usize| DAY_NAMES.get(d).copied().unwrap_or_default();
                    hints.add("DS10", &item.loc, format!("{} is a {}, the text says {}", m.as_str(), name(*first), name(day)));
                }
            }
        }
    }
    Ok(())
}

/// The tables of a Markdown file: runs of rows that follow each other.
pub(super) fn markdown_tables(items: &[Item]) -> Vec<Grid> {
    let mut tables: Vec<Grid> = Vec::new();
    let mut last = 0;
    for item in items.iter().filter(|i| i.table) {
        let line: usize = item.loc.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0);
        let row = Row { loc: item.loc.clone(), cells: cells(&item.text).into_iter().map(plain).collect() };
        match tables.last_mut() {
            Some(t) if line == last + 1 => t.push(row),
            _ => tables.push(vec![row]),
        }
        last = line;
    }
    tables
}

/// A number and its decimals. `dot` = the thousands mark is a dot (1.234,5).
fn number(cell: &str, dot: bool) -> Result<Option<(f64, i32)>, QErr> {
    let s = text::nfkc(cell).replace(['*', '`', '_', ' ', '\u{a0}'], "").replace('−', "-");
    let s = re(&MONEY)?.sub("", &s, 0)?;
    let (s, minus) = match s.strip_prefix(['-', '△', '▲']) {
        Some(rest) => (rest.to_owned(), true),
        None => match s.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
            Some(rest) => (rest.to_owned(), true),
            None => (s, false),
        },
    };
    let s = re(&MONEY)?.sub("", &s, 0)?;
    if !re(&NUMBER)?.is_match(&s) {
        return Ok(None);
    }
    let (group, point) = if dot { ('.', ',') } else { (',', '.') };
    let (whole, part) = s.split_once(point).unwrap_or((&s, ""));
    let mut groups = whole.split(group);
    let first = groups.next().unwrap_or_default();
    let grouped = whole.contains(group);
    // no group starts with a zero: 0.125 is a fraction in both styles
    let odd = first.len() > 3 || first.starts_with('0') || groups.any(|g| g.len() != 3);
    if part.contains([',', '.']) || grouped && odd {
        return Ok(None);
    }
    let value = format!("{}.{part}0", whole.replace(group, "")).parse::<f64>().ok();
    Ok(value.map(|v| (if minus { -v } else { v }, i32::try_from(part.len()).unwrap_or(0))))
}

/// One reading of a column, with the dot or the comma as the thousands mark.
struct Sum {
    /// The total is the sum to the last digit.
    exact: bool,
    /// It is the sum of rounded values.
    near: bool,
    sum: f64,
    /// The most decimals of a number.
    decimals: i32,
}

/// The sum of the rows when the total is wrong. In `1.240 / 980 / 2.320` both styles can be read; three digits after the
/// mark are thousands there, for as fractions the numbers would have three decimals or none. The other reading counts
/// only when it fits to the last digit. `q design report-check` (rule H19) reads a column the same way.
fn wrong(read: [Option<Sum>; 2]) -> Option<f64> {
    let least = read.iter().flatten().map(|s| s.decimals).min()?;
    if read.iter().flatten().any(|s| s.exact || s.near && s.decimals == least) {
        return None;
    }
    read.into_iter().flatten().find(|s| s.decimals == least).map(|s| s.sum)
}

/// Do the values (cell, is a subtotal, is a discount) give the total? None = the column is not one of numbers.
fn adds_up(values: &[(&str, bool, bool)], total: &str, dot: bool) -> Result<Option<Sum>, QErr> {
    let Some((want, decimals)) = number(total, dot)? else { return Ok(None) };
    let (mut all, mut plain_rows, mut off, mut count, mut finest) = (0.0, 0.0, 0.0, 0, decimals);
    for (cell, sub, discount) in values {
        let blank = text::strip(cell);
        if ["", "-", "–", "—", "ー"].contains(&blank) {
            continue;
        }
        let Some((v, d)) = number(cell, dot)? else { return Ok(None) };
        all += v;
        if !sub {
            plain_rows += v;
            off += if *discount { v.max(0.0) } else { 0.0 };
        }
        count += 1;
        finest = finest.max(d);
    }
    if count < 2 {
        return Ok(None);
    }
    // rounded values may differ from the rounded total by half a unit each
    let rounding = if finest > 0 || decimals > 0 { 0.5 * 10f64.powi(-decimals) * f64::from(count) } else { 0.0 };
    let within = |d: f64| (all - want).abs() <= d + 1e-6 || (plain_rows - want).abs() <= d + 1e-6;
    // a discount without its minus sign is taken off, or it is a remark only
    let less = off > 0.0 && [off, 2.0 * off].iter().any(|d| (plain_rows - d - want).abs() <= rounding + 1e-6);
    Ok(Some(Sum { exact: within(0.0), near: less || within(rounding), sum: plain_rows, decimals: finest }))
}

/// DS11: a total row whose number is not the sum of its column. A column with a `%`, a text or a gap in its numbers is
/// left out: a total row may hold a rate or an average there. So is a table with "of which" rows or an opening balance.
pub(super) fn totals(tables: &[Grid], hints: &mut Hints) -> Result<(), QErr> {
    for table in tables {
        let mut start = 0;
        for (at, row) in table.iter().enumerate() {
            let label = row.cells.iter().map(|c| text::strip(c.trim_matches(['*', '_', ' ', ':', '：']))).find(|c| !c.is_empty());
            let Some(label) = label.filter(|l| re(&TOTAL).is_ok_and(|r| r.is_match(&text::nfkc(l)))) else { continue };
            let above = table.get(start..at).unwrap_or_default();
            start = at + 1;
            let says = |r: &Row, rx: &StaticRe| r.cells.iter().any(|c| re(rx).is_ok_and(|p| p.is_match(text::strip(&text::nfkc(c)))));
            if above.iter().any(|r| says(r, &NO_SUM)) {
                continue;
            }
            for (col, total) in row.cells.iter().enumerate() {
                let mut values = Vec::new();
                for r in above {
                    let sub = r.cells.iter().any(|c| re(&SUBTOTAL).is_ok_and(|p| p.is_match(c)));
                    values.push((r.cells.get(col).map_or("", String::as_str), sub, says(r, &DISCOUNT)));
                }
                // everything above the first number is the head of the table
                let numeric = |c: &str| Ok::<bool, QErr>(number(c, false)?.is_some() || number(c, true)?.is_some());
                let mut first = values.len();
                for (i, (c, _, _)) in values.iter().enumerate() {
                    if numeric(c)? {
                        first = i;
                        break;
                    }
                }
                let body = values.get(first..).unwrap_or_default();
                if let Some(sum) = wrong([adds_up(body, total, false)?, adds_up(body, total, true)?]) {
                    let shown = format!("{sum:.3}");
                    let shown = shown.trim_end_matches('0').trim_end_matches('.');
                    hints.add("DS11", &row.loc, format!(
                        "row \"{}\", column {}: {} is written, the rows above give {shown}",
                        clip(label, 30)?,
                        col + 1,
                        text::strip(total)
                    ));
                }
            }
        }
    }
    Ok(())
}

/// DS12: characters that look right but are not found by a search: letters in pieces, invisible ones, half-width kana.
pub(super) fn characters(items: &[Item], hints: &mut Hints) {
    let split = |s: &str| {
        let mark = |c: char| matches!(c, '\u{300}'..='\u{36f}' | '\u{3099}' | '\u{309a}');
        s.chars().filter(|c| mark(*c)).count().saturating_sub(text::nfc(s).chars().filter(|c| mark(*c)).count())
    };
    let hidden = |s: &str| s.chars().filter(|c| matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2060}' | '\u{feff}')).count();
    let kana = |s: &str| s.chars().filter(|c| matches!(c, '\u{ff66}'..='\u{ff9f}')).count();
    type Count<'a> = &'a dyn Fn(&str) -> usize;
    let kinds: [(Count<'_>, &str); 3] = [
        (&split, "letter(s) written in pieces (not NFC): a search does not find them"),
        (&hidden, "invisible character(s) (zero width or direction mark)"),
        (&kana, "half-width katakana character(s)"),
    ];
    for (count, what) in kinds {
        let found: Vec<(&Item, usize)> = items.iter().map(|i| (i, count(&i.text))).filter(|(_, n)| *n > 0).collect();
        if let Some((first, _)) = found.first() {
            let total: usize = found.iter().map(|(_, n)| n).sum();
            hints.add("DS12", &first.loc, format!("{total} {what}, first here"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(s: &str) -> Item {
        Item { text: s.to_owned(), loc: "L1".to_owned(), ..Item::default() }
    }

    fn hint(f: impl Fn(&mut Hints)) -> Vec<String> {
        let mut h = Hints::default();
        f(&mut h);
        h.0.into_iter().map(|h| h.message).collect()
    }

    #[test]
    fn patterns_compile() {
        let all = [&YMD, &DMY, &JA, &VI, &EN, &DAY_AFTER, &DAY_BEFORE, &TOTAL, &SUBTOTAL, &MONEY, &NUMBER];
        assert!(qlib::re::force_all(&all).is_empty());
    }

    #[test]
    fn dates_and_weekdays() {
        assert_eq!(weekday(2026, 12, 22), Some(2));
        assert_eq!((weekday(2024, 2, 29), weekday(2026, 2, 29)), (Some(4), None));
        let of = |s: &str| hint(|h| dates(&[item(s)], h).unwrap());
        for good in [
            "2026-12-22 (Tue)",
            "Thứ ba, 22/12/2026",
            "2026年12月22日(火)",
            "2026年12月22日（火曜日）",
            "Tuesday, December 22, 2026",
            "ngày 22 tháng 12 năm 2026",
            "12/22/2026",
            "Chủ nhật ngày 20/12/2026",
            "part 1234-56-78, version 2026-13",
            "2026/12/22 月次報告",
            "2026-12-22, sun protection",
        ] {
            assert_eq!(of(good), Vec::<String>::new(), "{good}");
        }
        for (bad, want) in [
            ("due 2026-04-31.", "no such date: 2026-04-31"),
            ("2026/13/01", "no such date: 2026/13/01"),
            ("31/02/2026", "no such date: 31/02/2026"),
            ("2026年2月30日", "no such date: 2026年2月30日"),
            ("February 30, 2026", "no such date: February 30, 2026"),
            ("2026年12月22日(水)", "2026年12月22日 is a Tuesday, the text says Wednesday"),
            ("Thứ tư, 22/12/2026", "22/12/2026 is a Tuesday, the text says Wednesday"),
            ("2026-12-22 (Monday)", "2026-12-22 is a Tuesday, the text says Monday"),
        ] {
            assert_eq!(of(bad), [want], "{bad}");
        }
    }

    #[test]
    fn totals_of_a_column() {
        let of = |rows: &[&str]| {
            let items: Vec<Item> = rows
                .iter()
                .enumerate()
                .map(|(i, r)| Item { text: (*r).to_owned(), loc: format!("L{}", i + 1), table: true, ..Item::default() })
                .collect();
            hint(|h| totals(&markdown_tables(&items), h).unwrap())
        };
        let table = |total: &str| of(&["| Item | Days |", "|---|---|", "| a | 40 |", "| b | 45 |", "| c | 30 |", total]);
        assert_eq!(table("| Total | 120 |"), ["row \"Total\", column 2: 120 is written, the rows above give 115"]);
        assert_eq!(table("| **Tổng cộng** | **115** |"), Vec::<String>::new());
        for (rows, message) in [
            (&["| a | 1.240 |", "| b | 980 |", "| Tổng | 2.320 |"][..], "row \"Tổng\", column 2: 2.320 is written, the rows above give 2220"),
            (&["| a | 1,200円 |", "| b | 800円 |", "| 合計 | 2,100円 |"], "row \"合計\", column 2: 2,100円 is written, the rows above give 2000"),
            (&["| a | 1,240 |", "| b | 980 |", "| c | 1,100 |", "| Total | 4,320 |"], "row \"Total\", column 2: 4,320 is written, the rows above give 3320"),
            (&["| a | 1.240 |", "| b | 980 |", "| Total | 981 |"], "row \"Total\", column 2: 981 is written, the rows above give 2220"),
        ] {
            assert_eq!(of(rows), [message]);
        }
        for good in [
            &["| a | 1.240 |", "| b | 980 |", "| Tổng | 2.220 |"][..],
            &["| a | 1.250 |", "| b | 2 |", "| Total | 3.250 |"],
            &["| a | 0.125 |", "| b | 0.250 |", "| Total | 0.375 |"],
            &["| 項目 | 金額 |", "| a | 1,200円 |", "| b | △200円 |", "| 合計 | 1,000円 |"],
            &["| a | 1.200 |", "| b | 1.300 |", "| Tổng | 2.500 |"],
            &["| a | 33.3 |", "| b | 33.3 |", "| c | 33.3 |", "| Total | 100.0 |"],
            &["| a | 10 |", "| 小計 | 10 |", "| b | 5 |", "| 小計 | 5 |", "| 合計 | 15 |"],
            &["| a | 80% |", "| b | 60% |", "| Total | 70% |"],
            &["| a | 3 days |", "| b | 4 |", "| Total | 9 |"],
            &["| a | 1 |", "| Total | 9 |"],
            // a part of the row above, an opening balance, a discount without its sign or as a remark
            &["| a | 100 |", "| trong đó: x | 30 |", "| b | 50 |", "| Tổng | 150 |"],
            &["| 1 | a | 100 |", "| | **Trong đó:** | |", "| | - x | 30 |", "| | - y | 20 |", "| 2 | b | 50 |", "| Tổng cộng | | 150 |"],
            &["| a | 100 |", "| （うち消費税） | 10 |", "| b | 50 |", "| 合計 | 150 |"],
            &["| a | 100 |", "| of which x | 30 |", "| b | 50 |", "| Total | 150 |"],
            &["| Tồn đầu kỳ | 10 |", "| Nhập | 50 |", "| Xuất | 55 |", "| Tổng | 5 |"],
            &["| 前月繰越 | 10 |", "| 入庫 | 50 |", "| 出庫 | 55 |", "| 合計 | 5 |"],
            &["| Opening balance | 10 |", "| In | 50 |", "| Out | 55 |", "| Total | 5 |"],
            &["| a | 60 |", "| b | 40 |", "| Giảm giá | 5 |", "| Tổng | 95 |"],
            &["| a | 600 |", "| b | 400 |", "| 値引 | 50 |", "| 合計 | 950 |"],
            &["| a | 60 |", "| b | 40 |", "| Discount given | 5 |", "| Total | 100 |"],
            &["| a | 60 |", "| b | 40 |", "| Discount | -5 |", "| Total | 95 |"],
        ] {
            assert_eq!(of(good), Vec::<String>::new(), "{good:?}");
        }
        // a discount hides no wrong total; other rows with such words are plain rows
        for wrong in [
            &["| a | 60 |", "| b | 40 |", "| Giảm giá | 5 |", "| Tổng | 150 |"][..],
            &["| a | 60 |", "| b | 40 |", "| Discount | -5 |", "| Total | 101 |"],
            &["| Khai trương đầu năm | 60 |", "| Grand opening event | 40 |", "| Tổng | 150 |"],
        ] {
            assert_eq!(of(wrong).len(), 1, "{wrong:?}");
        }
        assert_eq!(of(&["| 金額 |", "| 1,000 |", "| 2,000 |", "| 合計 |"]).len(), 0);
    }

    #[test]
    fn odd_characters() {
        let of = |s: &str| hint(|h| characters(&[item("x"), item(s)], h));
        assert_eq!(of("tiếng Việt, がぎ, 👨\u{200d}👩, x\u{304}\u{323}y").len(), 0);
        assert!(of("ti\u{ea}\u{301}ng")[0].starts_with("1 letter(s) written in pieces"));
        assert!(of("か\u{3099}き\u{3099}")[0].starts_with("2 letter(s)"));
        assert!(of("a\u{200b}b")[0].starts_with("1 invisible"));
        assert!(of("ｶﾞｲﾄﾞ")[0].starts_with("5 half-width"));
    }
}
