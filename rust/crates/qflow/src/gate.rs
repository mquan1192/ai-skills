//! Port of plugins/q-flow/scripts/cardflow/gate.py @94a2429d66a4 (RS-07).
//!
//! Secret scan + the card's tests on the zone files -> `<cards>/<card>/receipts/gate.json`.
//!
//! Tests:
//! - `test_*.py` files in the zones: run as `<python> -I -B <file>` from the project root, host "python"; exit code 0 =
//!   PASS. A file without a `__main__` block runs nothing and FAILs. Python is the project's, found on PATH, and only
//!   looked for when a card has such a file; none found FAILs the gate.
//! - `*.Tests.ps1` files in the zones (optional): run on PowerShell when it is installed: hosts ps7 (pwsh) / ps5
//!   (Windows PowerShell) from config gate.hosts, default ps7; a needed host that is missing FAILs the gate (the file
//!   cannot prove anything).
//! - config gate.tests commands `[{name, run, cwd, timeout_s}]`: each runs once through the platform shell (cmd.exe on
//!   Windows, /bin/sh elsewhere) in `<root>/<cwd>`; receipt entry `{file "cmd:<name>", host "cmd"}`; tests_sha256 =
//!   SHA-256 of the list the gate ran with.
//!
//! No test at all -> FAIL. policy_sha256 = SHA-256 of the release rules of the config (see `policy`).

use crate::cards::{self, FileEntry};
use crate::core::{self, CFG_REL, DOT, Project, as_values, out, prop, refuse, s};
use crate::{baseline, testcount};
use qlib::err::QErr;
use qlib::proc::which;
use qlib::pyjson::Value;
use qlib::re::{StaticRe, flags};
use qlib::{obj, re_static, text};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

pub const HOSTS: &[&str] = &["python", "ps5", "ps7"];
const PS_HOSTS: &[&str] = &["ps5", "ps7"];
/// One test file; a declared command has its own timeout_s.
const FILE_TIMEOUT_S: u64 = 900;

re_static!(REQUIRES, r"^\s*#Requires\s+-Version\s+([0-9]+)", flags::I);
re_static!(TEST_NAME, r"^[A-Za-z0-9][A-Za-z0-9_.\-]{0,39}$"); // T-2: a config value; a final newline is no name

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&REQUIRES, &TEST_NAME]
}

// ---------------------------------------------------------------- test files and hosts

/// `python` for test_*.py, `ps` for *.Tests.ps1 (by file name, any case), else ''.
pub fn test_kind(path: &str) -> &'static str {
    let low = path.replace('\\', "/").to_lowercase();
    let leaf = low.rsplit('/').next().unwrap_or("");
    if leaf.starts_with("test_") && leaf.ends_with(".py") {
        "python"
    } else if leaf.ends_with(".tests.ps1") {
        "ps"
    } else {
        ""
    }
}

pub fn test_files(zone: &[FileEntry]) -> Vec<&FileEntry> {
    zone.iter().filter(|e| !test_kind(&e.path).is_empty()).collect()
}

/// config gate.hosts (python, ps5, ps7), else python. Old values ps5 / ps7 still name the PowerShell hosts of
/// *.Tests.ps1 files.
pub fn gate_hosts(p: &Project) -> Result<Vec<String>, QErr> {
    let hosts: Vec<String> = core::texts(prop(p.get("gate"), "hosts")).into_iter().map(|h| h.to_lowercase()).collect();
    let bad: Vec<&str> = hosts.iter().map(String::as_str).filter(|h| !HOSTS.contains(h)).collect();
    if !bad.is_empty() {
        return refuse(format!("{CFG_REL}: gate.hosts may hold only {} (got {}).", HOSTS.join(", "), bad.join(", ")));
    }
    Ok(if hosts.is_empty() { vec!["python".into()] } else { hosts })
}

/// The PowerShell hosts of gate.hosts, default ps7.
fn ps_hosts(p: &Project) -> Result<Vec<&'static str>, QErr> {
    let named = gate_hosts(p)?;
    let ps: Vec<&str> = PS_HOSTS.iter().copied().filter(|h| named.iter().any(|n| n == h)).collect();
    Ok(if ps.is_empty() { vec!["ps7"] } else { ps })
}

