//! The hints DS13 (one label, two numbers), DS14 (a percentage or a product that does not follow from the numbers beside
//! it) and DS15 (the same digits with another unit). New, no Python source.
//!
//! A report repeats its main numbers: summary, table, text, conclusion. Only numbers that are said to be the same thing
//! are compared: the same label, the same unit, the same qualifiers (year, option, plan or actual, per month, …), and one
//! of the two in a summary, a conclusion or beside its table. Everything else is left alone: a missed fault costs less
//! than a list of false ones.

use super::{Grid, Hints, Item, clip};
use crate::design_report::re;
use qlib::err::QErr;
use qlib::re::{Match, StaticRe, flags};
use qlib::{re_static, text};
use std::collections::BTreeSet;

macro_rules! num {
    () => {
        r"(\d+(?:[.,]\d+)*)"
    };
}
macro_rules! scale {
    () => {
        r"(nghìn|ngàn|triệu|tỷ|tỉ|千万|百万|万|億|千|thousand|million|billion)"
    };
}
macro_rules! currency {
    () => {
        r"(đồng|vnđ|vnd|đ|₫|usd|đô la|dollars?|\$|円|¥|jpy|yen|euros?|eur|€)"
    };
}

re_static!(QUANTITY, concat!(r"(?<![A-Za-z0-9_.,/:#〜~–-])(?:(usd|vnd|jpy|eur|[$¥€₫])\s?)?", num!(), r"(?![\d])(?:\s?", scale!(), r"(?![A-Za-zÀ-ỹ]))?(?:\s?(?:", currency!(), r"|(%|phần trăm|percent)|(giờ|phút|giây|ngày|tuần|tháng|năm|người|nhân viên|đơn hàng|đơn|ca|trang|điểm|kg|tấn|km|hours?|minutes?|seconds?|days?|weeks?|months?|years?|people|persons?|orders?|desks?|cases?|items?|pages?|points?|staff|時間|分|秒|日間|日|か月|ヶ月|年|名|人|件|台|個|回|枚|GB|MB|KB|ms))(?![A-Za-zÀ-ỹ]))?(?!\s?[–〜~/-]\s?\d|[A-Za-z_]|[.,]\d)"), flags::I);
re_static!(UNIT, concat!(scale!(), r"(?![A-Za-zÀ-ỹ])\s?", currency!(), "?|", currency!(), r"(?![A-Za-zÀ-ỹ])(?:\s", scale!(), ")?|(%)"), flags::I);
re_static!(CAPTION_UNIT, r"(?:đơn vị(?: tính)?|đvt|units?|単位)\s*[::]\s*(.{1,30})", flags::I);
re_static!(NOISE, r"`[^`]*`|\*+|!?\[([^\]]*)\]\([^)]*\)|https?://\S+", 0);
re_static!(BREAK, r"(?<=[。！？!?])|(?<=\.)\s+|;", 0);
// What makes two numbers with one label different things; also hides years, dates and ordinals from `QUANTITY`.
re_static!(QUALIFIER, concat!(
    r"\d{1,4}[/-]\d{1,2}(?:[/-]\d{1,4})?(?!\d)|\d{4}年(?:\d{1,2}月)?(?:\d{1,2}日)?|\d{1,2}月(?:\d{1,2}日)?|(?<![\d.,])(?:19|20)\d\d(?![\d.,]*\d|\s?(?:%|",
    r"triệu|nghìn|tỷ|đồng|円|千円|万円|usd|件|人|名))|\bv\d+(?:\.\d+)*|(?<![\d.])(?!\d{1,3}(?:\.\d{3})+(?!\d))\d+\.\d+\.\d+(?![\d,])",
    r"|\b(?:q[1-4]|quý|tháng|tuần|giai đoạn|đợt|bước|phase|sprint|week|month|quarter|step|năm thứ|phương án|option|plan|gói|kịch bản|scenario|vòng|round|nhóm|group|team|phòng|chi nhánh|kỳ)(?:\s?\d+|\s[ivx]+\b|\s[a-z]\b)",
    r"|第\d+\S?|案\s?[a-z0-9]|[a-z]案|[a-z]社",
    r"|\b(?:sau|trong|within|after|in|over|next)\s+\d+\s+(?:năm|tháng|tuần|ngày|years?|months?|weeks?|days?)\b|\d+\s?(?:年|か月|ヶ月)(?:間|後)",
    r"|(?:mỗi|hằng|hàng|một|/|per|a|each|every)\s?(?:năm|tháng|tuần|ngày|người|đơn|giờ|year|month|week|day|person|order|hour|user)\b|\b(?:monthly|annual(?:ly)?|yearly|weekly|daily)\b|月額|年額|年間|月間|毎月|毎年|日次|月次|あたり|当たり",
), flags::I);
re_static!(CONTRAST, r"\b(?:trước|cũ|mới|hiện tại|hiện nay|ban đầu|còn lại|thực tế|mục tiêu|kỳ trước|trung bình|bình quân|cao nhất|thấp nhất|chưa (?:gồm|bao gồm|có)|đã gồm|bao gồm|trước thuế|sau thuế|before|previous|old|new|current|initial|remaining|actual|target|average|mean|median|highest|lowest|excluding|including|excl|incl|net|gross|p\d\d)\b|以前|従来|現在|現行|旧|新|前回|今回|前年|前期|今期|当期|前月|残り|実績|目標|平均|税抜|税込|税別|最高|最低|除く|含む", flags::I);
re_static!(DELTA, r"\b(?:tăng|giảm|thêm|bớt|vượt|chênh|lệch|từ|xuống|lên|đến|tới|còn|tối đa|tối thiểu|ít nhất|nhiều nhất|không quá|dưới|trên|hạn mức|giới hạn|increase[ds]?|decrease[ds]?|by|up|down|from|to|rose|fell|more|less|fewer|than|most|least|max|min|maximum|minimum|under|over|below|above|limit|cap|between)\b|増|減|から|まで|差|最大|最小|上限|下限|[<>≤≥±+]", flags::I);
re_static!(LIMIT_AFTER, r"^\s?(?:trở lên|trở xuống|or (?:more|less|fewer)|以上|以下|以内|未満|超|増|減|の差)", flags::I);
re_static!(APPROX, r"(?:\b(?:khoảng|chừng|gần|hơn|xấp xỉ|ước chừng|about|around|approximately|roughly|nearly|almost|some)\b|約|およそ|ほぼ|[~≈])\s*$", flags::I);
re_static!(SUMMARY, r"tóm tắt|tóm lược|kết luận|đề nghị|kiến nghị|tổng quan|điểm chính|summary|conclusion|overview|abstract|at a glance|key (?:figures|findings|numbers|points)|recommendation|要旨|要約|概要|結論|まとめ|総括|サマリ|結び", flags::I);
re_static!(CONNECTOR, r"(?:[:=]|(?<![^\W\d_])(?:là|bằng|đạt|ở mức|được|hết|ước tính|dự kiến|vào|is|are|was|were|will be|of|at|equals?|totals?|reach(?:es|ed)?|comes? to|came to|amounts? to|stands? at|(?:stays?|stayed|remains?|remained)(?: at)?|takes?|took|estimated|expected|usd|vnd|jpy)|として|にて|見込みは|は|が|を|も|で|に)\s*$", flags::I);
re_static!(LEAD, r"^(?:(?:đề nghị|kính trình|kính đề nghị|xin|cần|duyệt|phê duyệt|trình|với|dự án|hệ thống|có|dùng|theo đó|như vậy|do đó|vậy|và|nhưng|ước tính|dự kiến|mức|at|the|an?|our|we|this|that|request|ask|approve|approval|for|with|and|but|project|system|has|have|needs?|estimated|expected|is|it|its|there|are)\s+|(?:本件|本プロジェクト|本システム|今回|全体|想定)の)+", flags::I);
re_static!(TAIL, r"(?:\s+(?:của|cho|of|for)\s+(?:cả\s+|toàn\s+|the\s+|this\s+|whole\s+)*(?:dự án|hệ thống|project|system|work)|\s+(?:in|on|for|năm|của|cho|trong))$", flags::I);
re_static!(TOTAL_WORD, r"^(?:tổng(?:\s+(?:cộng|số))?|cộng|(?:in|grand|sub)?\s?total|sum|総|合計|総計|計)\s*|(?:合計|総額|の合計)$", flags::I);
re_static!(TOTAL_LABEL, r"^(?:(?:grand\s+)?total|sum|tổng(?:\s+(?:cộng|số))?|cộng|合計|総計|総合計|計)$", flags::I);
re_static!(IN_TOTAL, r"^\s*(?:[^\W\d_]+\s+)?(?:in total|tất cả|altogether)\b", flags::I);
re_static!(ONE_WORD, r"^(?:vốn|giá|npv|irr|roi|budget|costs?|revenue|sales|profit|price|investment|headcount|capital|savings)$", flags::I);
re_static!(MONEY_WORD, r"^(?:vốn|chi phí|kinh phí|giá trị|tiền|số tiền|costs?|expenses?|price|費用?|代金?|金額)(?!\w)", flags::I);
re_static!(HEAD_NO, r"^[\d.\s]+|第?\d+章?", 0);
re_static!(PUNCT, r"[,;:()\[\]{}“”|、。・→➞=≈]|\s[-–—]\s|(?<![^\W\d_])(?:và|and|nhưng|but|while|trong đó|thì)(?![^\W\d_])", flags::I);

