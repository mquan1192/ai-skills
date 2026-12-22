//! Port of plugins/q-video/skills/subtitle/scripts/q video srt-check @a75a22bf85ff (RS-15).
//!
//! Read-only check of an SRT or WebVTT subtitle file. First line = result, then one line per finding
//! `FAIL|CHECK T<nn> line <n>: <message>`. Exit 0 = no FAIL, 1 = at least one FAIL, 2 = unreadable input.

use super::{Emit, Finding, read_utf8_sig};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::re::{Re, StaticRe};
use qlib::{out, re_static, text};

const MIN_DURATION: f64 = 1.0;
const MAX_DURATION: f64 = 7.0;
const MAX_LINES: usize = 2;

re_static!(
    TIMING_RX,
    r"^\s*((?:\d+:)?\d{1,2}:\d{2}[,.]\d{1,3})\s*-->\s*((?:\d+:)?\d{1,2}:\d{2}[,.]\d{1,3})(?:\s+.*)?$"
);
// WebVTT: a dot, exactly three digits after it, two digits everywhere else (hours may have more)
re_static!(
    VTT_TIMING_RX,
    r"^\s*((?:\d{2,}:)?[0-5]\d:[0-5]\d\.\d{3})\s*-->\s*((?:\d{2,}:)?[0-5]\d:[0-5]\d\.\d{3})(?:\s+.*)?$"
);
// <i>, </v>, <v Name>, <c.red>, <font color=..>, <00:00:01.000>; `a < b` is text
re_static!(TAG_RX, r"</?[A-Za-z][^<>]*>|</>|<\d[\d:.]*>");
// marks that must not start a line in Japanese
re_static!(JA_LINE_START, r"^[、。，．」』）】〉》！？ぁぃぅぇぉっゃゅょァィゥェォッャュョー]");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&TIMING_RX, &VTT_TIMING_RX, &TAG_RX, &JA_LINE_START]
}

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

/// What the viewer sees of a line: no tags; in WebVTT the character references are read too.
fn visible(line: &str, is_vtt: bool) -> Result<String, QErr> {
    let s = re(&TAG_RX)?.sub("", line, 0)?;
    if !is_vtt {
        return Ok(s);
    }
    Ok(s.replace("&nbsp;", "\u{a0}")
        .replace("&lrm;", "")
        .replace("&rlm;", "")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&"))
}

const SPEC: Spec = Spec::new(
    "q video srt-check",
    &[
        Opt::value("lang").choices(&["en", "ja", "vi"]),
        Opt::flag("json"),
        Opt::value("out"),
        Opt::flag("force").help("overwrite an existing --out file"),
        Opt::value("limit").int(),
    ],
    &[Pos::one("file")],
);

/// Characters per line.
fn line_length(lang: &str) -> usize {
    if lang == "ja" { 16 } else { 42 }
}

/// Characters per second, upper limit.
fn speed_max(lang: &str) -> f64 {
    if lang == "ja" { 8.0 } else { 17.0 }
}

/// Characters per second, lower limit (`ja` only).
fn speed_min(lang: &str) -> Option<f64> {
    (lang == "ja").then_some(4.0)
}

struct Cue {
    index: Option<i64>,
    index_line: usize,
    start_line: usize,
    start: f64,
    end: f64,
    lines: Vec<String>,
    has_index: bool,
}

fn to_seconds(stamp: &str) -> f64 {
    let s = stamp.replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let n = parts.len();
    let secs = parts.last().and_then(|p| text::py_float(p)).unwrap_or(0.0);
    let mins = n.checked_sub(2).and_then(|i| parts.get(i)).and_then(|p| text::py_int(p)).unwrap_or(0);
    let hours = if n == 3 { parts.first().and_then(|p| text::py_int(p)).unwrap_or(0) } else { 0 };
    hours as f64 * 3600.0 + mins as f64 * 60.0 + secs
}

/// `str.isdigit()` for a stripped, non-empty string of digits of any script.
fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || (c.is_numeric() && text::py_int(&c.to_string()).is_some()))
}

