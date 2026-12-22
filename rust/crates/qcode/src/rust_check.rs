//! Port of plugins/q-code/skills/rust/scripts/rust_check.py @4f56cabb3d8b (RS-12).
//!
//! cargo fmt / check / clippy / test in a fixed order, `--offline`; dry run unless `--apply`. Differs from the script on
//! purpose: every member of a workspace is checked, rustup installs nothing, and a build that fails shows its first
//! errors, not the last lines. `--rules` lists candidates for the rules of the pack; they never fail the check.

use crate::go_check::{
    Step, cap, commands_json, float_opt, list_json, pick_steps, report_steps, required, run_steps, usage_error,
};
use crate::lint::{self, RUST_ENV};
use crate::pack::{self, Rule};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson;
use qlib::{obj, out, proc};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const PROG: &str = "q code rust-check";
const ORDER: [&str; 4] = ["fmt", "check", "clippy", "test"];
/// With `--rules`: the lints of the rule pack get a step of their own, without `-D warnings`.
const ORDER_RULES: [&str; 5] = ["fmt", "check", "clippy", "test", "rules"];
/// Errors shown of a build that fails.
const SHOW_ERRORS: usize = 20;
const SPEC: Spec = Spec::new(
    PROG,
    &[
        Opt::value("project"),
        Opt::value("cargo"),
        Opt::value("steps"),
        Opt::value("timeout"),
        Opt::flag("json"),
        Opt::flag("apply"),
        Opt::flag("rules"),
    ],
    &[],
);

fn step_args(step: &str) -> &'static [&'static str] {
    match step {
        "fmt" => &["fmt", "--check"],
        "check" => &["check", "--offline", "--workspace", "--all-targets", "--message-format=short"],
        "clippy" => &[
            "clippy", "--offline", "--workspace", "--all-targets", "--message-format=short", "--", "-D", "warnings",
        ],
        _ => &["test", "--offline", "--workspace"],
    }
}

/// The first errors of a build in the short format, one line each; none = keep the last lines.
fn first_errors(body: &str) -> Vec<String> {
    let is_error = |l: &&str| l.contains(": error: ") || l.contains(": error[") || l.starts_with("error");
    body.lines().filter(is_error).take(SHOW_ERRORS).map(str::to_owned).collect()
}

/// The candidates of the pack, one line per rule with its first place.
fn candidates(rules: &[&Rule], job: &lint::Job, project: &str, timeout: f64) -> Vec<String> {
    let found = match lint::run(rules, job, timeout) {
        Ok(f) => f,
        Err(why) => return vec![format!("rules: not complete: {why}")],
    };
    let root = qlib::fs::abspath(Path::new(project));
    let mut by_code: BTreeMap<&str, BTreeSet<(String, usize)>> = BTreeMap::new();
    for m in found {
        let path = m.path.strip_prefix(&root).unwrap_or(&m.path);
        by_code.entry(m.code).or_default().insert((qlib::fs::as_posix(path), m.line));
    }
    let total: usize = by_code.values().map(BTreeSet::len).sum();
    let mut lines = vec![format!("rules: {total} candidate(s) for {} rule(s); they do not fail the check", by_code.len())];
    for (code, places) in &by_code {
        if let Some((path, line)) = places.first() {
            let more = if places.len() > 1 { format!(" and {} more", places.len() - 1) } else { String::new() };
            lines.push(format!("  {code}  {path}:{line}{more}"));
        }
    }
    if total > 0 {
        lines.push(format!("All places: q code lang-scan --lang rust --root {project} --files {project} --lint --apply --max 0"));
    }
    lines
}

