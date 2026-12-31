//! What `plan-check` and `raid-check` share: a table saved as CSV, its columns by name in Vietnamese, Japanese and
//! English, calendar dates, lists in one cell, and the report of at most 40 lines. Reads only.

use crate::core::{self, DOT};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{enc, obj, text};
use std::collections::BTreeMap;
use std::path::Path;

mod quotes;

/// Lines of the report without `--all` (STANDARDS, command contract).
const MAX_LINES: usize = 40;
/// Findings of one rule without `--all`.
const PER_RULE: usize = 5;
/// The header is looked for in this many rows: a Japanese sheet has a title block above it.
const HEADER_ROWS: usize = 20;

// ---- dates ----------------------------------------------------------------------------------------------------------

/// Days since 1970-01-01.
pub type Day = i64;

pub fn day(y: i64, m: i64, d: i64) -> Day {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let yoe = y.rem_euclid(400);
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub fn civil(day: Day) -> (i64, i64, i64) {
    let z = day + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + z.div_euclid(146_097) * 400 + i64::from(m <= 2);
    (y, m, doy - (153 * mp + 2) / 5 + 1)
}

pub fn iso(day: Day) -> String {
    let (y, m, d) = civil(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 0 = Monday.
pub fn weekday(day: Day) -> i64 {
    (day + 3).rem_euclid(7)
}

pub fn weekend(day: Day) -> bool {
    weekday(day) > 4
}

pub const DAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// `2027-01-11 Mon`
pub fn iso_day(day: Day) -> String {
    let name = usize::try_from(weekday(day)).ok().and_then(|i| DAY_NAMES.get(i)).unwrap_or(&"");
    format!("{} {name}", iso(day))
}

/// How a date such as `05/01/2027` is read. Without it such a date is refused: it reads two ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    None,
    Dmy,
    Mdy,
}

impl Order {
    pub fn from_arg(v: Option<&str>) -> Order {
        match v {
            Some("dmy") => Order::Dmy,
            Some("mdy") => Order::Mdy,
            _ => Order::None,
        }
    }
}

/// The date at the start of a text and what stands behind it.
fn date_head(t: &str, order: Order) -> Option<(Day, &str)> {
    let mut rest = t;
    let mut part = |ends: &[char], last: bool| -> Option<&str> {
        let cut = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let (num, tail) = rest.split_at(cut);
        let after = tail.strip_prefix(ends);
        rest = match after {
            // 2027年 1月 5日
            Some(a) if !last && tail.starts_with(['年', '月']) => a.trim_start_matches(' '),
            Some(a) => a,
            None if last => tail,
            None => return None,
        };
        (!num.is_empty()).then_some(num)
    };
    let one = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len()) == 8;
    let (a, b, c) = if one {
        let all = part(&[], true)?;
        (all.get(..4)?, all.get(4..6)?, all.get(6..)?)
    } else {
        (part(&['-', '/', '.', '年'], false)?, part(&['-', '/', '.', '月'], false)?, part(&['日'], true)?)
    };
    let (y, m, d) = match order {
        _ if a.len() == 4 => (a, b, c),
        Order::Dmy if c.len() == 4 => (c, b, a),
        Order::Mdy if c.len() == 4 => (c, a, b),
        _ => return None,
    };
    let (y, m, d) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    Some((real(y, m, d)?, rest))
}

/// 30 February comes back as another date.
fn real(y: i64, m: i64, d: i64) -> Option<Day> {
    let sane = (0..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d);
    sane.then(|| day(y, m, d)).filter(|at| civil(*at) == (y, m, d))
}

const WEEKDAYS: &[&str] = &[
    "mon", "tue", "tues", "wed", "thu", "thur", "thurs", "fri", "sat", "sun", "monday", "tuesday", "wednesday", "thursday", "friday",
    "saturday", "sunday", "月", "火", "水", "木", "金", "土", "日", "祝", "月曜", "火曜", "水曜", "木曜", "金曜", "土曜", "日曜", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日", "日曜日", "t2", "t3", "t4", "t5", "t6",
    "t7", "cn", "thứ 2", "thứ 3", "thứ 4", "thứ 5", "thứ 6", "thứ 7", "thứ hai", "thứ ba", "thứ tư", "thứ năm", "thứ sáu", "thứ bảy",
    "chủ nhật",
];

/// `火`, `Tue`, `火・祝`
fn weekday_word(t: &str) -> bool {
    t.split(['・', '/']).all(|w| WEEKDAYS.contains(&text::strip(w).trim_end_matches('.')))
}

/// Nothing, a weekday or a time of day behind a date: `(火)`, ` 09:00`, `T09:00:00Z`, ` 9:30 PM`, ` 9時30分`.
fn only_time(rest: &str) -> bool {
    let t = text::casefold(rest);
    let mut t = text::strip(&t).trim_start_matches(',').trim_start();
    if let Some((day, tail)) = t.strip_prefix('(').and_then(|x| x.split_once(')')) {
        if !weekday_word(day) {
            return false;
        }
        t = tail.trim_start();
    } else if weekday_word(t) {
        return true;
    }
    if t.is_empty() {
        return true;
    }
    let t = t.strip_prefix('t').unwrap_or(t);
    let t = ["午前", "午後"].iter().find_map(|p| t.strip_prefix(p)).unwrap_or(t);
    let t = ["am", "pm", "a.m.", "p.m.", "sa", "ch", "z"].iter().find_map(|s| t.strip_suffix(s)).unwrap_or(t).trim_end();
    // the offset of a time zone: +09:00
    let t = t.rsplit_once(['+', '-']).filter(|(a, b)| a.contains(':') && b.starts_with(|c: char| c.is_ascii_digit())).map_or(t, |x| x.0);
    let clock = t.replace(['時', 'h'], ":").replace('分', ":").replace('秒', "");
    let clock = clock.trim_end_matches(':');
    let marked = t.contains([':', '時', 'h']);
    let parts: Vec<&str> = clock.split(':').collect();
    let two = |p: &str, max: u32| (1..=2).contains(&p.len()) && p.parse::<u32>().is_ok_and(|n| n <= max);
    marked
        && parts.len() <= 3
        && parts.iter().enumerate().all(|(i, p)| match i {
            0 => two(p, 24),
            1 => two(p, 59),
            _ => p.split('.').next().is_some_and(|s| two(s, 60)) && p.chars().all(|c| c.is_ascii_digit() || c == '.'),
        })
}

/// `2027-01-05`, `2027/1/5`, `2027.1.5`, `20270105`, `2027年1月5日`, alone or with a weekday or a time of day behind it.
/// Any other text behind the date makes it no date: `2027-01-05 → 2027-01-30` is not its first day.
pub fn date(raw: &str, order: Order) -> Option<Day> {
    let t = text::nfkc(raw);
    let (day, rest) = date_head(text::strip(&t), order)?;
    only_time(rest).then_some(day)
}

/// The first and the last day of a cell: one date, or `A - B`, `A → B`, `A〜B`, `A to B`. The second date may leave out
/// what it shares with the first: `2027/2/5〜2/11`, `2027年2月5日〜11日`.
pub fn dates(raw: &str, order: Order) -> Option<(Day, Day)> {
    if let Some(d) = date(raw, order) {
        return Some((d, d));
    }
    let t = text::casefold(&text::nfkc(raw));
    let t = text::strip(&t).trim_start_matches("từ ").trim_start_matches("from ");
    let (a, rest) = date_head(t, order)?;
    let rest = match rest.trim_start().strip_prefix('(').and_then(|x| x.split_once(')')) {
        Some((day, tail)) if weekday_word(day) => tail,
        _ => rest,
    };
    let rest = text::strip(rest);
    let second = ["->", "=>", "→", "⇒", "~", "〜", "–", "—", "-", "から", "..", "to ", "until ", "through ", "đến ", "tới "]
        .iter()
        .find_map(|s| rest.strip_prefix(s))?;
    let hyphen = rest.starts_with('-') && !rest.starts_with("->");
    let second = second.trim_start_matches(['-', '>', '.']).trim_start().trim_end_matches("まで").trim_end();
    if let Some(b) = date(second, order) {
        return Some((a, b)).filter(|(a, b)| a <= b);
    }
    let (y, m, _) = civil(a);
    let second = second.split('(').next().map(text::strip)?;
    let num = |s: &str| (!s.is_empty() && s.len() < 3).then(|| s.parse::<i64>().ok()).flatten();
    let plain = second.trim_end_matches('日').replace('月', "/");
    let b = match plain.split(['/', '-', '.']).collect::<Vec<&str>>().as_slice() {
        [d] if second.ends_with('日') || !hyphen => real(y, m, num(d)?),
        [p, q] => {
            let day_first = order == Order::Dmy && !second.contains('月') && !t.get(..4).is_some_and(|y| y.bytes().all(|b| b.is_ascii_digit()));
            let (m, d) = if day_first { (num(q)?, num(p)?) } else { (num(p)?, num(q)?) };
            // 29 December to 3 January
            real(y, m, d).filter(|b| *b >= a).or_else(|| real(y + 1, m, d).filter(|b| b - a < 32))
        }
        _ => None,
    };
    Some((a, b?)).filter(|(a, b)| a <= b)
}

/// Why a date cell was not read.
pub fn date_hint(raw: &str) -> &'static str {
    let t = text::nfkc(raw);
    if date_head(text::strip(&t), Order::Dmy).is_some_and(|(_, rest)| date_head(rest.trim_start_matches(|c: char| !c.is_ascii_digit()), Order::Dmy).is_some()) {
        return "two dates in one cell; write one date, YYYY-MM-DD";
    }
    let tail_year = raw.rsplit(['/', '-', '.']).next().is_some_and(|y| y.len() == 4);
    if tail_year && raw.contains(['/', '-', '.']) {
        "day and month cannot be told apart; write YYYY-MM-DD, or say --dates dmy or --dates mdy"
    } else {
        "not a date; write YYYY-MM-DD"
    }
}