fn parse_cues(src: &str) -> Result<(bool, Vec<Cue>, Vec<Finding>), QErr> {
    let lines: Vec<&str> = src.split('\n').collect();
    let is_vtt = lines.first().is_some_and(|l| l.trim_start_matches('\u{feff}').starts_with("WEBVTT"));
    let mut cues = Vec::new();
    let mut errors = Vec::new();
    let timing = re(if is_vtt { &VTT_TIMING_RX } else { &TIMING_RX })?;
    let mut i = 0;
    if is_vtt {
        while lines.get(i).is_some_and(|l| !text::strip(l).is_empty()) {
            i += 1;
        }
    }
    while let Some(line) = lines.get(i) {
        if text::strip(line).is_empty() {
            i += 1;
            continue;
        }
        let mut block: Vec<(usize, &str)> = Vec::new();
        let start_no = i + 1;
        while let Some(l) = lines.get(i).filter(|l| !text::strip(l).is_empty()) {
            block.push((i + 1, l));
            i += 1;
        }
        let first = block.first().map_or("", |b| b.1);
        if is_vtt && matches!(first.split(' ').next().unwrap_or(""), "NOTE" | "STYLE" | "REGION") {
            continue;
        }
        let Some(t_at) = block.iter().position(|(_, l)| l.contains("-->")) else {
            errors.push(Finding::new("FAIL", "T02", start_no, "no timing line 'start --> end' in this block".to_owned()));
            continue;
        };
        let (t_no, t_line) = block.get(t_at).copied().unwrap_or((start_no, ""));
        let Some(m) = timing.match_start(t_line) else {
            errors.push(Finding::new(
                "FAIL",
                "T02",
                t_no,
                if is_vtt {
                    "timing line not readable; WebVTT needs 00:00:01.000 --> 00:00:03.500 (a dot, then three digits); a player drops this cue"
                } else {
                    "timing line not readable; write 00:00:01,000 --> 00:00:03,500 (VTT: a dot before the milliseconds)"
                }
                .to_owned(),
            ));
            continue;
        };
        if !is_vtt && (m.group_str(1).contains('.') || m.group_str(2).contains('.')) {
            errors.push(Finding::new(
                "CHECK",
                "T02",
                t_no,
                "SRT writes a comma before the milliseconds; some players do not read the dot".to_owned(),
            ));
        }
        let mut index = None;
        if t_at >= 1 && is_digits(text::strip(first)) {
            index = text::py_int(text::strip(first));
        }
        cues.push(Cue {
            index,
            index_line: block.first().map_or(0, |b| b.0),
            start_line: t_no,
            start: to_seconds(m.group_str(1)),
            end: to_seconds(m.group_str(2)),
            lines: block.iter().skip(t_at + 1).map(|(_, l)| text::rstrip(l).to_owned()).collect(),
            has_index: t_at >= 1,
        });
    }
    Ok((is_vtt, cues, errors))
}

