//! The checks of one transcript. FAIL only for what no recording can produce; every limit that a person may
//! overrule is a CHECK.

use super::media::Sound;
use super::read::{Segment, Transcript, Turn};
use super::{re, stamp};
use qlib::err::QErr;
use qlib::re::flags::I;
use qlib::{re_static, text};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Words or characters of one repeated phrase.
const MAX_PERIOD: usize = 40;
/// A hole between two texts that is named without a recording to compare with.
const HOLE: f64 = 30.0;
/// Seconds of sound without text.
const UNHEARD: f64 = 3.0;

re_static!(
    CLOSING,
    r"ご視聴(?:いただき)?.{0,4}ありがとうございま|チャンネル登録(?:を|お願い|よろしく)|高評価.{0,6}お願い|字幕.{0,6}(?:制作|作成|提供)|thank(?:s| you)(?: so much| very much)? for watching|(?:please |don't forget to )(?:like and )?subscribe|subtitles? by|transcription by|amara\.org|(?:đăng ký|subscribe|ủng hộ)(?: cho)? kênh|cảm ơn (?:các bạn|quý vị)(?: và các bạn)? đã (?:theo dõi|xem|lắng nghe)|hẹn gặp lại (?:các bạn|quý vị).{0,20}video|không bỏ lỡ những video",
    I
);
re_static!(LOST, r"Return an empty result|Caught exception", I);
re_static!(CUT, r"stopped at the token limit \(\d+ tokens for (\d+(?:\.\d+)?) s");
// UTF-8 that a Windows program read as an old one-byte code page
re_static!(
    GARBLED,
    concat!(
        "\u{FFFD}|(?:á[º»]|ã[\u{80}-\u{83}‚ƒ])[\u{80}-\u{BF}€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ]|Æ[°¡]|Ä[‘\u{91}]|ß║|ß╗|πü|πé|πâ",
        "|Ã[\u{80}-\u{9F}¡-ª¬-¶¸-º¼-¾€ƒ†‡ˆ‰Š‹ŒŽ˜™š›œžŸ]",
        // ĐÃ”, NGÃ…: a capital Ã may stand before a mark; inside a word, or at the start of one, it is a broken Ô, Ó, Ò
        "|(?<![^\\W\\d_])Ã[‘’“”](?=[^\\W\\d_])|(?<=[A-ZĐ])Ã[‘’“”](?=[A-ZĐ])"
    )
);
// «cá», «má»”: a quotation of one's own, which ends in the same two characters
re_static!(QUOTED, r"(?<![^\s(\[“\x22'])«[^«»]*»");

pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&CLOSING, &LOST, &CUT, &GARBLED, &QUOTED]
}

pub struct Finding {
    pub level: &'static str,
    pub code: &'static str,
    /// Seconds into the recording; `None` = the whole file.
    pub at: Option<f64>,
    pub message: String,
}

pub struct Scope<'a> {
    pub langs: &'a [String],
    pub speakers: Option<usize>,
    pub sound: Option<&'a Sound>,
    /// Length of the recording in seconds.
    pub length: Option<f64>,
    pub log: Option<&'a str>,
    /// Two voices in one segment (start, first, second).
    pub mixed: &'a [(f64, String, String)],
    /// Labels were replaced by names.
    pub named: bool,
}

/// ISO 639-1, and what people write for the languages of this command.
pub fn language(code: &str) -> Option<String> {
    const CODES: &str = " aa ab ae af ak am an ar as av ay az ba be bg bh bi bm bn bo br bs ca ce ch co cr cs cu cv cy da de dv dz ee el en eo es et eu fa ff fi fj fo fr fy ga gd gl gn gu gv ha he hi ho hr ht hu hy hz ia id ie ig ii ik io is it iu ja jv ka kg ki kj kk kl km kn ko kr ks ku kv kw ky la lb lg li ln lo lt lu lv mg mh mi mk ml mn mr ms mt my na nb nd ne ng nl nn no nr nv ny oc oj om or os pa pi pl ps pt qu rm rn ro ru rw sa sc sd se sg si sk sl sm sn so sq sr ss st su sv sw ta te tg th ti tk tl tn to tr ts tt tw ty ug uk ur uz ve vi vo wa wo xh yi yo za zh zu yue fil ";
    let code = match code {
        "vn" | "vie" => "vi",
        "jp" | "jpn" => "ja",
        "eng" | "us" | "gb" => "en",
        "kor" => "ko",
        "cn" | "chi" | "zho" => "zh",
        _ => code,
    };
    (!code.is_empty() && CODES.contains(&format!(" {code} "))).then(|| code.to_owned())
}