// ---- cells ----------------------------------------------------------------------------------------------------------

/// A cell that says "nothing".
pub fn blank(cell: &str) -> bool {
    let t = text::casefold(&text::nfkc(cell));
    matches!(text::strip(&t), "" | "-" | "--" | "–" | "—" | "ー" | "―" | "n/a" | "none" | "なし" | "無し" | "無" | "không" | "không có")
}

/// The form two spellings of one id or name are compared in.
pub fn key(s: &str) -> String {
    text::strip(&text::casefold(&text::nfkc(s))).to_owned()
}

/// A header cell without what differs from sheet to sheet: accents, case, width, spaces, signs, a remark in brackets.
fn header_key(s: &str) -> String {
    let t = text::casefold(&text::nfkc(s));
    // "開始日(実績)" is not the planned start: this remark stays
    let actual = ["実績", "actual", "thực tế", "thuc te"].iter().any(|w| t.contains(w));
    let cut = if actual { t.as_str() } else { t.split(['(', '[', '【']).next().unwrap_or("") };
    let cut = if text::strip(cut).is_empty() { t.as_str() } else { cut };
    let plain: String = text::nfd(cut).chars().filter(|c| text::combining(*c) == 0 || is_kana_mark(*c)).collect();
    let plain = text::nfc(&plain).replace('đ', "d");
    plain.chars().filter(|c| c.is_alphanumeric() || matches!(c, 'ー' | '#' | '%')).collect()
}

