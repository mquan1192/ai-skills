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
// a weekday, without a group
macro_rules! a_day {
    () => {
        r"(?:\b(?-i:Mon|Tue|Wed|Thu|Fri|Sat|Sun)(?:[a-z]*day)?|\bthứ\s+(?:hai|ba|tư|năm|sáu|bảy|[2-7])|\bchủ\s+nhật|[日月火水木金土]曜日?)"
    };
}
// what stands between the two ends of a range, or between two things named together
macro_rules! joint {
    () => {
        r"\s*(?:[-–—~〜～&]|から|(?:to|through|thru|until|till|and|or|và|hoặc|đến|tới)\b(?:\s+(?:hết|sáng|trưa|chiều|tối)\b)?)\s*"
    };
}
re_static!(YMD, r"(?<![\d/.-])((?:19|20)\d{2})([-/])(\d{1,2})\2(\d{1,2})(?![\d/-])");
re_static!(DMY, r"(?<![\d/.-])(\d{1,2})([-/])(\d{1,2})\2((?:19|20)\d{2})(?![\d/-])");
re_static!(JA, r"(?:((?:19|20)\d{2})年\s?)?(?<!\d)(\d{1,2})月\s?(\d{1,2})日");
re_static!(VI, r"ngày\s+(\d{1,2})\s+tháng\s+(\d{1,2})(?:\s+năm\s+((?:19|20)\d{2}))?", I);
re_static!(EN_MD, concat!(r"\b", month!(), r"\s+(\d{1,2})(?:st|nd|rd|th)?\b(?:,?\s+((?:19|20)\d{2})\b)?"));
re_static!(EN_DM, concat!(r"\b(\d{1,2})(?:st|nd|rd|th)?\s+(?:of\s+)?", month!(), r"(?:,?\s+((?:19|20)\d{2})\b)?"));
re_static!(SLASH, r"(?<![\d/.-])(\d{1,2})/(\d{1,2})(?![\d/])");
// a weekday beside a date: after it with the comma (group 1) and bracket (group 2) between them, before it with the comma
// (group 3)
re_static!(
    DAY_AFTER,
    concat!(
        r"^\s*([,、])?\s*([(（])?\s*(?:(日|月|火|水|木|金|土)(?:曜日?)?(?:[・･、,/]?(?:祝日?|休日?|振休|振替休日))?\s*[)）]|(日|月|火|水|木|金|土)曜日?",
        r"|((?-i:Mon|Tue|Wed|Thu|Fri|Sat|Sun))(?:[a-z]*day)?\b|(thứ\s+(?:hai|ba|tư|năm|sáu|bảy|[2-7])|chủ\s+nhật)\b)"
    ),
    I
);
re_static!(
    DAY_BEFORE,
    r"(?:\b((?-i:Mon|Tue|Wed|Thu|Fri|Sat|Sun))(?:[a-z]*day)?|\b(thứ\s+(?:hai|ba|tư|năm|sáu|bảy|[2-7])|chủ\s+nhật)(?:\s+tuần\s+(?:này|sau|tới|trước))?)\s*(?:(,)|\.)?\s*(?:ngày\s+|the\s+)?[(（]?$",
    I
);
// a date right after a weekday, or right before it, with the comma between them (group 1, group 3)
re_static!(
    DATE_NEXT,
    concat!(
        r"^\s*([,、;])?\s*(?:ngày\s+|the\s+)?(?:\d{1,4}[/-]\d|\d{1,2}\s*月|\d{4}年|\d{1,2}\s+tháng|\d{1,2}(?:st|nd|rd|th)?\s+(?:of\s+)?",
        month!(),
        r"|",
        month!(),
        r"\s+\d)"
    ),
    I
);
re_static!(
    DATE_LAST,
    concat!(r"(?:\d[/-]\d{1,4}|日|tháng\s+\d{1,2}|năm\s+\d{4}|", month!(), r"|", month!(), r"\s+\d{1,2}(?:st|nd|rd|th)?|\d{4})\s*([,、;])?\s*$"),
    I
);
// "3/4, thứ hai là …": after a comma "thứ hai" in small letters may be "second"; at the end of a clause it is a day
re_static!(ORDINAL, r"^thứ\s+(?:hai|ba|tư|năm|sáu|bảy|[2-7])$");
re_static!(CLAUSE_END, r"^\s*(?:$|[.;)）]|lúc\b)");
// "lần thứ hai 3/4 số đơn", "báo cáo thứ ba 5/10 điểm": a word that is counted before it, or a share after it
re_static!(
    COUNTED,
    r"\b(?:lần|bản|báo\s+cáo|đợt|vòng|kỳ|ca|khóa|giai\s+đoạn|bước|câu|bài|phần|chương|mục|điểm|nhóm|người|hạng|tầng|tuần|tháng|quý|năm)\s+$",
    I
);
re_static!(SHARE, r"^\s*(?:số|điểm|phần|tổng|đơn|câu|phiếu|sao)\b", I);
// "Mon-Fri, Jan 4-8", "Mon, Wed and Fri, Jan 4": the weekday named together with this one, before or after it
re_static!(FIRST_DAY, concat!(r"(", a_day!(), r")(?:", joint!(), r"|\s*,\s*)$"), I);
re_static!(LAST_DAY, concat!(r"^", joint!(), r"(", a_day!(), r")"), I);
// 1月8日(金)〜12日(月): the next day of the same month
re_static!(JA_NEXT, r"^(?:\s?[(（][^()（）]{1,6}[)）])?\s?(?:[-–~〜～、,・と]|から|及び|および)\s?(\d{1,2})日(?![間目])");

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
    vec![
        &YMD, &DMY, &JA, &VI, &EN_MD, &EN_DM, &SLASH, &DAY_AFTER, &DAY_BEFORE, &DATE_NEXT, &DATE_LAST, &ORDINAL, &CLAUSE_END, &COUNTED,
        &SHARE, &FIRST_DAY, &LAST_DAY, &JA_NEXT,
    ]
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

