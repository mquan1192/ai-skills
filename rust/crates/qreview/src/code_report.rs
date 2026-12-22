//! Port of plugins/q-review/skills/code/scripts/check_report.py @58407d6f38b2 (RS-12).

use crate::design_report::{cells, is_rule_row, re, read_report};
use qlib::err::QErr;
use qlib::re::flags;
use qlib::{args, out, re_static, text};
use std::collections::BTreeSet;

const SEVERITY: [&str; 3] = ["Critical", "Major", "Minor"];
const VERDICT: [&str; 4] = ["Met", "Partly", "Not met", "Not checked"];

re_static!(FID, r"^CR-(\d+)$", 0);
re_static!(LOCATION, r"[^\s:|]+:\d+", 0);
re_static!(TESTNAME, r"test|::|\(\)", flags::I);
re_static!(HEADING, r"^#{1,6}\s+(.+)$", flags::M);
re_static!(NOT_REVIEWED, r"not\s+reviewed", flags::I);
re_static!(NOT_CHECKED, r"not\s+checked", flags::I);

fn check(report: &str) -> Result<(Vec<String>, usize), QErr> {
    let mut lines: Vec<String> = Vec::new();
    let mut fails = 0;
    let mut fail = |lines: &mut Vec<String>, rule: &str, message: String| {
        fails += 1;
        lines.push(format!("FAIL {rule}: {message}"));
    };
    let (fid_re, location) = (re(&FID)?, re(&LOCATION)?);
    let (mut findings, mut axis_s, mut outside) = (Vec::new(), Vec::new(), Vec::new());
    for line in text::splitlines(report, false) {
        if !text::lstrip(line).starts_with('|') {
            outside.push(line);
            continue;
        }
        let parts = cells(line);
        if is_rule_row(&parts)? {
            continue;
        }
        if parts.first().is_some_and(|c| fid_re.match_start(c).is_some()) {
            findings.push(parts);
        } else if parts.len() >= 3 && parts.get(1).is_some_and(|c| VERDICT.contains(c)) {
            axis_s.push(parts);
        }
    }
    let mut seen = BTreeSet::new();
    for parts in &findings {
        let fid = parts.first().copied().unwrap_or_default();
        if !seen.insert(fid) {
            fail(&mut lines, "C01", format!("{fid} appears twice"));
        }
        let &[_, sev, rule, loc, quote, fix] = parts.as_slice() else {
            let n = parts.len();
            fail(&mut lines, "C01", format!("{fid} has {n} cells, expected 6 (ID, severity, rule, location, quote, fix)"));
            continue;
        };
        if !SEVERITY.contains(&sev) {
            fail(&mut lines, "C02", format!("{fid}: severity {} is not Critical / Major / Minor", text::repr(sev)));
        }
        for (name, value) in [("rule", rule), ("quote", quote), ("fix", fix)] {
            if value.is_empty() || value == "-" || value == "—" {
                fail(&mut lines, "C02", format!("{fid}: {name} is empty"));
            }
        }
        if !location.is_match(loc) {
            fail(&mut lines, "C03", format!(
                "{fid}: location {} is not file:line: a finding without a source citation is dropped",
                text::repr(loc)
            ));
        }
    }
    let testname = re(&TESTNAME)?;
    for parts in &axis_s {
        let &[item, verdict, evid, ..] = parts.as_slice() else { continue };
        if verdict != "Not checked" && !(location.is_match(evid) || testname.is_match(evid)) {
            fail(&mut lines, "C04", format!(
                "axis S item {}: {verdict} without evidence (file:line or a test name)",
                text::repr(item)
            ));
        }
    }
    let joined = outside.join("\n");
    let heads = re(&HEADING)?.findall(&joined);
    let (reviewed, checked) = (re(&NOT_REVIEWED)?, re(&NOT_CHECKED)?);
    if !heads.iter().any(|h| reviewed.is_match(h)) {
        lines.push(if heads.iter().any(|h| checked.is_match(h)) {
            "CHECK C05: heading 'NOT CHECKED' is the old name; use 'Not reviewed, with reason' (accepted for now)".to_owned()
        } else {
            "CHECK C05: no section 'Not reviewed, with reason': list what was not reviewed and why, or write that nothing was left out".to_owned()
        });
    }
    lines.push(format!("check_report: {} finding(s), {} axis S row(s), {fails} FAIL", findings.len(), axis_s.len()));
    Ok((lines, fails))
}

const SPEC: args::Spec = args::Spec::new("q review code-check-report", &[], &[args::Pos::one("report")]);

/// `q review code-check-report …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let report = match read_report(a.pos("report").unwrap_or_default()) {
        Ok(r) => r,
        Err(why) => {
            out::line(&format!("check_report: {why}"));
            return Ok(2);
        }
    };
    let (lines, fails) = check(&report)?;
    out::line(&lines.join("\n"));
    Ok(i32::from(fails > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_rows() {
        let report = "| CR-01 | Major | r | a.py:3 | q | f |\n| item | Met | trust me |\n## Not reviewed, with reason\n";
        let (lines, fails) = check(report).unwrap_or_default();
        assert_eq!(fails, 1, "{lines:?}");
        assert!(lines.first().is_some_and(|l| l.starts_with("FAIL C04")));
    }

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&[&FID, &LOCATION, &TESTNAME, &HEADING, &NOT_REVIEWED, &NOT_CHECKED]).is_empty());
    }
}
