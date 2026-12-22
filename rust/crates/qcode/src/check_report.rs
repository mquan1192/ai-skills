//! Port of plugins/q-code/skills/debug/scripts/check_report.py @0d65d8c92ca6 (RS-12).
//!
//! Shape check of a debug report (rules D01-D03). D02 takes more than the script did: a file without an extension
//! (`Makefile:12`), and for a cause outside the code a line `Evidence: <command> -> <output>`. Read-only. Exit 0 = no FAIL, 1 = FAIL, 2 = unreadable.

use crate::shortcuts::os_error_text;
use qlib::args::{self, Pos, Spec};
use qlib::err::QErr;
use qlib::re::{StaticRe, flags};
use qlib::{fs, out, re_static, text};

re_static!(LOCATION, r"[^\s:|`]+\.\w+:\d+|\b(?:[A-Z][A-Za-z]*file|BUILD|WORKSPACE):\d+");
// the command stands in a code span or before the arrow
re_static!(EVIDENCE, r"^[\s>*-]*Evidence\s*\**\s*:\s*\**\s*(?:`[^`\n]+`|\S.*(?:→|->)\s*\S)", flags::I | flags::M);
// T-2: no trailing `\n`, the subject is one line of `splitlines`.
re_static!(HEADING, r"^#{1,6}\s+(.+?)\s*$");
re_static!(CAUSE, r"cause\b", flags::I);
re_static!(NOT_REVIEWED, r"not\s+reviewed", flags::I);
re_static!(NOT_CHECKED, r"not\s+checked", flags::I);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&LOCATION, &EVIDENCE, &HEADING, &CAUSE, &NOT_REVIEWED, &NOT_CHECKED]
}

const SPEC: Spec = Spec::new("q code check-report", &[], &[Pos::one("report")]);

/// `(heading, body)` of each section.
fn sections(src: &str) -> Vec<(&str, String)> {
    let mut result: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text::splitlines(src, false) {
        if let Some(m) = HEADING.get().and_then(|r| r.match_start(line)) {
            result.push((m.group_str(1), Vec::new()));
        } else if let Some(last) = result.last_mut() {
            last.1.push(line);
        }
    }
    result.into_iter().map(|(h, b)| (h, b.join("\n"))).collect()
}

/// The output lines and the number of FAIL lines.
fn run(report: &str) -> (Vec<String>, usize) {
    let hit = |re: &StaticRe, s: &str| re.get().is_some_and(|r| r.is_match(s));
    let mut lines = Vec::new();
    let mut fails = 0;
    let secs = sections(report);
    let causes: Vec<&str> = secs
        .iter()
        .filter(|(h, _)| CAUSE.get().is_some_and(|r| r.match_start(h).is_some()))
        .map(|(_, b)| b.as_str())
        .collect();
    if causes.is_empty() || text::strip(&causes.concat()).is_empty() {
        fails += 1;
        lines.push("FAIL D01: no section 'Cause' (or it is empty)".to_owned());
    } else if ![&LOCATION, &EVIDENCE].iter().any(|p| hit(p, &causes.join("\n"))) {
        fails += 1;
        lines.push(
            "FAIL D02: the Cause has no source citation file:line and no line 'Evidence: <command> -> <output>': a finding without a citation is dropped".to_owned(),
        );
    }
    if !secs.iter().any(|(h, _)| hit(&NOT_REVIEWED, h)) {
        lines.push(
            if secs.iter().any(|(h, _)| hit(&NOT_CHECKED, h)) {
                "CHECK D03: heading 'Not checked and risks' is the old name; use 'Not reviewed, with reason' (accepted for now)"
            } else {
                "CHECK D03: no section 'Not reviewed, with reason': list what was not run or read and why, or write 'nothing left out'"
            }
            .to_owned(),
        );
    }
    lines.push(format!("check_report: {} section(s), {fails} FAIL", secs.len()));
    (lines, fails)
}

/// `q code check-report REPORT.md`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let path = a.pos("report").unwrap_or_default();
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            out::line(&format!("check_report: {}", os_error_text(&e, path)));
            return Ok(2);
        }
    };
    // A file that is not UTF-8 ended the script with a traceback (exit 1).
    let src = fs::universal_newlines(&fs::decode(bytes)?);
    let (lines, fails) = run(src.strip_prefix('\u{feff}').unwrap_or(&src));
    out::line(&lines.join("\n"));
    Ok(i32::from(fails > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn cause_needs_a_location() {
        let (l, f) = run("## Cause\nsomewhere\n## Not reviewed, with reason\nnothing\n");
        assert_eq!((f, l.len()), (1, 2));
        for (cause, fails) in [
            ("src/a.py:3", 0),
            ("Makefile:12", 0),
            ("`ci/Dockerfile:8`", 0),
            ("- **Evidence:** `printenv TOKEN` → empty", 0),
            ("Evidence: node --version -> v16.0.0", 0),
            ("localhost:8080 does not answer", 1),
            ("Evidence: it looks like the network", 1),
            ("No evidence: `x`", 1),
        ] {
            assert_eq!(run(&format!("# Cause\n{cause}\n# Not reviewed\nx\n")).1, fails, "{cause}");
        }
    }
}
