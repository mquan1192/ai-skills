//! The marks of a transcript that are no facts of the meeting: the time stamps of a recording (`[43:12]`,
//! `(00:12:33)`, SRT / VTT cue lines), the numbers of the utterances and of the speakers. Mode `summary` leaves them
//! out, so that "43 boxes" in the minutes is not found in `[43:12]`.
//!
//! A clock time stays a fact: the lines of a plan ("14:30 opening"), of a log and of a chat are read as before.
//! A recording shows itself by a cue line, by a stamp that no clock has (`43:12`) or by stamps that begin near zero.

use super::re;
use qlib::err::QErr;
use qlib::re::flags::I;
use qlib::re::{Match, StaticRe};
use qlib::{re_static, text};
use std::collections::HashSet;

macro_rules! stamp {
    () => {
        r"(\d{1,3}):([0-5]\d)(?::([0-5]\d))?(?:[.,]\d{1,3})?(?![\d:])"
    };
}
re_static!(CUE, r"^\s*(?:\d{1,3}:)?\d{1,2}:\d{2}[.,]\d{1,3}\s*-->\s*(?:\d{1,3}:)?\d{1,2}:\d{2}[.,]\d{1,3}");
re_static!(CUE_NO, r"^\s*\d{1,6}\s*$");
// 1 = list mark or utterance number, 2 = bracket, 3..5 = stamp, 6 = end of a range, 7 = closing bracket
re_static!(
    LEAD,
    concat!(
        r"^\s*((?:[-*>]\s+)?(?:[#\[(]?\d{1,5}[\])]?[.:]?\s+)?)([\[(<]\s*)?",
        stamp!(),
        r"(\s*[-–~]+>?\s*\d{1,3}:\d{2}(?::\d{2})?(?:[.,]\d{1,3})?)?(\s*[\])>])?"
    )
);
// "Nguyen An   0:12", "Nam (00:12:33)", "Speaker 1 00:12": a line that only says who speaks from when
re_static!(
    TAIL,
    concat!(
        r"^\s*(?:(?:speaker|người nói|話者|発言者)\s*\d{1,3}\s*|[^\s\d:][^:]{0,40}?(?:\s{2,}|\s*(?=[\[(])))([\[(]\s*)?",
        stamp!(),
        r"(\s*[\])])?\s*:?\s*$"
    ),
    I
);
re_static!(BRACKETED, concat!(r"([\[(<])\s*", stamp!(), r"(?:\s*[-–~]\s*\d{1,3}:\d{2}(?::\d{2})?)?\s*[\])>]"));
re_static!(CITED, concat!(r"(?<![\d:.,])", stamp!()));
re_static!(LOG, r"^[\s\])]*(?:\[?(?:TRACE|DEBUG|INFO|NOTICE|WARN(?:ING)?|ERROR|FATAL|CRITICAL)\b)");
re_static!(LABEL, r"^[\s\])]*[-–|]?\s*[^\s\d:][^:]{0,40}:");
re_static!(UTTERANCE, r"^\s*[#\[(]?(\d{1,5})[\])]?[.:]?\s+[^\s\d:][^:]{0,40}:");
re_static!(UTTERANCE_BEFORE_STAMP, r"^\s*[#\[(]?(\d{1,5})[\])]?[.:]?\s+[\[(<]?\s*\d{1,3}:[0-5]\d");
re_static!(UTTERANCE_CITED, r"(?:#|\[)(\d{1,5})(?![\d:.,])\]?");
re_static!(SPEAKER, r"^[\s\])]*(?:[-*]\s+)?(?:speaker|người nói|話者|発言者)[\s_]*(\d{1,3})(?!\d)", I);
re_static!(SPEAKER_CITED, r"(?:speaker|người nói|話者|発言者)[\s_]*(\d{1,3})(?!\d)", I);

