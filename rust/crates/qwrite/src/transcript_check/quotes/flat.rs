//! A text as one run of letters that two texts can be compared by: no case, punctuation, spacing or width (NFKC), but
//! whole words and whole numbers. A number keeps its value: 1.5 is not 15, 15 is not the end of 215.

use crate::transcript_check::checks::is_cjk;
use qlib::text;

/// Stands on both sides of a number in the run.
const EDGE: char = '\u{1}';

/// How exactly the numbers are compared.
#[derive(Clone, Copy, PartialEq)]
pub enum Numbers {
    /// 1.500 is not 1,500: one of them may be one and a half.
    Exact,
    /// Everything that may be the same amount is the same: 1.500, 1,500, 1 500, 1500; 09 and 9; 5 % and 5; 31.12 and
    /// 31/12.
    Loose,
}

#[derive(Clone)]
pub struct Token {
    /// Place in the run.
    pub from: usize,
    pub to: usize,
    /// As it is written.
    pub raw: String,
    pub number: bool,
    /// No word starts here: the 3 of Q3, the t of can't.
    glued: bool,
    /// A comma or a full stop stands before it.
    pause: bool,
}

#[derive(Default)]
pub struct Flat {
    pub run: String,
    pub tokens: Vec<Token>,
}

/// `1.234,5` as digits with one point; `None` when the marks are no part of a number (31.12.2026).
fn value(raw: &str, numbers: Numbers) -> Option<String> {
    let marks: Vec<char> = raw.chars().filter(|c| !c.is_ascii_digit()).collect();
    let parts: Vec<&str> = raw.split(['.', ',']).collect();
    let (first, last) = (*parts.first()?, *parts.last()?);
    let grouped = |p: &[&str]| p.iter().skip(1).all(|g| g.len() == 3) && (1..=3).contains(&first.len()) && !first.starts_with('0');
    let whole = parts.concat();
    let decimal = |whole: String, rest: &str| {
        let rest = if numbers == Numbers::Loose { rest.trim_end_matches('0') } else { rest };
        if rest.is_empty() { whole } else { format!("{whole}.{rest}") }
    };
    let out = match marks.as_slice() {
        [] => raw.to_owned(),
        // may be a thousand or a fraction
        [_] if grouped(&parts) => if numbers == Numbers::Loose { whole } else { raw.to_owned() },
        [_] => decimal(first.to_owned(), last),
        [a, rest @ ..] if rest.iter().all(|m| m == a) => {
            if !grouped(&parts) {
                return None;
            }
            whole
        }
        [a, middle @ .., z] if a != z && middle.iter().all(|m| m == a) => {
            let head = parts.get(..parts.len() - 1)?;
            if !grouped(head) {
                return None;
            }
            decimal(head.concat(), last)
        }
        _ => return None,
    };
    if numbers == Numbers::Loose {
        let short = out.trim_start_matches('0');
        return Some(if short.is_empty() || short.starts_with('.') { format!("0{short}") } else { short.to_owned() });
    }
    Some(out)
}

impl Flat {
    pub fn new(t: &str, numbers: Numbers) -> Flat {
        let mut out = Flat::default();
        out.push(t, numbers);
        out
    }

    fn add(&mut self, raw: String, own: &str, number: bool, glued: bool, pause: bool) {
        let from = self.run.len();
        self.run.push_str(own);
        self.tokens.push(Token { from, to: self.run.len(), raw, number, glued, pause });
    }