fn check(is_vtt: bool, cues: &[Cue], lang: &str) -> Result<Vec<Finding>, QErr> {
    let mut out: Vec<Finding> = Vec::new();
    let mut prev: Option<&Cue> = None;
    for (k, cue) in cues.iter().enumerate() {
        let pos = k + 1;
        let at = cue.start_line;
        if !is_vtt {
            if !cue.has_index {
                out.push(Finding::new(
                    "FAIL",
                    "T01",
                    at,
                    format!("cue {pos} has no number line; SRT cues are numbered 1, 2, 3 ..."),
                ));
            } else if cue.index != i64::try_from(pos).ok() {
                let shown = cue.index.map_or_else(|| "None".to_owned(), |v| v.to_string());
                out.push(Finding::new(
                    "FAIL",
                    "T01",
                    cue.index_line,
                    format!("cue number is {shown}, expected {pos}; renumber from 1 without gaps"),
                ));
            }
        }
        let dur = cue.end - cue.start;
        if cue.end <= cue.start {
            out.push(Finding::new(
                "FAIL",
                "T03",
                at,
                format!("cue {pos} ends ({:.3} s) at or before it starts ({:.3} s)", cue.end, cue.start),
            ));
        } else if dur < MIN_DURATION {
            out.push(Finding::new(
                "FAIL",
                "T05",
                at,
                format!("cue {pos} lasts {dur:.2} s, less than {MIN_DURATION:.0} s; merge it with a neighbour or lengthen it"),
            ));
        } else if dur > MAX_DURATION {
            out.push(Finding::new(
                "FAIL",
                "T05",
                at,
                format!("cue {pos} lasts {dur:.2} s, more than {MAX_DURATION:.0} s; split it"),
            ));
        }
        if let Some(p) = prev
            && cue.start < p.end
        {
            // WebVTT allows two cues at the same time (two speakers); SRT does not
            out.push(Finding::new(
                if is_vtt { "CHECK" } else { "FAIL" },
                "T04",
                at,
                format!("cue {pos} starts at {:.3} s, before cue {} ends ({:.3} s)", cue.start, pos - 1, p.end),
            ));
        }
        prev = Some(cue);
        let mut text_lines: Vec<String> = Vec::new();
        let mut line_nos: Vec<usize> = Vec::new();
        for (j, l) in cue.lines.iter().enumerate() {
            let seen = visible(l, is_vtt)?;
            if !text::strip(&seen).is_empty() {
                text_lines.push(seen);
                line_nos.push(at + 1 + j);
            }
        }
        if text_lines.is_empty() {
            out.push(Finding::new("FAIL", "T06", at, format!("cue {pos} has no text")));
            continue;
        }
        if text_lines.len() > MAX_LINES {
            out.push(Finding::new(
                "FAIL",
                "T07",
                at,
                format!("cue {pos} has {} lines, at most {MAX_LINES}; split the cue", text_lines.len()),
            ));
        }
        for (l, no) in text_lines.iter().zip(&line_nos) {
            if lang == "ja"
                && let Some(m) = re(&JA_LINE_START)?.match_start(text::strip(l))
            {
                out.push(Finding::new(
                    "CHECK",
                    "T11",
                    *no,
                    format!("cue {pos} line starts with {}; move it to the end of the line before", m.as_str()),
                ));
            }
            let n = text::len(text::strip(l));
            if n > line_length(lang) {
                out.push(Finding::new(
                    "FAIL",
                    "T08",
                    *no,
                    format!(
                        "cue {pos} line is {n} characters, limit {} for {lang}; break the line earlier",
                        line_length(lang)
                    ),
                ));
            }
        }
        let joined = text_lines.join("\n");
        if text::nfc(&joined) != joined {
            out.push(Finding::new(
                "FAIL",
                "T09",
                at + 1,
                format!("cue {pos} text is not in Unicode NFC; normalise it (python: unicodedata.normalize('NFC', text))"),
            ));
        }
        if dur > 0.0 {
            let chars = if lang == "ja" {
                joined.chars().filter(|c| !text::is_space(*c)).count()
            } else {
                text::len(&text_lines.iter().map(|l| text::strip(l)).collect::<Vec<_>>().join(" "))
            };
            let cps = chars as f64 / dur;
            if cps > speed_max(lang) {
                out.push(Finding::new(
                    "CHECK",
                    "T10",
                    at,
                    format!(
                        "cue {pos} reads at {cps:.1} characters/s, above {:.0} for {lang}; shorten the text or lengthen the cue",
                        speed_max(lang)
                    ),
                ));
            } else if let Some(lo) = speed_min(lang)
                && cps < lo
                && dur >= 2.0
            {
                out.push(Finding::new(
                    "CHECK",
                    "T10",
                    at,
                    format!("cue {pos} reads at {cps:.1} characters/s, below {lo:.0} for {lang}; it may be too thin for its time"),
                ));
            }
        }
    }
    Ok(out)
}

