//! Where a long name breaks: at a space, before an opening bracket, after a middle dot or between scripts, and inside
//! a word only when nothing else fits.

use crate::diagram::text_w;
use qlib::text;

/// Characters that may not begin a line.
const NO_LINE_START: &str = "、。，．・：；？！）」』】〉》〕］｝〜ー々ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ";
const OPENING: &str = "（「『【〈《〔［｛";
const CLOSING: &str = "）」』】〉》〕］｝、。，；！？";
/// Hiragana that mostly ends a phrase.
const PARTICLES: &str = "のにをはがとでやへも";

/// One more line costs as much as this.
const LINE: f64 = 100.0;
/// One or two characters alone on a line.
const LONELY: f64 = 80.0;

#[derive(PartialEq, Clone, Copy)]
enum Script {
    Kanji,
    Hiragana,
    Katakana,
    Narrow,
}

fn script(c: char) -> Script {
    match c {
        '\u{3041}'..='\u{309f}' => Script::Hiragana,
        '\u{30a0}'..='\u{30ff}' => Script::Katakana,
        _ if text::east_asian_wide(c) => Script::Kanji,
        _ => Script::Narrow,
    }
}

/// How bad a break between `a` and `b` is; `None` = never there.
fn break_cost(a: char, b: char) -> Option<f64> {
    if NO_LINE_START.contains(b) || OPENING.contains(a) || text::is_space(b) || text::combining(b) != 0 {
        return None;
    }
    if text::is_space(a) || OPENING.contains(b) || CLOSING.contains(a) {
        return Some(0.0);
    }
    if "・：／".contains(a) {
        return Some(15.0);
    }
    use Script::*;
    Some(match (script(a), script(b)) {
        // inside a word that is wider than the line; after a joint if there is one
        (Narrow, Narrow) => if "-_/.".contains(a) { 300.0 } else { 500.0 },
        // a number and its counter
        (Narrow, _) if a.is_ascii_digit() => 90.0,
        (Narrow, _) | (_, Narrow) => 10.0,
        (Kanji, Kanji) => 60.0,
        (Katakana, Katakana) => 120.0,
        (_, Hiragana) => 90.0,
        (Hiragana, _) if "おご".contains(a) => 90.0,
        (Hiragana, _) if PARTICLES.contains(a) => 10.0,
        (Hiragana, _) => 50.0,
        (Kanji, Katakana) | (Katakana, Kanji) => 10.0,
    })
}