/// Every pattern of this file, for the `force_all` test (R-3).
pub(super) fn statics() -> Vec<&'static StaticRe> {
    vec![
        &CUE, &CUE_NO, &LEAD, &TAIL, &BRACKETED, &CITED, &LOG, &LABEL, &UTTERANCE, &UTTERANCE_BEFORE_STAMP,
        &UTTERANCE_CITED, &SPEAKER, &SPEAKER_CITED,
    ]
}

/// First, second and third part; the third is -1 when the stamp has two parts.
type Stamp = (i64, i64, i64);

fn stamp(m: &Match<'_>, first: usize) -> Stamp {
    let n = |i: usize| m.group(i).and_then(text::py_int);
    (n(first).unwrap_or(0), n(first + 1).unwrap_or(0), n(first + 2).unwrap_or(-1))
}

/// 43:12 is no time of day, 00:12:33 is hardly one.
fn no_clock(s: Stamp) -> bool {
    s.2 >= 0 || s.0 >= 24
}

fn blank(line: &mut String, start: usize, end: usize) {
    if let Some(part) = line.get(start..end) {
        let spaces = " ".repeat(part.len());
        line.replace_range(start..end, &spaces);
    }
}

fn blank_group(line: &mut String, span: Option<(usize, usize)>) {
    if let Some((a, b)) = span {
        blank(line, a, b);
    }
}

/// One stamp that opens a line or closes a "who speaks" line: its value, its bracket, its span.
struct Mark {
    line: usize,
    value: Stamp,
    bracket: Option<char>,
    span: (usize, usize),
    /// A speaker follows it, or it stands alone.
    speech: bool,
}

fn marks(lines: &[String]) -> Result<Vec<Mark>, QErr> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let bracket = |m: &Match<'_>, g: usize| m.group(g).and_then(|b| b.chars().next());
        if let Some(m) = re(&LEAD)?.match_start(line) {
            let rest = line.get(m.end()..).unwrap_or("");
            if re(&LOG)?.is_match(rest) {
                return Ok(Vec::new());
            }
            let start = m.group_span(1).map_or(m.start(), |s| s.1);
            let speech = text::strip(rest).is_empty() || re(&LABEL)?.is_match(rest);
            out.push(Mark { line: i, value: stamp(&m, 3), bracket: bracket(&m, 2), span: (start, m.end()), speech });
        } else if let Some(m) = re(&TAIL)?.match_start(line) {
            let start = m.group_span(1).or_else(|| m.group_span(2)).map_or(m.start(), |s| s.0);
            out.push(Mark { line: i, value: stamp(&m, 2), bracket: bracket(&m, 1), span: (start, m.end()), speech: true });
        }
    }
    Ok(out)
}

/// Do the marks come from a recording, or are they clock times?
fn recording(marks: &[Mark]) -> bool {
    let many = marks.len() >= 3;
    let certain = |m: &Mark| m.value.2 < 0 && m.value.0 >= 24 && (many || m.bracket.is_some());
    let from_zero = many
        && marks.first().is_some_and(|m| m.value.0 == 0)
        && marks.iter().filter(|m| m.bracket.is_some() || m.speech).count() * 2 >= marks.len();
    marks.iter().any(certain) || from_zero
}

/// Line index, utterance number, bytes of the number in the line.
type Utterance = (usize, i64, (usize, usize));

/// The lines with a number before each speaker or stamp, when those numbers count up one by one.
fn utterances(lines: &[String]) -> Result<Vec<Utterance>, QErr> {
    let mut all = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        for rx in [&UTTERANCE_BEFORE_STAMP, &UTTERANCE] {
            if let Some(m) = re(rx)?.match_start(line)
                && let (Some(n), Some(span)) = (text::py_int(m.group_str(1)), m.group_span(1))
            {
                all.push((i, n, span));
                break;
            }
        }
    }
    let rising = all.windows(2).filter(|w| matches!(w, [a, b] if b.1 == a.1 + 1)).count();
    if rising < 2 || rising * 10 < (all.len() - 1) * 8 {
        all.clear();
    }
    Ok(all)
}

