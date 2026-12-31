//! `q write length-check`: how long a short passage or a spoken script is, against the length that was asked for.
//!
//! A passage is counted the way its reader counts: words in English, words (syllables) in Vietnamese, characters
//! with punctuation in Japanese. A script is counted the way it is said: a number takes the time of its spoken
//! form ("4.820" is seven syllables, not one word). Reads one file or stdin, writes nothing, no network.
//! Exit code: 0 = no FAIL (CHECK lines may exist); 1 = at least one FAIL; 2 = usage error.

use crate::storyline_check::rate;
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::num::fmt_g;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::{Re, StaticRe};
use qlib::{num, obj, out, re_static, text};
use std::io::Read;

/// A passage or a script is short; more than this is another kind of document.
const MAX_BYTES: u64 = 1_048_576;
/// Lines of one rule before "and N more".
const MAX_LINES: usize = 5;
/// A listener keeps about three numbers of a sentence.
const MAX_NUMBERS: usize = 3;

re_static!(HEADING, r"^#{1,6}\s");
// a sentence in bold is text, a line in bold without an end mark is a heading
re_static!(BOLD_LINE, r"^\*\*[^*]*[^*.!?。！？…]\*\*:?$");
re_static!(RULE, r"^(?:-{3,}|\*{3,}|_{3,})$");
re_static!(UNDERLINE, r"^(?:-{3,}|={3,})$");
re_static!(LIST, r"^(?:(?:[-*+]|\d+[.)])\s+|[•・]\s*)");
re_static!(MD_LINK, r"!?\[([^\]]*)\]\([^)\s]*(?:\s[^)]*)?\)");
re_static!(TABLE, r"^\|.*\|$");
re_static!(DIRECTION, r"\[[^\]]*\]|［[^］]*］");
re_static!(NUMBER, r"\d+(?:[.,]\d+)*");
re_static!(SENTENCE_END, r"[.!?…]+[)”’\x22']*\s+|[。！？]+[」』）]*\s*");
re_static!(SPACE, r"\s+");
re_static!(JA_SILENT, r"[\s、。，．・「」『』（）()\[\]【】:：!！?？…―ー〜]");
re_static!(LINK, r"https?://\S+");
re_static!(SLASH, r"[^\s/／、。]+(?:[/／][^\s/／、。]+)+");
re_static!(BRACKETS, r"\([^)]*\)|（[^）]*）");
re_static!(SYMBOL, r"[→➞⇒⇔※≥≤≈≠±×÷<>＝=]|[~〜～]\s?\d");
// "5–7 days", "2025-2026"; not a phone number or a date of three parts
re_static!(RANGE, r"(?<![A-Za-z0-9-])\d+(?:[.,]\d+)*\s?[-–—]\s?\d+(?:[.,]\d+)*(?![\d-])");

re_static!(
    DATE,
    r"\d{1,2}[:h]\d{2}(?!\d)|\d{1,2}時(?:\d{1,2}分)?|ngày \d+ tháng \d+(?: năm \d+)?|tháng \d+ năm \d+|(?:\d+年)?\d+月\d+日|\d{1,2} (?:january|february|march|april|may|june|july|august|september|october|november|december)(?: \d{4})?|(?:january|february|march|april|may|june|july|august|september|october|november|december) \d{1,2}(?:, \d{4})?",
    I
);

re_static!(HIRAGANA, r"[ぁ-ゖ]");
re_static!(JA_CHAR, r"[ぁ-ヿ一-鿿々]");
re_static!(VI_CHAR, "[ăâđêôơưạ-ỹáàãéèíìĩóòõúùũýỳ]", I);
re_static!(LATIN_WORD, r"[^\W\d_ぁ-ヿ一-鿿々]+");
re_static!(EN_WORD, r"\b(?:the|of|and|is|are|was|were|by|for|with|from|that|this)\b", I);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &HEADING, &BOLD_LINE, &RULE, &LIST, &TABLE, &DIRECTION, &NUMBER, &SENTENCE_END, &SPACE, &JA_SILENT, &LINK,
        &SLASH, &BRACKETS, &SYMBOL, &DATE, &UNDERLINE, &MD_LINK, &RANGE, &HIRAGANA, &JA_CHAR, &VI_CHAR, &LATIN_WORD,
        &EN_WORD,
    ]
}