    pub fn push(&mut self, t: &str, numbers: Numbers) {
        const MONEY: &str = "%$€£¥₫";
        let c: Vec<char> = text::casefold(&text::nfkc(t)).chars().collect();
        let at = |i: usize| c.get(i).copied().unwrap_or(' ');
        let before = |i: usize| i.checked_sub(1).map_or(' ', at);
        let (mut i, mut pause) = (0, false);
        while i < c.len() {
            let x = at(i);
            let glued = i > 0 && before(i).is_alphanumeric() && !is_cjk(before(i)) && !is_cjk(x)
                || "'’ʼ".contains(before(i)) && i > 1 && at(i - 2).is_alphabetic() && x.is_alphabetic();
            let from = i;
            if x.is_ascii_digit() {
                while at(i).is_ascii_digit() || ".,".contains(at(i)) && at(i + 1).is_ascii_digit() {
                    i += 1;
                }
                // 1 500
                while numbers == Numbers::Loose
                    && at(i) == ' '
                    && (1..=3).all(|k| at(i + k).is_ascii_digit())
                    && !at(i + 4).is_ascii_digit()
                    && !".,".contains(at(i + 4))
                    && c.get(from..i).is_some_and(|d| d.iter().rev().take_while(|x| x.is_ascii_digit()).count() <= 3)
                {
                    i += 4;
                }
                let mut raw: String = c.get(from..i).unwrap_or(&[]).iter().filter(|x| **x != ' ').collect();
                let left = |k: usize| from.checked_sub(k).map_or(' ', at);
                if left(1) == '.' && !(left(2).is_alphanumeric() || left(2) == '.') {
                    raw = format!("0.{raw}");
                }
                let Some(value) = value(&raw, numbers) else {
                    // a date or a version: each part for itself
                    for (k, part) in raw.split(['.', ',']).enumerate() {
                        let own = if numbers == Numbers::Loose { part.trim_start_matches('0') } else { part };
                        self.add(part.to_owned(), &format!("{EDGE}{own}{EDGE}"), true, glued || k > 0, pause);
                    }
                    pause = false;
                    continue;
                };
                let minus = "-−".contains(left(1)) && !(left(2).is_alphanumeric() || left(2) == ')' || "-−".contains(left(2)));
                let mark = [left(1), if left(1) == ' ' { left(2) } else { ' ' }, at(i), if at(i) == ' ' { at(i + 1) } else { ' ' }]
                    .into_iter()
                    .find(|m| MONEY.contains(*m));
                let sign = if minus { "-" } else { "" };
                let mark = mark.map(String::from).unwrap_or_default();
                if let Some((whole, rest)) = value.split_once('.').filter(|_| numbers == Numbers::Loose) {
                    // 31.12 may be the 31/12 of the other text
                    self.add(format!("{sign}{raw}{mark}"), &format!("{EDGE}{whole}{EDGE}"), true, glued, pause);
                    self.add(String::new(), &format!("{EDGE}{rest}{EDGE}"), true, true, false);
                    pause = false;
                    continue;
                }
                let own = if numbers == Numbers::Exact { format!("{EDGE}{sign}{value}{mark}{EDGE}") } else { format!("{EDGE}{value}{EDGE}") };
                self.add(format!("{sign}{raw}{mark}"), &own, true, glued, pause);
                pause = false;
            } else if x.is_alphanumeric() {
                i += 1;
                if !is_cjk(x) {
                    while at(i).is_alphanumeric() && !at(i).is_ascii_digit() && !is_cjk(at(i)) || text::combining(at(i)) != 0 {
                        i += 1;
                    }
                }
                let own: String = c.get(from..i).unwrap_or(&[]).iter().filter(|x| x.is_alphanumeric()).collect();
                self.add(own.clone(), &own, false, glued, pause);
                pause = false;
            } else {
                pause |= ".,;:!?、。…".contains(x);
                i += 1;
            }
        }
        // what comes next is a new line
        if let Some(last) = self.tokens.last_mut().filter(|_| pause) {
            last.raw.push('.');
        }
    }

    /// Tokens from `first` on that say `want`: the index after the last one.
    fn says(&self, first: usize, want: &str) -> Option<usize> {
        let t = self.tokens.get(first).filter(|t| !t.glued)?;
        let end = t.from + want.len();
        if !self.run.get(t.from..)?.starts_with(want) {
            return None;
        }
        let last = first + self.tokens.get(first..)?.partition_point(|t| t.to < end);
        let whole = self.tokens.get(last)?.to == end && !self.tokens.get(last + 1).is_some_and(|n| n.glued);
        whole.then_some(last + 1)
    }

    /// Every place where the parts stand one after the other: for each part its first token and the one after its last.
    pub fn places(&self, parts: &[Flat]) -> Vec<Vec<(usize, usize)>> {
        let Some((first, rest)) = parts.split_first() else { return Vec::new() };
        let mut out = Vec::new();
        for i in 0..self.tokens.len() {
            let Some(end) = self.says(i, &first.run) else { continue };
            let mut place = vec![(i, end)];
            let mut from = end;
            for p in rest {
                let Some((a, b)) = (from..self.tokens.len()).find_map(|k| Some((k, self.says(k, &p.run)?))) else { return out };
                place.push((a, b));
                from = b;
            }
            out.push(place);
            if out.len() == 200 {
                break;
            }
        }
        out
    }

