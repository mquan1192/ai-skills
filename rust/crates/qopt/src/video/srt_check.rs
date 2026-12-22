//! Port of plugins/q-video/skills/subtitle/scripts/srt_check.py @a75a22bf85ff (RS-15).
//!
//! Read-only check of an SRT or WebVTT subtitle file. First line = result, then one line per finding
//! `FAIL|CHECK T<nn> line <n>: <message>`. Exit 0 = no FAIL, 1 = at least one FAIL, 2 = unreadable input.

use super::{Emit, Finding, read_utf8_sig};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::re::StaticRe;
use qlib::{out, re_static, text};

const MIN_DURATION: f64 = 1.0;
const MAX_DURATION: f64 = 7.0;
const MAX_LINES: usize = 2;

re_static!(
    TIMING_RX,
    r"^\s*((?:\d+:)?\d{1,2}:\d{2}[,.]\d{1,3})\s*-->\s*((?:\d+:)?\d{1,2}:\d{2}[,.]\d{1,3})(?:\s+.*)?$"
);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&TIMING_RX]
}

const SPEC: Spec = Spec::new(
    "srt_check.py",
    &[
        Opt::value("lang").choices(&["en", "ja", "vi"]),
        Opt::flag("json"),
        Opt::value("out"),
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
    let timing = TIMING_RX.try_get().map_err(|e| QErr::failed(e.msg.clone()))?;
    let lines: Vec<&str> = src.split('\n').collect();
    let is_vtt = lines.first().is_some_and(|l| l.trim_start_matches('\u{feff}').starts_with("WEBVTT"));
    let mut cues = Vec::new();
    let mut errors = Vec::new();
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
                "timing line not readable; write 00:00:01,000 --> 00:00:03,500 (VTT: a dot before the milliseconds)".to_owned(),
            ));
            continue;
        };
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

fn check(is_vtt: bool, cues: &[Cue], lang: &str) -> Vec<Finding> {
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
            out.push(Finding::new(
                "FAIL",
                "T04",
                at,
                format!("cue {pos} starts at {:.3} s, before cue {} ends ({:.3} s)", cue.start, pos - 1, p.end),
            ));
        }
        prev = Some(cue);
        let text_lines: Vec<&str> = cue.lines.iter().map(String::as_str).filter(|l| !text::strip(l).is_empty()).collect();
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
        for (j, l) in text_lines.iter().enumerate() {
            let n = text::len(text::strip(l));
            if n > line_length(lang) {
                out.push(Finding::new(
                    "FAIL",
                    "T08",
                    at + 1 + j,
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
    out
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
    findings.extend(check(is_vtt, &cues, lang));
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
        json: a.flag("json"),
        limit,
        full_list: format!("python srt_check.py {file} --lang {lang} --out report.txt"),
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
        let found: Vec<String> = check(vtt, &cues, "en").iter().map(|f| format!("{}@{}", f.code, f.line)).collect();
        assert_eq!(found, vec!["T05@2".to_owned(), "T01@5".to_owned()]);
    }

    #[test]
    fn seconds() {
        assert!((to_seconds("01:02:03,500") - 3723.5).abs() < 1e-9);
        assert!((to_seconds("02:03.5") - 123.5).abs() < 1e-9);
    }
}