const SPEC: Spec = Spec::new(
    "q write length-check",
    &[
        Opt::value("lang").choices(&["auto", "vi", "en", "ja"]),
        Opt::value("target").help("length asked for: words (vi, en) or characters (ja)"),
        Opt::value("seconds").help("time asked for; the text is a script to be spoken"),
        Opt::value("minutes").help("the same in minutes"),
        Opt::flag("spoken").help("the text is a script, no time asked for"),
        Opt::flag("json"),
    ],
    &[Pos::one("file")],
);

struct Item {
    level: &'static str,
    rule: &'static str,
    message: String,
}

struct Report {
    lang: String,
    size: usize,
    seconds: f64,
    /// Words or characters after the line `---` of a script.
    notes: usize,
    items: Vec<Item>,
}

/// What `body` finds in a file.
#[derive(Default)]
struct Body {
    /// The text by paragraph and list item; lines wrapped by hand are joined.
    parts: Vec<String>,
    /// Lines that are a list or a table.
    shaped: usize,
    /// The notes to the author.
    notes: String,
}

fn re(s: &StaticRe) -> Result<&Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

/// The language most of the text is in. A name or a quotation in another language does not decide: kana count only
/// against the number of other words, words with Vietnamese marks only against the small words of English.
fn main_lang(t: &str) -> Result<&'static str, QErr> {
    let count = |p: &StaticRe| Ok::<usize, QErr>(re(p)?.find_iter(t).len());
    let (ja, latin) = (count(&JA_CHAR)?, count(&LATIN_WORD)?);
    if ja > 0 && (ja >= latin * 3 || count(&HIRAGANA)? > 0 && ja >= latin) {
        return Ok("ja");
    }
    let mark = re(&VI_CHAR)?;
    let marked = re(&LATIN_WORD)?.find_iter(t).iter().filter(|w| mark.is_match(w.as_str())).count();
    Ok(if marked * 7 >= latin.max(1) && marked >= count(&EN_WORD)? * 3 { "vi" } else { "en" })
}

/// The text a reader or a listener gets: no front matter, no headings, no stage directions in `[ ]`, no Markdown marks.
/// In a script a line `---` that follows the text ends it: the rest are notes to the author. In a passage it is a rule
/// between two parts, and both count.
fn body(t: &str, script: bool) -> Result<Body, QErr> {
    let (heading, bold, rule, list, table) = (re(&HEADING)?, re(&BOLD_LINE)?, re(&RULE)?, re(&LIST)?, re(&TABLE)?);
    let (direction, link, underline) = (re(&DIRECTION)?, re(&MD_LINK)?, re(&UNDERLINE)?);
    let bare = |raw: &&str| text::strip(text::strip(raw).trim_start_matches('>')).to_owned();
    let lines: Vec<String> = text::splitlines(t, false).iter().map(bare).collect();
    let at = |i: usize| lines.get(i).map_or("", String::as_str);
    let mut i = 0;
    // front matter: `---`, lines `key: value`, `---`
    if at(0) == "---" && at(1).split_once(':').is_some_and(|(k, _)| !k.is_empty() && !k.contains(' ')) {
        i = lines.iter().skip(1).position(|l| l == "---").map_or(0, |n| n + 2);
    }
    let mut out = Body::default();
    let mut open = false;
    while i < lines.len() {
        let line = at(i);
        i += 1;
        // a heading with a line of `===` or `---` under it: one short line of its own, no sentence
        let titled = !open
            && !line.is_empty()
            && underline.is_match(at(i))
            && !rule.is_match(line)
            && !line.ends_with(['.', '!', '?', '…', '。', '！', '？', ']', '］']);
        if titled {
            i += 1;
            continue;
        }
        if rule.is_match(line) {
            open = false;
            if script && !out.parts.is_empty() {
                out.notes = lines.get(i..).unwrap_or(&[]).join("\n");
                break;
            }
            continue;
        }
        if line.is_empty() || heading.is_match(line) || bold.is_match(line) {
            open = false;
            continue;
        }
        let is_table = table.is_match(line);
        let mark = list.match_start(line).map_or(0, |m| m.end());
        if is_table || mark > 0 {
            out.shaped += 1;
            open = false;
        }
        let rest = line.get(mark..).unwrap_or(line);
        let plain = link.sub_fn(rest, 0, |m| m.group_str(1).to_owned());
        let plain = direction.sub_fn(&plain, 0, |_| String::new()).replace("**", "").replace(['*', '`'], "");
        let plain = if is_table { plain.replace('|', " ") } else { plain };
        let plain = text::strip(&plain);
        if plain.is_empty() {
            continue;
        }
        match out.parts.last_mut().filter(|_| open) {
            Some(last) => {
                last.push(' ');
                last.push_str(plain);
            }
            None => out.parts.push(plain.to_owned()),
        }
        open = !is_table;
    }
    Ok(out)
}

