//! Japanese checks shared by `lint-text`, `mail-lint` and `report-lint` (WR-12). Patterns only, no morphological
//! analysis: every hit is a hint for the writer. The idea of the ら抜き and さ入れ checks comes from the textlint rules
//! no-dropping-the-ra and no-insert-dropping-sa (MIT); the patterns here are our own.

use qlib::err::QErr;
use qlib::re::{Re, StaticRe};
use qlib::{re_static, text};
use std::collections::BTreeMap;

re_static!(DESU, r"(?:です|ます|でした|ました|ません|ましょう|ください)。");
re_static!(DEARU, r"(?:である|であった|であろう|(?<!で)(?<!ま)した|(?<!ま)せん(?=。)|する|ない|いる|ある|れる|られる)。");
re_static!(HEADING, r"^#{1,6}\s");
re_static!(LIST_NUM, r"^\d+[.)]");

// JAK001. "担当者がさせていただく", "何かさせてください" are correct, so さ入れ needs a verb stem. "お元気になられる", "ご病気になられる" are plain honorific forms of 〜になる and stay out.
re_static!(DOUBLE_O, r"お(?!幸せ|年寄り|知り合い)[一-鿿]{1,2}[ぁ-ん]{0,2}[いきぎしちにびみりえけげせてねべめれ]になられ");
re_static!(
    DOUBLE_GO,
    r"ご(?!病気|一緒|立派|高齢|不幸|不自由|無事|満足|心配)(?:覧|[一-鿿]{2})になられ"
);
re_static!(DOUBLE_VERB, r"おっしゃられ|いらっしゃられ|召し上がられ|お召し上がりになられ");
re_static!(DOUBLE_VISIT, r"お伺いさせていただ|お伺いさせて頂");
re_static!(HUMBLE_FOR_READER, r"ご(?!案内|紹介)[一-鿿]{2,4}して(?:いただ|頂|ください|下さい)");
re_static!(EXTRA_SA, r"(?:(?![何誰皆])[一-鿿][わかさたなばまら]|やら|終わら|もらわ)させて(?:いただ|頂|もら|くださ|下さ)");
re_static!(
    DROPPED_RA,
    r"(?:見|来|出|寝|着|食べ|起き|考え|決め|受け|覚え|答え|始め|続け|変え|開け|調べ|信じ|感じ|借り|降り)れ(?:る|ない|なかった|ます|ません|た|て)"
);
/// (pattern, what is wrong). At most 15 patterns: a short list the writer can trust.
static KEIGO: [(&StaticRe, &str); 7] = [
    (&DOUBLE_O, "二重敬語: お〜になる + られる"),
    (&DOUBLE_GO, "二重敬語: ご〜になる + られる"),
    (&DOUBLE_VERB, "二重敬語: 尊敬の動詞 + られる"),
    (&DOUBLE_VISIT, "二重敬語: お伺いする + させていただく"),
    (&HUMBLE_FOR_READER, "ご〜する は自分の動作: ご〜いただく / ご〜ください"),
    (&EXTRA_SA, "さ入れ"),
    (&DROPPED_RA, "ら抜き"),
];

// JAW001
re_static!(HALF_KANA, "[\u{ff66}-\u{ff9f}]+");
re_static!(FULL_DIGIT, r"[０-９]+");
re_static!(HALF_DIGIT, r"[0-9]");
re_static!(FULL_LATIN, r"[Ａ-Ｚａ-ｚ]+");
re_static!(HALF_LATIN, r"[A-Za-z]");
// a pair with Japanese inside, or right after Japanese; the call `foo()を` is code
re_static!(HALF_PAREN_IN, r"\([^()]*[ぁ-ゖァ-ヺー一-鿿々〆][^()]*\)");
re_static!(HALF_PAREN_AFTER, r"[ぁ-ゖァ-ヺー一-鿿々〆]\([^()]+\)");
re_static!(LABEL, r"^\s*(?:[-*+・]\s*)?(?:#{1,6}\s+)?\([^()]{1,2}\)");
re_static!(LINK_TARGET, r"\]\([^)]*\)|https?://[^\s)>\]]+");

