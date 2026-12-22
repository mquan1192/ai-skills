//! How many tests a runner says it ran, for the gate receipt; skipped tests did not run. A command that ends with exit
//! code 0 may have run no test at all; the receipt shows the number, and "unknown" (`null`) for an output that no rule
//! below knows.

use qlib::re::StaticRe;
use qlib::{re_static, text};

// T-2: every pattern is used on one line of the output, without its newline
re_static!(COLOUR, r"\x1b\[[0-9;]*m");
// lines that hold the numbers themselves: the sum of the groups
re_static!(CARGO, r"^test result: \w+\. (\d+) passed; (\d+) failed");
re_static!(UNITTEST, r"^Ran (\d+) tests? in ");
re_static!(TAP, "^(?:#|\u{2139}) (?:pass|fail) ([0-9]+)$");
re_static!(DOTNET, r"^\s*(?:Passed|Failed)!\s+- Failed:\s+(\d+), Passed:\s+(\d+), Skipped:");
re_static!(DOTNET_NEW, r"^\s*Test summary: total: \d+, failed: (\d+), succeeded: (\d+), skipped: ");
// lines with parts in any order: the sum of `<n> passed` and `<n> failed`
re_static!(PYTEST, r"^=* ?\d+ [a-z]+(?:, \d+ [a-z]+)* in [\d.]+s(?: \([\d:]+\))? ?=*$");
re_static!(JEST, r"^\s*Tests:?\s+\d+ (?:passed|failed|skipped|todo|total)\b");
re_static!(PART, r"(\d+) (?:passed|failed|xfailed|xpassed)\b");
re_static!(MAVEN, r"^(?:\[\w+\]\s+)?Tests run: (\d+), Failures: \d+, Errors: \d+, Skipped: (\d+)\s*$");
re_static!(
    NONE,
    r"^=* ?no tests ran in |^No tests? (?:files? )?found\b|^No test is available in |^(?:\[\w+\]\s+)?No tests to run\.$"
);
re_static!(GO_LOUD, r"^=== RUN\s");
re_static!(GO_ONE, r"^\s*--- (?:PASS|FAIL): ");
re_static!(GO_NONE, r"\t\[no test files\]$|\[no tests to run\]$");
re_static!(GO_PACKAGE, r"^(?:ok|FAIL)\s+\S+\s+(?:[\d.]+s|\(cached\))");

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &COLOUR,
        &CARGO,
        &UNITTEST,
        &TAP,
        &DOTNET,
        &DOTNET_NEW,
        &PYTEST,
        &JEST,
        &PART,
        &MAVEN,
        &NONE,
        &GO_LOUD,
        &GO_ONE,
        &GO_NONE,
        &GO_PACKAGE,
    ]
}

/// The groups of the pattern as numbers; `None` when the line does not match.
fn numbers(r: &StaticRe, line: &str) -> Option<Vec<u64>> {
    let m = r.get()?.search(line)?;
    Some((1..m.groups_len() + 1).filter_map(|i| m.group(i)?.parse::<u64>().ok()).collect())
}

fn hit(r: &StaticRe, line: &str) -> bool {
    r.get().is_some_and(|r| r.is_match(line))
}

/// The number that one summary line gives.
fn summary(line: &str) -> Option<u64> {
    let sum = [&CARGO, &UNITTEST, &TAP, &DOTNET, &DOTNET_NEW].into_iter().find_map(|r| numbers(r, line));
    if let Some(n) = sum {
        return Some(n.iter().sum());
    }
    if hit(&PYTEST, line) || hit(&JEST, line) {
        let parts = PART.get().into_iter().flat_map(|r| r.find_iter(line));
        return Some(parts.filter_map(|m| m.group(1)?.parse::<u64>().ok()).sum());
    }
    if let Some([all, skipped]) = numbers(&MAVEN, line).as_deref() {
        return Some(all.saturating_sub(*skipped));
    }
    hit(&NONE, line).then_some(0)
}

/// The sum over all summary lines (cargo prints one for each test program). `None` = not known.
pub fn count(output: &str) -> Option<u64> {
    let mut sum = None::<u64>;
    let (mut go_loud, mut go_ran, mut go_none, mut go_package) = (false, 0u64, false, false);
    for raw in output.lines() {
        let clean = COLOUR.get().map(|r| r.sub_fn(raw, 0, |_| String::new())).unwrap_or_default();
        let line = text::rstrip(&clean);
        if let Some(n) = summary(line) {
            sum = Some(sum.unwrap_or(0).saturating_add(n));
        }
        go_loud |= hit(&GO_LOUD, line);
        go_ran += u64::from(hit(&GO_ONE, line));
        if hit(&GO_NONE, line) {
            go_none = true;
        } else {
            go_package |= hit(&GO_PACKAGE, line);
        }
    }
    // without -v, `go test` names the packages but not how many tests ran, so the whole number is unknown
    match (go_loud, go_package, go_none) {
        (true, ..) => Some(sum.unwrap_or(0).saturating_add(go_ran)),
        (false, true, _) => None,
        (false, false, true) => Some(sum.unwrap_or(0)),
        (false, false, false) => sum,
    }
}