/// The voiced marks of kana are letters of the word, not accents (`が`).
fn is_kana_mark(c: char) -> bool {
    matches!(c, '\u{3099}' | '\u{309a}')
}

/// A number of days: `3`, `2.5`, `2,5`, `1,200`, `3 ngày`, `3人日`, `3d`.
pub fn number(raw: &str) -> Option<f64> {
    let t = text::casefold(&text::nfkc(raw));
    let t = text::strip(&t);
    let cut = t.find(|c: char| !matches!(c, '0'..='9' | '.' | ',' | '-' | '+')).unwrap_or(t.len());
    let (num, unit) = t.split_at(cut);
    let unit: String = unit.chars().filter(|c| !c.is_whitespace()).collect();
    if !matches!(unit.as_str(), "" | "d" | "day" | "days" | "pd" | "ngày" | "ngay" | "công" | "cong" | "日" | "人日") {
        return None;
    }
    let mut groups = num.split(',');
    let first = groups.next()?.trim_start_matches(['+', '-']);
    let rest: Vec<&str> = groups.collect();
    // 0,125 is an eighth: a thousands group never starts with 0
    let thousands = !rest.is_empty()
        && (1..=3).contains(&first.len())
        && !first.starts_with('0')
        && rest.iter().all(|g| g.split('.').next().is_some_and(|x| x.len() == 3));
    let plain = match rest.len() {
        0 => num.to_owned(),
        _ if thousands => num.replace(',', ""),
        1 if !num.contains('.') => num.replace(',', "."),
        _ => return None,
    };
    text::py_float(&plain).filter(|v| v.is_finite())
}