// JAW002
re_static!(FULL_COMMA, r"(?<=[ぁ-ゖァ-ヺー一-鿿々〆])，");
re_static!(FULL_STOP, r"(?<=[ぁ-ゖァ-ヺー一-鿿々〆])．");
re_static!(ZERO_WIDTH, "[\u{200b}\u{200c}\u{2060}\u{feff}]");
re_static!(CLOSE_LABEL, r"^\s*(?:[-*+・]\s*)?(?:#{1,6}\s+)?[0-9０-９A-Za-zＡ-Ｚａ-ｚァ-ヺ①-⑳]{1,3}）");
const PAIRS: [(char, char); 8] =
    [('「', '」'), ('『', '』'), ('（', '）'), ('【', '】'), ('〈', '〉'), ('《', '》'), ('〔', '〕'), ('［', '］')];

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &DESU, &DEARU, &HEADING, &LIST_NUM, &DOUBLE_O, &DOUBLE_GO, &DOUBLE_VERB, &DOUBLE_VISIT, &HUMBLE_FOR_READER,
        &EXTRA_SA, &DROPPED_RA, &HALF_KANA, &FULL_DIGIT, &HALF_DIGIT, &FULL_LATIN, &HALF_LATIN, &HALF_PAREN_IN,
        &HALF_PAREN_AFTER, &LABEL, &LINK_TARGET, &FULL_COMMA, &FULL_STOP, &ZERO_WIDTH, &CLOSE_LABEL,
    ]
}

fn re(s: &StaticRe) -> Result<&Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

/// How often the body sentences end in です・ます and in である, with the first line of each.
pub struct Style {
    pub desu: usize,
    pub dearu: usize,
    pub first_desu: usize,
    pub first_dearu: usize,
}

/// です・ます and である in one text: `Some` when each occurs at least twice. Headings, lists, tables and quotes
/// may use another style and do not count. Used by `report-lint` R06 and `lint-text` JAS001.
pub fn mixed_style(lines: &[(usize, String)]) -> Result<Option<Style>, QErr> {
    let (mut desu, mut dearu) = (Vec::new(), Vec::new());
    for (no, line) in lines {
        let s = text::strip(line);
        if s.is_empty()
            || re(&HEADING)?.match_start(s).is_some()
            || ["|", "-", "*", ">", "・"].iter().any(|p| s.starts_with(p))
            || re(&LIST_NUM)?.match_start(s).is_some()
        {
            continue;
        }
        desu.extend(std::iter::repeat_n(*no, re(&DESU)?.findall(s).len()));
        dearu.extend(std::iter::repeat_n(*no, re(&DEARU)?.findall(s).len()));
    }
    Ok(match (desu.first(), dearu.first()) {
        (Some(&a), Some(&b)) if desu.len() >= 2 && dearu.len() >= 2 => {
            Some(Style { desu: desu.len(), dearu: dearu.len(), first_desu: a, first_dearu: b })
        }
        _ => None,
    })
}