/// `q code rust-check --project DIR …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let timeout = float_opt(&a, PROG, "timeout", 900.0)?;
    let project = required(&a, PROG, "project")?;
    let steps = match pick_steps(a.value("steps"), if a.flag("rules") { &ORDER_RULES } else { &ORDER }) {
        Ok(s) => s,
        Err(code) => return Ok(code),
    };
    if !Path::new(project).join("Cargo.toml").is_file() {
        return Ok(usage_error(
            &format!("no Cargo.toml in {project}"),
            "pass the folder that holds Cargo.toml with --project",
        ));
    }
    let cargo = a.value("cargo").unwrap_or("cargo");
    if !Path::new(cargo).is_file() && proc::which(cargo).is_none() {
        return Ok(usage_error(&format!("cargo not found ({cargo})"), "pass the full path with --cargo"));
    }
    let mut commands: Vec<(&'static str, Vec<String>)> = steps
        .iter()
        .map(|&s| (s, std::iter::once(cargo).chain(step_args(s).iter().copied()).map(str::to_owned).collect()))
        .collect();
    let pack = pack::load("rust")?;
    let version = crate::lang_detect::version_of(Path::new(project), "rust");
    let rules: Vec<&Rule> = pack.rules.iter().filter(|r| !r.beta() && r.applies("rust", version.as_deref())).collect();
    let setup = lint::Setup { root: Path::new(project), program: Some(cargo), staticcheck: None, build_dir: None, files: vec![] };
    let mut rules_job = None;
    if let Some((_, c)) = commands.iter_mut().find(|(s, _)| *s == "rules") {
        let mut job = lint::job("rust", &rules, &setup).map_err(QErr::failed)?;
        job.cwd = Path::new(project).to_path_buf();
        c.clone_from(&job.argv);
        rules_job = Some(job);
    }
    let json = a.flag("json");
    if !a.flag("apply") {
        if json {
            let v = obj! {"dry_run" => true, "project" => project, "commands" => commands_json(&commands)};
            out::line(&cap(&pyjson::dumps(&v, pyjson::Opts::default()), "--json to a file"));
        } else {
            out::line(&format!("DRY RUN: {} steps in {project}", commands.len()));
            for (s, c) in &commands {
                out::line(&format!("  {s:<6} {}", list_json(c)));
            }
            out::line("Next: add --apply to run them (trusted code only).");
        }
        return Ok(0);
    }
    commands.retain(|(s, _)| *s != "rules");
    let mut results = match run_steps(&commands, project, &RUST_ENV, timeout, None, "check the --cargo path") {
        Ok(r) => r,
        Err(code) => return Ok(code),
    };
    for r in results.iter_mut().filter(|r| !r.ok && ["check", "clippy"].contains(&r.step)) {
        let errors = first_errors(&r.body);
        if !errors.is_empty() {
            (r.tail, r.shown) = (errors, "first errors");
        }
    }
    let notes = match &rules_job {
        Some(job) if results.iter().all(|r| r.ok) => candidates(&rules, job, project, timeout),
        _ => vec![],
    };
    if !notes.is_empty() {
        results.push(Step::new("rules", 0, true, notes.clone()));
    }
    let code = report_steps(&results, json, "--json to a file", |step| {
        let more = if a.flag("rules") { " --rules" } else { "" };
        format!(
            "Fix: correct the first failing step, then run `q code rust-check --project {project} --steps {step} --apply{more}`."
        )
    });
    if !json {
        notes.iter().for_each(|n| out::line(n));
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Lab;

    fn run(argv: &[&str]) -> (String, String, i32) {
        let argv: Vec<String> = argv.iter().map(|s| (*s).to_owned()).collect();
        crate::testing::capture(|| qlib::err::finish(main(&argv)))
    }

    #[test]
    fn rules_is_a_step_of_its_own() {
        let lab = Lab::new(&[("Cargo.toml", "[package]\nname = \"a\"\nrust-version = \"1.30\"\n")]);
        let root = lab.text();
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let steps = |extra: &[&str]| {
            let (o, _, c) = run(&[&["--project", &root, "--cargo", &me, "--json"][..], extra].concat());
            assert_eq!(c, 0);
            let v = pyjson::loads(&o).unwrap();
            let rows = v["commands"].as_array().unwrap().clone();
            rows.iter().map(|r| (r["step"].as_str().unwrap().to_owned(), r["command"].to_string())).collect::<Vec<_>>()
        };
        assert_eq!(steps(&[]).iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ORDER);
        let with = steps(&["--rules"]);
        assert_eq!(with.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ORDER_RULES);
        assert!(!with[2].1.contains("clippy::"), "the project's own lint step stays as it is");
        assert!(with[4].1.contains("clippy::unwrap_used") && !with[4].1.contains("-D"));
        assert!(with[1..].iter().all(|s| s.1.contains("--workspace")), "{with:?}");
        // RUST-ASYNC-01 needs 1.39, the project states 1.30
        assert!(!with[4].1.contains("await_holding_lock"));
        lab.write("Cargo.toml", "[package]\nname = \"a\"\n");
        assert!(steps(&["--rules", "--steps", "rules"])[0].1.contains("await_holding_lock"));
        assert_eq!(run(&["--project", &root, "--cargo", &me, "--steps", "rules"]).2, 2, "only with --rules");
    }

    #[test]
    fn the_first_errors_are_shown() {
        let body = "    Checking a v0.1.0\nsrc/a.rs:3:5: error[E0308]: mismatched types\nsrc/a.rs:9:1: warning: x\n\
                    src/b.rs:1:1: error: unused\nerror: could not compile `a` (lib) due to 2 previous errors\n";
        assert_eq!(first_errors(body).len(), 3);
        assert!(first_errors(body)[0].starts_with("src/a.rs:3:5"));
        assert!(first_errors("warning: x\n").is_empty());
    }

    /// Runs the real cargo and clippy where the machine has them: a broken member fails (RU-D01) and shows its first
    /// error (RU-D04), candidates of the pack do not fail (RU-D02), a toolchain that is missing is not installed (RU-D03).
    #[test]
    fn a_workspace_with_the_real_tools() {
        if proc::which("cargo-clippy").is_none() {
            return;
        }
        let member = "[package]\nname = \"m\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
        let lab = Lab::new(&[
            ("Cargo.toml", "[package]\nname = \"top\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\nmembers = [\"m\"]\n"),
            ("src/lib.rs", "pub fn a(v: &[u8]) -> u8 {\n    v[0]\n}\n"),
            ("m/Cargo.toml", member),
            ("m/src/lib.rs", "pub fn b() -> u8 {\n    \"x\"\n}\n"),
        ]);
        let root = lab.text();
        let check = |steps: &str| run(&["--project", &root, "--rules", "--steps", steps, "--apply"]);
        let (o, _, c) = check("check,rules");
        assert!(c == 1 && o.starts_with("FAIL: check FAILED\n") && o.contains("first errors:"), "{o}");
        assert!(o.contains("lib.rs:2:5: error[E0308]") && !o.contains("rules:"), "{o}");
        lab.write("m/src/lib.rs", "pub fn b(x: Option<u8>) -> u8 {\n    x.unwrap()\n}\n");
        let (o, _, c) = check("clippy,rules");
        assert!(c == 0 && o.starts_with("PASS: clippy ok, rules ok\nrules: "), "{o}");
        assert!(o.contains("RUST-ERR-01  m/src/lib.rs:2\n"), "{o}");
        if proc::which("rustup").is_some() {
            lab.write("rust-toolchain.toml", "[toolchain]\nchannel = \"1.0.0\"\n");
            let (o, _, c) = check("check");
            // cargo set by the test run itself may not go through rustup: then there is nothing to install either
            assert!(c == 0 || o.contains("is not installed"), "{o}");
        }
    }
}