/// The weekday that is written beside a date from byte `start` to `end`: the one before it, else the one after it. Beside
/// a range or list of weekdays ("Mon-Fri, Jan 4-8") all of them, since the date may be that of any. In a list of dates ("thứ
/// Sáu 8/1, thứ Hai 11/1") a weekday between two dates belongs to the one it has no comma to; equally near both, to
/// neither.
fn written_day(s: &str, start: usize, end: usize, slash: bool) -> Result<Vec<usize>, QErr> {
    let (before, after) = (s.get(..start).unwrap_or_default(), s.get(end..).unwrap_or_default());
    let day = |word: &str| {
        let word = text::split_ws(&word.to_lowercase()).join(" ");
        let known = |names: &&[&str]| names.contains(&word.as_str()) || names.iter().take(2).any(|n| word.starts_with(n));
        WEEKDAYS.iter().position(known)
    };
    let share = slash && re(&SHARE)?.is_match(after);
    if let Some(d) = re(&DAY_BEFORE)?.search(before)
        && let Some(word) = d.group(1).or(d.group(2))
    {
        let head = before.get(..d.start()).unwrap_or_default();
        let loose = d.group(3).is_some();
        let other = re(&DATE_LAST)?.search(head);
        // "thứ hai, 3/4 số đơn": the second point, and three quarters
        let ordinal = slash && re(&ORDINAL)?.is_match(word) && (loose || re(&COUNTED)?.is_match(head)) || share;
        if !ordinal && other.is_none_or(|o| !loose && o.group(3).is_some()) {
            let (mut said, mut head) = (Vec::from_iter(day(word)), head);
            while let Some(m) = re(&FIRST_DAY)?.search(head) {
                said.splice(0..0, m.group(1).and_then(day));
                head = head.get(..m.start()).unwrap_or_default();
            }
            return Ok(said);
        }
    }
    let Some(d) = re(&DAY_AFTER)?.search(after) else { return Ok(Vec::new()) };
    let Some(word) = (3..=6).find_map(|g| d.group(g)) else { return Ok(Vec::new()) };
    let rest = after.get(d.end()..).unwrap_or_default();
    let loose = d.group(1).is_some();
    let bracket = d.group(2).is_some() || d.group(3).is_some();
    let ordinal = loose && re(&ORDINAL)?.is_match(word) && !re(&CLAUSE_END)?.is_match(rest);
    let other = re(&DATE_NEXT)?.search(rest);
    if !bracket && (ordinal || other.is_some_and(|o| loose || o.group(1).is_none())) {
        return Ok(Vec::new());
    }
    let last = re(&LAST_DAY)?.search(rest).and_then(|m| m.group(1).and_then(day));
    Ok(day(word).into_iter().chain(last).collect())
}