// Percentages. The words in between hold no other number.
re_static!(RATIO, concat!(r"(?<![\d.,/-])", num!(), r"(?:\s?/\s?|\s(?:[^\W\d_]+\s)?(?:trên(?: tổng số)?|trong(?: tổng)?(?: số)?|out of|of(?: the)?)\s)", num!(), r"(?![/-]?\d)(?:\s?[^\W\d_]+){0,4}\s?(?:[(=]|,?\s(?:tương đương|tức(?: là)?|hay|or|i\.e\.|that is)\s)\s*(?:(?!khoảng|gần|hơn|about|around|nearly)[^\W\d_]+\s){0,3}(khoảng|gần|hơn|about|around|nearly|約|~|≈)?\s*", num!(), r"\s?%"), flags::I);
re_static!(RATIO_JA, concat!(num!(), r"\s?(?:件|人|名|台|個|回|項目|社|画面|本)の?(?:うち|中)[、,]?\s?", num!(), r"\s?(?:件|人|名|台|個|回|項目|社|画面|本)[^\d。、%(]{0,10}[(、][^\d。、%()約]{0,8}(約)?", num!(), r"\s?%"), 0);
re_static!(CHANGE, concat!(r"\b(?:từ|from)\s+[$¥€]?", num!(), r"([^\d,;.()]{0,16}?)\s(?:lên|xuống|còn|đến|tới|sang|to)(?:\s(?:lên|xuống|còn|đến|tới|mức))*\s+[$¥€]?", num!(), r"(?![.,]?\d)([^\d,;.()%]{0,24})[,(]?\s?(?:tức |hay |or |a |an )?(?:giảm|tăng|down|up|drop of|rise of|[+−-])?\s?(khoảng|gần|hơn|about|around|nearly|~|≈)?\s?", num!(), r"\s?%(?!\s?(?:điểm|points?|pt))"), flags::I);
re_static!(MOVE, r"\b(?:giảm|tăng|down|up|drop\w*|rise|rose|fall\w*|fell|cut|less|more|decreas\w*|increas\w*|grew|growth|sav\w+|faster|slower)\b|減|増|短縮|改善|向上|低下|上昇", flags::I);
re_static!(IS_CHANGE, r"\((?:[^\d()]*)[\d.,]+\s?%$|\b(?:lên|xuống|còn|giảm|tăng|down|up|drop|rise|fall|increase|decrease|less|more)\b", flags::I);
re_static!(CHANGE_JA, concat!(num!(), r"([^\d、。()%]{0,6}?)から", num!(), r"(?![.,]?\d)([^\d、。()%]{0,6}?)(?:へ|に)[^\d。%]{0,8}?(約)?", num!(), r"\s?%(?!\s?ポイント)"), 0);
re_static!(CHANGE_BACK, concat!(num!(), r"\s?%\s?[(,]?\s?(?:từ|from)\s+[$¥€]?", num!(), r"([^\d,;.()%]{0,16}?)\s(?:lên|xuống|còn|đến|tới|to)(?:\s(?:lên|xuống|còn|mức))*\s+[$¥€]?", num!(), r"(?![.,]?\d)([^\d,;.()%]{0,16})"), flags::I);
re_static!(QTY, r"^(?:số lượng|sl|quantity|qty|数量|個数)\b", flags::I);
re_static!(PRICE, r"^(?:đơn giá|unit price|price per unit|単価)", flags::I);
re_static!(AMOUNT, r"^(?:thành tiền|amount|line total|金額|小計)", flags::I);

#[cfg(test)]
pub(super) const ALL: [&StaticRe; 35] = [
    &QUANTITY, &UNIT, &CAPTION_UNIT, &NOISE, &BREAK, &QUALIFIER, &CONTRAST, &DELTA, &LIMIT_AFTER, &APPROX, &SUMMARY,
    &CONNECTOR, &LEAD, &TAIL, &TOTAL_WORD, &TOTAL_LABEL, &IN_TOTAL, &ONE_WORD, &HEAD_NO, &PUNCT, &RATIO, &RATIO_JA,
    &CHANGE, &IS_CHANGE, &MOVE, &MONEY_WORD, &CHANGE_JA, &CHANGE_BACK, &QTY, &PRICE, &AMOUNT, &super::VI_MARKS, &super::JA_CHARS, &super::SPACES,
    &super::HEADING,
];

/// The ways to read a written number, as value and decimals: `1.200` is 1200 in Vietnamese and 1.2 in English.
fn readings(s: &str) -> Vec<(f64, i32)> {
    let mut out = Vec::new();
    for (group, point) in [(',', '.'), ('.', ',')] {
        let (whole, part) = s.split_once(point).unwrap_or((s, ""));
        let mut groups = whole.split(group);
        let first = groups.next().unwrap_or_default();
        let grouped = whole.contains(group);
        if part.contains([',', '.']) || (grouped && (first.len() > 3 || first == "0" || groups.any(|g| g.len() != 3))) {
            continue;
        }
        if let Ok(v) = format!("{}.{part}0", whole.replace(group, "")).parse::<f64>() {
            let found = (v, i32::try_from(part.len()).unwrap_or(0));
            if !out.contains(&found) {
                out.push(found);
            }
        }
    }
    out
}

fn factor(word: &str) -> f64 {
    match word.to_lowercase().as_str() {
        "nghìn" | "ngàn" | "千" | "thousand" => 1e3,
        "万" => 1e4,
        "triệu" | "百万" | "million" => 1e6,
        "千万" => 1e7,
        "億" => 1e8,
        "tỷ" | "tỉ" | "billion" => 1e9,
        _ => 1.0,
    }
}

fn money(word: &str) -> &'static str {
    match word.to_lowercase().as_str() {
        "đồng" | "vnđ" | "vnd" | "đ" | "₫" => "VND",
        "円" | "¥" | "jpy" | "yen" => "JPY",
        "euro" | "euros" | "eur" | "€" => "EUR",
        _ => "USD",
    }
}