    /// Is a number that is written in words (hai mươi | lăm triệu, 十 | 五件) cut before token `k`?
    pub fn cuts(&self, k: usize) -> bool {
        let Some(before) = k.checked_sub(1).and_then(|b| self.tokens.get(b)) else { return false };
        self.tokens.get(k).is_some_and(|t| !t.pause && !before.raw.ends_with('.') && one_number(before, t))
    }
}

/// Do two words side by side say one number?
fn one_number(a: &Token, b: &Token) -> bool {
    const DIGITS: &str = "〇一二三四五六七八九十百千万億兆";
    const SCALE: [&str; 17] = [
        "mươi", "trăm", "nghìn", "ngàn", "triệu", "tỷ", "tỉ", "rưỡi", "mốt", "lăm", "hundred", "thousand", "million", "billion",
        "trillion", "percent", "k",
    ];
    const UNIT: [&str; 19] = [
        "một", "hai", "ba", "bốn", "tư", "sáu", "bảy", "bẩy", "tám", "chín", "two", "three", "four", "five", "six", "seven",
        "eight", "nine", "one",
    ];
    const TENS: [&str; 10] = ["mười", "ten", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let kanji = |t: &Token| t.raw.chars().all(|c| DIGITS.contains(c));
    let (x, y) = (a.raw.as_str(), b.raw.as_str());
    let (unit, tens) = (UNIT.contains(&x) || x == "năm", TENS.contains(&x));
    if b.number {
        return false;
    }
    if kanji(b) {
        return !a.number && kanji(a) || a.number && "十百千万億兆".contains(y);
    }
    if SCALE.contains(&y) {
        return a.number || unit || tens || SCALE.contains(&x);
    }
    (tens && x != "ten" || SCALE.contains(&x) && !["rưỡi", "mốt", "lăm", "percent", "k"].contains(&x)) && (UNIT.contains(&y) || TENS.contains(&y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_their_value() {
        for (a, b, exact, loose) in [
            ("1.5", "15", false, false),
            ("1,5", "1.5", true, true),
            ("1.500", "1,500", false, true),
            ("1500", "1,500", false, true),
            ("1 500", "1.500", false, true),
            ("1.500.000", "1,500,000", true, true),
            ("1500000", "1.500.000", true, true),
            ("1.234,5", "1,234.5", true, true),
            ("1.234,5", "12345", false, false),
            ("09", "9", false, true),
            ("2.50", "2.5", false, true),
            ("0,125", "125", false, false),
            ("0.125", "0,125", true, true),
            (".5", "0.5", true, true),
            (".5", "5", false, false),
            ("5%", "5 %", true, true),
            ("5%", "5", false, true),
            ("100 $", "$100", true, true),
            ("100 $", "100 €", false, true),
            ("-5", "5", false, true),
            ("31.12.2026", "31/12/2026", true, true),
            ("31/12", "3112", false, false),
            ("31.12", "31/12", false, true),
            ("31.12", "3112", false, false),
            ("14:00", "1400", false, false),
            ("２０件", "20件", true, true),
            ("1.2.3", "123", false, false),
            ("1.2.3", "1.23", false, false),
            ("Q3", "Q 3", true, true),
            ("Q3", "Q31", false, false),
        ] {
            let same = |n| Flat::new(a, n).run == Flat::new(b, n).run;
            assert_eq!((same(Numbers::Exact), same(Numbers::Loose)), (exact, loose), "{a} / {b}");
        }
    }

    #[test]
    fn a_number_in_words_is_one() {
        let cut = |a: &str, b: &str| {
            let k = Flat::new(a, Numbers::Exact).tokens.len();
            Flat::new(&format!("{a} {b}"), Numbers::Exact).cuts(k)
        };
        for (a, b) in [("hai mươi", "lăm triệu"), ("ba mươi", "hai triệu"), ("mười", "hai lỗi"), ("15", "triệu đồng"), ("二十", "五件"), ("3", "万円"), ("twenty", "five cases"), ("five", "hundred")] {
            assert!(cut(a, b), "{a} | {b}");
        }
        for (a, b) in [("mười", "năm qua chúng ta"), ("kho có", "hai lỗi"), ("trang 14", "20 người"), ("có 15,", "hai trong số đó"), ("第", "一回"), ("trong tháng ba", "chúng ta"), ("we have", "five cases")] {
            assert!(!cut(a, b), "{a} | {b}");
        }
    }
}
