//! Port of plugins/q-video/skills/cut/scripts/q video cutlist-check @a75a22bf85ff (RS-15).
//!
//! Read-only check of a cut list: `source | in | out | label` per line, `#` starts a comment. Findings
//! `FAIL C<nn> line <n>: <message>`. Exit 0 = no FAIL, 1 = at least one FAIL, 2 = unreadable input.

use super::{Emit, Finding, dirname, read_utf8_sig};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::re::StaticRe;
use qlib::{fs, num, out, re_static, text};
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
    // dict in order of first appearance
    let mut by_source: Vec<(String, Vec<&Cut>)> = Vec::new();
    for cut in cuts.iter().filter(|c| c.end > c.start) {
        let key = resolve(base_dir, &cut.source);
        match by_source.iter_mut().find(|(k, _)| *k == key) {
            Some((_, g)) => g.push(cut),
            None => by_source.push((key, vec![cut])),
        }
    }
    for (_, group) in &mut by_source {
        group.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.end.total_cmp(&b.end)));
        for pair in group.windows(2) {
            if let (Some(a), Some(b)) = (pair.first(), pair.get(1))
                && b.start < a.end
            {
                out.push(Finding::new(
                    "FAIL",
                    "C03",
                    a.line.max(b.line),
                    format!("cut at line {} overlaps the cut at line {} of the same source", b.line, a.line),
                ));
            }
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
    let kept: f64 = cuts.iter().filter(|c| c.end > c.start).map(|c| c.end - c.start).fold(0.0, |a, b| a + b); // Python `sum` starts at int 0, not -0.0
    let e = Emit {
        tool: "cutlist_check",
        summary: format!("{} cut(s), {kept:.1} s kept", cuts.len()),
        with_check: false,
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

    #[test]
    fn overlap_and_range() {
        let (cuts, errs) = parse_cutlist("a.mp4 | 0 | 5\na.mp4 | 4 | 9 | x # note\n# only a comment\nb | 9 | 3\n");
        assert!(errs.is_empty());
        assert_eq!(cuts.len(), 3);
        let c: Vec<String> = check(&cuts, ".").iter().filter(|f| f.code != "C01").map(|f| f.text()).collect();
        assert_eq!(
            c,
            vec![
                "FAIL C02 line 4: out (3) must be later than in (9)".to_owned(),
                "FAIL C03 line 2: cut at line 2 overlaps the cut at line 1 of the same source".to_owned()
            ]
        );
    }
}