#[derive(Clone)]
struct Quantity {
    readings: Vec<(f64, i32)>,
    scale: f64,
    /// `VND`, `%`, `giờ`, …; empty = not written.
    unit: String,
    /// Neither a scale nor a unit is known: a cell under a head without a unit.
    open: bool,
    approx: bool,
    /// The digits with their separators, and the whole as it is written.
    digits: String,
    shown: String,
}

impl Quantity {
    fn is_money(&self) -> bool {
        matches!(self.unit.as_str(), "VND" | "USD" | "JPY" | "EUR") || (self.unit.is_empty() && self.scale > 1.0)
    }

    fn comparable(&self, o: &Quantity) -> bool {
        self.unit == o.unit || self.unit.is_empty() || o.unit.is_empty()
    }

    /// Equal at the precision of the coarser of the two.
    fn same(&self, o: &Quantity) -> bool {
        self.readings.iter().any(|a| o.readings.iter().any(|b| self.near(*a, o, *b, 1.0)))
            || ((self.open || o.open)
                && [1e3, 1e4, 1e6, 1e8, 1e9].iter().any(|s| {
                    self.readings.iter().any(|a| {
                        o.readings.iter().any(|b| self.near(*a, o, *b, *s) || self.near(*a, o, *b, 1.0 / s))
                    })
                }))
    }

    fn near(&self, a: (f64, i32), o: &Quantity, b: (f64, i32), more: f64) -> bool {
        let (x, y) = (a.0 * self.scale, b.0 * o.scale * more);
        let (ux, uy) = (self.scale * 10f64.powi(-a.1), o.scale * more * 10f64.powi(-b.1));
        let tiny = 1e-6 * x.abs().max(y.abs()).max(1e-9);
        let room = if self.approx || o.approx { 0.1 * x.abs().max(y.abs()) } else { 0.0 };
        // the same precision: written alike or not at all
        let coarse = if (ux - uy).abs() <= tiny { 0.0 } else { ux.max(uy) };
        (x - y).abs() < tiny + coarse.max(room)
    }

    /// A cell without a unit says something else unless its size is close to the number in the text.
    fn far(&self, o: &Quantity) -> bool {
        (self.open || o.open)
            && !self.readings.iter().any(|a| {
                o.readings.iter().any(|b| {
                    [1e-9, 1e-8, 1e-6, 1e-4, 1e-3, 1.0, 1e3, 1e4, 1e6, 1e8, 1e9].iter().any(|s| {
                        let r = a.0 * self.scale / (b.0 * o.scale * s);
                        (0.5..=2.0).contains(&r)
                    })
                })
            })
    }

    /// How far apart, as a power of ten.
    fn gap(&self, o: &Quantity) -> f64 {
        let first = |q: &Quantity| q.readings.first().map_or(1.0, |r| r.0 * q.scale).max(1e-9);
        (first(self) / first(o)).log10().abs()
    }

    /// The same digits, and a scale or a unit that is another one.
    fn other_unit(&self, o: &Quantity) -> bool {
        self.digits == o.digits && !self.open && !o.open && (self.scale != o.scale || !self.comparable(o))
    }
}

fn quantity(m: &Match<'_>, before: &str) -> Result<Quantity, QErr> {
    let g = |i: usize| m.group_str(i);
    let unit = if !g(1).is_empty() {
        money(g(1)).to_owned()
    } else if !g(4).is_empty() {
        money(g(4)).to_owned()
    } else if !g(5).is_empty() {
        "%".to_owned()
    } else {
        g(6).to_lowercase()
    };
    Ok(Quantity {
        readings: readings(g(2)),
        scale: factor(g(3)),
        open: unit.is_empty() && g(3).is_empty(),
        unit,
        approx: re(&APPROX)?.is_match(before),
        digits: g(2).to_owned(),
        shown: text::strip(m.as_str()).to_owned(),
    })
}

/// The scale and unit that a head or a caption names.
fn unit_of(s: &str) -> Result<Option<(f64, String)>, QErr> {
    Ok(re(&UNIT)?.search(s).map(|m| {
        let scale = factor(m.group(1).or(m.group(4)).unwrap_or_default());
        let unit = if m.group(5).is_some() { "%" } else { m.group(2).or(m.group(3)).map_or("", money) };
        (scale, unit.to_owned())
    }))
}

/// Text as it is compared: NFKC, no code, no link target, no bold marks.
fn clean(s: &str) -> Result<String, QErr> {
    Ok(re(&NOISE)?.sub_fn(&text::nfkc(s), 0, |m| m.group(1).map_or(" ", |_| m.group_str(1)).to_owned()))
}

/// What sets two numbers apart: the qualifiers of a text, in lower case.
fn marks(s: &str) -> Result<BTreeSet<String>, QErr> {
    let mut out = BTreeSet::new();
    for r in [&QUALIFIER, &CONTRAST] {
        out.extend(re(r)?.find_iter(s).iter().map(|m| text::split_ws(&m.as_str().to_lowercase()).join(" ")));
    }
    Ok(out)
}

/// Where an item stands.
#[derive(Clone, Default)]
struct Place {
    section: usize,
    /// A summary, a conclusion, or the text before the first section.
    summary: bool,
    heading: String,
    marks: BTreeSet<String>,
}

fn places(items: &[Item]) -> Result<Vec<Place>, QErr> {
    let mut out = Vec::with_capacity(items.len());
    let mut chain: Vec<(i64, String)> = Vec::new();
    let mut now = Place { summary: true, ..Place::default() };
    for (i, item) in items.iter().enumerate() {
        if item.heading {
            chain.retain(|(level, _)| *level < item.level);
            let title = clean(&item.text)?;
            chain.push((item.level, re(&HEAD_NO)?.sub("", &title, 1)?.to_lowercase()));
            let first = out.iter().all(|p: &Place| p.section == 0);
            let mut marked = BTreeSet::new();
            // the title of the document holds for all its numbers
            for (_, h) in chain.iter().filter(|(level, _)| *level > 1) {
                marked.extend(marks(h)?);
            }
            now = Place {
                section: i + 1,
                summary: (first && item.level == 1) || chain.iter().any(|(_, h)| re(&SUMMARY).is_ok_and(|r| r.is_match(h))),
                heading: chain.iter().map(|(_, h)| h.as_str()).collect::<Vec<_>>().join(" / "),
                marks: marked,
            };
        }
        out.push(now.clone());
    }
    Ok(out)
}

/// A number with its label.
struct Fact {
    label: String,
    q: Quantity,
    loc: String,
    item: usize,
    marks: BTreeSet<String>,
}

/// The label before a number, or None when it names no fixed thing.
fn label(before: &str, after: &str, japanese: bool) -> Result<Option<String>, QErr> {
    let mut s = text::strip(before).to_owned();
    loop {
        let cut = re(&APPROX)?.sub("", &s, 1)?;
        let cut = text::strip(&re(&CONNECTOR)?.sub("", &cut, 1)?).to_owned();
        if cut == s {
            break;
        }
        s = cut;
    }
    if let Some(m) = re(&PUNCT)?.find_iter(&s).last() {
        s = s.get(m.end()..).unwrap_or_default().to_owned();
    }
    if re(&DELTA)?.is_match(&s) || re(&LIMIT_AFTER)?.is_match(after) {
        return Ok(None);
    }
    let s = text::split_ws(&s.to_lowercase()).join(" ");
    let s = s.trim_start_matches(['の', ' ']);
    let s = re(&LEAD)?.sub("", &format!("{s} "), 1)?;
    let s = re(&TAIL)?.sub("", text::strip(&s), 1)?;
    let s = text::strip(s.trim_matches(['-', '+', '•', '"', '\'', '*', '.'])).to_owned();
    let words = text::split_ws(&s).len();
    let good = if japanese {
        (2..=20).contains(&text::len(&s)) && !s.contains(' ')
    } else {
        re(&ONE_WORD)?.is_match(&s) || re(&TOTAL_LABEL)?.is_match(&s) || (2..=7).contains(&words)
    };
    Ok(good.then_some(s))
}

