//! What a person has to hear again whatever the checks say: numbers, dates, money, and names that come close to one
//! of the glossary. Also the names that were never heard.

use super::checks::{is_cjk, units};
use super::read::Segment;
use super::{re, stamp};
use qlib::err::QErr;
use qlib::re::flags::I;
use qlib::{re_static, text};
use std::path::Path;

re_static!(
    NUMBER,
    r"(?:(?<!\w)(?:thứ|ngày|mùng|tháng|quý|trang|page|pages)\s)?(?<![\w.,])(?:[$¥€£]\s?)?\d+(?:[.,:/-]\d+)*(?:\s?%|\s?(?!(?:sẽ|và|là|thì|mà|cần|của|ở|rồi|này|cho|còn|đã|to|and|of|in|is|are|the|on|for|at|or|đến|tới)(?!\w))[^\W\d_]{1,8}(?!\w)(?:\s(?:đồng|đô|yên|USD|VND|JPY)(?!\w))?)?(?:\s\d+(?!\w)|(?<=tháng)\s(?:giêng|chạp|một|hai|ba|tư|năm|sáu|bảy|tám|chín|mười(?:\s(?:một|hai))?)(?!\w))?",
    I
);
// 1月31日, 二十三件, 8秒
re_static!(JA_NUMBER, r"第?(?:\d+(?:[.,:/]\d+)*|[〇一二三四五六七八九十百千万億]{2,}|[一二三四五六七八九十]+(?=[月日時分秒円名個件回年%％]))(?:[ヶか]月|週間|時間|\d+|[年月日時分秒円万億千百個件名人回本台目%％])*");
// "ngày mười lăm tháng một", "bốn mươi lăm triệu đồng", "hai tuần"
macro_rules! run {
    () => {
        r"(?:không|một|hai|ba|bốn|tư|năm|lăm|sáu|bảy|bẩy|tám|chín|mười|mươi|mốt|trăm|linh|lẻ|nghìn|ngàn|triệu|tỷ|tỉ|phẩy|chấm|rưỡi)(?:\s+(?:không|một|hai|ba|bốn|tư|năm|lăm|sáu|bảy|bẩy|tám|chín|mười|mươi|mốt|trăm|linh|lẻ|nghìn|ngàn|triệu|tỷ|tỉ|phẩy|chấm|rưỡi))*"
    };
}
// every run of number words; `spoken` keeps those that say an amount, a date or a time
re_static!(
    VI_NUMBER,
    concat!(
        r"(?<!\w)(?<!\d\s)((?:ngày|mùng|tháng|thứ)\s+)?",
        run!(),
        r"(?:\s+(?:tháng|năm)\s+",
        run!(),
        r")*(?!\w)(?:\s+(giờ|phút|giây|ngày|tuần|tháng|phần trăm|đồng|đô|yên|người|lỗi|ca|mặt hàng|trang|cái)(?!\w))?"
    ),
    I
);
re_static!(
    EN_NUMBER,
    r"\b(?:(?:two|three|four|five|six|seven|eight|nine|one|a)\s+)?(?:ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twent(?:y|ieth)|thirt(?:y|ieth)|fort(?:y|ieth)|fift(?:y|ieth)|sixt(?:y|ieth)|sevent(?:y|ieth)|eight(?:y|ieth)|ninet(?:y|ieth)|hundred|thousand|million|billion|percent)\b(?:[\s-](?:and\s+)?(?:one|two|three|four|five|six|seven|eight|nine|ten|hundred|thousand|million|billion|percent|first|second|third|\w+th|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety)\b)*|\b(?:mon|tues|wednes|thurs|fri|satur|sun)day\b",
    I
);

pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&NUMBER, &JA_NUMBER, &VI_NUMBER, &EN_NUMBER]
}

#[derive(Clone)]
pub struct Item {
    pub kind: &'static str,
    pub at: f64,
    pub what: String,
}

impl Item {
    pub fn line(&self) -> String {
        format!("{} {}", stamp(self.at), self.what)
    }
}

/// The names a project uses: a glossary file (Markdown table, CSV, TSV: every language column), or one per line.
pub fn names(path: &str) -> Result<Vec<String>, QErr> {
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_lowercase).unwrap_or_default();
    let mut all = if ["md", "csv", "tsv"].contains(&ext.as_str()) {
        crate::glossary_check::all_terms(path)?
    } else {
        let t = crate::source::read_named(path)?;
        let lines = t.lines().map(|l| text::strip(l).trim_start_matches(['-', '*', '•']).to_owned());
        lines.filter(|l| !l.starts_with('#')).flat_map(|l| l.split([',', ';', '、']).map(str::to_owned).collect::<Vec<_>>()).collect()
    };
    all = all.into_iter().map(|n| text::nfc(text::strip(&n))).filter(|n| text::len(n) >= 2).collect();
    all.sort();
    all.dedup();
    if all.is_empty() {
        return Err(QErr::failed(format!("{path}: no name found (one per line, or a glossary table)")));
    }
    Ok(all)
}