/// Lines of `s` no wider than `width` mm. Text that fits stays exactly as it is.
pub(super) fn wrap_mm(s: &str, size: f64, width: f64) -> Vec<String> {
    if text_w(s, size) <= width {
        return vec![s.to_owned()];
    }
    let cs: Vec<char> = text::rstrip(s).chars().collect();
    let n = cs.len();
    // the cheapest way to write the characters from `i` on: its cost and where the first line ends
    let mut best: Vec<(f64, usize)> = vec![(0.0, n); n + 1];
    for i in (0..n).rev() {
        let mut found = (f64::INFINITY, n);
        let (mut w, mut used, mut count) = (0.0, 0.0, 0);
        for j in i + 1..=n {
            let Some(c) = cs.get(j - 1) else { break };
            w += text_w(&c.to_string(), size);
            if !text::is_space(*c) {
                used = w;
                count += 1;
            }
            // a line holds one character at least
            if used > width && count > 1 {
                break;
            }
            let end = match cs.get(j) {
                None => 0.0,
                Some(next) => match break_cost(*c, *next) {
                    // the last resort: the line is full and has no other place
                    None if found.0.is_infinite() && !text::is_space(*next) => 900.0,
                    None => continue,
                    Some(cost) => cost,
                },
            };
            // like the setting of a paragraph: the last line may be short, the others are about as long
            let slack = if j == n { 0.0 } else { ((width - used) / width).powi(2) * 20.0 };
            let lonely = if count <= 2 { LONELY } else { 0.0 };
            let cost = LINE + end + slack + lonely + best.get(j).map_or(0.0, |b| b.0);
            if cost < found.0 {
                found = (cost, j);
            }
        }
        if let Some(b) = best.get_mut(i) {
            *b = found;
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let j = best.get(i).map_or(n, |b| b.1).max(i + 1);
        let line: String = cs.get(i..j).unwrap_or_default().iter().collect();
        out.push(text::rstrip(&line).to_owned());
        i = j;
    }
    out
}

/// `wrap_mm` with lines of about the same length: the narrowest setting that keeps their number and their breaks good.
pub(crate) fn wrap_name(s: &str, size: f64, width: f64) -> Vec<String> {
    let mut lines = wrap_mm(s, size, width);
    if lines.len() < 2 {
        return lines;
    }
    let bad = |l: &[String]| {
        let ends = l.iter().zip(l.iter().skip(1)).filter_map(|(a, b)| Some((a.chars().last()?, b.chars().next()?)));
        ends.map(|(a, b)| if s.contains(&format!("{a} {b}")) { 0.0 } else { break_cost(a, b).unwrap_or(900.0) }).sum::<f64>()
    };
    let most = bad(&lines);
    let mut narrow = width - size;
    while narrow > width * 0.4 {
        let next = wrap_mm(s, size, narrow);
        if next.len() > lines.len() || bad(&next) > most {
            break;
        }
        lines = next;
        narrow -= size;
    }
    lines
}

/// The parts of a note, joined with a middle dot, on lines no wider than `width` mm. No line begins or ends with the dot.
pub(super) fn wrap_note(note: &str, size: f64, width: f64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in note.split(" · ").filter(|s| !s.is_empty()) {
        if let Some(last) = out.last_mut() {
            let joined = format!("{last} · {part}");
            if text_w(&joined, size) <= width {
                *last = joined;
                continue;
            }
        }
        out.extend(wrap_mm(part, size, width));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_wraps() {
        assert_eq!(wrap_mm("short  text ", 3.0, 100.0), ["short  text "]);
        assert_eq!(wrap_mm("alpha beta gamma", 3.0, 18.0), ["alpha beta", "gamma"]);
        // no line begins with the long vowel mark or a small kana
        let lines = wrap_mm("外部インターフェース設計書", 3.0, 16.0);
        assert_eq!(lines.concat(), "外部インターフェース設計書");
        assert!(lines.len() > 1 && lines.iter().all(|l| !l.starts_with(['ー', 'ェ'])), "{lines:?}");
        // one long word
        let word = wrap_mm("a_very_long_column_name_without_spaces", 3.0, 20.0);
        assert!(word.len() > 1 && word.iter().all(|l| text_w(l, 3.0) <= 20.0), "{word:?}");
        // a line too narrow for anything still ends
        assert_eq!(wrap_mm("ab", 3.0, 0.1), ["a", "b"]);
    }

    #[test]
    fn names_break_between_words() {
        for (name, width, want) in [
            ("オンライン問い合わせ窓口（チャット）", 50.0, ["オンライン問い合わせ窓口", "（チャット）"]),
            ("法人契約サポートデスク（年間保守契約）", 50.0, ["法人契約サポートデスク", "（年間保守契約）"]),
            ("東日本お客様相談センター 第一受付グループ", 50.0, ["東日本お客様相談センター", "第一受付グループ"]),
            ("請求・お支払いに関するお問い合わせ窓口", 50.0, ["請求・お支払いに", "関するお問い合わせ窓口"]),
            ("Thời gian xử lý khiếu nại của khách", 40.0, ["Thời gian xử lý khiếu nại", "của khách"]),
        ] {
            assert_eq!(wrap_mm(name, 3.2, width), want);
        }
    }

    #[test]
    fn the_lines_of_a_name_are_about_equal() {
        let vi = "Đối chiếu thông tin với cơ quan cấp phép địa phương";
        assert_eq!(wrap_mm(vi, 3.2, 70.0).last().map(String::as_str), Some("phương"));
        let lines = wrap_name(vi, 3.2, 70.0);
        assert!(lines.len() == 2 && lines.iter().all(|l| l.split(' ').count() > 3), "{lines:?}");
        assert_eq!(wrap_name("オンライン問い合わせ窓口（メール・フォーム）", 3.2, 66.0), ["オンライン問い合わせ窓口", "（メール・フォーム）"]);
        assert_eq!(wrap_name("Billing", 3.2, 60.0), ["Billing"]);
    }

    #[test]
    fn no_line_of_one_or_two_characters() {
        for width in [26.0, 32.0, 38.0, 44.0, 50.0, 56.0] {
            for name in ["外国語対応デスク（英語・ベトナム語・中国語）", "会員情報の変更・退会手続き窓口", "店舗スタッフ向け社内ヘルプデスク"] {
                let lines = wrap_mm(name, 3.2, width);
                assert!(lines.iter().all(|l| l.chars().count() > 2 && text_w(l, 3.2) <= width), "{width} {lines:?}");
            }
        }
    }

    #[test]
    fn a_note_has_no_dot_at_the_end_of_a_line() {
        assert!(wrap_note("", 3.0, 100.0).is_empty(), "no note, no empty line under the chart");
        assert_eq!(wrap_note("Source: a.csv · columns: b", 3.0, 100.0), ["Source: a.csv · columns: b"]);
        assert_eq!(wrap_note("Source: a.csv · columns: b", 3.0, 24.0), ["Source: a.csv", "columns: b"]);
    }
}