fn facts(items: &[Item], places: &[Place]) -> Result<Vec<Fact>, QErr> {
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate().filter(|(_, it)| !it.heading && !it.table) {
        let whole = clean(&item.text)?;
        for sentence in re(&BREAK)?.split(&whole, 0) {
            let above = places.get(i).map(|p| p.marks.clone()).unwrap_or_default();
            // spaces of the same length: a place in `hidden` is the same place in `sentence`
            let hidden = re(&QUALIFIER)?.sub_fn(sentence, 0, |m| " ".repeat(m.end() - m.start()));
            let japanese = re(&super::JA_CHARS)?.is_match(&hidden);
            let mut from = 0;
            // qualifiers hold for the numbers after them ("In 2026, …") and for those of their own clause
            let digit = |at: usize| sentence.get(at + 1..).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
            let commas: Vec<usize> = sentence.match_indices([',', '、']).map(|(at, _)| at).filter(|at| !digit(*at)).collect();
            for m in re(&QUANTITY)?.find_iter(&hidden) {
                let before = hidden.get(from..m.start()).unwrap_or_default();
                let after = hidden.get(m.end()..).unwrap_or_default();
                // a label that starts right after another number belongs to that number,
                // and one in brackets says something about the words before them
                let inside = sentence.get(..m.start()).is_some_and(|s| s.matches('(').count() > s.matches(')').count());
                let cut = inside || from > 0 && re(&PUNCT)?.search(before).is_none();
                from = m.end();
                let (start, end) = clause(&commas, sentence.len(), m.start());
                let near = marks(sentence.get(start..end).unwrap_or_default())?;
                let mut marked = above.clone();
                marked.extend(near.iter().cloned());
                marked.extend(marks(sentence.get(..start).unwrap_or_default())?);
                let q = quantity(&m, before)?;
                let Some(mut label) = label(before, after, japanese)?.filter(|_| !cut) else {
                    if !cut && re(&IN_TOTAL)?.is_match(after) && !q.unit.is_empty() {
                        let label = format!("total {}", q.unit);
                        // "phase 1 has 40, phase 2 has 45, 85 in total": the total is not of phase 2
                        let marked = above.iter().cloned().chain(near).collect();
                        out.push(Fact { label, q, loc: item.loc.clone(), item: i, marks: marked });
                    }
                    continue;
                };
                if re(&TOTAL_LABEL)?.is_match(&label) {
                    if q.unit.is_empty() || q.is_money() {
                        continue;
                    }
                    label = format!("total {}", q.unit);
                }
                if q.open && !re(&ONE_WORD)?.is_match(&label) && q.digits.len() < 4 {
                    continue;
                }
                out.push(Fact { label, q, loc: item.loc.clone(), item: i, marks: marked });
            }
        }
    }
    Ok(out)
}

/// The clause around a place: from the comma before it to the comma after it.
fn clause(commas: &[usize], len: usize, at: usize) -> (usize, usize) {
    let start = commas.iter().rfind(|c| **c < at).copied().unwrap_or(0);
    (start, commas.iter().find(|c| **c > at).copied().unwrap_or(len))
}

/// A table row: its label, and its numbers with the head of their column.
struct Line {
    label: String,
    total: bool,
    cells: Vec<(String, Quantity)>,
    /// Heading, caption and heads of the table.
    about: String,
    loc: String,
    item: usize,
    marks: BTreeSet<String>,
}

fn cell_number(cell: &str) -> Result<Option<Quantity>, QErr> {
    let s = clean(cell)?;
    let s = text::strip(&s).trim_start_matches(['+', '-', '−', '△', '▲', '±', ' ']);
    let Some(m) = re(&QUANTITY)?.search(s) else { return Ok(None) };
    let rest = format!("{}{}", s.get(..m.start()).unwrap_or_default(), s.get(m.end()..).unwrap_or_default());
    // a cell that says more than the number is a text
    if text::strip(&rest).is_empty() { quantity(&m, "").map(Some) } else { Ok(None) }
}

fn lines(items: &[Item], places: &[Place], tables: &[Grid]) -> Result<Vec<Line>, QErr> {
    let mut out = Vec::new();
    for table in tables {
        let Some(first) = table.first() else { continue };
        let Some(at) = items.iter().position(|i| i.loc == first.loc) else { continue };
        let Some(place) = places.get(at) else { continue };
        let mut heads: Vec<String> = Vec::new();
        for c in &first.cells {
            heads.push(clean(c)?.to_lowercase());
        }
        let near: Vec<&Item> = items.get(..at).unwrap_or_default().iter().rev().take(3).take_while(|i| !i.heading).collect();
        let mut caption = String::new();
        let mut unit = None;
        for item in near.iter().filter(|i| !i.table) {
            let s = clean(&item.text)?;
            if let Some(m) = re(&CAPTION_UNIT)?.search(&s).filter(|_| unit.is_none()) {
                unit = unit_of(m.group_str(1))?;
            }
            if caption.is_empty() {
                caption = s.to_lowercase();
            }
        }
        // "Phase 1 (USD thousand) | Phase 2 (USD thousand) | Total"
        let mut named = Vec::new();
        for h in &heads {
            named.extend(unit_of(h)?.filter(|(_, u)| u != "%"));
        }
        let shared = named.first().filter(|u| named.iter().all(|o| o == *u)).cloned();
        let about = format!("{} / {caption} / {}", place.heading, heads.join(" / "));
        for row in table.iter().skip(1) {
            let mut cells = Vec::new();
            let mut name = String::new();
            for (c, cell) in row.cells.iter().enumerate() {
                let head = heads.get(c).map_or("", String::as_str);
                match cell_number(cell)? {
                    Some(mut q) if !(name.is_empty() && c == 0) => {
                        if q.open
                            && let Some((scale, u)) = unit_of(head)?.or(unit_of(&name)?).or(unit.clone())
                                .or(if re(&TOTAL_LABEL)?.is_match(head) { shared.clone() } else { None })
                        {
                            (q.scale, q.unit, q.open) = (scale, u, false);
                            q.shown = format!("{} [{}]", q.shown, text::strip(head));
                        }
                        cells.push((head.to_owned(), q));
                    }
                    _ if name.is_empty() => {
                        let s = clean(cell)?.to_lowercase();
                        name = text::split_ws(s.trim_matches([':', ' '])).join(" ");
                    }
                    _ => {}
                }
            }
            if cells.is_empty() || name.is_empty() {
                continue;
            }
            let mut marked = marks(&name)?;
            marked.extend(place.marks.iter().cloned());
            if let [(head, _)] = cells.as_slice() {
                marked.extend(marks(head)?);
            }
            out.push(Line {
                total: re(&TOTAL_LABEL)?.is_match(&name),
                label: name,
                cells,
                about: about.clone(),
                loc: row.loc.clone(),
                item: items.iter().position(|i| i.loc == row.loc).unwrap_or(at),
                marks: marked,
            });
        }
    }
    Ok(out)
}