/// No tone marks, no case, đ = d.
fn bare(s: &str) -> Vec<char> {
    let d = text::nfkd(&text::casefold(s)).replace('đ', "d");
    d.chars().filter(|c| c.is_alphanumeric() && text::combining(*c) == 0).collect()
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut before = i;
        let mut left = i + 1;
        for (j, y) in b.iter().enumerate() {
            let up = row.get(j + 1).copied().unwrap_or(0);
            let next = (before + usize::from(x != y)).min(up + 1).min(left + 1);
            before = up;
            if let Some(cell) = row.get_mut(j) {
                *cell = left;
            }
            left = next;
        }
        if let Some(cell) = row.get_mut(b.len()) {
            *cell = left;
        }
    }
    row.last().copied().unwrap_or(0)
}

/// Does `t` hold a spelling close to `name`, and not the name itself?
fn near(t: &str, name: &str) -> Option<String> {
    let japanese = name.chars().any(is_cjk);
    let want = if japanese { name.chars().collect() } else { bare(name) };
    let allowed = match want.len() {
        0..=2 => return None,
        3 if japanese => 1,
        3 => 0,
        4..=7 => 1,
        _ => 2,
    };
    if japanese {
        let all: Vec<char> = t.chars().collect();
        return all.windows(want.len()).find_map(|w| {
            // the first or the last character is right, the rest of the word is of the same kind
            let ends = w.first() == want.first() || w.last() == want.last();
            let kana = |c: &char| ('\u{3040}'..='\u{30FF}').contains(c);
            let kind = w.iter().zip(&want).all(|(a, b)| kana(a) == kana(b) && is_cjk(*a));
            (ends && kind && distance(w, &want) <= allowed).then(|| w.iter().collect())
        });
    }
    // a name that was heard as a name starts with a capital letter
    let trim = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
    let words: Vec<String> = text::split_ws(t).into_iter().map(trim).filter(|w| !w.is_empty()).collect();
    let n = text::split_ws(name).len();
    (n.saturating_sub(1).max(1)..=n + 1).find_map(|k| {
        words.windows(k).find_map(|w| {
            let said = w.join(" ");
            let same = text::casefold(&text::nfc(&said)) == text::casefold(name);
            let capital = w.iter().all(|x| x.chars().next().is_some_and(|c| c.is_uppercase() || c.is_numeric()));
            let close = capital && !same && distance(&bare(&said), &want) <= allowed;
            // the same words with one more in front or behind are no other spelling
            (close && !text::casefold(&said).contains(&text::casefold(name))).then_some(said)
        })
    })
}

/// "hai tuần", "mười tám lỗi", "thứ tư"; not the "một" of "một người" or the "năm" of "năm nay".
fn spoken(m: &qlib::re::Match<'_>) -> bool {
    let big = ["mươi", "mười", "trăm", "nghìn", "ngàn", "triệu", "tỷ", "tỉ"];
    let measure = ["giờ", "phút", "giây", "ngày", "tuần", "tháng", "phần trăm", "đồng"];
    let said = m.as_str().to_lowercase();
    m.group(1).is_some()
        || text::split_ws(&said).iter().any(|w| big.contains(w))
        || m.group(2).is_some_and(|u| measure.contains(&u.to_lowercase().as_str()))
}

fn numbers(t: &str) -> Result<Vec<String>, QErr> {
    let japanese = t.chars().filter(|c| is_cjk(*c)).count() * 3 > text::len(t);
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let forms: &[&'static qlib::re::StaticRe] = if japanese { &[&JA_NUMBER] } else { &[&VI_NUMBER, &NUMBER, &EN_NUMBER] };
    for form in forms {
        for m in re(form)?.find_iter(t) {
            let vietnamese = form.pattern() == VI_NUMBER.pattern();
            if (!vietnamese || spoken(&m)) && !spans.iter().any(|(a, b)| m.start() < *b && *a < m.end()) {
                spans.push((m.start(), m.end()));
            }
        }
    }
    spans.sort_unstable();
    Ok(spans.iter().filter_map(|(a, b)| t.get(*a..*b)).map(|s| text::strip(s).to_owned()).collect())
}

/// The numbers of two texts of the same turn, when they are not the same.
pub fn numbers_differ(a: &str, b: &str) -> Result<Option<String>, QErr> {
    let plain = |t: &str| -> Result<Vec<String>, QErr> { Ok(numbers(t)?.iter().map(|n| n.to_lowercase()).collect()) };
    let (x, y) = (plain(a)?, plain(b)?);
    let show = |l: &[String]| if l.is_empty() { "no number".to_owned() } else { format!("'{}'", l.join(", ")) };
    Ok((x != y).then(|| format!("{} or {}", show(&x), show(&y))))
}

pub fn list(all: &[Segment], names: &[String]) -> Result<Vec<Item>, QErr> {
    let mut out = Vec::new();
    for s in all {
        let found = numbers(&s.text)?;
        if !found.is_empty() {
            out.push(Item { kind: "numbers", at: s.start, what: found.join(", ") });
        }
    }
    let joined: Vec<String> = all.iter().map(|s| units(&s.text).join(" ")).collect();
    for name in names {
        let exact = units(name).join(" ");
        let heard = joined.iter().any(|t| format!(" {t} ").contains(&format!(" {exact} ")));
        let mut close = false;
        for s in all {
            if let Some(said) = near(&s.text, name) {
                close = true;
                out.push(Item { kind: "names", at: s.start, what: format!("'{said}' for '{name}'?") });
            }
        }
        if !heard && !close {
            out.push(Item { kind: "never heard", at: 0.0, what: name.clone() });
        }
    }
    Ok(out)
}