/// Syllables of a whole number read in Vietnamese; words of it read in English.
fn whole(digits: &str, vi: bool) -> usize {
    let year = !vi && digits.len() == 4 && (digits.starts_with("19") || digits.starts_with("20"));
    if year {
        return 2;
    }
    let ds: Vec<u32> = digits.trim_start_matches('0').chars().filter_map(|c| c.to_digit(10)).collect();
    if ds.is_empty() {
        return 1;
    }
    let mut total = 0;
    let groups = ds.len().div_ceil(3);
    for g in 0..groups {
        // digit `k` places from the right, 0 when the number is shorter
        let at = |k: usize| ds.len().checked_sub(g * 3 + k + 1).and_then(|i| ds.get(i)).copied().unwrap_or(0);
        let (unit, ten, hundred) = (at(0), at(1), at(2));
        if unit + ten + hundred == 0 {
            continue;
        }
        let full = ds.len() > g * 3 + 2;
        if vi {
            if full {
                total += 2; // "tám trăm", "không trăm"
            }
            total += match ten {
                0 if full && unit > 0 => 1, // "linh"
                0 => 0,
                1 => 1,
                _ => 2,
            };
            total += usize::from(unit > 0);
        } else {
            total += if hundred > 0 { 2 } else { 0 };
            total += usize::from(ten > 0 || unit > 0);
        }
        total += usize::from(g > 0); // "nghìn", "triệu", "thousand"
    }
    total
}

/// One figure as written ("4.820", "3,4", "1,200.5").
fn figure(s: &str, vi: bool) -> usize {
    let (thousands, decimal) = if vi { ('.', ',') } else { (',', '.') };
    let (left, tail) = s.split_once(decimal).unwrap_or((s, ""));
    let parts: Vec<&str> = left.split(thousands).collect();
    let grouped = parts.iter().skip(1).all(|p| p.len() == 3);
    let mut total = if grouped {
        whole(&parts.concat(), vi)
    } else {
        // a version number, a clock time: each part, and the word for the mark
        parts.iter().map(|p| whole(p, vi)).sum::<usize>() + parts.len() - 1
    };
    let digits = tail.chars().filter(char::is_ascii_digit).count();
    if digits > 0 {
        total += 1 + digits;
    }
    total
}

/// Syllables (vi), words (en) or characters (ja) of the text as it is said.
fn spoken_size(t: &str, lang: &str) -> Result<usize, QErr> {
    if lang == "ja" {
        return Ok(text::len(&re(&JA_SILENT)?.sub_fn(t, 0, |_| String::new())));
    }
    let vi = lang == "vi";
    let number = re(&NUMBER)?;
    let mut total = 0;
    for w in text::split_ws(t) {
        let figures = number.findall(w);
        if figures.is_empty() {
            total += usize::from(w.chars().any(char::is_alphanumeric));
            continue;
        }
        total += figures.iter().map(|f| figure(f, vi)).sum::<usize>();
        total += figures.len() - 1; // the word for the mark between two figures
        total += usize::from(w.chars().any(char::is_alphabetic));
        if w.contains('%') {
            total += if vi { 2 } else { 1 };
        }
    }
    Ok(total)
}

/// Words (vi, en) or characters with punctuation (ja), as a reader counts them.
fn written_size(t: &str, lang: &str) -> Result<usize, QErr> {
    if lang == "ja" {
        return Ok(text::len(&re(&SPACE)?.sub_fn(t, 0, |_| String::new())));
    }
    Ok(text::split_ws(t).iter().filter(|w| w.chars().any(char::is_alphanumeric)).count())
}

fn sentences(parts: &[String]) -> Result<Vec<String>, QErr> {
    let end = re(&SENTENCE_END)?;
    let all = parts.iter().flat_map(|p| end.split(p, 0));
    Ok(all.map(|s| text::strip(s).to_owned()).filter(|s| !s.is_empty()).collect())
}

fn quote(s: &str) -> String {
    let s = s.replace('\n', " ");
    if text::len(&s) > 60 { format!("{}…", text::slice(&s, 0, Some(60))) } else { s }
}

