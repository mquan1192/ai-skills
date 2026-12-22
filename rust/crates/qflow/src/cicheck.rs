//! Port of plugins/q-flow/scripts/cardflow/cicheck.py @212ac83ccf3d (RS-08).
//!
//! `q flow ci-check`: the check a CI job runs on a project that uses Q Kit. Writes nothing.
//!
//! 1. Secret scan (the rules of the gate) over every file of the project, except the folder names of zones.ignore, the
//!    trash and process-log folders, binary files and files over 5 MB (listed as skipped). Only file, line and rule
//!    are printed, never the value. A text file whose encoding is not known is named too: only its ASCII text is safe
//!    to compare.
//! 2. Every gate.tests command of the config, the way the gate runs them (platform shell, cwd, timeout_s).
//!
//! No receipt, no log: a CI machine checks; the gate of a card stays the release proof. A project without gate.tests
//! FAILs (a CI check that runs no test proves nothing); --allow-no-tests lets the secret scan alone pass.
//! Exit code: 0 PASS, 1 FAIL, 2 wrong input (the message says how to fix it).

use crate::core::{self, DOT, Project, out};
use crate::gate;
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::obj;
use qlib::pyjson::{self, Value};

const MAX_BYTES: u64 = 5 * 1024 * 1024;
const TAIL_LINES: usize = 8;
const HELP: &str = include_str!("data/help/ci-check.txt");

struct Secret {
    file: String,
    line: usize,
    rule: &'static str,
}

struct Checked {
    secrets: Vec<Secret>,
    /// File, why.
    skipped: Vec<(String, &'static str)>,
    /// Name, run.
    tests: Vec<(String, gate::Ran)>,
    reasons: Vec<String>,
}

type Scan = (Vec<Secret>, Vec<(String, &'static str)>);

fn scan_secrets(p: &Project) -> Result<Scan, QErr> {
    let own: Vec<String> =
        ["trash", "process_log"].iter().filter_map(|k| p.rel(k).ok()).map(|r| r.to_lowercase() + "/").collect();
    let (mut hits, mut skipped) = (Vec::new(), Vec::new());
    for e in core::path_list_under(&p.root, &p.zone_ignore()?)? {
        let low = e.rel.to_lowercase();
        if own.iter().any(|r| low.starts_with(r)) {
            continue;
        }
        if e.length > MAX_BYTES {
            skipped.push((e.rel, "over 5 MB"));
            continue;
        }
        let data = core::read_bytes(&e.full)?;
        let utf16 = data.starts_with(b"\xff\xfe") || data.starts_with(b"\xfe\xff");
        if !utf16 && data.iter().take(8000).any(|b| *b == 0) {
            skipped.push((e.rel, "binary"));
            continue;
        }
        let known = qlib::enc::decode_any(&data).map(|(t, _)| t);
        if known.is_none() {
            skipped.push((e.rel.clone(), "unknown encoding: only its ASCII text was scanned"));
        }
        let t = known.unwrap_or_else(|| core::decode_text(&data));
        let found = core::find_secrets_in_text(&t).into_iter();
        hits.extend(found.map(|(line, rule)| Secret { file: e.rel.clone(), line, rule }));
    }
    Ok((hits, skipped))
}

fn check(p: &Project, allow_no_tests: bool) -> Result<Checked, QErr> {
    let declared = gate::gate_tests(p)?; // a wrong config is told before the scan
    let (secrets, skipped) = scan_secrets(p)?;
    let tests: Vec<(String, gate::Ran)> =
        declared.into_iter().map(|t| (t.name.clone(), gate::run_declared(p, &t))).collect();
    let mut reasons = Vec::new();
    if !secrets.is_empty() {
        reasons.push(format!("secret scan: {} finding(s)", secrets.len()));
    }
    let failed = tests.iter().filter(|(_, r)| r.result != "PASS").count();
    if failed > 0 {
        reasons.push(format!("tests: {failed} of {} not PASS", tests.len()));
    }
    if tests.is_empty() && !allow_no_tests {
        reasons.push("no tests: the config has no gate.tests command (add one, or run with --allow-no-tests)".into());
    }
    Ok(Checked { secrets, skipped, tests, reasons })
}

impl Checked {
    fn result(&self) -> &'static str {
        if self.reasons.is_empty() { "PASS" } else { "FAIL" }
    }

    fn json(&self) -> Value {
        let secret = |h: &Secret| obj! {"file" => h.file.as_str(), "line" => h.line, "rule" => h.rule};
        let skipped = |(file, why): &(String, &str)| obj! {"file" => file.as_str(), "why" => *why};
        let test =
            |(name, r): &(String, gate::Ran)| obj! {"name" => name.as_str(), "exit" => r.exit, "result" => r.result};
        obj! {
            "result" => self.result(),
            "secrets" => self.secrets.iter().map(secret).collect::<Vec<Value>>(),
            "skipped" => self.skipped.iter().map(skipped).collect::<Vec<Value>>(),
            "tests" => self.tests.iter().map(test).collect::<Vec<Value>>(),
            "reasons" => self.reasons.clone(),
        }
    }

    fn report(&self) {
        for h in &self.secrets {
            out(format!("SECRET {}:{} ({}) - value not shown", h.file, h.line, h.rule));
        }
        for (file, why) in &self.skipped {
            out(format!("SKIPPED {file} ({why})"));
        }
        let passed = |r: &gate::Ran| r.result == "PASS";
        for (name, r) in self.tests.iter().filter(|(_, r)| !passed(r)) {
            out(format!("TEST {} {name} (exit {})", r.result, r.exit));
            for line in r.tail.iter().skip(r.tail.len().saturating_sub(TAIL_LINES)) {
                // a test's own output can carry anything
                let shown = if core::find_secrets_in_text(line).is_empty() { line } else { "[MASKED line]" };
                out(format!("   {shown}"));
            }
        }
        for r in &self.reasons {
            out(format!("  - {r}"));
        }
        out(format!(
            "ci-check: {} {DOT} secrets {} {DOT} tests {}/{} PASS",
            self.result(),
            self.secrets.len(),
            self.tests.iter().filter(|(_, r)| passed(r)).count(),
            self.tests.len()
        ));
    }
}

const SPEC: Spec = Spec::new(
    "q flow ci-check",
    &[Opt::flag("help").short('h'), Opt::flag("allow-no-tests"), Opt::flag("json"), Opt::value("root")],
    &[],
);

/// `q flow ci-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)?.filter(|a| !a.flag("help")) else {
        qlib::out::text(HELP);
        return Ok(0);
    };
    let checked = core::resolve_root(a.value("root").unwrap_or(""))
        .and_then(|root| Project::new(&root))
        .and_then(|p| check(&p, a.flag("allow-no-tests")));
    let c = match checked {
        Ok(c) => c,
        Err(e) => {
            out(core::message_of(&e));
            return Ok(2);
        }
    };
    if a.flag("json") {
        out(pyjson::dumps(&c.json(), pyjson::Opts::utf8()));
    } else {
        c.report();
    }
    Ok(i32::from(!c.reasons.is_empty()))
}

#[cfg(test)]
mod tests;
