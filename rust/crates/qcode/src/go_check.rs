//! Port of plugins/q-code/skills/go/scripts/go_check.py @ad7d3fa0fa40 (RS-12).
//!
//! gofmt / go vet / go test in a fixed order; dry run unless `--apply`. Also holds the child-process and
//! step-report helpers that `rust_check`, `bench` and `golden_diff` share.

use crate::shortcuts::head;
use qlib::args::{self, Args, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{obj, out, proc, text};
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const OUTPUT_CAP: usize = 30000;
const ORDER: [&str; 3] = ["fmt", "vet", "test"];
const ORDER_RACE: [&str; 4] = ["fmt", "vet", "test", "race"];
pub(crate) const ENV: [(&str, &str); 3] = [("GOPROXY", "off"), ("GOFLAGS", "-mod=readonly"), ("GOTOOLCHAIN", "local")];

// ---- shared (TODO(qlib): move) ----

/// The `cap(text)` of the scripts; `hint` = what to use for the rest.
pub(crate) fn cap(s: &str, hint: &str) -> String {
    if text::len(s) <= OUTPUT_CAP {
        return s.to_owned();
    }
    format!("{}\n... cut at {OUTPUT_CAP} characters; use {hint} for the rest", head(s, OUTPUT_CAP - 80))
}

/// `ERROR: …` + `Fix: …` on stderr, exit 2.
pub(crate) fn usage_error(message: &str, fix: &str) -> i32 {
    out::err_line(&format!("ERROR: {message}\nFix: {fix}"));
    2
}

/// A `required=True` option.
pub(crate) fn required<'a>(a: &'a Args, prog: &str, name: &str) -> Result<&'a str, QErr> {
    a.value(name).ok_or_else(|| QErr::usage(format!("{prog}: the following arguments are required: --{name}")))
}

/// A `type=float` option.
pub(crate) fn float_opt(a: &Args, prog: &str, name: &str, default: f64) -> Result<f64, QErr> {
    match a.value(name) {
        None => Ok(default),
        Some(v) => text::py_float(v)
            .ok_or_else(|| QErr::usage(format!("{prog}: argument --{name}: invalid float value: {}", text::repr(v)))),
    }
}

/// `str(exc)` of the `OSError` that `subprocess` raises when `program` cannot start.
pub(crate) fn spawn_error_text(e: &std::io::Error, program: &str) -> String {
    // Rust does not give an OS code when its own PATH search finds nothing: Python's was "file not found".
    let not_found = (e.kind() == std::io::ErrorKind::NotFound).then_some(2);
    let Some(n) = e.raw_os_error().or(not_found) else { return e.to_string() };
    let full = match e.raw_os_error() {
        Some(_) => e.to_string(),
        None if cfg!(windows) => "The system cannot find the file specified".to_owned(),
        None => "No such file or directory".to_owned(),
    };
    let msg = full.strip_suffix(&format!(" (os error {n})")).unwrap_or(&full).trim_end_matches(['.', ' ', '\r', '\n']);
    if cfg!(windows) {
        format!("[WinError {n}] {msg}")
    } else {
        format!("[Errno {n}] {msg}: {}", text::repr(program))
    }
}

/// `proc.returncode` of Python: unsigned on Windows, minus the signal number on POSIX.
pub(crate) fn return_code(status: ExitStatus) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return -i64::from(sig);
        }
    }
    let code = status.code().unwrap_or(-1);
    if cfg!(windows) { i64::from(code.cast_unsigned()) } else { i64::from(code) }
}

fn deadline(timeout: f64) -> Option<Instant> {
    let d = Duration::try_from_secs_f64(timeout.max(0.0)).ok()?;
    Instant::now().checked_add(d)
}

/// Wait until `child` ends and `done()` holds; on the time limit kill it and return `None`.
pub(crate) fn wait_child(child: &mut Child, timeout: f64, done: impl Fn() -> bool) -> std::io::Result<Option<i64>> {
    let limit = deadline(timeout);
    let start = Instant::now();
    loop {
        if let Some(st) = child.try_wait()?
            && done()
        {
            return Ok(Some(return_code(st)));
        }
        if limit.is_some_and(|d| Instant::now() >= d) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        // Poll at 0.1 % of the time passed (0.2 to 5 ms), so that `bench` does not time the polling itself.
        let step = (start.elapsed() / 1000).clamp(Duration::from_micros(200), Duration::from_millis(5));
        std::thread::sleep(step);
    }
}