/// `q video srt-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let file = a.pos("file").unwrap_or("");
    let lang = a.value("lang").unwrap_or("en");
    let limit = a.int("limit").unwrap_or(30);
    let src = match read_utf8_sig(file) {
        Ok(s) => s,
        Err(name) => {
            out::line(&format!("srt_check: cannot read {file} ({name}); give an existing UTF-8 .srt or .vtt file"));
            return Ok(2);
        }
    };
    let (is_vtt, cues, errors) = parse_cues(&src)?;
    let mut findings = errors;
    findings.extend(check(is_vtt, &cues, lang)?);
    if cues.is_empty() && findings.is_empty() {
        findings.push(Finding::new("FAIL", "T02", 1, "no cue found; is this an SRT or WebVTT file?".to_owned()));
    }
    let total = cues.last().map_or(0.0, |c| c.end);
    let summary = format!(
        "{}, {} cue(s), ends at {total:.1} s, language {lang}",
        if is_vtt { "VTT" } else { "SRT" },
        cues.len()
    );
    let e = Emit {
        tool: "srt_check",
        summary,
        with_check: true,
        out_file: a.value("out").filter(|s| !s.is_empty()),
        force: a.flag("force"),
        json: a.flag("json"),
        limit,
        full_list: format!("q video srt-check {file} --lang {lang} --out report.txt"),
    };
    Ok(super::emit(&e, findings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn numbering_and_duration() {
        let src = "1\n00:00:01,000 --> 00:00:01,500\nhi\n\n3\n00:00:03,000 --> 00:00:05,000\nok\n";
        let (vtt, cues, errs) = parse_cues(src).unwrap();
        assert!(!vtt && errs.is_empty());
        let found: Vec<String> =
            check(vtt, &cues, "en").unwrap().iter().map(|f| format!("{}@{}", f.code, f.line)).collect();
        assert_eq!(found, vec!["T05@2".to_owned(), "T01@5".to_owned()]);
    }

    /// `LEVEL code@line` of every finding.
    fn found(src: &str, lang: &str) -> Vec<String> {
        let (vtt, cues, mut all) = parse_cues(src).unwrap();
        all.extend(check(vtt, &cues, lang).unwrap());
        all.iter().map(|f| format!("{} {}@{}", f.level, f.code, f.line)).collect()
    }

    #[test]
    fn vtt_times_need_a_dot_and_three_digits() {
        let vtt = |t: &str| found(&format!("WEBVTT\n\n{t}\nhello there\n"), "en");
        for good in
            ["00:01.000 --> 00:03.500", "00:00:01.000 --> 00:00:03.500 align:start", "100:00:01.000 --> 100:00:03.000"]
        {
            assert_eq!(vtt(good), Vec::<String>::new(), "{good}");
        }
        for bad in
            ["00:01,000 --> 00:03,500", "00:01.000 --> 00:03,500", "00:01.0 --> 00:03.5", "0:01.000 --> 0:03.500"]
        {
            assert_eq!(vtt(bad), vec!["FAIL T02@3"], "{bad}");
        }
    }

    #[test]
    fn srt_with_a_dot_is_a_check() {
        assert_eq!(found("1\n00:00:01.000 --> 00:00:03.500\nhello\n", "en"), vec!["CHECK T02@2"]);
        assert_eq!(found("1\n00:00:01,000 --> 00:00:03,500\nhello\n", "en"), Vec::<String>::new());
    }

    #[test]
    fn tags_do_not_count_as_text() {
        let line = "<v Nguyễn Văn A><c.yellow.bg_blue>Xin chào &amp; cảm ơn bạn nhé</c></v>";
        assert_eq!(visible(line, true).unwrap(), "Xin chào & cảm ơn bạn nhé");
        assert_eq!(visible("a < b and c > d", false).unwrap(), "a < b and c > d");
        assert_eq!(visible("Tom &amp; <i>Ann</i>", false).unwrap(), "Tom &amp; Ann");
        assert_eq!(found(&format!("WEBVTT\n\n00:01.000 --> 00:03.500\n{line}\n"), "vi"), Vec::<String>::new());
        assert_eq!(found("WEBVTT\n\n00:01.000 --> 00:03.500\n<i></i>\n", "vi"), vec!["FAIL T06@3"]);
    }

    #[test]
    fn overlap_is_allowed_in_vtt_only() {
        let a = "00:00:01.000 --> 00:00:04.000\nhi there\n\n";
        let b = "00:00:03.000 --> 00:00:05.000\nyes\n";
        assert_eq!(found(&format!("WEBVTT\n\n{a}{b}"), "en"), vec!["CHECK T04@6"]);
        let srt = format!("1\n{a}2\n{b}").replace('.', ",");
        assert_eq!(found(&srt, "en"), vec!["FAIL T04@6"]);
    }

    #[test]
    fn japanese_line_start() {
        let f = found("1\n00:00:01,000 --> 00:00:03,500\n次の行です\n。次の行です\n", "ja");
        assert_eq!(f, vec!["CHECK T11@4"]);
        assert_eq!(found("1\n00:00:01,000 --> 00:00:03,500\n「次の行です\nあの行です。\n", "ja"), Vec::<String>::new());
    }

    #[test]
    fn seconds() {
        assert!((to_seconds("01:02:03,500") - 3723.5).abs() < 1e-9);
        assert!((to_seconds("02:03.5") - 123.5).abs() < 1e-9);
    }
}