/// Hosts a test file (a zone entry: path = live target path, full = zone file) must pass on. test_*.py: python.
/// *.Tests.ps1: the PowerShell hosts of gate.hosts (default ps7), except ps7 only when its live target lies under
/// config paths.scripts AND one of its first 20 lines is '#Requires -Version 7' (or higher).
pub fn hosts_needed(p: &Project, path: &str, full: &Path) -> Result<Vec<&'static str>, QErr> {
    if test_kind(path) == "python" {
        return Ok(vec!["python"]);
    }
    let need = ps_hosts(p)?;
    let scripts = format!("{}/", p.rel("scripts")?).to_lowercase();
    if !path.replace('\\', "/").to_lowercase().starts_with(&scripts) {
        return Ok(need);
    }
    let t = qlib::fs::universal_newlines(&core::read_text(full).unwrap_or_default());
    let version = |line: &str| {
        let m = REQUIRES.get()?.match_start(line)?;
        text::py_int(m.group_str(1))
    };
    Ok(if t.split('\n').take(20).filter_map(version).any(|v| v >= 7) { vec!["ps7"] } else { need })
}

/// Hosts a gate run uses without --hosts: python, plus the PowerShell hosts of gate.hosts (default ps7).
pub fn default_run_hosts(p: &Project) -> Result<Vec<&'static str>, QErr> {
    let mut hosts = vec!["python"];
    hosts.extend(ps_hosts(p)?);
    Ok(hosts)
}

/// An installed host: the program, the words before the test file, its version.
#[derive(Debug, Clone)]
pub struct Host {
    pub exe: PathBuf,
    pub args: Vec<&'static str>,
    pub version: String,
}

/// The first Python 3 that starts. Each candidate is run: a Windows app alias or a broken launcher is on PATH and
/// does nothing. `python` comes first on Windows, where a virtual environment has no `python3`.
fn find_python() -> Option<Host> {
    let names: &[(&str, &[&str])] = if cfg!(windows) {
        &[("python", &[]), ("py", &["-3"]), ("python3", &[])]
    } else {
        &[("python3", &[]), ("python", &[])]
    };
    names.iter().find_map(|(name, first)| {
        let exe = which(name)?;
        let ask = first.iter().chain(&["-I", "-B", "-c", "import platform; print(platform.python_version())"]);
        let version = probe(&exe, ask)?;
        version.starts_with("3.").then(|| Host {
            exe,
            args: first.iter().chain(&["-I", "-B"]).copied().collect(),
            version,
        })
    })
}

/// The first output line of a short command that ends with exit code 0.
fn probe<'a>(exe: &Path, args: impl IntoIterator<Item = &'a &'a str>) -> Option<String> {
    let mut c = Command::new(exe);
    c.args(args.into_iter().map(OsStr::new));
    let r = run_process(c, Path::new("."), 60);
    if r.result == "PASS" { r.tail.into_iter().next() } else { None }
}

/// Program of a host, or `None` when it is not installed.
pub fn resolve_host(name: &str) -> Option<Host> {
    let below = |var: &str, rel: &[&str]| {
        let base = std::env::var_os(var).filter(|v| !v.is_empty())?;
        let exe = rel.iter().fold(PathBuf::from(base), |p, x| p.join(x));
        exe.is_file().then_some(exe)
    };
    let exe = match name {
        "python" => return find_python(),
        "ps7" => which("pwsh").or_else(|| below("ProgramFiles", &["PowerShell", "7", "pwsh.exe"]))?,
        _ => below("SystemRoot", &["System32", "WindowsPowerShell", "v1.0", "powershell.exe"])?,
    };
    let ask = &["-NoProfile", "-NonInteractive", "-Command", "$PSVersionTable.PSVersion.ToString()"];
    Some(Host {
        version: probe(&exe, ask).unwrap_or_default(),
        args: vec!["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"],
        exe,
    })
}

// ---------------------------------------------------------------- declared tests (config gate.tests)

/// One command of config gate.tests, checked and normalised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    pub name: String,
    pub run: String,
    pub cwd: String,
    pub timeout_s: u64,
}

