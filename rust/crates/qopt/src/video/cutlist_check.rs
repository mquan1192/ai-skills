//! Port of plugins/q-video/skills/cut/scripts/cutlist_check.py @a75a22bf85ff.
//!
//! Read-only check of a cut list: `source | in | out | label` per line, `#` starts a comment. Findings
//! `FAIL|CHECK C<nn> line <n>: <message>`. Exit 0 = no FAIL, 1 = at least one FAIL, 2 = unreadable input. With ffmpeg on
//! PATH the length of every source is read too (C08).

use super::{Emit, Finding, dirname, read_utf8_sig};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::re::StaticRe;
use qlib::{fs, num, out, proc, re_static, text};
use std::path::Path;

re_static!(TC_RX, r"^(?:(?:(\d+):)?(\d{1,2}):)?(\d+(?:\.\d{1,3})?)$");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&TC_RX]
}

const SPEC: Spec = Spec::new(
    "q video cutlist-check",
    &[Opt::value("base-dir"), Opt::flag("json"), Opt::value("out"), Opt::flag("force").help("overwrite an existing --out file"), Opt::value("limit").int()],
    &[Pos::one("file")],
);

/// One cut of a cut list.
pub(crate) struct Cut {
    pub(crate) line: usize,
    pub(crate) source: String,
    pub(crate) start: f64,
    pub(crate) end: f64,
    /// Parsed like the Python, which does not read it either.
    #[allow(dead_code)]
    pub(crate) label: String,
    pub(crate) start_text: String,
    pub(crate) end_text: String,
}

/// Seconds between the asked and the real length that need no word (one AAC frame per part is normal).
pub(crate) const LENGTH_TOLERANCE: f64 = 0.5;

/// Seconds, or `None` when the text is not a timecode.
pub(crate) fn parse_timecode(s: &str) -> Option<f64> {
    let m = TC_RX.get()?.match_start(text::strip(s))?;
    let secs = text::py_float(m.group_str(3))?;
    let mins = m.group(2);
    let hours = m.group(1);
    if mins.is_some() {
        let mins_v = text::py_int(mins.unwrap_or("0")).unwrap_or(0);
        if secs >= 60.0 || (hours.is_some() && mins_v >= 60) {
            return None;
        }
    }
    let h = hours.and_then(text::py_int).unwrap_or(0);
    let mi = mins.and_then(text::py_int).unwrap_or(0);
    Some(h as f64 * 3600.0 + mi as f64 * 60.0 + secs)
}

/// `HH:MM:SS.mmm`.
pub(crate) fn format_timecode(seconds: f64) -> String {
    let mut whole = num::trunc(seconds);
    let mut ms = num::round_int((seconds - whole as f64) * 1000.0).unwrap_or(0);
    if ms == 1000 {
        whole += 1;
        ms = 0;
    }
    format!("{:02}:{:02}:{:02}.{:03}", whole.div_euclid(3600), whole.rem_euclid(3600).div_euclid(60), whole.rem_euclid(60), ms)
}

/// `(cuts, errors)`.
pub(crate) fn parse_cutlist(src: &str) -> (Vec<Cut>, Vec<Finding>) {
    let mut cuts = Vec::new();
    let mut errors = Vec::new();
    for (k, raw) in text::splitlines(src, false).into_iter().enumerate() {
        let n = k + 1;
        let body = text::strip(raw.split_once('#').map_or(raw, |(a, _)| a));
        if body.is_empty() {
            continue;
        }
        let parts: Vec<&str> = body.split('|').map(text::strip).collect();
        let (Some(&p0), Some(&p1), Some(&p2)) = (parts.first(), parts.get(1), parts.get(2)) else {
            errors.push(Finding::new(
                "FAIL",
                "C05",
                n,
                "write one cut as: source | in | out | label (3 or 4 fields separated by '|')".to_owned(),
            ));
            continue;
        };
        if parts.len() > 4 || p0.is_empty() {
            errors.push(Finding::new(
                "FAIL",
                "C05",
                n,
                "write one cut as: source | in | out | label (3 or 4 fields separated by '|')".to_owned(),
            ));
            continue;
        }
        let (start, end) = (parse_timecode(p1), parse_timecode(p2));
        let (Some(start), Some(end)) = (start, end) else {
            let bad = if start.is_none() { p1 } else { p2 };
            errors.push(Finding::new(
                "FAIL",
                "C04",
                n,
                format!(
                    "timecode {} not readable; use SS, MM:SS or HH:MM:SS with at most 3 decimals",
                    text::repr(bad)
                ),
            ));
            continue;
        };
        cuts.push(Cut {
            line: n,
            source: p0.to_owned(),
            start,
            end,
            label: parts.get(3).map_or_else(String::new, |s| (*s).to_owned()),
            start_text: p1.to_owned(),
            end_text: p2.to_owned(),
        });
    }
    (cuts, errors)
}