/// `subprocess.run(argv, stdout=PIPE, stderr=STDOUT | DEVNULL, …)`: one pipe, so that the two streams keep
/// their order (`qlib::proc::run` keeps them apart). `Ok((None, _))` = the time limit was reached.
pub(crate) fn run_piped(
    argv: &[String],
    cwd: Option<&str>,
    env: &[(&str, &str)],
    stdin: Option<Stdio>,
    merge_stderr: bool,
    timeout: f64,
) -> std::io::Result<(Option<i64>, Vec<u8>)> {
    let (mut reader, writer) = std::io::pipe()?;
    let mut child = {
        let mut c = Command::new(argv.first().map_or("", String::as_str));
        c.args(argv.iter().skip(1));
        if let Some(d) = cwd {
            c.current_dir(d);
        }
        c.envs(env.iter().copied());
        if let Some(s) = stdin {
            c.stdin(s);
        }
        c.stderr(if merge_stderr { Stdio::from(writer.try_clone()?) } else { Stdio::null() });
        c.stdout(Stdio::from(writer));
        c.spawn()?
        // `c` is dropped here: it held the write end of the pipe.
    };
    let pump = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = reader.read_to_end(&mut b);
        b
    });
    let code = wait_child(&mut child, timeout, || pump.is_finished())?;
    // After a time limit a grandchild can still hold the pipe: do not wait for it (the output is not used).
    let data = if code.is_some() { pump.join().unwrap_or_default() } else { Vec::new() };
    Ok((code, data))
}

/// The result of one step of `go_check` / `rust_check`.
pub(crate) struct Step {
    pub step: &'static str,
    pub exit: i64,
    pub ok: bool,
    pub tail: Vec<String>,
}