pub fn gate_tests(p: &Project) -> Result<Vec<Declared>, QErr> {
    let mut found: Vec<Declared> = Vec::new();
    for t in as_values(prop(p.get("gate"), "tests")).into_iter().filter(|t| !t.is_null()) {
        let get = |key: &str| prop(Some(t), key);
        let (name, run) = (s(get("name")), s(get("run")));
        if TEST_NAME.get().is_none_or(|r| r.match_start(&name).is_none()) {
            return refuse(format!("{CFG_REL}: gate.tests name '{name}' must be 1-40 letters, digits, _ . -"));
        }
        if found.iter().any(|f| core::ieq(&f.name, &name)) {
            return refuse(format!("{CFG_REL}: gate.tests holds the name '{name}' twice."));
        }
        if text::strip(&run).is_empty() {
            return refuse(format!("{CFG_REL}: gate.tests '{name}' has no run command."));
        }
        let slashed = s(get("cwd")).replace('\\', "/");
        let mut cwd = text::strip(&slashed);
        while let Some(rest) = cwd.strip_prefix("./") {
            cwd = rest;
        }
        cwd = cwd.trim_end_matches('/');
        if cwd.is_empty() {
            cwd = ".";
        }
        if cwd != "." && (cwd.contains(':') || cwd.split('/').any(|x| matches!(x, ".." | "." | ""))) {
            return refuse(format!(
                "{CFG_REL}: gate.tests '{name}' cwd '{cwd}' must be a plain relative path inside the project."
            ));
        }
        let timeout = match get("timeout_s") {
            Some(v) if !s(Some(v)).is_empty() => {
                let n = if v.is_boolean() { None } else { text::py_float(&s(Some(v))) };
                let Some(n) = n.filter(|n| (1.0..=86400.0).contains(n)) else {
                    return refuse(format!("{CFG_REL}: gate.tests '{name}' timeout_s must be 1..86400."));
                };
                n as u64
            }
            _ => 600,
        };
        found.push(Declared { cwd: cwd.to_owned(), name, run, timeout_s: timeout });
    }
    Ok(found)
}

/// SHA-256 of the normalised gate.tests list: a receipt made with another list does not count at release.
pub fn tests_hash(tests: &[Declared]) -> String {
    core::sha256_text(&core::to_json(&tests_value(tests)))
}

/// The normalised gate.tests list as JSON.
pub fn tests_value(tests: &[Declared]) -> Value {
    let item = |t: &Declared| {
        obj! { "name" => t.name.as_str(), "run" => t.run.as_str(), "cwd" => t.cwd.as_str(), "timeout_s" => t.timeout_s }
    };
    Value::Array(tests.iter().map(item).collect())
}

/// The config keys that decide the release rules. gate stores their SHA-256 in the receipt (policy_sha256); release
/// refuses when the config differs from the one the gate ran with.
pub fn policy(p: &Project) -> Result<Value, QErr> {
    let cfg = Some(&p.cfg);
    let approver = p.approver().unwrap_or_else(|_| format!("invalid:{}", s(prop(cfg, "approver"))));
    // 2.0 compatibility of the hash: a missing gate.hosts was hashed as [""] (one empty value), an empty list as []
    let hosts = match prop(p.get("gate"), "hosts") {
        Some(Value::Array(a)) => a.iter().map(core::sv).collect(),
        other => vec![s(other)],
    };
    Ok(obj! {
        // the hash keeps the 3.1.0 value team for mode multi: a gate receipt made before the upgrade stays valid
        "mode" => if p.multi() { "team" } else { "solo" },
        "approver" => approver,
        "solo" => core::plain(prop(cfg, "solo")),
        "zones" => core::plain(prop(cfg, "zones")),
        "gate_hosts" => hosts,
        "protected_paths" => p.cfg_list("protected_paths"),
        "release" => core::plain(prop(cfg, "release")),
        "shared_paths" => p.cfg_list("shared_paths"),
        "shared_paths_except" => p.cfg_list("shared_paths_except"),
    })
}

pub fn policy_hash(p: &Project) -> Result<String, QErr> {
    Ok(core::sha256_text(&core::to_json(&policy(p)?)))
}

// ---------------------------------------------------------------- running a process

/// The end of one test: exit code (-1 = did not start or was killed after its time), PASS | FAIL | TIMEOUT, the last
/// 8 non-empty output lines, the command line and the number of tests that the output names (`None` = not known).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub exit: i64,
    pub result: &'static str,
    pub tail: Vec<String>,
    pub command: String,
    pub tests: Option<u64>,
}