fn resolve(base_dir: &str, source: &str) -> String {
    fs::normcase(&fs::abspath(&Path::new(base_dir).join(source)).to_string_lossy())
}

/// The findings C01 to C03 for the cuts.
pub(crate) fn check(cuts: &[Cut], base_dir: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut seen_missing: Vec<String> = Vec::new();
    for cut in cuts {
        let path = resolve(base_dir, &cut.source);
        if !Path::new(&path).is_file() && !seen_missing.contains(&path) {
            seen_missing.push(path);
            out.push(Finding::new(
                "FAIL",
                "C01",
                cut.line,
                format!("source {} not found under {base_dir}; fix the path or pass --base-dir", text::repr(&cut.source)),
            ));
        }
        if cut.end <= cut.start {
            out.push(Finding::new(
                "FAIL",
                "C02",
                cut.line,
                format!("out ({}) must be later than in ({})", cut.end_text, cut.start_text),
            ));
        }
    }
    // C03: a part that comes again later (an opening taken from the clip) is cut on its own and plays as asked: CHECK. Two
    // cuts that follow each other, where the second starts inside the first and goes on, jump back at the join: FAIL
    let keys: Vec<String> = cuts.iter().map(|c| resolve(base_dir, &c.source)).collect();
    let real = |c: &Cut| c.end > c.start;
    for (j, (b, key)) in cuts.iter().zip(&keys).enumerate().filter(|(_, (c, _))| real(c)) {
        let before = cuts.iter().zip(&keys).enumerate().take(j);
        let mut same = before.filter(|(_, (a, k))| real(a) && *k == key && a.start < b.end && b.start < a.end).map(|(i, (a, _))| (i, a));
        let Some((first, a)) = same.next() else { continue };
        let last = same.next_back().unwrap_or((first, a));
        if last.0 + 1 == j && last.1.start < b.start && last.1.end < b.end {
            let twice = format_timecode(last.1.end - b.start);
            out.push(Finding::new(
                "FAIL",
                "C03",
                b.line,
                format!(
                    "cut at line {} overlaps the cut at line {} of the same source: the join jumps back and shows {twice} twice; start it at {}",
                    b.line, last.1.line, last.1.end_text
                ),
            ));
        } else {
            out.push(Finding::new(
                "CHECK",
                "C03",
                b.line,
                format!(
                    "cut at line {} shows a part of the same source again that the cut at line {} shows; right for an opening or a repeat, otherwise change one of the two",
                    b.line, a.line
                ),
            ));
        }
    }
    out
}

/// C08: a cut that leaves the source, whose length `seconds` tells (`None` = not known, no finding).
pub(crate) fn check_lengths(cuts: &[Cut], base_dir: &str, seconds: &dyn Fn(&str) -> Option<f64>) -> Vec<Finding> {
    let mut known: Vec<(String, Option<f64>)> = Vec::new();
    let mut out = Vec::new();
    for cut in cuts.iter().filter(|c| c.end > c.start) {
        let path = resolve(base_dir, &cut.source);
        let length = match known.iter().find(|(p, _)| *p == path) {
            Some((_, l)) => *l,
            None => {
                let l = if Path::new(&path).is_file() { seconds(&path) } else { None };
                known.push((path, l));
                l
            }
        };
        let Some(length) = length else { continue };
        let shown = format_timecode(length);
        if cut.start >= length {
            let msg = format!("in ({}) is at or after the end of the source ({shown}): the part would be empty", cut.start_text);
            out.push(Finding::new("FAIL", "C08", cut.line, msg));
        } else if cut.end > length + LENGTH_TOLERANCE {
            let msg = format!(
                "out ({}) is after the end of the source ({shown}): the part would be {:.2} s long, not {:.2} s",
                cut.end_text,
                length - cut.start,
                cut.end - cut.start
            );
            out.push(Finding::new("CHECK", "C08", cut.line, msg));
        }
    }
    out
}

/// The default `--base-dir`: the folder of the cut list.
pub(crate) fn default_base(file: &str) -> String {
    dirname(&fs::abspath(Path::new(file)).to_string_lossy())
}