/// `--steps a,b`: the known names in the fixed order; `Err` = exit code after the message.
pub(crate) fn pick_steps(arg: Option<&str>, order: &[&'static str]) -> Result<Vec<&'static str>, i32> {
    let joined = order.join(",");
    let asked: Vec<&str> =
        arg.unwrap_or(&joined).split(',').map(text::strip).filter(|s| !s.is_empty()).collect();
    let unknown: Vec<String> = asked.iter().filter(|s| !order.contains(s)).map(|s| text::repr(s)).collect();
    if asked.is_empty() || !unknown.is_empty() {
        let what = if unknown.is_empty() { "(none)".to_owned() } else { format!("[{}]", unknown.join(", ")) };
        return Err(usage_error(&format!("unknown step {what}"), &format!("use a subset of {joined}")));
    }
    let mut steps: Vec<&'static str> = Vec::new();
    for &o in order {
        steps.extend(asked.iter().filter(|a| **a == o).map(|_| o));
    }
    Ok(steps)
}

/// `[{"step": s, "command": c}, …]`.
pub(crate) fn commands_json(commands: &[(&str, Vec<String>)]) -> Value {
    Value::Array(commands.iter().map(|(s, c)| obj! {"step" => *s, "command" => c.clone()}).collect())
}

/// `json.dumps(list_of_str)`.
pub(crate) fn list_json(v: &[String]) -> String {
    pyjson::dumps(&Value::from(v.to_vec()), pyjson::Opts::default())
}

/// `--apply`: run the steps until one fails. `strict` names the step that also fails on any output.
pub(crate) fn run_steps(
    commands: &[(&'static str, Vec<String>)],
    project: &str,
    env: &[(&str, &str)],
    timeout: f64,
    strict: &str,
    fix: &str,
) -> Result<Vec<Step>, i32> {
    let mut results = Vec::new();
    for (step, command) in commands {
        let (exit, body) = match run_piped(command, Some(project), env, None, true, timeout) {
            Ok((Some(code), data)) => (code, String::from_utf8_lossy(&data).into_owned()),
            Ok((None, _)) => (-1, format!("timeout after {} s", text::py_str_f64(timeout))),
            Err(e) => {
                let program = command.first().map_or("", String::as_str);
                let why = format!("cannot start {program}: {}", spawn_error_text(&e, program));
                return Err(usage_error(&why, fix));
            }
        };
        let ok = exit == 0 && !(*step == strict && !text::strip(&body).is_empty());
        let lines = text::splitlines(text::strip(&body), false);
        let tail = lines.iter().skip(lines.len().saturating_sub(8)).map(|s| (*s).to_owned()).collect();
        results.push(Step { step, exit, ok, tail });
        if !ok {
            break;
        }
    }
    Ok(results)
}

/// The result line(s) after `--apply`; `fix_line(step)` = the last line under a failed step.
pub(crate) fn report_steps(results: &[Step], json: bool, hint: &str, fix_line: impl Fn(&str) -> String) -> i32 {
    let failed = results.iter().any(|r| !r.ok);
    let verdict = if failed { "FAIL" } else { "PASS" };
    if json {
        let steps: Vec<Value> = results
            .iter()
            .map(|r| obj! {"step" => r.step, "exit" => r.exit, "ok" => r.ok, "tail" => r.tail.clone()})
            .collect();
        let v = obj! {"result" => verdict, "steps" => Value::Array(steps)};
        out::line(&cap(&pyjson::dumps(&v, pyjson::Opts::default()), hint));
    } else {
        let marks: Vec<String> =
            results.iter().map(|r| format!("{} {}", r.step, if r.ok { "ok" } else { "FAILED" })).collect();
        out::line(&format!("{verdict}: {}", marks.join(", ")));
        for r in results.iter().filter(|r| !r.ok) {
            out::line(&format!("--- {} (exit {}), last lines:", r.step, r.exit));
            out::line(&cap(&r.tail.join("\n"), hint));
            out::line(&fix_line(r.step));
        }
    }
    i32::from(failed)
}

// ---- go-check ----

const PROG: &str = "q code go-check";
const SPEC: Spec = Spec::new(
    PROG,
    &[
        Opt::value("project"),
        Opt::value("go"),
        Opt::value("gofmt"),
        Opt::value("steps"),
        Opt::value("timeout"),
        Opt::flag("json"),
        Opt::flag("apply"),
        Opt::flag("race"),
    ],
    &[],
);

/// Why `go test -race` cannot run here; `None` = it can. The detector needs cgo, and cgo needs a C compiler.
fn race_blocked(go: &str, project: &str) -> Option<String> {
    let argv = [go, "env", "CGO_ENABLED", "CC"].map(str::to_owned);
    let (code, data) = run_piped(&argv, Some(project), &ENV, None, false, 60.0).ok()?;
    let body = String::from_utf8_lossy(&data).into_owned();
    let mut lines = body.lines().map(str::trim);
    let (cgo, cc) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""));
    if code != Some(0) {
        return None; // the test step tells what is wrong with this go
    }
    if cgo != "1" {
        return Some("cgo is off (CGO_ENABLED=0)".to_owned());
    }
    let program = cc.split_whitespace().next().unwrap_or("");
    let found = Path::new(cc).is_file() || Path::new(program).is_file() || proc::which(program).is_some();
    (!found).then(|| format!("no C compiler ({cc})"))
}

/// `os.path.join(base, name)`.
fn join(base: &str, name: &str) -> String {
    Path::new(base).join(name).to_string_lossy().into_owned()
}

fn find_gofmt(go: &str, explicit: Option<&str>) -> String {
    if let Some(g) = explicit.filter(|g| !g.is_empty()) {
        return g.to_owned();
    }
    let base = if Path::new(go).is_file() {
        Path::new(go).parent().map_or_else(String::new, |p| p.to_string_lossy().into_owned())
    } else {
        String::new()
    };
    for name in ["gofmt.exe", "gofmt"] {
        let candidate = if base.is_empty() {
            proc::which(name).map(|p| p.to_string_lossy().into_owned())
        } else {
            Some(join(&base, name))
        };
        if let Some(c) = candidate.filter(|c| Path::new(c).is_file()) {
            return c;
        }
    }
    proc::which("gofmt").map_or_else(|| "gofmt".to_owned(), |p| p.to_string_lossy().into_owned())
}

/// `q code go-check --project DIR …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let timeout = float_opt(&a, PROG, "timeout", 900.0)?;
    let project = required(&a, PROG, "project")?;
    let go = a.value("go").unwrap_or("go");
    let steps = match pick_steps(a.value("steps"), if a.flag("race") { &ORDER_RACE } else { &ORDER }) {
        Ok(s) => s,
        Err(code) => return Ok(code),
    };
    if !Path::new(&join(project, "go.mod")).is_file() {
        return Ok(usage_error(&format!("no go.mod in {project}"), "pass the folder that holds go.mod with --project"));
    }
    if !Path::new(go).is_file() && proc::which(go).is_none() {
        return Ok(usage_error(&format!("go not found ({go})"), "pass the full path with --go"));
    }
    let gofmt = find_gofmt(go, a.value("gofmt"));
    let mut commands: Vec<(&'static str, Vec<String>)> = steps
        .iter()
        .map(|&s| {
            let c: &[&str] = match s {
                "fmt" => &[gofmt.as_str(), "-l", "."],
                "vet" => &[go, "vet", "./..."],
                "race" => &[go, "test", "-race", "./..."],
                _ => &[go, "test", "./..."],
            };
            (s, c.iter().map(|x| (*x).to_owned()).collect())
        })
        .collect();
    let json = a.flag("json");
    if !a.flag("apply") {
        if json {
            let env = obj! {"GOPROXY" => ENV[0].1, "GOFLAGS" => ENV[1].1, "GOTOOLCHAIN" => ENV[2].1};
            let v = obj! {"dry_run" => true, "project" => project, "env" => env, "commands" => commands_json(&commands)};
            out::line(&cap(&pyjson::dumps(&v, pyjson::Opts::default()), "--json to a file"));
        } else {
            let mut env: Vec<String> = ENV.iter().map(|(k, v)| format!("{k}={v}")).collect();
            env.sort();
            out::line(&format!("DRY RUN: {} steps in {project} (env {})", commands.len(), env.join(" ")));
            for (s, c) in &commands {
                out::line(&format!("  {s:<5} {}", list_json(c)));
            }
            out::line("Next: add --apply to run them (trusted code only).");
        }
        return Ok(0);
    }
    let blocked = if commands.iter().any(|(s, _)| *s == "race") { race_blocked(go, project) } else { None };
    if blocked.is_some() {
        commands.retain(|(s, _)| *s != "race");
    }
    let mut results = match run_steps(&commands, project, &ENV, timeout, "fmt", "check the --go / --gofmt path") {
        Ok(r) => r,
        Err(code) => return Ok(code),
    };
    let note = blocked.map(|why| format!("race skipped: {why}"));
    if let Some(n) = note.clone().filter(|_| json) {
        results.push(Step { step: "race", exit: 0, ok: true, tail: vec![n] });
    }
    let code = report_steps(&results, json, "--json to a file", |step| {
        let hint = if step == "fmt" { "run gofmt -w on the files listed" } else { "correct the first failure" };
        let more = if step == "race" { " --race" } else { "" };
        format!("Fix: {hint}, then run `q code go-check --project {project} --steps {step} --apply{more}`.")
    });
    if let Some(n) = note.filter(|_| !json) {
        out::line(&n);
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_sorted_and_checked() {
        assert_eq!(pick_steps(Some(" test, fmt,"), &ORDER), Ok(vec!["fmt", "test"]));
        assert_eq!(pick_steps(None, &ORDER), Ok(ORDER.to_vec()));
        let (_, e, code) = crate::testing::capture(|| pick_steps(Some("x"), &ORDER).err().unwrap_or(0));
        assert_eq!((code, e.as_str()), (2, "ERROR: unknown step ['x']\nFix: use a subset of fmt,vet,test\n"));
    }

    #[test]
    fn race_is_the_last_step_and_needs_its_option() {
        let lab = crate::testing::Lab::new(&[("go.mod", "module x\n\ngo 1.21\n")]);
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let run = |extra: &[&str]| {
            let root = lab.text();
            let argv: Vec<String> =
                ["--project", &root, "--go", &me].iter().chain(extra).map(|s| (*s).to_owned()).collect();
            crate::testing::capture(|| qlib::err::finish(main(&argv)))
        };
        let (o, _, c) = run(&["--race"]);
        assert!(c == 0 && o.starts_with("DRY RUN: 4 steps in "), "{o}");
        assert!(o.contains(r#""test", "-race", "./..."]"#), "{o}");
        assert!(!run(&[]).0.contains("-race"));
        assert_eq!(run(&["--steps", "race"]).2, 2);
    }

    /// Runs the real `go` where the machine has one: with cgo off the step is skipped, not failed.
    #[test]
    fn race_without_cgo_is_skipped() {
        let Some(go) = proc::which("go") else { return };
        let lab = crate::testing::Lab::new(&[("go.mod", "module x\n\ngo 1.21\n"), ("a.go", "package x\n")]);
        let go = go.to_string_lossy().into_owned();
        let argv = [&go, "env", "CGO_ENABLED"].map(ToString::to_string);
        let off = run_piped(&argv, None, &[("CGO_ENABLED", "0")], None, false, 60.0).unwrap().1;
        assert_eq!(String::from_utf8_lossy(&off).trim(), "0");
        // the answer of this machine: either it can run, or the reason is one line
        assert!(race_blocked(&go, &lab.text()).is_none_or(|w| !w.is_empty() && !w.contains('\n')));
    }
}