impl Ran {
    fn failed(why: impl Into<String>) -> Ran {
        Ran { exit: -1, result: "FAIL", tail: vec![why.into()], command: String::new(), tests: None }
    }
    fn of(mut self, command: String) -> Ran {
        self.command = command;
        self
    }
}

/// `Popen.returncode`: minus the signal number on Unix, the unsigned code on Windows.
fn exit_code(st: ExitStatus) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(n) = st.signal() {
            return -i64::from(n);
        }
        i64::from(st.code().unwrap_or(-1))
    }
    #[cfg(not(unix))]
    st.code().map_or(-1, |c| i64::from(c.cast_unsigned()))
}

/// The child and everything it started: the process group on Unix, the process tree on Windows.
fn kill_tree(child: &mut Child) {
    let pid = child.id();
    let mut c = if cfg!(windows) {
        let mut c = Command::new("taskkill");
        c.args(["/F", "/T", "/PID", &pid.to_string()]);
        c
    } else {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", &format!("kill -9 -{pid}")]);
        c
    };
    // best effort: the direct child is killed below in any case
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = child.kill();
}

/// `proc.wait(timeout=…)`: `None` when the time is over.
fn wait(child: &mut Child, timeout: Duration) -> Option<ExitStatus> {
    let end = Instant::now() + timeout;
    let mut nap = Duration::from_millis(1);
    loop {
        match child.try_wait() {
            Ok(Some(st)) => return Some(st),
            Ok(None) if Instant::now() < end => std::thread::sleep(nap),
            _ => return None,
        }
        nap = (nap * 2).min(Duration::from_millis(50));
    }
}

/// Runs one command with a time limit. The output goes to a temporary file: a child that keeps the pipes open cannot
/// block the gate.
pub fn run_process(c: Command, cwd: &Path, timeout_s: u64) -> Ran {
    if !cwd.is_dir() {
        return Ran::failed("cwd not found in the project");
    }
    let folder = match qlib::fs::temp_dir("qflow-gate-") {
        Ok(d) => d,
        Err(e) => return Ran::failed(format!("could not start: {}", e.msg)),
    };
    let ran = run_in(c, cwd, timeout_s, &folder.join("output.txt"));
    let _ = std::fs::remove_dir_all(&folder); // a killed child on Windows may still hold the file: left to the system
    ran.unwrap_or_else(|e| Ran::failed(format!("could not start: {e}")))
}

fn run_in(mut c: Command, cwd: &Path, timeout_s: u64, log: &Path) -> std::io::Result<Ran> {
    let file = std::fs::File::create(log)?;
    c.current_dir(cwd).stdin(Stdio::null()).stderr(file.try_clone()?).stdout(file);
    c.env("PYTHONDONTWRITEBYTECODE", "1").env("PYTHONIOENCODING", "utf-8");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0); // so that kill_tree reaches the grandchildren
    }
    let mut child = c.spawn()?;
    drop(c); // closes our copies of the output file
    let done = wait(&mut child, Duration::from_secs(timeout_s));
    if done.is_none() {
        kill_tree(&mut child);
        let _ = wait(&mut child, Duration::from_secs(10));
    }
    let mut t = core::decode_foreign(&std::fs::read(log)?).0.replace("\r\n", "\n");
    let (exit, result) = match done.map(exit_code) {
        Some(0) => (0, "PASS"),
        Some(n) => (n, "FAIL"),
        None => {
            t.push_str(&format!("\n(killed after {timeout_s} s)"));
            (-1, "TIMEOUT")
        }
    };
    let lines: Vec<&str> = t.split('\n').filter(|l| !text::strip(l).is_empty()).collect();
    let mut tail: Vec<String> = lines.iter().skip(lines.len().saturating_sub(8)).map(|l| (*l).to_owned()).collect();
    // the lines of a key after the first one look like nothing special
    if core::find_secrets_in_text(&t).iter().any(|(_, rule)| *rule == "private-key") {
        tail = vec!["(output not shown: it holds a private key)".into()];
    }
    Ok(Ran { exit, result, tail, command: String::new(), tests: testcount::count(&t) })
}