fn split(t: &str) -> Vec<String> {
    text::splitlines(t, false).into_iter().map(text::nfkc).collect()
}

/// Source and output without the marks of the transcript. A stamp, an utterance or a speaker number that the output
/// cites (`[43:12]`, `#12`, `Speaker 12`) is left out there too when the source has it.
pub(super) fn leave_out(source: &str, output: &str) -> Result<(String, String), QErr> {
    let (mut src, mut out) = (split(source), split(output));
    let numbers = utterances(&src)?;
    let mut stamps: HashSet<Stamp> = HashSet::new();
    let mut brackets: HashSet<char> = HashSet::new();

    let mut cues = false;
    for i in 0..src.len() {
        let Some(line) = src.get(i).filter(|l| l.contains("-->")).cloned() else { continue };
        if !re(&CUE)?.is_match(&line) {
            continue;
        }
        cues = true;
        stamps.extend(re(&CITED)?.find_iter(&line).iter().map(|m| stamp(m, 1)));
        if let Some(l) = src.get_mut(i) {
            l.clear();
        }
        if let Some(before) = i.checked_sub(1).and_then(|p| src.get_mut(p))
            && re(&CUE_NO)?.is_match(before)
        {
            before.clear();
        }
    }
    let marks = marks(&src)?;
    if cues || recording(&marks) {
        // among stamps in square brackets, a line that begins with "09:30 on Monday" keeps that time
        let same = |b: Option<char>| marks.iter().filter(|m| m.bracket == b).count();
        let style = marks.iter().map(|m| m.bracket).max_by_key(|b| same(*b)).flatten();
        for m in marks.iter().filter(|m| m.bracket == style || no_clock(m.value)) {
            stamps.insert(m.value);
            brackets.extend(m.bracket);
            if let Some(line) = src.get_mut(m.line) {
                blank(line, m.span.0, m.span.1);
            }
        }
        for line in &mut src {
            let found: Vec<_> = re(&BRACKETED)?
                .find_iter(line)
                .iter()
                .map(|m| (m.group_str(1).chars().next(), stamp(m, 2), m.span()))
                .collect();
            for (b, value, (start, end)) in found {
                if b != Some('(') || no_clock(value) {
                    stamps.insert(value);
                    brackets.extend(b);
                    blank(line, start, end);
                }
            }
        }
    }
    for (i, _, span) in &numbers {
        if let Some(line) = src.get_mut(*i) {
            blank(line, span.0, span.1);
        }
    }
    let mut speakers = HashSet::new();
    for line in &mut src {
        let found = re(&SPEAKER)?.match_start(line).map(|m| (m.group_str(1).to_owned(), m.group_span(1)));
        if let Some((n, span)) = found {
            speakers.insert(n);
            blank_group(line, span);
        }
    }

    for line in &mut out {
        let mut spans = Vec::new();
        for m in re(&CITED)?.find_iter(line) {
            let side = |c: Option<char>| c.is_some_and(|c| brackets.contains(&c) || c == ']' && brackets.contains(&'['));
            let near = side(line.get(..m.start()).and_then(|s| s.trim_end().chars().next_back()))
                || side(line.get(m.end()..).and_then(|s| s.trim_start().chars().next()));
            let value = stamp(&m, 1);
            if stamps.contains(&value) && (near || no_clock(value)) {
                spans.push(m.span());
            }
        }
        for m in re(&UTTERANCE_CITED)?.find_iter(line) {
            if text::py_int(m.group_str(1)).is_some_and(|n| numbers.iter().any(|x| x.1 == n)) {
                spans.extend(m.group_span(1));
            }
        }
        for m in re(&SPEAKER_CITED)?.find_iter(line) {
            if speakers.contains(m.group_str(1)) {
                spans.extend(m.group_span(1));
            }
        }
        for (a, b) in spans {
            blank(line, a, b);
        }
    }
    Ok((src.join("\n"), out.join("\n")))
}