/// `2`, `2.5`: a number of days for a line.
pub fn show(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    let t = format!("{r:.2}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" { "0".into() } else { t.to_owned() }
}

fn katakana(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| matches!(c, '\u{30a0}'..='\u{30ff}' | ' '))
}

/// The persons of one cell, in the spelling of the file without a remark in brackets, a share or `さん`.
pub fn people(cell: &str) -> Vec<String> {
    if blank(cell) {
        return Vec::new();
    }
    let t = text::nfkc(cell);
    let mut plain = String::new();
    let mut depth = 0_usize;
    for c in t.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let plain = plain.replace(" và ", ",").replace(" and ", ",");
    let mut out: Vec<String> = Vec::new();
    for part in plain.split([',', ';', '/', '+', '&', '、', '\n', '\r']) {
        // 佐藤・鈴木 are two persons, グエン・アン is one name
        let dots: Vec<&str> = part.split('・').collect();
        let names = if dots.iter().all(|d| katakana(text::strip(d))) { vec![part] } else { dots };
        for name in names {
            let name = text::strip(name).trim_end_matches("さん");
            // お客様 is the customer, not a person called お客
            let name = if name.ends_with("客様") { name } else { name.trim_end_matches('様') };
            let name = match name.rsplit_once(' ') {
                Some((head, share)) if share.ends_with('%') => head,
                _ => name,
            };
            let name = text::strip(name.trim_end_matches(|c: char| c == ':' || c == '%' || c.is_ascii_whitespace()));
            if !name.is_empty() && !out.iter().any(|o| key(o) == key(name)) {
                out.push(name.to_owned());
            }
        }
    }
    out
}

/// The comparison form of a name given in an option: cleaned the way a cell is.
pub fn name_key(name: &str) -> String {
    people(name).first().map_or_else(|| key(name), |n| key(n))
}

/// Open, closed, or a word this program does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open,
    Closed,
    Unknown,
}