/// The platform shell (`subprocess(shell=True)`) and its name in the receipt.
fn shell(line: &str) -> (Command, String) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let exe = std::env::var("COMSPEC").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "cmd.exe".into());
        let mut c = Command::new(&exe);
        c.raw_arg(format!("/c \"{line}\""));
        (c, core::file_name(Path::new(&exe)))
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", line]);
        (c, "/bin/sh".into())
    }
}

pub fn run_declared(p: &Project, t: &Declared) -> Ran {
    let cwd = if t.cwd == "." { p.root.clone() } else { core::join(&p.root, &t.cwd) };
    if !cwd.is_dir() {
        return Ran::failed(format!("cwd '{}' not found in the project", t.cwd));
    }
    run_process(shell(&t.run).0, &cwd, t.timeout_s).of(t.run.clone())
}

fn run_test_file(p: &Project, name: &str, host: &Host, full: &Path) -> Ran {
    if name == "python" {
        match core::read_text(full) {
            Ok(t) if !t.contains("__main__") => {
                return Ran::failed(
                    "no `if __name__ == \"__main__\":` block - the file runs no test when started; call \
                     unittest.main() there, or declare the test runner in gate.tests",
                );
            }
            Ok(_) => {}
            Err(e) => return Ran::failed(e.msg),
        }
    }
    let mut c = Command::new(&host.exe);
    c.args(&host.args).arg(full);
    // as typed from the project root: the receipt names no folder of this machine
    let exe = host.exe.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let rel = full.strip_prefix(&p.root).unwrap_or(full).to_string_lossy().replace('\\', "/");
    let line = [&[exe.as_str()], &host.args[..], &[rel.as_str()]].concat().join(" ");
    run_process(c, &p.root, FILE_TIMEOUT_S).of(line)
}

// ---------------------------------------------------------------- secret scan

/// One finding: file, line and rule, never the value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub file: String,
    pub line: usize,
    pub rule: &'static str,
}

/// `(findings, binary files that were not scanned)`.
pub fn find_secrets(zone: &[FileEntry]) -> Result<(Vec<Hit>, Vec<String>), QErr> {
    let (mut hits, mut skipped) = (Vec::new(), Vec::new());
    for z in zone {
        let data = core::read_bytes(&z.full)?;
        let wide = data.starts_with(b"\xff\xfe") || data.starts_with(b"\xfe\xff");
        if !wide && data.iter().take(8000).any(|b| *b == 0) {
            skipped.push(z.zone_rel.clone());
            continue;
        }
        let (t, known) = core::decode_foreign(&data);
        if !known {
            skipped.push(z.zone_rel.clone());
        }
        let found = core::find_secrets_in_text(&t);
        hits.extend(found.into_iter().map(|(line, rule)| Hit { file: z.zone_rel.clone(), line, rule }));
    }
    Ok((hits, skipped))
}

// ---------------------------------------------------------------- the gate command

/// The test entries of a receipt and the reasons against a PASS, filled while the tests run.
#[derive(Default)]
struct Results {
    entries: Vec<Value>,
    passed: usize,
    reasons: Vec<String>,
}

/// `text` without the folder `dir`: `<dir>/a` -> `<put>a`. `\` and `/` count as the same, on Windows letter case too;
/// `<dir>2/a` is another folder.
fn without_dir(text: &str, dir: &str, put: &str) -> String {
    let same = |t: &str| {
        let t = t.replace('\\', "/");
        if cfg!(windows) { t.to_ascii_lowercase() } else { t } // the length in bytes stays the same
    };
    let dir = same(dir.trim_end_matches(['/', '\\']));
    if dir.len() < 3 {
        return text.to_owned(); // `/` or a drive
    }
    let (low, mut res, mut from) = (same(text), String::new(), 0);
    while let Some(at) = low.get(from..).and_then(|rest| rest.find(&dir)).map(|n| n + from) {
        let end = at + dir.len();
        let next = low.get(end..).and_then(|rest| rest.chars().next());
        let whole = next.is_none_or(|c| !(c.is_alphanumeric() || "_-.".contains(c)));
        res.push_str(text.get(from..at).unwrap_or(""));
        let slash = usize::from(next == Some('/'));
        res.push_str(if whole { put } else { text.get(at..end).unwrap_or("") });
        from = if whole { end + slash } else { end };
    }
    res + text.get(from..).unwrap_or("")
}