/// The years a date without one may mean: the nearest, and both when it is about half a year away.
fn years(month: i64, today: (i64, i64)) -> Vec<i64> {
    let ahead = (month - today.1).rem_euclid(12);
    let next = today.0 + i64::from(month < today.1);
    match ahead {
        0..=4 => vec![next],
        5..=7 => vec![next, next - 1],
        _ => vec![next - 1],
    }
}

/// One date: the year when it is written, and the readings as month and day.
type Date = (Option<i64>, Vec<(i64, i64)>);

/// The dates of a line whose weekday is wrong, as messages. `today` = year and month, for a date without a year.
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
    // one date of the line: its place, and what it may mean
    let mut judge = |start: usize, end: usize, dates: &[(Option<i64>, i64, i64)]| -> Result<(), QErr> {
        let mut days: Vec<(usize, i64)> = Vec::new();
        for (written, mo, d) in dates {
            let years = written.map_or_else(|| years(*mo, today), |y| vec![y]);
            days.extend(years.into_iter().filter_map(|y| weekday(y, *mo, *d).map(|w| (w, y))));
        }
        let shown = line.get(start..end).unwrap_or_default();
        let written = dates.iter().any(|d| d.0.is_some());
        let Some((first, y)) = days.first() else {
            if written {
                out.push(format!("no such date: {shown}"));
            }
            return Ok(());
        };
        let said = written_day(line, start, end, !written)?;
        if !said.is_empty() && !days.iter().any(|(w, _)| said.contains(w)) {
            let name = |w: usize| DAY_NAMES.get(w).copied().unwrap_or_default();
            let said = said.into_iter().map(name).collect::<Vec<_>>().join(" and ");
            let of = if written { String::new() } else { format!(" in {y}") };
            out.push(format!("{} is a {}{of}, the text says {said}", shown.trim_end_matches('.'), name(*first)));
        }
        Ok(())
    };
    for (pattern, read) in forms {
        for m in re(pattern)?.find_iter(line) {
            let (written, readings) = read(&m);
            let dates: Vec<_> = readings.iter().map(|(mo, d)| (written, *mo, *d)).collect();
            judge(m.start(), m.end(), &dates)?;
        }
    }
    for m in re(&JA)?.find_iter(line) {
        let (written, mo, mut last, mut from) = (year(&m, 1), num(&m, 2), num(&m, 3), m.end());
        while let Some(next) = re(&JA_NEXT)?.match_start(line.get(from..).unwrap_or_default()) {
            let (at, d) = (next.group_span(1).map_or(0, |g| g.0), num(&next, 1));
            let mut dates = vec![(written, mo, d)];
            if d <= last {
                // 12月30日(水)〜2日(土)
                dates.push((written.map(|y| y + mo / 12), mo % 12 + 1, d));
            }
            let end = from + next.end();
            // without its own weekday a day is not judged: 1月8日、12日
            if re(&DAY_AFTER)?.is_match(line.get(end..).unwrap_or_default()) {
                judge(from + at, end, &dates)?;
            }
            if d <= last {
                break;
            }
            (last, from) = (d, end);
        }
    }
    Ok(out)
}