/// Words that close an item. The whole cell must be one of them: 一部完了 (partly done) and 連絡済 (told somebody) end the
/// way 完了 and 対応済 do and close nothing.
const CLOSED: &[&str] = &[
    "done", "closed", "close", "resolved", "solved", "completed", "complete", "finished", "fixed", "cancelled", "canceled", "rejected",
    "dropped", "withdrawn", "won't fix", "wontfix", "duplicate",
    "済", "済み", "完了", "完", "完了済", "完了済み", "対応済", "対応済み", "対応完了", "処理済", "処理済み", "処理完了", "処置済", "処置済み", "処置完了",
    "解決", "解決済", "解決済み", "修正済", "修正済み", "修正完了", "作業完了", "全て完了", "すべて完了", "クローズ", "クローズド", "クローズ済", "クローズ済み",
    "終了", "終了済", "終了済み", "取下げ", "取り下げ", "取消", "取り消し", "中止", "却下", "対応不要",
    "đóng", "đã đóng", "xong", "đã xong", "hoàn thành", "đã hoàn thành", "hoàn tất", "đã hoàn tất", "kết thúc", "đã kết thúc", "xử lý xong",
    "đã xử lý", "đã xử lý xong", "đã giải quyết", "đã khắc phục", "đã sửa", "đã sửa xong", "hủy", "huỷ", "đã hủy", "đã huỷ", "hủy bỏ", "từ chối",
    "đã từ chối", "dong", "da dong", "da xong", "hoan thanh", "da hoan thanh",
];
const OPEN: &[&str] = &[
    "open", "new", "in progress", "inprogress", "in-progress", "doing", "wip", "todo", "to do", "started", "ongoing", "on hold", "hold",
    "blocked", "reopened", "reopen", "monitoring", "watch", "accepted", "mitigating", "active", "in review", "waiting", "pending", "awaiting",
    "着手", "保留", "オープン", "新規", "起票", "起票済", "起票済み", "再オープン", "継続", "監視", "受容", "遅延",
    "mở", "mới", "mở lại", "tạm dừng", "theo dõi", "tạm hoãn", "chấp nhận", "trễ", "chờ", "mo", "moi",
];
/// How an open state may begin or end. No word closes an item this way: a cell that is not known counts as open too.
const OPEN_STARTS: &[&str] = &["chờ ", "đang ", "chưa ", "dang ", "cho ", "chua ", "waiting ", "pending ", "under ", "awaiting ", "not ", "partly ", "partially ", "未", "一部"];
const OPEN_ENDS: &[&str] = &["中", "待ち", "待", "予定", " pending"];

pub fn state(cell: &str) -> State {
    let t = key(cell).split_whitespace().collect::<Vec<&str>>().join(" ").replace('’', "'");
    let t = t.trim_end_matches(['.', '!', '。']);
    if CLOSED.contains(&t) {
        return State::Closed;
    }
    if OPEN.contains(&t)
        || OPEN_STARTS.iter().any(|p| t.starts_with(p))
        // 中 alone is "medium"
        || OPEN_ENDS.iter().any(|p| t.strip_suffix(p).is_some_and(|x| !x.is_empty()))
    {
        return State::Open;
    }
    match t.strip_suffix('%').and_then(|n| n.trim().parse::<f64>().ok()) {
        Some(p) if p >= 100.0 => State::Closed,
        Some(_) => State::Open,
        None => State::Unknown,
    }
}

// ---- the table ------------------------------------------------------------------------------------------------------

/// One column the command knows: its name for `--col` and in messages, and the header words that mean it.
pub struct Field {
    pub name: &'static str,
    /// Written the way `header_key` leaves them.
    pub words: &'static [&'static str],
}

pub struct Row {
    /// Line of the file where the record ends, as a text editor counts.
    pub line: usize,
    cells: Vec<String>,
}

pub struct Table {
    pub file: String,
    pub header: Vec<String>,
    pub rows: Vec<Row>,
    cols: BTreeMap<&'static str, usize>,
    /// Two columns that read as one field: (field, used, left out).
    pub twice: Vec<(&'static str, String, String)>,
}

impl Table {
    pub fn has(&self, field: &str) -> bool {
        self.cols.contains_key(field)
    }