/// The cells of a row that a label speaks of.
fn cells_for<'a>(label: &str, line: &'a Line) -> Result<Vec<&'a Quantity>, QErr> {
    let all = || line.cells.iter().map(|(_, q)| q).collect::<Vec<_>>();
    if line.label == label {
        return Ok(all());
    }
    let is_money = line.cells.iter().any(|(_, q)| q.is_money());
    if line.total {
        // "tỷ lệ đạt" and the column of that name in the total row
        let named: Vec<&Quantity> = line.cells.iter().filter(|(h, _)| h == label).map(|(_, q)| q).collect();
        if !named.is_empty() {
            return Ok(named);
        }
        // "tổng chi phí" and the row "Tổng" of a table about "chi phí"
        let about = re(&TOTAL_WORD)?.sub("", label, 0)?;
        let about = text::strip(&about);
        if about == label || text::len(about) < 2 {
            return Ok(Vec::new());
        }
        // "tổng vốn đầu tư" and a table about "chi phí đầu tư"
        let thing = re(&MONEY_WORD)?.sub("", about, 1)?;
        let thing = text::strip(&thing);
        let about = if is_money && text::split_ws(thing).len() > 1 { thing } else { about };
        let column: Vec<&Quantity> = line.cells.iter().filter(|(h, _)| h.contains(about)).map(|(_, q)| q).collect();
        return Ok(if !column.is_empty() { column } else if line.about.contains(about) { all() } else { Vec::new() });
    }
    // "chi phí phần mềm", "training cost", "教育費" and the rows "Phần mềm", "Training", "教育" of a table of costs
    let rest = label.strip_suffix(line.label.as_str()).or(label.strip_prefix(line.label.as_str()));
    if text::len(&line.label) >= 2
        && let Some(rest) = rest.map(|r| text::strip(r.trim_matches('の')))
        && !rest.is_empty()
        && (is_money && re(&MONEY_WORD)?.fullmatch(rest).is_some() || text::len(rest) >= 2 && line.about.contains(rest))
    {
        return Ok(all());
    }
    Ok(Vec::new())
}

/// "tổng vốn đầu tư" and "vốn đầu tư" are one thing; "tổng chi phí" and "chi phí" need not be.
fn core(label: &str) -> Result<String, QErr> {
    let rest = re(&TOTAL_WORD)?.sub("", label, 1)?;
    Ok(if text::split_ws(&rest).len() > 2 { text::strip(&rest).to_owned() } else { label.to_owned() })
}

/// The sum and the mean of a row can stand in the text as well.
fn sum_or_mean(q: &Quantity, cells: &[&Quantity]) -> bool {
    let Some(first) = cells.first().filter(|_| cells.len() > 1) else { return false };
    [0, 1].iter().any(|at| {
        let pick = |c: &&Quantity| c.readings.get(*at).or(c.readings.first()).map_or(0.0, |r| r.0 * c.scale);
        let sum: f64 = cells.iter().map(pick).sum();
        [sum, sum / cells.len() as f64].iter().any(|v| {
            let as_one = Quantity { readings: vec![(v / first.scale, 3)], ..(*first).clone() };
            q.same(&as_one)
        })
    })
}

/// DS13 and DS15 between two places.
fn repeated(items: &[Item], tables: &[Grid], hints: &mut Hints) -> Result<(), QErr> {
    let places = places(items)?;
    let lines = lines(items, &places, tables)?;
    let mut facts = facts(items, &places)?;
    let prose = facts.len();
    let at = |i: usize| places.get(i).cloned().unwrap_or_default();
    // a table of key figures in the summary
    for l in lines.iter().filter(|l| at(l.item).summary && !l.total) {
        if let [(_, q)] = l.cells.as_slice() {
            facts.push(Fact { label: l.label.clone(), q: q.clone(), loc: l.loc.clone(), item: l.item, marks: l.marks.clone() });
        }
    }
    // first the numbers that nothing supports, then those that one witness supports and the other does not
    let (mut alone, mut disputed) = (Vec::new(), Vec::new());
    for (n, f) in facts.iter().enumerate() {
        let here = at(f.item);
        // a table and the text are two witnesses: each may agree or not
        let (mut found, mut agrees) = ([Vec::new(), Vec::new()], [false, false]);
        for l in lines.iter().filter(|l| l.item != f.item && l.marks == f.marks) {
            let there = at(l.item);
            if n >= prose && there.section == here.section || !here.summary && there.section != here.section {
                continue;
            }
            let cells: Vec<&Quantity> = cells_for(&f.label, l)?.into_iter().filter(|q| q.comparable(&f.q)).collect();
            agrees[0] |= cells.iter().any(|q| q.same(&f.q)) || sum_or_mean(&f.q, &cells);
            let near = cells.iter().filter(|q| !q.far(&f.q)).min_by(|x, y| x.gap(&f.q).total_cmp(&y.gap(&f.q)));
            if let Some(q) = cells.iter().find(|q| q.other_unit(&f.q)).or(near) {
                found[0].push(((*q).clone(), l.loc.clone(), format!("row \"{}\"", clip(&l.label, 30)?)));
            }
        }
        for g in facts.iter().take(prose).filter(|g| g.item != f.item && !g.q.approx && g.marks == f.marks) {
            if core(&g.label)? != core(&f.label)? {
                continue;
            }
            if !here.summary || at(g.item).section == here.section {
                continue;
            }
            agrees[1] |= g.q.comparable(&f.q) && g.q.same(&f.q);
            if g.q.comparable(&f.q) && !g.q.far(&f.q) || g.q.other_unit(&f.q) {
                found[1].push((g.q.clone(), g.loc.clone(), String::new()));
            }
        }
        let wrong = found.iter().zip(agrees).filter(|(_, ok)| !ok).find_map(|(list, _)| list.first());
        let Some(other) = wrong.cloned() else { continue };
        if agrees.contains(&true) { disputed.push((f, other)) } else { alone.push((f, other)) }
    }
    let mut told: BTreeSet<(String, String)> = BTreeSet::new();
    let blamed: BTreeSet<&str> = alone.iter().map(|(f, _)| f.loc.as_str()).collect();
    disputed.retain(|(_, (_, loc, _))| !blamed.contains(loc.as_str()));
    for (f, (q, loc, what)) in alone.iter().chain(&disputed) {
        let pair = (f.loc.clone().min(loc.clone()), f.loc.clone().max(loc.clone()));
        if !told.insert(pair) {
            continue;
        }
        let code = if q.other_unit(&f.q) { "DS15" } else { "DS13" };
        let name = clip(&f.label, 40)?;
        let what = if what.is_empty() { String::new() } else { format!("{what} ") };
        let end = if code == "DS15" { ": the same digits, another unit" } else { "" };
        hints.add(code, &f.loc, format!("\"{name}\" is {} here and {} at {what}{loc}{end}", f.q.shown, q.shown));
    }
    Ok(())
}

/// DS15 for amounts of money, whatever their label: three digits or more that come back with another scale.
fn scales(items: &[Item], hints: &mut Hints) -> Result<(), QErr> {
    let mut seen: Vec<(Quantity, String)> = Vec::new();
    let mut told: BTreeSet<String> = BTreeSet::new();
    for item in items {
        let s = clean(&item.text)?;
        for m in re(&QUANTITY)?.find_iter(&s) {
            let q = quantity(&m, "")?;
            let digits: String = q.digits.chars().filter(char::is_ascii_digit).collect();
            if !q.is_money() || q.scale == 1.0 || digits.trim_matches('0').len() < 3 {
                continue;
            }
            match seen.iter().find(|(o, _)| o.digits == q.digits && o.scale != q.scale && o.comparable(&q)) {
                Some((o, loc)) if !told.contains(&q.digits) => {
                    if !hints.0.iter().any(|h| h.code == "DS15" && h.message.contains(&q.digits)) {
                        hints.add("DS15", &item.loc, format!("{} here and {} at {loc}: the same digits, another unit", q.shown, o.shown));
                    }
                    told.insert(q.digits.clone());
                }
                _ => seen.push((q, item.loc.clone())),
            }
        }
    }
    Ok(())
}

