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
const SPEC: Spec = Spec::new(
    PROG,
    &[
        Opt::value("project"),
        Opt::value("cargo"),
        Opt::value("steps"),
        Opt::value("timeout"),
        Opt::flag("json"),
        Opt::flag("apply"),
    ],
    &[],
);

fn step_args(step: &str) -> &'static [&'static str] {
    match step {
        "fmt" => &["fmt", "--check"],
        "check" => &["check", "--offline", "--all-targets"],
        "clippy" => &["clippy", "--offline", "--all-targets", "--", "-D", "warnings"],
        _ => &["test", "--offline"],
    }
}

/// `q code rust-check --project DIR …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let timeout = float_opt(&a, PROG, "timeout", 900.0)?;
    let project = required(&a, PROG, "project")?;
    let steps = match pick_steps(a.value("steps"), &ORDER) {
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
    let commands: Vec<(&'static str, Vec<String>)> = steps
        .iter()
        .map(|&s| (s, std::iter::once(cargo).chain(step_args(s).iter().copied()).map(str::to_owned).collect()))
        .collect();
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
        format!(
            "Fix: correct the first failing step, then run `q code rust-check --project {project} --steps {step} --apply`."
        )
    }))
}