    /// The cell of a field, without spaces around it; empty when the column or the cell is missing.
    pub fn cell<'a>(&self, row: &'a Row, field: &str) -> &'a str {
        self.cols.get(field).and_then(|i| row.cells.get(*i)).map_or("", |c| text::strip(c))
    }

    /// The header cell a field was read from.
    pub fn title(&self, field: &str) -> &str {
        self.cols.get(field).and_then(|i| self.header.get(*i)).map_or("", |c| text::strip(c))
    }

    /// Cells by header, for a comparison of every column.
    pub fn by_title(&self, row: &Row, title: &str) -> Option<String> {
        let want = header_key(title);
        let at = self.header.iter().position(|h| header_key(h) == want)?;
        Some(row.cells.get(at).map_or(String::new(), |c| text::strip(c).to_owned()))
    }

    /// A filled cell to the right of the header: a comma in a text without quotes moved the cells.
    pub fn too_wide(&self, row: &Row) -> bool {
        row.cells.iter().skip(self.header.len()).any(|c| !text::strip(c).is_empty())
    }

    /// Headers of columns that no field took although they hold a date that the row's `date` does not.
    pub fn other_dates(&self, order: Order) -> Vec<String> {
        let stamp = ["updated", "created", "capnhat", "ngaytao", "更新日", "作成日", "登録日"];
        let free = |i: &usize| !self.cols.values().any(|c| c == i);
        let other = |r: &Row, i: usize| {
            let d = r.cells.get(i).and_then(|c| date(c, order));
            d.is_some() && d != dates(self.cell(r, "date"), order).map(|x| x.0)
        };
        (0..self.header.len())
            .filter(free)
            .filter(|i| self.rows.iter().any(|r| other(r, *i)))
            .filter_map(|i| self.header.get(i))
            .filter(|h| !stamp.contains(&header_key(h).as_str()))
            .map(|h| core::one_line(text::strip(h)))
            .collect()
    }

    pub fn has_title(&self, title: &str) -> bool {
        let want = header_key(title);
        self.header.iter().any(|h| header_key(h) == want)
    }
}

fn pick(row: &[String], fields: &[Field]) -> BTreeMap<&'static str, Vec<usize>> {
    let keys: Vec<String> = row.iter().map(|c| header_key(c)).collect();
    let mut cols: BTreeMap<&'static str, Vec<usize>> = BTreeMap::new();
    for f in fields {
        // the words stand in the order of choice: 開始予定日 before 開始日
        let hits: Vec<usize> = f
            .words
            .iter()
            .flat_map(|w| keys.iter().enumerate().filter(move |(_, k)| k == w).map(|(i, _)| i))
            .filter(|i| !cols.values().any(|v| v.contains(i)))
            .collect();
        if !hits.is_empty() {
            cols.insert(f.name, hits);
        }
    }
    cols
}

fn bad(file: &str, why: &str) -> QErr {
    QErr::code(2, format!("{file}: {why}"))
}

