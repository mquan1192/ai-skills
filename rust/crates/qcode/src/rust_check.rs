//! Port of plugins/q-code/skills/rust/scripts/rust_check.py @4f56cabb3d8b (RS-12).
//!
//! cargo fmt / check / clippy / test in a fixed order, `--offline`; dry run unless `--apply`.

use crate::go_check::{
    cap, commands_json, float_opt, list_json, pick_steps, report_steps, required, run_steps, usage_error,
};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson;
use qlib::{obj, out, proc};
use std::path::Path;

const PROG: &str = "q code rust-check";
const ORDER: [&str; 4] = ["fmt", "check", "clippy", "test"];
/// With `--rules`: the lints of the rule pack get a step of their own. It leaves test code out (no `--all-targets`),
/// because rules such as RUST-ERR-01 are about code outside tests.
const ORDER_RULES: [&str; 5] = ["fmt", "check", "clippy", "rules", "test"];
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
        "check" => &["check", "--offline", "--all-targets"],
        "clippy" => &["clippy", "--offline", "--all-targets", "--", "-D", "warnings"],
        "rules" => &["clippy", "--offline", "--", "-D", "warnings"],
        _ => &["test", "--offline"],
    }
}

/// `-W clippy::x …` for every clippy lint of a stable rule that the Rust version of the project meets.
fn rule_flags(project: &str) -> Result<Vec<String>, QErr> {
    let pack = crate::pack::load("rust")?;
    let version = crate::lang_detect::version_of(Path::new(project), "rust");
    let rules: Vec<&crate::pack::Rule> =
        pack.rules.iter().filter(|r| !r.beta() && r.applies("rust", version.as_deref())).collect();
    Ok(crate::lint::clippy_flags(&rules, false))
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
    if let Some((_, c)) = commands.iter_mut().find(|(s, _)| *s == "rules") {
        c.extend(rule_flags(project)?);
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
    let results = match run_steps(&commands, project, &[], timeout, "", "check the --cargo path") {
        Ok(r) => r,
        Err(code) => return Ok(code),
    };
    Ok(report_steps(&results, json, "--json to a file", |step| {
        let more = if a.flag("rules") { " --rules" } else { "" };
        format!(
            "Fix: correct the first failing step, then run `q code rust-check --project {project} --steps {step} --apply{more}`."
        )
    }))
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
        assert!(with[3].1.contains("clippy::unwrap_used") && !with[3].1.contains("--all-targets"));
        // RUST-ASYNC-01 needs 1.39, the project states 1.30
        assert!(!with[3].1.contains("await_holding_lock"));
        lab.write("Cargo.toml", "[package]\nname = \"a\"\n");
        assert!(steps(&["--rules", "--steps", "rules"])[0].1.contains("await_holding_lock"));
        assert_eq!(run(&["--project", &root, "--cargo", &me, "--steps", "rules"]).2, 2, "only with --rules");
    }
}