/// `q video cutlist-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let file = a.pos("file").unwrap_or("");
    let limit = a.int("limit").unwrap_or(30);
    let src = match read_utf8_sig(file) {
        Ok(s) => s,
        Err(name) => {
            out::line(&format!("cutlist_check: cannot read {file} ({name}); give an existing UTF-8 text file"));
            return Ok(2);
        }
    };
    let base = a.value("base-dir").filter(|s| !s.is_empty()).map_or_else(|| default_base(file), str::to_owned);
    let (cuts, errors) = parse_cutlist(&src);
    let mut findings = errors;
    findings.extend(check(&cuts, &base));
    let ffmpeg = proc::which("ffmpeg").map(|p| p.to_string_lossy().into_owned());
    if let Some(ffmpeg) = &ffmpeg {
        findings.extend(check_lengths(&cuts, &base, &|f| super::cut_commands::length(ffmpeg, f)));
    }
    let unread = if ffmpeg.is_none() { "; no ffmpeg: length of the sources not checked" } else { "" };
    let kept: f64 = cuts.iter().filter(|c| c.end > c.start).map(|c| c.end - c.start).fold(0.0, |a, b| a + b); // Python `sum` starts at int 0, not -0.0
    let e = Emit {
        tool: "cutlist_check",
        summary: format!("{} cut(s), {kept:.1} s kept{unread}", cuts.len()),
        with_check: true,
        out_file: a.value("out").filter(|s| !s.is_empty()),
        force: a.flag("force"),
        json: a.flag("json"),
        limit,
        full_list: format!("q video cutlist-check {file} --out report.txt"),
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
    fn timecodes() {
        assert_eq!(parse_timecode("1:05"), Some(65.0));
        assert_eq!(parse_timecode("01:02:03.5"), Some(3723.5));
        assert_eq!(parse_timecode("1:90"), None);
        assert_eq!(parse_timecode("00:75:00:00"), None);
        assert_eq!(parse_timecode("5.12345"), None);
        assert_eq!(parse_timecode("-5"), None);
        assert_eq!(format_timecode(3723.5), "01:02:03.500");
        assert_eq!(format_timecode(1.9996), "00:00:02.000");
    }

    /// The findings of a list without C01 (the clips do not exist).
    fn found(list: &str) -> Vec<String> {
        let (cuts, errs) = parse_cutlist(list);
        assert!(errs.is_empty());
        check(&cuts, ".").iter().filter(|f| f.code != "C01").map(|f| f.text()).collect()
    }

    #[test]
    fn overlap_and_range() {
        assert_eq!(
            found("a.mp4 | 0 | 5\na.mp4 | 4 | 9 | x # note\n# only a comment\nb | 9 | 3\n"),
            vec![
                "FAIL C02 line 4: out (3) must be later than in (9)".to_owned(),
                "FAIL C03 line 2: cut at line 2 overlaps the cut at line 1 of the same source: the join jumps back and shows 00:00:01.000 twice; start it at 5".to_owned()
            ]
        );
        assert_eq!(found("a | 0 | 5\na | 5 | 9\nb | 2 | 4\n"), Vec::<String>::new());
    }

    #[test]
    fn a_part_used_again_is_only_a_check() {
        for list in [
            "a | 0:02 | 0:03 | teaser\na | 0:00 | 0:04 | full\n",
            "a | 0 | 2\na | 0 | 9\n",
            "a | 0 | 4\na | 0 | 4\n",
            "a | 0 | 9\na | 2 | 3\n",
            "a | 0 | 5\nb | 0 | 1\na | 4 | 9\n",
        ] {
            let f = found(list);
            assert!(f.len() == 1 && f[0].starts_with("CHECK C03 line "), "{list}: {f:?}");
        }
        // an opening, and further down a real slip
        let f = found("a | 7 | 8\na | 0 | 5\na | 4 | 9\n");
        assert!(f.len() == 1 && f[0].starts_with("FAIL C03 line 3: cut at line 3 overlaps the cut at line 2"), "{f:?}");
    }

    #[test]
    fn a_cut_after_the_end_of_its_source_is_found_before_rendering() {
        let dir = fs::temp_dir("cl_").unwrap();
        std::fs::write(dir.join("a.mp4"), "x").unwrap();
        let base = dir.to_string_lossy().into_owned();
        let of = |list: &str, seconds: Option<f64>| -> Vec<String> {
            check_lengths(&parse_cutlist(list).0, &base, &|_| seconds).iter().map(Finding::text).collect()
        };
        assert_eq!(
            of("a.mp4 | 1 | 8.5\n", Some(5.0)),
            ["CHECK C08 line 1: out (8.5) is after the end of the source (00:00:05.000): the part would be 4.00 s long, not 7.50 s"]
        );
        assert_eq!(
            of("a.mp4 | 0:06 | 0:08\n", Some(5.0)),
            ["FAIL C08 line 1: in (0:06) is at or after the end of the source (00:00:05.000): the part would be empty"]
        );
        assert_eq!(of("a.mp4 | 0 | 5.04\n", Some(5.0)), Vec::<String>::new());
        assert_eq!(of("a.mp4 | 0 | 9\n", None), Vec::<String>::new());
        assert_eq!(of("gone.mp4 | 0 | 9\n", Some(5.0)), Vec::<String>::new());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