/// Reads a table. `named` are the `--col field=Header` pairs, `need` the fields a header row must have.
pub fn read(path: &str, fields: &[Field], need: &[&str], named: &[String]) -> Result<Table, QErr> {
    let bytes = std::fs::read(Path::new(path)).map_err(|e| bad(path, &format!("cannot be opened ({e})")))?;
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"\xd0\xcf\x11\xe0") {
        return Err(bad(path, "an Excel workbook; save the sheet as \"CSV UTF-8\" and check that file"));
    }
    let Some((t, _)) = enc::decode_any(&bytes) else {
        return Err(bad(path, "not text in an encoding q reads; save it as \"CSV UTF-8\""));
    };
    let t = t.strip_prefix('\u{feff}').unwrap_or(&t);
    if text::strip(t).is_empty() {
        return Err(bad(path, "the file is empty"));
    }
    let mut forced: Vec<(&'static str, &str)> = Vec::new();
    for pair in named {
        let field = pair.split_once('=').and_then(|(f, h)| fields.iter().find(|x| x.name == text::strip(f)).map(|x| (x.name, h)));
        let names: Vec<&str> = fields.iter().map(|f| f.name).collect();
        forced.push(field.ok_or_else(|| {
            QErr::usage(format!("--col {pair}: write <field>=<header of your file>; fields: {}", names.join(", ")))
        })?);
    }
    let mut best: Option<(usize, char, Table)> = None;
    let mut first: Option<Vec<String>> = None;
    let mut broken = None;
    // Excel writes ";" where the decimal sign is a comma
    for delim in [',', ';', '\t'] {
        let records = match qlib::csv::records(t, delim) {
            Ok(r) => r,
            Err(e) => {
                broken = Some(e.msg);
                continue;
            }
        };
        let filled = |r: &&(usize, Vec<String>)| r.1.iter().any(|c| !text::strip(c).is_empty());
        if first.as_ref().is_none_or(|f| f.len() < 2) {
            first = records.iter().find(filled).map(|r| r.1.clone());
        }
        for (at, (_, cells)) in records.iter().enumerate().take(HEADER_ROWS) {
            let mut cols = pick(cells, fields);
            for (field, title) in &forced {
                if let Some(i) = cells.iter().position(|c| header_key(c) == header_key(title)) {
                    cols.values_mut().for_each(|v| v.retain(|x| *x != i));
                    cols.insert(field, vec![i]);
                }
            }
            cols.retain(|_, v| !v.is_empty());
            if !need.iter().all(|n| cols.contains_key(n)) || best.as_ref().is_some_and(|(n, _, _)| *n >= cols.len()) {
                continue;
            }
            let title = |i: &usize| cells.get(*i).map_or(String::new(), |c| text::strip(c).to_owned());
            let twice = cols
                .iter()
                .filter_map(|(f, v)| Some((*f, title(v.first()?), title(v.get(1)?))))
                .filter(|(_, a, b)| header_key(a) == header_key(b))
                .collect();
            let rows = records
                .iter()
                .skip(at + 1)
                .filter(filled)
                .map(|(line, cells)| Row { line: *line, cells: cells.clone() })
                .collect();
            let table = Table {
                file: path.to_owned(),
                header: cells.clone(),
                rows,
                twice,
                cols: cols.iter().filter_map(|(f, v)| Some((*f, *v.first()?))).collect(),
            };
            best = Some((cols.len(), delim, table));
        }
    }
    let Some((_, delim, table)) = best else {
        // the quote may have swallowed the header
        if let Some(why) = [',', ';', '\t'].into_iter().find_map(|d| quotes::fault(t, d, None)) {
            return Err(bad(path, &why));
        }
        let seen = first.unwrap_or_default();
        if seen.is_empty() {
            return Err(bad(path, &broken.unwrap_or_else(|| "no row can be read".into())));
        }
        let seen: Vec<String> = seen.iter().map(|c| core::one_line(c)).filter(|c| !c.is_empty()).collect();
        return Err(bad(
            path,
            &format!(
                "no header row with the columns {} found; first row: {}. Name a column with --col {}=<header>",
                need.join(", "),
                text::slice(&seen.join(" | "), 0, Some(300)),
                need.first().unwrap_or(&"id"),
            ),
        ));
    };
    if let Some(why) = quotes::fault(t, delim, Some(table.header.len())) {
        return Err(bad(path, &why));
    }
    for (field, title) in &forced {
        if !table.has_title(title) {
            return Err(QErr::usage(format!("--col {field}={title}: {path} has no such header")));
        }
    }
    if table.rows.is_empty() {
        return Err(bad(path, "a header but no row under it"));
    }
    Ok(table)
}

/// `"An=0.5,Hoa=1"` of an option that may be given several times.
pub fn pairs(values: &[String], option: &str) -> Result<Vec<(String, String)>, QErr> {
    let mut out = Vec::new();
    for part in values.iter().flat_map(|v| v.split([',', ';'])).filter(|p| !text::strip(p).is_empty()) {
        let (a, b) = part
            .split_once('=')
            .ok_or_else(|| QErr::usage(format!("--{option} {part}: write name=value, for example --{option} \"An=0.5\"")))?;
        out.push((text::strip(a).to_owned(), text::strip(b).to_owned()));
    }
    Ok(out)
}

// ---- the report -----------------------------------------------------------------------------------------------------

/// FAIL contradicts something the files say; CHECK is a point a person must confirm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Fail,
    Check,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Fail => "FAIL",
            Level::Check => "CHECK",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub level: Level,
    pub code: &'static str,
    /// Line of the file; 0 for the file as a whole.
    pub line: usize,
    pub id: String,
    pub text: String,
}

#[derive(Default)]
pub struct Findings(pub Vec<Finding>);

impl Findings {
    pub fn add(&mut self, level: Level, code: &'static str, line: usize, id: &str, text: impl Into<String>) {
        self.0.push(Finding { level, code, line, id: core::one_line(id), text: core::one_line(&text.into()) });
    }
    pub fn fail(&mut self, code: &'static str, line: usize, id: &str, text: impl Into<String>) {
        self.add(Level::Fail, code, line, id, text);
    }
    pub fn check(&mut self, code: &'static str, line: usize, id: &str, text: impl Into<String>) {
        self.add(Level::Check, code, line, id, text);
    }
    pub fn count(&self, level: Level) -> usize {
        self.0.iter().filter(|f| f.level == level).count()
    }