pub fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '々' | '〆')
}

/// Words, and each Japanese character on its own; no punctuation, one form for all widths and cases.
pub fn units(t: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    for c in text::casefold(&text::nfkc(t)).chars() {
        if c.is_alphanumeric() && !is_cjk(c) {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        if is_cjk(c) && c != '・' {
            out.push(c.to_string());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

pub fn quote(s: &str) -> String {
    if text::len(s) > 60 { format!("{}…", text::slice(s, 0, Some(60))) } else { s.to_owned() }
}

/// How long the text takes at the fastest pace a person keeps up: 7 Vietnamese syllables, 5 English words or
/// 12 Japanese characters a second.
fn least_time(words: &[String], vietnamese: bool) -> f64 {
    let per_word = if vietnamese { 1.0 / 7.0 } else { 1.0 / 5.0 };
    words.iter().map(|w| if w.chars().all(is_cjk) { 1.0 / 12.0 } else { per_word }).sum()
}

/// The longest a text may take: a second for a word, half of that for a Japanese character.
pub fn slow_time(t: &str) -> f64 {
    units(t).iter().map(|w| if w.chars().all(is_cjk) { 0.5 } else { 1.0 }).sum()
}

fn has_vietnamese(t: &str) -> bool {
    text::nfc(t).to_lowercase().chars().any(|c| "ăđơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹ".contains(c))
}

/// The languages a text is surely written in: letters or words that only one of the three has.
pub fn languages(t: &str) -> Vec<&'static str> {
    // none of these is a word of Vietnamese
    const ENGLISH: [&str; 20] = [
        "the", "is", "this", "and", "of", "from", "will", "we", "are", "you", "have", "with", "that", "was", "were", "they", "not",
        "been", "would", "should",
    ];
    // "the end of the month report" is a borrowed phrase; a sentence has one of these
    const CLAUSE: [&str; 13] =
        ["is", "will", "we", "are", "you", "have", "was", "were", "they", "not", "been", "would", "should"];
    let words = units(t);
    let kana = t.chars().filter(|c| ('\u{3041}'..='\u{30FF}').contains(c)).count();
    let mut english: Vec<&str> = words.iter().map(String::as_str).filter(|w| ENGLISH.contains(w)).collect();
    english.sort_unstable();
    english.dedup();
    // a capital letter: a name, which can stand in any language
    let small = |w: &&str| w.chars().next().is_some_and(char::is_lowercase);
    let vietnamese = text::split_ws(t).into_iter().filter(|w| small(w) && has_vietnamese(w)).count();
    [("vi", vietnamese >= 2), ("ja", kana >= 3), ("en", english.len() >= 2 && english.iter().any(|w| CLAUSE.contains(w)))].into_iter().filter(|x| x.1).map(|x| x.0).collect()
}

struct Out(Vec<Finding>);

impl Out {
    fn add(&mut self, level: &'static str, code: &'static str, at: Option<f64>, message: String) {
        self.0.push(Finding { level, code, at, message });
    }
}

/// Laughter, a filler, a yes or a no.
fn is_call(word: &str) -> bool {
    const CALLS: [&str; 47] = [
        "ha", "hah", "haha", "hahaha", "hi", "hihi", "he", "hehe", "ho", "hoho", "há", "hề", "hì", "hê", "hí", "hờ", "ah", "à", "á",
        "a", "ừ", "ờ", "ơ", "ư", "ừm", "uh", "um", "hm", "hmm", "mm", "la", "na", "no", "yes", "yeah", "ok", "okay", "vâng", "dạ",
        "không", "はい", "いい", "うん", "ええ", "いえ", "どうも", "どう",
    ];
    CALLS.contains(&word) || !word.is_empty() && word.chars().all(|c| "はハあアうウえエへヘほホふフひヒわワんンっッー笑wｗ".contains(c))
}

/// A phrase that comes again and again without a break, inside one segment or over several.
fn loops(all: &[Segment], out: &mut Out) {
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut stream: Vec<(usize, usize)> = Vec::new(); // (word, segment)
    let mut names: Vec<String> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        for u in units(&s.text) {
            let id = *ids.entry(u.clone()).or_insert_with(|| {
                names.push(u);
                names.len() - 1
            });
            stream.push((id, i));
        }
    }
    let word = |k: usize| stream.get(k).map(|w| w.0);
    let name = |k: usize| word(k).and_then(|id| names.get(id)).map_or("", String::as_str);
    let mut taken = 0; // the stream up to here is part of a loop that was found
    let mut found: Vec<(usize, usize, usize)> = Vec::new(); // start, period, repeats
    for period in 1..=MAX_PERIOD.min(stream.len() / 3) {
        let mut run = 0;
        for k in 0..stream.len() {
            if word(k + period).is_some() && word(k) == word(k + period) {
                run += 1;
                continue;
            }
            let (start, total, times) = (k - run, run + period, run / period + 1);
            run = 0;
            let wide = (start..start + total).filter(|x| name(*x).chars().all(is_cjk)).count() * 2 > total;
            if times >= 3 && total >= if wide { 24 } else { 12 } {
                let known = found.iter().any(|(s, p, t)| start < s + p * t && *s < start + total);
                if !known {
                    found.push((start, period, times));
                }
            }
        }
    }
    found.sort_unstable();
    for (start, period, times) in found {
        if start < taken {
            continue;
        }
        taken = start + period * times;
        let phrase: Vec<&str> = (start..start + period).map(name).collect();
        let sep = if phrase.iter().all(|w| w.chars().all(is_cjk)) { "" } else { " " };
        let at = stream.get(start).and_then(|w| all.get(w.1)).map(|s| s.start);
        // people laugh, and say yes, as often as they like
        let level = if times >= 5 && !phrase.iter().all(|w| is_call(w)) && !is_call(&phrase.concat()) { "FAIL" } else { "CHECK" };
        out.add(level, "TC01", at, format!("{times} times in a row: '{}'", quote(&phrase.join(sep))));
    }
}

/// Text where nothing can be heard, sound without text, holes, an early end.
fn sound(t: &Transcript, scope: &Scope, out: &mut Out) {
    if let Some(sound) = scope.sound {
        for s in &t.segments {
            let Some(end) = s.end.filter(|e| *e - s.start >= 0.5) else { continue };
            if sound.silent(s.start, end) {
                out.add("FAIL", "TC02", Some(s.start), format!("text over silence: '{}'", quote(&s.text)));
            } else if end - s.start >= 1.0 && sound.heard(s.start, end) < 0.1 * (end - s.start) {
                out.add("CHECK", "TC02", Some(s.start), format!("almost nothing to hear under: '{}'", quote(&s.text)));
            }
        }
    }
    // the parts without a segment
    let mut spans: Vec<(f64, f64)> = Vec::new();
    for (i, s) in t.segments.iter().enumerate() {
        let next = t.segments.get(i + 1).map(|n| n.start);
        spans.push((s.start, s.end.or(next).unwrap_or(s.start).max(s.start)));
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let timed = t.segments.iter().any(|s| s.end.is_some());
    if !timed {
        // only start times: a text takes at most a second a word, and what is left up to the next one is a hole
        let next = t.segments.iter().skip(1).map(|s| s.start).chain([scope.length.unwrap_or(0.0)]);
        spans = t.segments.iter().zip(next).map(|(s, n)| (s.start, (s.start + slow_time(&s.text)).min(n.max(s.start)))).collect();
    }
    let mut at = 0.0;
    let mut holes: Vec<(f64, f64)> = Vec::new();
    for (start, end) in spans {
        if start > at {
            holes.push((at, start));
        }
        at = f64::max(at, end);
    }
    if let Some(length) = scope.length.filter(|l| *l > at) {
        holes.push((at, length));
    }
    for turn in t.silent.iter().filter(|x| x.end - x.start >= 1.0) {
        let what = format!("no text for a turn of {:.0} s by {}", turn.end - turn.start, turn.speaker);
        out.add("CHECK", "TC04", Some(turn.start), what);
    }
    // a turn without text is said once
    holes.retain(|(from, to)| !t.silent.iter().any(|x| x.end - x.start >= 1.0 && x.start < *to && *from < x.end));
    for (from, to) in holes {
        let place = format!("{} to {}", stamp(from), stamp(to));
        match scope.sound {
            Some(sound) => {
                // the breath before and after a sentence belongs to it
                let heard = sound.heard(from + 0.3, to - 0.3);
                if heard >= UNHEARD && (timed || to - from >= HOLE) {
                    out.add("CHECK", "TC04", Some(from), format!("{heard:.0} s of sound without text, {place}"));
                }
            }
            None if to - from >= HOLE => {
                out.add("CHECK", "TC04", Some(from), format!("no text for {:.0} s, {place}: a pause, music, or lost", to - from));
            }
            None => {}
        }
    }
}

/// Words against the clock. The slow side is measured against the file itself: a segment with less than half of the
/// usual text a second has lost words, often those of a second language or a second voice.
fn pace(t: &Transcript, scope: &Scope, out: &mut Out) {
    let vi_file = t.segments.iter().filter(|s| has_vietnamese(&s.text)).count() * 3 >= t.segments.len();
    let need = |s: &Segment| {
        let words = units(&s.text);
        let least = least_time(&words, has_vietnamese(&s.text) || vi_file && !s.text.chars().any(is_cjk));
        (words.len(), least)
    };
    // seconds of voice, or of the segment when there is no recording to measure
    let voice = |s: &Segment, end: f64| scope.sound.map_or(end - s.start, |x| x.heard(s.start, end));
    let mut usual: Vec<f64> = Vec::new();
    for s in &t.segments {
        if let Some(v) = s.end.map(|e| voice(s, e)).filter(|v| *v >= 2.0) {
            usual.push(need(s).1 / v);
        }
    }
    usual.sort_by(f64::total_cmp);
    let usual = usual.get(usual.len() / 2).copied().filter(|_| usual.len() >= 8);
    for (i, s) in t.segments.iter().enumerate() {
        // whole-second start times: the pace is known to a second only
        let next = || t.segments.get(i + 1).map(|n| n.start + 1.0);
        let Some(end) = s.end.or_else(next) else { continue };
        let length = end - s.start;
        let (n, least) = need(s);
        if length <= 0.0 || n == 0 {
            continue;
        }
        if n >= 6 && least > length {
            let level = if least > 2.5 * length && n >= 12 { "FAIL" } else { "CHECK" };
            let what = format!("{n} words or characters in {length:.1} s, faster than speech: '{}'", quote(&s.text));
            out.add(level, "TC05", Some(s.start), what);
        } else if s.end.is_some() {
            let v = voice(s, end);
            let few = if scope.sound.is_some() { 4.0 } else { 10.0 };
            if v >= few && (least < 0.12 * v || usual.is_some_and(|u| least / v < 0.55 * u)) {
                let what = format!("only {n} words or characters for {v:.0} s of voice, words may be lost: '{}'", quote(&s.text));
                out.add("CHECK", "TC05", Some(s.start), what);
            }
        }
    }
}

fn trust(all: &[Segment], out: &mut Out) {
    for s in all {
        let t = s.trust;
        let mut why = Vec::new();
        if let Some(p) = t.p.filter(|p| *p < 0.5) {
            why.push(format!("mean probability {p:.2}"));
        }
        if let Some(x) = t.logprob.filter(|x| *x < -1.0) {
            why.push(format!("avg_logprob {x:.2}"));
        }
        if let Some(x) = t.no_speech.filter(|x| *x > 0.6) {
            why.push(format!("no_speech_prob {x:.2}"));
        }
        if let Some(x) = t.compression.filter(|x| *x > 2.4) {
            why.push(format!("compression_ratio {x:.1}"));
        }
        if !why.is_empty() {
            out.add("CHECK", "TC06", Some(s.start), format!("{}: '{}'", why.join(", "), quote(&s.text)));
        }
    }
}

fn times(t: &Transcript, scope: &Scope, out: &mut Out) {
    let mut before: Option<&Segment> = None;
    for s in &t.segments {
        if let Some(end) = s.end.filter(|e| *e < s.start) {
            out.add("FAIL", "TC07", Some(s.start), format!("ends before it starts ({})", stamp(end)));
        }
        if let Some(b) = before {
            let overlap = b.end.map_or(0.0, |e| e - s.start);
            if s.start < b.start - 0.5 {
                out.add("FAIL", "TC07", Some(s.start), format!("stands after {}: times go back", stamp(b.start)));
            } else if overlap > 1.0 && (s.speaker.is_none() || s.speaker == b.speaker) {
                out.add("CHECK", "TC07", Some(s.start), format!("overlaps the segment before it by {overlap:.1} s"));
            }
        }
        before = Some(s);
    }
    for (segment, level) in [(true, "FAIL"), (false, "CHECK")] {
        let texts: Vec<String> = t.lost.iter().filter(|l| l.segment == segment).map(|l| format!("'{}'", quote(&l.text))).collect();
        if texts.is_empty() {
            continue;
        }
        let more = texts.len().saturating_sub(super::MAX_TEXTS);
        let tail = if more > 0 { format!(" and {more} more: --all, or --full FILE") } else { String::new() };
        let what = if segment { "segment(s) without a time that can be read, not checked" } else { "text(s) before the first time, a heading or lost" };
        let shown: Vec<String> = texts.iter().take(super::MAX_TEXTS).cloned().collect();
        out.add(level, "TC07", None, format!("{} {what}: {}{tail}", texts.len(), shown.join(", ")));
    }
    if let Some(length) = scope.length {
        let outside = t.segments.iter().filter(|s| s.start > length + 1.0);
        for s in outside {
            out.add("FAIL", "TC07", Some(s.start), format!("starts after the end of the recording ({})", stamp(length)));
        }
        let late = t.segments.iter().filter(|s| s.start <= length + 1.0 && s.end.is_some_and(|e| e > length + 2.0));
        for s in late {
            out.add("CHECK", "TC07", Some(s.start), format!("runs past the end of the recording ({})", stamp(length)));
        }
    }
}

/// Chinese forms that no Japanese text has: the common simplified characters (first level of GB 2312) that the Japanese
/// character sets lack, and the words of Cantonese speech. An engine that guesses writes such a word.
static CHINESE: LazyLock<HashSet<char>> = LazyLock::new(|| include_str!("chinese.txt").trim().chars().collect());

fn script_of(c: char) -> Option<(&'static str, &'static [&'static str])> {
    Some(match c {
        '\u{1100}'..='\u{11FF}' | '\u{AC00}'..='\u{D7AF}' => ("Korean", &["ko"]),
        '\u{0400}'..='\u{052F}' => ("Cyrillic", &["ru", "uk", "bg"]),
        '\u{0E00}'..='\u{0E7F}' => ("Thai", &["th"]),
        '\u{0E80}'..='\u{0EFF}' => ("Lao", &["lo"]),
        '\u{1780}'..='\u{17FF}' => ("Khmer", &["km"]),
        '\u{0600}'..='\u{06FF}' => ("Arabic", &["ar", "fa"]),
        '\u{0590}'..='\u{05FF}' => ("Hebrew", &["he"]),
        '\u{0900}'..='\u{0DFF}' => ("Indic", &["hi", "bn", "ta"]),
        '\u{0370}'..='\u{03FF}' => ("Greek", &["el"]),
        '\u{3040}'..='\u{30FA}' => ("Japanese", &["ja"]),
        _ if CHINESE.contains(&c) => ("Chinese", &["zh"]),
        _ if is_cjk(c) && c != 'ー' && c != '・' => ("Chinese or Japanese", &["ja", "zh"]),
        _ => return None,
    })
}

fn scripts(all: &[Segment], langs: &[String], out: &mut Out) {
    if langs.is_empty() {
        return;
    }
    let known = |list: &[&str]| langs.iter().any(|l| list.contains(&l.as_str()));
    for s in all {
        let mut odd: Vec<(&str, usize)> = Vec::new();
        for c in s.text.chars() {
            let Some((name, _)) = script_of(c).filter(|(_, of)| !known(of)) else { continue };
            match odd.iter_mut().find(|(n, _)| *n == name) {
                Some((_, n)) => *n += 1,
                None => odd.push((name, 1)),
            }
        }
        if has_vietnamese(&s.text) && !known(&["vi"]) {
            odd.push(("Vietnamese", 2));
        }
        // Greek letters stand in units and formulas
        odd.retain(|(name, n)| *name == "Chinese" || *n > if *name == "Greek" { 3 } else { 1 });
        if let Some((name, _)) = odd.first() {
            let what = format!("{name} letters, declared: {}: '{}'", langs.join(", "), quote(&s.text));
            out.add("CHECK", "TC08", Some(s.start), what);
        }
    }
}

/// Only characters that Chinese and Japanese share, no kana and no other word: a short Japanese answer (了解), or another
/// language that the engine took for Chinese.
fn only_han(t: &str) -> bool {
    let mut letters = t.chars().filter(|c| c.is_alphanumeric()).peekable();
    letters.peek().is_some() && letters.all(|c| is_cjk(c) && !('\u{3040}'..='\u{30FF}').contains(&c))
}

/// Two languages in one segment, or a voice that speaks another language than in the rest of the meeting.
fn tongues(all: &[Segment], out: &mut Out) {
    let spoken: Vec<Vec<&str>> = all.iter().map(|s| languages(&s.text)).collect();
    let mut voices: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
    for (s, tongue) in all.iter().zip(&spoken) {
        if let (Some(who), [one]) = (s.speaker.as_deref(), tongue.as_slice()) {
            *voices.entry(who).or_default().entry(one).or_default() += 1;
        }
    }
    for (s, tongue) in all.iter().zip(&spoken) {
        if tongue.len() > 1 {
            let what = format!("{} in one segment, two voices or a cut in the wrong place: '{}'", tongue.join(" and "), quote(&s.text));
            out.add("CHECK", "TC09", Some(s.start), what);
            continue;
        }
        let Some((who, own)) = s.speaker.as_deref().and_then(|w| Some((w, voices.get(w)?))) else { continue };
        let count = |of: &str| own.get(of).copied().unwrap_or(0);
        let usual = |here: &str| ["vi", "ja", "en"].into_iter().find(|l| count(l) >= 3 && count(l) >= 3 * count(here));
        if let Some(first) = tongue.first() {
            if let Some(usual) = usual(first) {
                let what = format!("{who} speaks {first} here and {usual} elsewhere, another voice? '{}'", quote(&s.text));
                out.add("CHECK", "TC09", Some(s.start), what);
            }
        } else if only_han(&s.text) && !s.text.chars().any(|c| CHINESE.contains(&c)) {
            // with a form that only Chinese has, TC08 has named it
            if let Some(usual) = usual("ja").filter(|l| *l != "ja") {
                let what = format!("{who} speaks {usual} elsewhere, here only Chinese characters, a wrong language? '{}'", quote(&s.text));
                out.add("CHECK", "TC09", Some(s.start), what);
            }
        }
    }
}

#[allow(clippy::cast_precision_loss)]
fn speakers(t: &Transcript, scope: &Scope, out: &mut Out) {
    let mut time: Vec<(&str, f64)> = Vec::new();
    let mut bare: Vec<&Segment> = Vec::new();
    for s in &t.segments {
        let Some(who) = s.speaker.as_deref() else {
            bare.push(s);
            continue;
        };
        let length = s.end.map_or(1.0, |e| (e - s.start).max(0.0));
        match time.iter_mut().find(|(n, _)| *n == who) {
            Some((_, sum)) => *sum += length,
            None => time.push((who, length)),
        }
    }
    // a voice of a text without a time counts too
    let lost = t.lost.iter().filter_map(|l| l.speaker.as_deref());
    // a voice that never holds the greater part of a segment was heard too
    let mut heard: Vec<&str> = time.iter().map(|(n, _)| *n).chain(scope.mixed.iter().map(|(_, _, b)| b.as_str())).chain(lost).collect();
    // nor one whose turns came back without text: its label is only new when no name was given
    if !scope.named {
        heard.extend(t.silent.iter().map(|x| x.speaker.as_str()));
    }
    heard.sort_unstable();
    heard.dedup();
    if let Some(want) = scope.speakers.filter(|n| *n != heard.len()) {
        let list = if heard.is_empty() { "none".to_owned() } else { heard.iter().take(12).copied().collect::<Vec<_>>().join(", ") };
        out.add("CHECK", "TC09", None, format!("{} speaker label(s), expected {want}: {list}", heard.len()));
    }
    if time.is_empty() {
        return;
    }
    for s in bare {
        out.add("CHECK", "TC09", Some(s.start), format!("no speaker: '{}'", quote(&s.text)));
    }
    let all: f64 = time.iter().map(|(_, x)| x).sum();
    if time.len() > 2 && t.segments.iter().any(|s| s.end.is_some()) {
        for (who, x) in time.iter().filter(|(_, x)| *x < 0.02 * all) {
            let first = t.segments.iter().find(|s| s.speaker.as_deref() == Some(*who)).map(|s| s.start);
            out.add("CHECK", "TC09", first, format!("{who} speaks for {x:.0} s in all: a voice of its own?"));
        }
    }
    for (at, a, b) in scope.mixed {
        out.add("CHECK", "TC09", Some(*at), format!("two voices in one segment: {a}, {b}"));
    }
}

/// The engine said that it stopped in the middle of a text.
fn cut(t: &Transcript, log: &str, out: &mut Out) -> Result<(), QErr> {
    // messages come in the order of the segments, and give only their length
    let mut after = 0;
    for m in re(&CUT)?.find_iter(log) {
        let length = text::py_float(m.group_str(1)).unwrap_or(0.0);
        let near = |by: f64| {
            let fits = |s: &Segment| s.end.is_some_and(|e| (e - s.start - length).abs() < by);
            t.segments.iter().enumerate().skip(after).find(|(_, s)| fits(s))
        };
        let (at, tail) = match near(0.011).or_else(|| near(0.04)) {
            Some((i, s)) => {
                after = i + 1;
                (Some(s.start), format!(": '{}'", quote(&s.text)))
            }
            None => (None, String::new()),
        };
        out.add("FAIL", "TC10", at, format!("the engine cut the text of a segment of {length} s at its token limit{tail}"));
    }
    let lost = re(&LOST)?.find_iter(log).len();
    if lost > 0 {
        out.add("FAIL", "TC10", None, format!("the engine reported {lost} time(s) that it failed on a segment: read its messages"));
    }
    Ok(())
}

pub fn run(t: &Transcript, scope: &Scope) -> Result<Vec<Finding>, QErr> {
    let mut out = Out(Vec::new());
    loops(&t.segments, &mut out);
    sound(t, scope, &mut out);
    let closing = re(&CLOSING)?;
    for s in t.segments.iter().filter(|s| closing.is_match(&text::nfkc(&s.text))) {
        let what = format!("a phrase that engines invent over silence and music: '{}'", quote(&s.text));
        out.add("CHECK", "TC03", Some(s.start), what);
    }
    pace(t, scope, &mut out);
    trust(&t.segments, &mut out);
    times(t, scope, &mut out);
    scripts(&t.segments, scope.langs, &mut out);
    tongues(&t.segments, &mut out);
    speakers(t, scope, &mut out);
    if let Some(log) = scope.log {
        cut(t, log, &mut out)?;
    }
    let (garbled, quoted) = (re(&GARBLED)?, re(&QUOTED)?);
    let broken = |s: &&Segment| garbled.is_match(&quoted.sub_fn(&s.text, 0, |_| " ".to_owned()));
    let bad: Vec<&Segment> = t.segments.iter().filter(broken).collect();
    if let Some(first) = bad.first() {
        let n = bad.len();
        let what = format!("broken letters in {n} segment(s): the output went through a wrong code page: '{}'", quote(&first.text));
        out.add(if n >= 3 { "FAIL" } else { "CHECK" }, "TC11", Some(first.start), what);
    }
    Ok(out.0)
}

/// Give each segment the voice it shares most time with. Returns the segments that hold two voices.
pub fn merge(t: &mut Transcript, turns: &[Turn]) -> Vec<(f64, String, String)> {
    let mut mixed = Vec::new();
    let starts: Vec<f64> = t.segments.iter().skip(1).map(|s| s.start).collect();
    for (i, s) in t.segments.iter_mut().enumerate() {
        let end = s.end.or_else(|| starts.get(i).copied()).unwrap_or(s.start + 1.0).max(s.start + 0.1);
        let mut share: Vec<(&str, f64)> = Vec::new();
        for turn in turns {
            let both = turn.end.min(end) - turn.start.max(s.start);
            if both <= 0.0 {
                continue;
            }
            match share.iter_mut().find(|(n, _)| *n == turn.speaker) {
                Some((_, sum)) => *sum += both,
                None => share.push((&turn.speaker, both)),
            }
        }
        share.sort_by(|a, b| b.1.total_cmp(&a.1));
        s.speaker = share.first().map(|(n, _)| (*n).to_owned());
        if let [(a, _), (b, second), ..] = share.as_slice()
            && *second >= 1.0
            && *second >= 0.2 * (end - s.start)
        {
            mixed.push((s.start, (*a).to_owned(), (*b).to_owned()));
        }
    }
    mixed
}