/// Does the written percentage fit one of the readings? `want` gives the exact percentages of two values.
fn fits(pct: &str, a: (&str, f64), b: (&str, f64), rough: bool, want: impl Fn(f64, f64) -> Vec<f64>) -> bool {
    readings(pct).iter().any(|(p, d)| {
        // "about 40 %" is round to tens, "about 42 %" is not
        let room = if !rough { 10f64.powi(-d) } else if p % 10.0 == 0.0 { 5.0 } else { 2.0 };
        readings(a.0).iter().any(|(x, dx)| {
            readings(b.0).iter().any(|(y, dy)| {
                // half a unit of the last digit written, when the number looks rounded
                let half = |d: i32, scale: f64| if *dx > 0 || *dy > 0 || scale > 1.0 { 0.5 * 10f64.powi(-d) } else { 0.0 };
                let (hx, hy) = (half(*dx, a.1), half(*dy, b.1));
                let mut ends = Vec::new();
                for (sx, sy) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                    ends.push(want((x + sx * hx) * a.1, (y + sy * hy) * b.1));
                }
                let ways = ends.first().map_or(0, Vec::len);
                (0..ways).any(|w| {
                    let of: Vec<f64> = ends.iter().filter_map(|e| e.get(w).copied()).filter(|v| v.is_finite()).collect();
                    let (low, high) = of.iter().fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
                    !of.is_empty() && *p >= low - room - 1e-9 && *p <= high + room + 1e-9
                })
            })
        })
    })
}

fn short(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_owned)
}

/// The value in the reading of the language: a dot before three digits groups thousands in Vietnamese.
fn value(s: &str, dot: bool) -> f64 {
    let all = readings(s);
    let pick = if dot { all.last() } else { all.first() };
    pick.map_or(0.0, |r| r.0)
}

/// The scales of the two numbers of a change; None = the units are not the same thing.
fn scales_of(a: &str, b: &str) -> Result<Option<(f64, f64)>, QErr> {
    let words = |s: &str| text::split_ws(&s.to_lowercase()).first().map(|w| (*w).to_owned()).unwrap_or_default();
    Ok(match (unit_of(a)?, unit_of(b)?) {
        (Some((_, u)), _) | (_, Some((_, u))) if u == "%" => None,
        (Some((x, u)), Some((y, v))) => (u == v || u.is_empty() || v.is_empty()).then_some((x, y)),
        (None, Some((y, _))) if text::strip(a).is_empty() => Some((y, y)),
        (None, None) if text::strip(a).is_empty() || words(a) == words(b) => Some((1.0, 1.0)),
        _ => None,
    })
}

/// DS14 in a sentence: `45/60 (70 %)`, `from 100 to 125 (20 %)`.
fn percentages(items: &[Item], dot: bool, hints: &mut Hints) -> Result<(), QErr> {
    let share = |a: f64, b: f64| vec![a / b * 100.0];
    for item in items {
        let s = clean(&item.text)?;
        for (rule, part, whole, rough, pct) in [(&RATIO, 1, 2, 3, 4), (&RATIO_JA, 2, 1, 3, 4)] {
            for m in re(rule)?.find_iter(&s) {
                let (a, b, p) = (m.group_str(part), m.group_str(whole), m.group_str(pct));
                // 12/2026 is a month
                if b.len() == 4 && (b.starts_with("19") || b.starts_with("20")) && value(a, dot) <= 12.0 {
                    continue;
                }
                if !fits(p, (a, 1.0), (b, 1.0), m.group(rough).is_some(), share) && value(b, dot) > 0.0 {
                    let real = short(value(a, dot) / value(b, dot) * 100.0);
                    hints.add("DS14", &item.loc, format!("{a} of {b} is {real} %, {p} % is written"));
                }
            }
        }
        for (rule, [from, unit_a, to, unit_b, pct], rough) in
            [(&CHANGE, [1, 2, 3, 4, 6], 5), (&CHANGE_JA, [1, 2, 3, 4, 6], 5), (&CHANGE_BACK, [2, 3, 4, 5, 1], 9)]
        {
            for m in re(rule)?.find_iter(&s) {
                let (a, b, p) = (m.group_str(from), m.group_str(to), m.group_str(pct));
                let Some((x, y)) = scales_of(m.group_str(unit_a), m.group_str(unit_b))? else { continue };
                // "from 6 to 10 cases, 96 % …" is a range, not a change
                let (start, end) = (m.start().saturating_sub(30), (m.end() + 24).min(s.len()));
                let start = (start..=m.start()).find(|i| s.is_char_boundary(*i)).unwrap_or(m.start());
                let end = (m.end()..=end).rev().find(|i| s.is_char_boundary(*i)).unwrap_or(m.end());
                let moved = re(&MOVE)?.is_match(s.get(start..end).unwrap_or_default());
                // without a word for the change, "from 40 to 30 (75 %)" can say what is left
                let change = |a: f64, b: f64| {
                    let part = (b - a).abs() / a * 100.0;
                    if moved { vec![part] } else { vec![part, b / a * 100.0] }
                };
                let range = std::ptr::eq(rule, &CHANGE) && !re(&IS_CHANGE)?.is_match(m.as_str());
                if !range && value(a, dot) > 0.0 && !fits(p, (a, x), (b, y), m.group(rough).is_some(), change) {
                    let (va, vb) = (value(a, dot) * x, value(b, dot) * y);
                    let real = short((vb - va) / va * 100.0);
                    hints.add("DS14", &item.loc, format!("from {a} to {b} is {real} %, {p} % is written"));
                }
            }
        }
    }
    Ok(())
}

/// One reading of a percentage column: the place, the percentage and the two numbers of every row.
struct Way {
    rows: Vec<(String, Quantity, Quantity, Quantity)>,
    /// Rows that must fit before the reading is believed.
    least: usize,
    sure: bool,
}