/// A line for a file of the card: without the folders of this machine; a line that looks like a secret is replaced, a
/// very long one is cut.
pub fn clean(p: &Project, line: &str) -> String {
    let root = p.root.to_string_lossy();
    let real = std::fs::canonicalize(&p.root).map(|r| r.to_string_lossy().into_owned()).unwrap_or_default();
    let home = ["HOME", "USERPROFILE"].map(|v| std::env::var(v).unwrap_or_default());
    let mut dirs = vec![(root.as_ref(), ""), (real.trim_start_matches(r"\\?\"), "")];
    dirs.extend(home.iter().map(|h| (h.as_str(), "~/")));
    let line = dirs.into_iter().fold(line.to_owned(), |t, (dir, put)| {
        let doubled = dir.replace('\\', r"\\"); // as Python and JSON print a Windows path
        without_dir(&without_dir(&t, &doubled, put), dir, put)
    });
    match core::find_secrets_in_text(&line).first() {
        Some((_, rule)) => format!("(line not stored: looks like a secret, {rule})"),
        None => text::slice(&line, 0, Some(400)).to_owned(),
    }
}

impl Results {
    fn add(&mut self, file: &str, host: &str, version: &str, exit: i64, result: &str) {
        self.passed += usize::from(result == "PASS");
        self.entries
            .push(obj! { "file" => file, "host" => host, "version" => version, "exit" => exit, "result" => result });
    }

    /// `on` = " on <host>" for a test file, '' for a declared command.
    fn ran(&mut self, p: &Project, file: &str, on: &str, r: &Ran) {
        if let Some(e) = self.entries.last_mut().and_then(Value::as_object_mut) {
            e.insert("command".into(), clean(p, &r.command).into());
            e.insert("tests_run".into(), r.tests.map_or(Value::Null, Value::from));
            let last = r.tail.iter().skip(r.tail.len().saturating_sub(5));
            e.insert("tail".into(), last.map(|l| Value::from(clean(p, l))).collect());
        }
        if r.result == "PASS" {
            return;
        }
        self.reasons.push(format!("test {}: {file}{on} (exit {})", r.result, r.exit));
        out(format!("  -- last lines of {file}{on}:"));
        r.tail.iter().for_each(|l| out(format!("     {l}")));
    }
}

/// `q flow gate <card> [--as <ROLE>] [--hosts …]`
pub fn gate(p: &Project, card: &str, as_: &str, hosts: Option<&[String]>) -> Result<i32, QErr> {
    gate_with(p, card, as_, hosts, &resolve_host)
}

/// `gate` with the search for the hosts given (tests).
pub fn gate_with(
    p: &Project,
    card_name: &str,
    as_: &str,
    hosts: Option<&[String]>,
    resolve: &dyn Fn(&str) -> Option<Host>,
) -> Result<i32, QErr> {
    let c = cards::get_card(p, card_name)?;
    if cards::is_closed(&c.state) {
        return refuse(format!("card '{card_name}' is {}.", c.state));
    }
    let by = if as_.is_empty() { "" } else { p.assert_role(as_, "--as")? };
    let run_hosts: Vec<String> = match hosts {
        Some(h) => h.iter().map(|h| h.to_lowercase()).collect(),
        None => default_run_hosts(p)?.into_iter().map(str::to_owned).collect(),
    };
    if let Some(h) = run_hosts.iter().find(|h| !HOSTS.contains(&h.as_str())) {
        return refuse(format!("unknown host '{h}' ({}).", HOSTS.join(", ")));
    }
    let m = cards::get_manifest(p, &c)?;
    if let Some(why) = baseline::no_change(p, &c, &m) {
        return refuse(format!("{why}."));
    }
    let mut res = Results::default();
    let (hits, skipped) = find_secrets(&m.zone)?;
    if !hits.is_empty() {
        res.reasons.push(format!("secret scan: {} finding(s)", hits.len()));
    }
    let declared = gate_tests(p)?;
    let mut needed = Vec::new();
    for f in test_files(&m.zone) {
        needed.push((f, hosts_needed(p, &f.path, &f.full)?));
    }
    if needed.is_empty() && declared.is_empty() {
        res.reasons.push(
            "no tests: no test_*.py or *.Tests.ps1 in the zones and no gate.tests command in the config (a card \
             without tests cannot pass)"
                .into(),
        );
    }
    let mut used: Vec<&str> = Vec::new();
    for h in run_hosts.iter().map(String::as_str) {
        let todo: Vec<&FileEntry> = needed.iter().filter(|(_, need)| need.contains(&h)).map(|(f, _)| *f).collect();
        if todo.is_empty() {
            continue;
        }
        let Some(host) = resolve(h) else {
            res.reasons.push(format!("host {h} not installed: {} test file(s) cannot run", todo.len()));
            res.add("-", h, "", -1, "MISSING");
            continue;
        };
        used.push(h);
        for f in todo {
            let r = run_test_file(p, h, &host, &f.full);
            res.add(&f.zone_rel, h, &host.version, r.exit, r.result);
            res.ran(p, &f.zone_rel, &format!(" on {h}"), &r);
        }
    }
    if !declared.is_empty() {
        used.push("cmd");
        let version = shell("").1;
        for t in &declared {
            let (file, r) = (format!("cmd:{}", t.name), run_declared(p, t));
            res.add(&file, "cmd", &version, r.exit, r.result);
            res.ran(p, &file, "", &r);
        }
    }
    if cards::get_manifest(p, &c)?.digest != m.digest {
        let why = if p.in_place() {
            " (a test wrote into a zone: move its output, or name the folder in zones.ignore)"
        } else {
            ""
        };
        res.reasons.push(format!("zone changed during the gate run{why}"));
    }
    // PASS only when every test file ran on every host it needs. Fewer -> PARTIAL.
    let miss: Vec<String> = needed
        .iter()
        .flat_map(|(f, need)| need.iter().map(move |h| (f, h)))
        .filter(|(_, h)| !run_hosts.iter().any(|r| r == *h))
        .map(|(f, h)| format!("{} on {h}", f.zone_rel))
        .collect();
    let result = match (res.reasons.is_empty(), miss.is_empty()) {
        (false, _) => "FAIL",
        (true, false) => "PARTIAL",
        (true, true) => "PASS",
    };
    if result == "PARTIAL" {
        let first: Vec<&str> = miss.iter().take(3).map(String::as_str).collect();
        res.reasons.push(format!(
            "PARTIAL: not run: {} - PASS needs every host a test file needs (python for test_*.py; the PowerShell \
             hosts of gate.hosts for *.Tests.ps1)",
            first.join(", ")
        ));
    }
    let Results { entries, passed, reasons } = res;
    let total = entries.len();
    let hit = |h: &Hit| obj! { "file" => h.file.as_str(), "line" => h.line, "rule" => h.rule };
    let receipt = obj! {
        "manifest_digest" => m.digest.as_str(),
        "tests" => entries,
        "tests_sha256" => tests_hash(&declared),
        "policy_sha256" => policy_hash(p)?,
        "secrets" => hits.iter().map(hit).collect::<Vec<Value>>(),
        "skipped" => skipped.clone(),
        "result" => result,
        "by" => by,
        "at" => core::now_text(&core::now()),
        // what the digest stands for: "<sha256>  <path>" for each changed file
        "manifest" => m.lines.clone(),
    };
    let folder = c.dir.join("receipts");
    core::ensure_dir(&folder)?;
    core::write_text(&folder.join("gate.json"), &(core::to_json(&receipt) + "\n"), false)?;
    out(format!(
        "gate: {result} {DOT} manifest {} {DOT} tests {passed}/{total} PASS ({}) {DOT} secrets {} {DOT} receipt \
         {}/{card_name}/receipts/gate.json",
        core::short(&m.digest),
        if used.is_empty() { "-".into() } else { used.join(", ") },
        hits.len(),
        p.rel("cards")?
    ));
    hits.iter().for_each(|h| out(format!("  SECRET {}:{} ({}) - value not shown", h.file, h.line, h.rule)));
    skipped.iter().for_each(|n| out(format!("  skipped (binary or unknown encoding, not fully scanned): {n}")));
    reasons.iter().for_each(|r| out(format!("  - {r}")));
    Ok(if result == "PASS" { 0 } else { 1 })
}