/// JAK001: (words found, what is wrong) for one line.
pub fn keigo(line: &str) -> Result<Vec<(String, &'static str)>, QErr> {
    let mut out: Vec<(usize, usize, String, &'static str)> = Vec::new();
    for (rx, why) in &KEIGO {
        for m in re(rx)?.find_iter(line) {
            if !out.iter().any(|o| o.0 < m.end() && m.start() < o.1) {
                out.push((m.start(), m.end(), m.as_str().to_owned(), why));
            }
        }
    }
    out.sort_by_key(|o| o.0);
    Ok(out.into_iter().map(|o| (o.2, o.3)).collect())
}

/// One slip of width or punctuation: first line, what was found, on how many lines.
pub struct Slip {
    pub line: usize,
    pub what: Kind,
    pub sample: String,
    pub lines: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    HalfKana,
    MixedDigits,
    MixedLatin,
    HalfParen,
    MixedComma,
    MixedStop,
    ZeroWidth,
    Unpaired,
}

fn note(found: &mut BTreeMap<Kind, Slip>, what: Kind, line: usize, sample: &str) {
    found
        .entry(what)
        .and_modify(|s| s.lines += 1)
        .or_insert_with(|| Slip { line, what, sample: sample.to_owned(), lines: 1 });
}

/// JAW001: half-width kana, both widths of digits or letters in one text, half-width brackets around Japanese.
pub fn widths(lines: &[(usize, String)]) -> Result<Vec<Slip>, QErr> {
    let mut found = BTreeMap::new();
    let bare: Vec<(usize, String)> = lines
        .iter()
        .map(|(no, l)| Ok((*no, re(&LINK_TARGET)?.sub_fn(l, 0, |_| "] ".to_owned()))))
        .collect::<Result<_, QErr>>()?;
    let any = |s: &'static StaticRe| -> Result<bool, QErr> {
        let r = re(s)?;
        Ok(bare.iter().any(|(_, l)| r.is_match(l)))
    };
    let (digits, latin) = (any(&HALF_DIGIT)?, any(&HALF_LATIN)?);
    for (no, line) in &bare {
        let mut look = |s: &'static StaticRe, what: Kind| -> Result<bool, QErr> {
            let m = re(s)?.search(line);
            if let Some(m) = &m {
                note(&mut found, what, *no, m.as_str());
            }
            Ok(m.is_some())
        };
        look(&HALF_KANA, Kind::HalfKana)?;
        if digits {
            look(&FULL_DIGIT, Kind::MixedDigits)?;
        }
        if latin {
            look(&FULL_LATIN, Kind::MixedLatin)?;
        }
        if re(&LABEL)?.match_start(line).is_none() && !look(&HALF_PAREN_IN, Kind::HalfParen)? {
            look(&HALF_PAREN_AFTER, Kind::HalfParen)?;
        }
    }
    Ok(found.into_values().collect())
}

/// JAW002: 、 with ，, 。 with ．, invisible characters, brackets without their pair (paragraph by paragraph).
pub fn punctuation(lines: &[(usize, String)]) -> Result<Vec<Slip>, QErr> {
    let mut found = BTreeMap::new();
    let (comma, stop) = (lines.iter().any(|l| l.1.contains('、')), lines.iter().any(|l| l.1.contains('。')));
    let mut open: Vec<(char, usize)> = Vec::new();
    let mut last = 0;
    for (no, line) in lines {
        let mut look = |s: &'static StaticRe, what: Kind| -> Result<(), QErr> {
            if let Some(m) = re(s)?.search(line) {
                let c = m.as_str().chars().next().unwrap_or(' ');
                let shown = if what == Kind::ZeroWidth { format!("U+{:04X}", u32::from(c)) } else { c.to_string() };
                note(&mut found, what, *no, &shown);
            }
            Ok(())
        };
        if comma {
            look(&FULL_COMMA, Kind::MixedComma)?;
        }
        if stop {
            look(&FULL_STOP, Kind::MixedStop)?;
        }
        look(&ZERO_WIDTH, Kind::ZeroWidth)?;

        if *no != last + 1 || text::strip(line).is_empty() {
            for (c, at) in open.drain(..) {
                note(&mut found, Kind::Unpaired, at, &c.to_string());
            }
        }
        last = *no;
        let skip = re(&CLOSE_LABEL)?.match_start(line).map_or(0, |m| m.end());
        for c in line.get(skip..).unwrap_or("").chars() {
            if PAIRS.iter().any(|p| p.0 == c) {
                open.push((c, *no));
            } else if let Some((left, _)) = PAIRS.iter().find(|p| p.1 == c) {
                // an unclosed bracket inside a closed pair is reported; the pair itself is fine
                if let Some(at) = open.iter().rposition(|o| o.0 == *left) {
                    for (c, at) in open.drain(at..).skip(1) {
                        note(&mut found, Kind::Unpaired, at, &c.to_string());
                    }
                } else {
                    note(&mut found, Kind::Unpaired, *no, &c.to_string());
                }
            }
        }
    }
    for (c, at) in open {
        note(&mut found, Kind::Unpaired, at, &c.to_string());
    }
    Ok(found.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
        assert!(KEIGO.len() <= 15, "a short list");
    }
}