/// DS14 in a table: a share of the total, a change between two columns, quantity x unit price.
fn columns(tables: &[Grid], dot: bool, hints: &mut Hints) -> Result<(), QErr> {
    for table in tables {
        let Some(head) = table.first() else { continue };
        let width = head.cells.len();
        let mut heads = Vec::new();
        for c in &head.cells {
            heads.push(text::strip(&clean(c)?).to_lowercase());
        }
        let mut rows = Vec::new();
        for r in table.iter().skip(1) {
            let mut cells = Vec::new();
            for c in &r.cells {
                cells.push(cell_number(c)?);
            }
            let total = r.cells.iter().any(|c| re(&TOTAL_LABEL).is_ok_and(|p| p.is_match(text::strip(c.trim_matches(['*', ' '])))));
            rows.push((r, cells, total));
        }
        let find = |r: &'static StaticRe| Ok::<Option<usize>, QErr>(heads.iter().position(|h| re(r).is_ok_and(|p| p.is_match(h))));
        if let (Some(q), Some(p), Some(a)) = (find(&QTY)?, find(&PRICE)?, find(&AMOUNT)?) {
            let one = |x: &Quantity, y: &Quantity, z: &Quantity| {
                x.readings.iter().any(|x| y.readings.iter().any(|y| z.readings.iter().any(|z| (x.0 * y.0 - z.0).abs() < 1.0)))
            };
            let full: Vec<_> = rows
                .iter()
                .filter(|r| !r.2)
                .filter_map(|(r, c, _)| Some((r, c.get(q)?.as_ref()?, c.get(p)?.as_ref()?, c.get(a)?.as_ref()?)))
                .collect();
            let good = full.iter().filter(|(_, x, y, z)| one(x, y, z)).count();
            // most rows must follow the rule: a discount or tax column in between breaks it everywhere
            for (r, x, y, z) in full.iter().filter(|(_, x, y, z)| !one(x, y, z) && good * 2 >= full.len()) {
                let real = short(value(&x.digits, dot) * value(&y.digits, dot));
                hints.add("DS14", &r.loc, format!("{} x {} is {real}, {} is written", x.shown, y.shown, z.shown));
            }
        }
        for p in 0..width {
            let is_pct = |c: &Option<Quantity>, col: usize| {
                c.as_ref().is_some_and(|q| q.unit == "%" || (q.open && heads.get(col).is_some_and(|h| h.contains('%'))))
            };
            let body: Vec<_> = rows.iter().filter(|r| !r.2).collect();
            let percent = |r: &(&super::Row, Vec<Option<Quantity>>, bool)| r.1.get(p).filter(|c| is_pct(c, p)).cloned().flatten();
            if body.len() < 3 || body.iter().filter(|r| percent(r).is_some()).count() < 3 {
                continue;
            }
            let plain = |r: &(&super::Row, Vec<Option<Quantity>>, bool), c: usize| r.1.get(c).filter(|q| !is_pct(q, c)).cloned().flatten();
            // (percentage as written, the two numbers, is it a change)
            let mut ways: Vec<Way> = Vec::new();
            for c in (0..width).filter(|c| *c != p) {
                if let Some((row, total)) = rows.iter().rfind(|r| r.2).and_then(|r| Some((r, plain(r, c)?))) {
                    let list = body.iter().filter_map(|r| Some((r.0.loc.clone(), percent(r)?, plain(r, c)?, total.clone()))).collect();
                    // a total row that says 100 % says that the column holds shares
                    let sure = percent(row).is_some_and(|q| q.readings.iter().any(|r| r.0 == 100.0));
                    ways.push(Way { rows: list, least: if sure { 2 } else { 3 }, sure });
                }
                for d in (0..width).filter(|d| *d != p && *d != c) {
                    let way = |r: &(&super::Row, Vec<Option<Quantity>>, bool)| Some((r.0.loc.clone(), percent(r)?, plain(r, c)?, plain(r, d)?));
                    ways.push(Way { rows: rows.iter().filter_map(way).collect(), least: 3, sure: false });
                }
            }
            let ok = |(_, w, a, b): &(String, Quantity, Quantity, Quantity)| {
                [false, true].map(|change| {
                    fits(&w.digits, (&a.digits, 1.0), (&b.digits, 1.0), false, |x, y| {
                        vec![if change { (y - x).abs() / x * 100.0 } else { x / y * 100.0 }]
                    })
                })
            };
            let good = |way: &Way, k: usize| way.rows.iter().filter(|r| ok(r).get(k) == Some(&true)).count();
            // the pair of columns that explains the percentages: three rows or more, and all but a quarter
            let best = ways
                .iter()
                .flat_map(|w| [0, 1].map(|k| (good(w, k), w, k)))
                .filter(|(g, w, k)| {
                    let n = w.rows.len();
                    *g >= w.least && if w.sure && *k == 0 { g * 2 > n } else { g * 4 >= n * 3 }
                })
                .max_by_key(|(g, _, _)| *g);
            if let Some((_, way, k)) = best {
                for r in way.rows.iter().filter(|r| ok(r).get(k) == Some(&false)) {
                    let (x, y) = (value(&r.2.digits, dot), value(&r.3.digits, dot));
                    let real = short(if k == 1 { (y - x) / x * 100.0 } else { x / y * 100.0 });
                    let how = if k == 1 { format!("from {} to {}", r.2.digits, r.3.digits) } else { format!("{} of {}", r.2.digits, r.3.digits) };
                    let pct = r.1.shown.trim_end_matches(['%', ' ']);
                    hints.add("DS14", &r.0, format!("column {}: {how} is {real} %, {pct} % is written", p + 1));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn check(items: &[Item], tables: &[Grid], lang: &str, hints: &mut Hints) -> Result<(), QErr> {
    let dot = lang == "vi";
    repeated(items, tables, hints)?;
    percentages(items, dot, hints)?;
    columns(tables, dot, hints)?;
    scales(items, hints)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(body: &str) -> Vec<String> {
        let d = qlib::fs::temp_dir("dn_").unwrap_or_default();
        let path = d.join("a.md");
        std::fs::write(&path, body).unwrap_or_default();
        let (items, extra) = super::super::load(&path.to_string_lossy()).unwrap_or_default();
        std::fs::remove_dir_all(&d).unwrap_or_default();
        let lang = super::super::guess_lang(&items).unwrap_or("en");
        let mut hints = Hints::default();
        check(&items, &extra.tables, lang, &mut hints).unwrap();
        hints.0.into_iter().map(|h| format!("{} {}: {}", h.code, h.loc, h.message)).collect()
    }

    /// Exactly these hints, each named by a part of its line.
    fn hits(body: &str, want: &[&str]) {
        let got = scan(body);
        assert_eq!(got.len(), want.len(), "{body}\n{got:#?}");
        for (g, w) in got.iter().zip(want) {
            assert!(g.contains(w), "{w}\n{got:#?}");
        }
    }

    const VI: &str = "# Tờ trình\n\n## Tóm tắt\nTổng chi phí 1.200 triệu đồng, vận hành 90 triệu mỗi năm.\n\n## Chi phí\n\
        | Khoản | Triệu đồng | Tỷ trọng |\n|---|---|---|\n| Kệ hàng | 600 | 50 % |\n| Xe nâng | 400 | 33,3 % |\n\
        | Đào tạo | 200 | 16,7 % |\n| Tổng | 1.200 | 100 % |\n\nChi phí đào tạo là 200 triệu.\n\n## Kết luận\n\
        Với tổng chi phí 1,2 tỷ đồng, dự án có lãi.\n";
    const JA: &str = "# 稟議書\n\n## 要旨\n総費用は1,200万円です。稼働率は92%でした。\n\n## 費用\n単位：万円\n\n\
        | 項目 | 金額 |\n|---|---|\n| 運送 | 700 |\n| 教育 | 500 |\n| 合計 | 1,200 |\n\n教育費は500万円です。\n\n## まとめ\n\
        総費用は約1,200万円、税込では1,320万円です。稼働率は92%です。\n";
    const EN: &str = "# Report\n\n## Summary\nThe total cost is $1.2 million. On-time delivery is 98.5%.\n\n## Costs\n\
        | Item | Cost (USD thousand) |\n|---|---|\n| Racks | 700 |\n| Training | 500 |\n| Total | 1,200 |\n\n\
        Training cost is $500,000.\n\n## Conclusion\nThe total cost of the project is $1.2 million; delivery is on time.\n";

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&ALL), Vec::<String>::new());
    }

    #[test]
    fn reports_that_agree_stay_quiet() {
        for body in [VI, JA, EN] {
            hits(body, &[]);
        }
    }

    #[test]
    fn a_summary_against_a_table_and_a_conclusion() {
        hits(&VI.replace("Tổng chi phí 1.200", "Tổng chi phí 1.250"), &["DS13 L4: \"tổng chi phí\" is 1.250 triệu đồng here and 1.200 [triệu đồng] at row \"tổng\" L12"]);
        hits(&VI.replace("đào tạo là 200", "đào tạo là 250"), &["DS13 L14: \"chi phí đào tạo\" is 250 triệu here and 200"]);
        hits(&JA.replace("要旨\n総費用は1,200", "要旨\n総費用は1,500"), &["DS13 L4: \"総費用\" is 1,500万円 here and 1,200"]);
        hits(&JA.replace("教育費は500", "教育費は600"), &["DS13 L15: \"教育費\" is 600万円 here"]);
        hits(&JA.replace("稼働率は92%です", "稼働率は95%です"), &["DS13 L4: \"稼働率\" is 92% here and 95% at L18"]);
        hits(&EN.replace("is $1.2 million. On", "is $1.5 million. On"), &["DS13 L4: \"total cost\" is $1.5 million"]);
        hits(&EN.replace("cost is $500,000", "cost is $550,000"), &["DS13 L13: \"training cost\" is $550,000"]);
        // no table in between: one word that names the money is enough
        hits("# A\n\n## Tóm tắt\nĐề nghị duyệt vốn 1.200 triệu đồng.\n\n## Kết luận\nVới vốn 1.150 triệu đồng, dự án có lãi.\n",
            &["DS13 L4: \"vốn\" is 1.200 triệu đồng here and 1.150 triệu đồng at L7"]);
        hits("# A\n\n## Move\nPhase 1 moves 40 desks, phase 2 moves 45 desks, 85 desks in total.\n\n| Phase | Desks |\n|---|---|\n| 1 | 40 |\n| 2 | 40 |\n| Total | 80 |\n",
            &["DS13 L4: \"total desks\" is 85 desks here and 80 at row \"total\" L10"]);
    }

    #[test]
    fn a_unit_that_changes() {
        hits(&JA.replace("約1,200万円", "1,200千円"), &["DS15 L18: \"総費用\" is 1,200千円 here and 1,200 [金額]"]);
        hits("Doanh thu quý 1 là 1.250 triệu đồng.\n\nCùng kỳ, 1.250 tỷ đồng tiền hàng đã giao.\n", &["DS15 L3: 1.250 tỷ đồng here and 1.250 triệu đồng at L1"]);
        // round numbers meet by chance
        hits("Quỹ A có 100 triệu đồng.\n\nQuỹ B có 100 tỷ đồng.\n", &[]);
    }

    #[test]
    fn different_things_with_one_label() {
        for body in [
            // years, options, plan and actual, per month and per year, before and after
            "# A\n\n## Tóm tắt\nDoanh thu năm 2025 là 100 tỷ đồng.\n\n## Chi tiết\nDoanh thu năm 2026 là 120 tỷ đồng.\n",
            "# A\n\n## Tóm tắt\nChi phí bảo trì 180 triệu mỗi năm.\n\n## Chi tiết\nChi phí bảo trì 15 triệu mỗi tháng.\n",
            "# A\n\n## Summary\nThe average response time is 240 ms.\n\n## Details\nThe old average response time was 300 ms.\n",
            "# A\n\n## まとめ\n今期の売上高は120万円です。\n\n## 詳細\n前期の売上高は100万円です。\n",
            "# A\n\n## 概要\n費用は120万円です。\n\n## A案\n費用は120万円です。\n\n## B案\n費用は300万円です。\n",
            // the summary agrees with one of the options
            "# A\n\n## Summary\nThe total cost is $500.\n\n## Rent\nThe total cost is $500.\n\n## Buy\nThe total cost is $900.\n",
            // two sections of one kind, no summary
            "# A\n\n## 1\ntext\n\n## Basic\nThe total price is $500.\n\n## Extended\nThe total price is $900.\n",
            // the sum of a row, a limit, a step, a rounded value
            "# A\n\n## Summary\nOperating cost is $360.\n\n## Years\n| Item | 2027 | 2028 | 2029 |\n|---|---|---|---|\n| Operating cost | 100 | 120 | 140 |\n",
            "# A\n\n## Summary\nThe file size is at most 10 MB.\n\n## Details\nThe file size is 4 MB.\n",
            "# A\n\n## Tóm tắt\nTổng chi phí khoảng 1,2 tỷ đồng.\n\n## Chi tiết\nTổng chi phí là 1.248 triệu đồng.\n",
        ] {
            hits(body, &[]);
        }
    }

    #[test]
    fn percentages_of_two_numbers() {
        for good in [
            "Đạt 45/60 ca (75 %).",
            "Đạt 1.200 ca trên 1.250 ca (tỷ lệ 96 %).",
            "45 of 60 orders (75%).",
            "2 of 3 cases (67%), 1 of 3 cases (33%).",
            "60件中45件（75%）です。1,250件のうち1,200件が合格（合格率96%）。",
            "Giảm từ 12 phút xuống 7 phút (giảm 41,7 %).",
            "Chi phí từ 900 triệu lên 1,2 tỷ (tăng 33,3 %).",
            "It fell from 40 minutes to 30 minutes, down 25%.",
            "40分から30分へ25%短縮。12分から7分へ約42%短縮。",
            "Tăng 25 % từ 100 lên 125.",
            // a range, points, ratios of percentages, another unit
            "In ten tries, from 6 to 10 hits happened in 96.7% of the runs.",
            "MAE giảm từ 3,2426 xuống 3,2279 % giá.",
            "Tỷ lệ tăng từ 80 % lên 90 % (10 điểm).",
            "From 2 hours to 30 minutes (75%).",
            "Dùng 2,9 / 4 GB (77 %).",
            "Ngày 12/2026 (50 %) và 3/4/2026 (20 %).",
        ] {
            hits(good, &[]);
        }
        for (bad, want) in [
            ("Đạt 45/60 ca (70 %).", "DS14 L1: 45 of 60 is 75 %, 70 % is written"),
            ("Đạt 1.200 ca trên 1.250 ca (tỷ lệ 69 %).", "1.200 of 1.250 is 96 %, 69 % is written"),
            ("45 of 60 orders (57%).", "45 of 60 is 75 %"),
            ("60件中45件（70%）です。", "45 of 60 is 75 %"),
            ("Giảm từ 12 phút xuống 7 phút (giảm 58 %).", "from 12 to 7 is -41.7 %, 58 % is written"),
            ("It fell from 40 minutes to 30 minutes, down 20%.", "from 40 to 30 is -25 %"),
            ("40分から30分へ20%短縮。", "from 40 to 30 is -25 %"),
            ("Tăng 20 % từ 100 lên 125.", "from 100 to 125 is 25 %, 20 % is written"),
        ] {
            hits(bad, &[want]);
        }
    }

    #[test]
    fn columns_that_follow_from_others() {
        hits(&VI.replace("| 200 | 16,7 %", "| 200 | 17,6 %"), &["DS14 L11: column 3: 200 of 1.200 is 16.7 %, 17,6 % is written"]);
        let price = "| Item | Quantity | Unit price | Amount |\n|---|---|---|---|\n| A | 12 | 1,500 | 18,000 |\n| B | 5 | 2,000 | 10,000 |\n";
        hits(price, &[]);
        hits(&price.replace("10,000", "11,000"), &["DS14 L4: 5 x 2,000 is 10000, 11,000 is written"]);
        let change = "| Metric | Before | After | Change |\n|---|---|---|---|\n| Orders | 400 | 520 | 30% |\n| Errors | 50 | 7 | -86% |\n\
            | Minutes | 12 | 7 | -41.7% |\n| Returns | 40 | 36 | -10% |\n";
        hits(change, &[]);
        hits(&change.replace("-10%", "-15%"), &["DS14 L6: column 4: from 40 to 36 is -10 %, 15 % is written"]);
        // percentages that have nothing to do with the columns beside them
        hits("| Name | Runs | Uptime |\n|---|---|---|\n| a | 10 | 99% |\n| b | 20 | 98% |\n| c | 30 | 97% |\n", &[]);
    }
}