/// `CHECK` lines of one rule, at most `MAX_LINES`.
fn push_some(items: &mut Vec<Item>, rule: &'static str, found: Vec<String>) {
    let more = found.len().saturating_sub(MAX_LINES);
    items.extend(found.into_iter().take(MAX_LINES).map(|message| Item { level: "CHECK", rule, message }));
    if more > 0 {
        items.push(Item { level: "CHECK", rule, message: format!("and {more} more of this kind") });
    }
}

/// What a voice cannot say or an ear cannot keep.
fn spoken_checks(found: &Body, lang: &str, items: &mut Vec<Item>) -> Result<(), QErr> {
    let (link, shaped) = (re(&LINK)?, found.shaped);
    let parts: Vec<String> = found.parts.iter().map(|p| link.sub_fn(p, 0, |_| String::new())).collect();
    let t = parts.join("\n");
    let mut marks = Vec::new();
    for (pattern, advice) in [
        (&SLASH, "write the words between the two parts"),
        (&BRACKETS, "say it in a clause of its own, or leave it out"),
        (&SYMBOL, "write the words"),
        (&RANGE, "write the word between the two numbers"),
    ] {
        for m in re(pattern)?.find_iter(&t) {
            marks.push(format!("'{}' cannot be said as written: {advice}", quote(m.as_str())));
        }
    }
    push_some(items, "N03", marks);
    if shaped > 0 {
        push_some(items, "N04", vec![format!("{shaped} list or table line(s): a script is sentences")]);
    }
    let limit = match lang {
        "ja" => 80,
        "vi" => 35,
        _ => 25,
    };
    let unit = if lang == "ja" { "characters" } else { "words" };
    let (number, date) = (re(&NUMBER)?, re(&DATE)?);
    let (mut long, mut dense) = (Vec::new(), Vec::new());
    for s in sentences(&parts)? {
        let n = written_size(&s, lang)?;
        if n > limit {
            long.push(format!("sentence of {n} {unit} (limit {limit}): '{}'", quote(&s)));
        }
        let figures = number.find_iter(&date.sub_fn(&s, 0, |_| "1".to_owned())).len();
        if figures > MAX_NUMBERS {
            dense.push(format!("{figures} numbers in one sentence (limit {MAX_NUMBERS}): '{}'", quote(&s)));
        }
    }
    push_some(items, "N05", long);
    push_some(items, "N06", dense);
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
fn check(t: &str, lang: &str, target: Option<f64>, slot: Option<f64>, spoken: bool) -> Result<Report, QErr> {
    let found = body(&text::nfc(t), spoken || slot.is_some())?;
    let t = found.parts.join("\n");
    let lang = if lang == "auto" { main_lang(&t)? } else { lang };
    let unit = if lang == "ja" { "characters" } else { "words" };
    let size = written_size(&t, lang)?;
    let per_second = rate(lang) as f64 / 60.0;
    let seconds = spoken_size(&t, lang)? as f64 / per_second;
    let mut items = Vec::new();
    let mut add = |level, rule, message| items.push(Item { level, rule, message });
    if size == 0 {
        add("FAIL", "N00", "no text to count".to_owned());
    } else {
        if let Some(want) = target {
            let n = size as f64;
            if n > want * 1.1 {
                add("FAIL", "N01", format!("{size} {unit}, asked {}: cut {}", fmt_g(want), num::round0(n - want)));
            } else if n < want * 0.9 {
                add(
                    "CHECK",
                    "N02",
                    format!("{size} {unit}, asked {}: add facts of the source, or say that it has no more", fmt_g(want)),
                );
            }
        }
        if let Some(want) = slot {
            if seconds > want * 1.1 {
                add(
                    "FAIL",
                    "N01",
                    format!(
                        "about {seconds:.0} s spoken, asked {}: cut about {} {unit}",
                        fmt_g(want),
                        num::round0((seconds - want) * per_second)
                    ),
                );
            } else if seconds < want * 0.7 {
                add(
                    "CHECK",
                    "N02",
                    format!(
                        "about {seconds:.0} s spoken, asked {}: tell the user the real time and what the rest is for",
                        fmt_g(want)
                    ),
                );
            }
        }
    }
    if spoken || slot.is_some() {
        spoken_checks(&found, lang, &mut items)?;
    }
    let notes = written_size(&found.notes, lang)?;
    Ok(Report { lang: lang.to_owned(), size, seconds, notes, items })
}

fn read(path: &str) -> Result<String, QErr> {
    if path != "-" {
        return Ok(qlib::fs::universal_newlines(&crate::source::read(path)?.0));
    }
    let mut raw = Vec::new();
    std::io::stdin().lock().take(MAX_BYTES + 1).read_to_end(&mut raw).map_err(|e| QErr::failed(e.to_string()))?;
    if raw.len() as u64 > MAX_BYTES {
        return Err(QErr::failed("more than 1 MiB of text"));
    }
    let (t, _) = qlib::enc::decode_any(&raw).ok_or_else(|| QErr::failed(crate::source::UNKNOWN))?;
    Ok(qlib::fs::universal_newlines(&t))
}

fn positive(name: &str, v: Option<&str>) -> Result<Option<f64>, QErr> {
    let Some(v) = v else {
        return Ok(None);
    };
    match text::py_float(v) {
        Some(x) if x.is_finite() && x > 0.0 => Ok(Some(x)),
        _ => Err(QErr::usage(format!("q write length-check: argument --{name}: not a number above 0: '{v}'"))),
    }
}

/// `q write length-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let target = positive("target", a.value("target"))?;
    let (seconds, minutes) = (positive("seconds", a.value("seconds"))?, positive("minutes", a.value("minutes"))?);
    let slot = match (seconds, minutes) {
        (Some(_), Some(_)) => {
            return Err(QErr::usage("q write length-check: give --seconds or --minutes, not both"));
        }
        (s, m) => s.or(m.map(|m| m * 60.0)),
    };
    let file = a.pos("file").unwrap_or("");
    let t = match read(file) {
        Ok(t) => t,
        Err(e) => {
            out::err_line(&format!("length_check: cannot read {file}: {}", e.msg));
            return Ok(2);
        }
    };
    let r = check(&t, a.value("lang").unwrap_or("auto"), target, slot, a.flag("spoken"))?;
    let fails = r.items.iter().filter(|i| i.level == "FAIL").count();
    let checks = r.items.len() - fails;
    if a.flag("json") {
        let list: Vec<Value> = r
            .items
            .iter()
            .map(|i| obj! {"level" => i.level, "rule" => i.rule, "message" => i.message.as_str()})
            .collect();
        let v = obj! {
            "lang" => r.lang.as_str(),
            "unit" => if r.lang == "ja" { "characters" } else { "words" },
            "size" => r.size,
            "notes_not_counted" => r.notes,
            "seconds_spoken" => num::round_n(r.seconds, 0),
            "fail" => fails,
            "check" => checks,
            "items" => Value::Array(list)
        };
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
    } else {
        out::line(&format!(
            "length_check: {} {}, about {:.0} s spoken (lang {}), {fails} FAIL, {checks} CHECK",
            r.size,
            if r.lang == "ja" { "characters" } else { "words" },
            r.seconds,
            r.lang
        ));
        if r.notes > 0 {
            out::line(&format!("not counted: {} {} after the line ---", r.notes, if r.lang == "ja" { "characters" } else { "words" }));
        }
        for i in &r.items {
            out::line(&format!("{} {} {}", i.level, i.rule, i.message));
        }
    }
    Ok(i32::from(fails > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }

    #[test]
    fn numbers_take_the_time_of_their_spoken_form() {
        // (as written, spoken form, Vietnamese)
        for (figure_text, said, vi) in [
            ("5", "năm", true),
            ("0", "không", true),
            ("14", "mười bốn", true),
            ("30", "ba mươi", true),
            ("212", "hai trăm mười hai", true),
            ("305", "ba trăm linh năm", true),
            ("4.820", "bốn nghìn tám trăm hai mươi", true),
            ("1.000", "một nghìn", true),
            ("2.000.000", "hai triệu", true),
            ("3,4", "ba phẩy bốn", true),
            ("2026", "hai nghìn không trăm hai mươi sáu", true),
            ("7", "seven", false),
            ("38", "thirty-eight", false),
            ("4,975", "four thousand nine hundred seventy-five", false),
            ("9.2", "nine point two", false),
            ("2027", "twenty twenty-seven", false),
            ("6,400", "six thousand four hundred", false),
        ] {
            assert_eq!(figure(figure_text, vi), said.split(' ').count(), "{figure_text}: {said}");
        }
    }
}
