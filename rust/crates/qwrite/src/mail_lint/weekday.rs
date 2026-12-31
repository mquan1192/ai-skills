//! M13: a weekday that does not fit the date beside it ("Friday, 7 January 2027" is a Thursday). The tables and
//! `weekday` are those of `doc_scan/checks.rs` (DS10) in the crate `qreview`, which `qwrite` does not depend on:
//! change both. New here: dates without a year, as mails write them.

use super::re;
use qlib::err::QErr;
use qlib::re::flags::I;
use qlib::re::{Match, StaticRe};
use qlib::{re_static, text};

macro_rules! month {
    () => {
        r"(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\.?"
    };
}
re_static!(YMD, r"(?<![\d/.-])((?:19|20)\d{2})([-/])(\d{1,2})\2(\d{1,2})(?![\d/-])");
re_static!(DMY, r"(?<![\d/.-])(\d{1,2})([-/])(\d{1,2})\2((?:19|20)\d{2})(?![\d/-])");
re_static!(JA, r"(?:((?:19|20)\d{2})年\s?)?(?<!\d)(\d{1,2})月\s?(\d{1,2})日");
re_static!(VI, r"ngày\s+(\d{1,2})\s+tháng\s+(\d{1,2})(?:\s+năm\s+((?:19|20)\d{2}))?", I);
re_static!(EN_MD, concat!(r"\b", month!(), r"\s+(\d{1,2})(?:st|nd|rd|th)?\b(?:,?\s+((?:19|20)\d{2})\b)?"));
re_static!(EN_DM, concat!(r"\b(\d{1,2})(?:st|nd|rd|th)?\s+", month!(), r"(?:,?\s+((?:19|20)\d{2})\b)?"));
re_static!(SLASH, r"(?<![\d/.-])(\d{1,2})/(\d{1,2})(?![\d/])");
re_static!(DAY_AFTER, r"^\s*[,、]?\s*[(（]?\s*(?:(日|月|火|水|木|金|土)(?:曜日?)?\s*[)）]|(日|月|火|水|木|金|土)曜|((?-i:Mon|Tue|Wed|Thu|Fri|Sat|Sun))(?:[a-z]*day)?\b|(thứ\s+(?:hai|ba|tư|năm|sáu|bảy|[2-7])|chủ\s+nhật)\b)", I);
re_static!(DAY_BEFORE, r"(?:\b((?-i:Mon|Tue|Wed|Thu|Fri|Sat|Sun))(?:[a-z]*day)?|\b(thứ\s+(?:hai|ba|tư|năm|sáu|bảy|[2-7])|chủ\s+nhật))\s*[,.]?\s*(?:ngày\s+)?[(（]?$", I);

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

/// Every pattern of this file, for the `force_all` test (R-3).
pub(super) fn statics() -> Vec<&'static StaticRe> {
    vec![&YMD, &DMY, &JA, &VI, &EN_MD, &EN_DM, &SLASH, &DAY_AFTER, &DAY_BEFORE]
}

/// Days after Sunday; None = no such day.
fn weekday(y: i64, m: i64, d: i64) -> Option<usize> {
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

/// One date: the year when it is written, and the readings as month and day.
type Date = (Option<i64>, Vec<(i64, i64)>);

/// The dates of a line whose weekday is wrong, as messages. `today` = year and month, for a date without a year: the
/// year that puts it nearest to today, or this year.
pub(super) fn wrong(line: &str, lang: &str, today: (i64, i64)) -> Result<Vec<String>, QErr> {
    let num = |m: &Match<'_>, g: usize| text::py_int(m.group_str(g)).unwrap_or(0);
    let year = |m: &Match<'_>, g: usize| m.group(g).and_then(text::py_int);
    let month = |m: &Match<'_>, g: usize| {
        let name = m.group_str(g).to_lowercase();
        MONTHS.iter().zip(1..).find(|(x, _)| **x == name).map_or(0, |(_, n)| n)
    };
    let either = |a: i64, b: i64| match lang {
        "vi" => vec![(b, a)],
        "ja" => vec![(a, b)],
        _ => vec![(b, a), (a, b)],
    };
    type Read<'a> = &'a dyn Fn(&Match<'_>) -> Date;
    let forms: [(&StaticRe, Read<'_>); 7] = [
        (&YMD, &|m| (year(m, 1), vec![(num(m, 3), num(m, 4))])),
        // 03/04/2026 is April in Vietnam and March in the United States
        (&DMY, &|m| (year(m, 4), vec![(num(m, 3), num(m, 1)), (num(m, 1), num(m, 3))])),
        (&JA, &|m| (year(m, 1), vec![(num(m, 2), num(m, 3))])),
        (&VI, &|m| (year(m, 3), vec![(num(m, 2), num(m, 1))])),
        (&EN_MD, &|m| (year(m, 3), vec![(month(m, 1), num(m, 2))])),
        (&EN_DM, &|m| (year(m, 3), vec![(month(m, 2), num(m, 1))])),
        (&SLASH, &|m| (None, either(num(m, 1), num(m, 2)))),
    ];
    let mut out = Vec::new();
    for (pattern, read) in forms {
        for m in re(pattern)?.find_iter(line) {
            let (written, readings) = read(&m);
            let mut days: Vec<(usize, i64)> = Vec::new();
            for (mo, d) in readings {
                let nearest = today.0 + if mo - today.1 > 6 { -1 } else { i64::from(today.1 - mo > 6) };
                let years = written.map_or(vec![nearest, today.0], |y| vec![y]);
                days.extend(years.into_iter().filter_map(|y| weekday(y, mo, d).map(|w| (w, y))));
            }
            let Some((first, y)) = days.first() else {
                if written.is_some() {
                    out.push(format!("no such date: {}", m.as_str()));
                }
                continue;
            };
            if let Some(day) = written_day(line, &m)?.filter(|w| !days.iter().any(|(x, _)| x == w)) {
                let name = |w: usize| DAY_NAMES.get(w).copied().unwrap_or_default();
                let of = if written.is_some() { String::new() } else { format!(" in {y}") };
                out.push(format!("{} is a {}{of}, the text says {}", m.as_str(), name(*first), name(day)));
            }
        }
    }
    Ok(out)
}