    pub fn json(&self) -> Vec<Value> {
        let one = |f: &Finding| {
            obj! {"level" => f.level.name(), "code" => f.code, "line" => f.line, "id" => f.id.as_str(), "text" => f.text.as_str()}
        };
        self.0.iter().map(one).collect()
    }

    /// FAIL first, then by rule; without `all` at most `PER_RULE` of one rule and `room` lines in all.
    fn lines(&self, all: bool, room: usize) -> Vec<String> {
        let mut order: Vec<&Finding> = self.0.iter().collect();
        order.sort_by_key(|f| (f.level, f.code));
        let mut out = Vec::new();
        let mut groups: BTreeMap<(Level, &str), usize> = BTreeMap::new();
        for f in &order {
            *groups.entry((f.level, f.code)).or_default() += 1;
        }
        // every rule keeps its first lines when there are many rules
        let per = if groups.values().map(|n| n.min(&PER_RULE) + 1).sum::<usize>() > room { 2 } else { PER_RULE };
        for ((level, code), n) in &groups {
            let cap = if all { usize::MAX } else { per };
            for f in order.iter().filter(|f| f.level == *level && f.code == *code).take(cap) {
                let place = if f.line == 0 { String::new() } else { format!(" line {}", f.line) };
                let id = if f.id.is_empty() { String::new() } else { format!(" [{}]", f.id) };
                out.push(format!("{} {}{place}{id}: {}", f.level.name(), f.code, f.text));
            }
            if *n > cap {
                out.push(format!("   … {} more {code} (--all shows them)", n - cap));
            }
        }
        out
    }
}

/// `head`, the findings, `tail`, the verdict line. Returns the exit code.
pub fn report(name: &str, head: &[String], found: &Findings, tail: &[String], all: bool) -> i32 {
    let room = MAX_LINES.saturating_sub(head.len() + tail.len() + 1);
    for l in head {
        core::out(l);
    }
    for l in found.lines(all, room) {
        core::out(l);
    }
    for l in tail {
        core::out(l);
    }
    core::out(format!("{name}: {}", verdict(found)));
    code(found)
}

pub fn verdict(found: &Findings) -> String {
    match (found.count(Level::Fail), found.count(Level::Check)) {
        (0, 0) => "OK".into(),
        (0, c) => format!("CHECK {c} {DOT} no FAIL"),
        (f, c) => format!("FAIL {f} {DOT} CHECK {c}"),
    }
}

/// 1 with a FAIL, else 0.
pub fn code(found: &Findings) -> i32 {
    i32::from(found.count(Level::Fail) > 0)
}

pub fn print_json(v: &Value) {
    core::out(pyjson::dumps(v, pyjson::Opts::utf8()));
}

/// `A → B → … 40 more … → Y → Z`: a long chain keeps its start and its end. Every step but the first brings its arrow.
pub fn chain(list: &[String], n: usize) -> String {
    let (head, tail) = (n.saturating_sub(5), 5.min(n));
    let steps = |l: &[String]| l.concat();
    match list.len().checked_sub(n) {
        Some(more @ 1..) => format!(
            "{} → … {more} more …{}",
            steps(list.get(..head).unwrap_or_default()),
            steps(list.get(list.len() - tail..).unwrap_or_default())
        ),
        _ => steps(list),
    }
}

/// The first `n` of a list and how many are left.
pub fn some<T: AsRef<str>>(list: &[T], n: usize) -> String {
    let shown: Vec<&str> = list.iter().take(n).map(AsRef::as_ref).collect();
    let more = list.len().saturating_sub(n);
    let shown = shown.join(", ");
    if more == 0 { shown } else { format!("{shown} … +{more}") }
}

#[cfg(test)]
mod tests;
