//! What machine this is and which binaries the `bin/` of the running `q` holds: `q setup env [--json]`.
//!
//! `bin/` is made at run time and each machine downloads only its own binary, so a `bin/` whose `SHA256SUMS` lists
//! more binaries than the folder holds is the normal case. Every fact comes from a [`Machine`]; only `Machine::real`
//! reads the environment.

use crate::core::plug;
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::hash::sha256_file;
use qlib::pyjson::Value;
use qlib::{fs as qfs, obj, out};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

pub const SUMS: &str = "SHA256SUMS";
/// The `bin/` of a folder install, below the project.
pub const FOLDER_BIN: &str = ".claude/qkit/bin";

/// A platform with a released binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    WindowsX64,
    LinuxX64,
}

impl Target {
    pub const ALL: [Target; 2] = [Target::WindowsX64, Target::LinuxX64];

    pub fn name(self) -> &'static str {
        match self {
            Target::WindowsX64 => "windows-x64",
            Target::LinuxX64 => "linux-x64",
        }
    }
    /// Its file in `bin/`.
    pub fn file(self) -> &'static str {
        match self {
            Target::WindowsX64 => "q.exe",
            Target::LinuxX64 => "linux-x64/q",
        }
    }
    /// Its file on the release page.
    pub fn asset(self) -> &'static str {
        match self {
            Target::WindowsX64 => "q-windows-x64.exe",
            Target::LinuxX64 => "q-linux-x64",
        }
    }
}

/// The environment as this crate sees it.
#[derive(Debug, Clone, Default)]
pub struct Machine {
    /// `std::env::consts::OS` and `ARCH`.
    pub os: String,
    pub arch: String,
    /// `CLAUDE_CODE_REMOTE`.
    pub remote: Option<String>,
    /// `QKIT_BIN_SOURCE`.
    pub bin_source: Option<String>,
    /// The running `q`.
    pub exe: Option<PathBuf>,
}

thread_local! {
    static GIVEN: RefCell<Option<Machine>> = const { RefCell::new(None) };
}

impl Machine {
    pub fn real() -> Machine {
        let var = |k: &str| std::env::var(k).ok();
        Machine {
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            remote: var("CLAUDE_CODE_REMOTE"),
            bin_source: var("QKIT_BIN_SOURCE"),
            exe: qlib::proc::self_exe().ok(),
        }
    }
    /// The machine of this run: the real one, or the one of [`with`].
    pub fn current() -> Machine {
        GIVEN.with(|g| g.borrow().clone()).unwrap_or_else(Machine::real)
    }
    /// A cloud session of Claude Code: exactly `true`.
    pub fn cloud(&self) -> bool {
        self.remote.as_deref() == Some("true")
    }
    pub fn target(&self) -> Option<Target> {
        match (self.os.as_str(), self.arch.as_str()) {
            ("windows", "x86_64" | "aarch64") => Some(Target::WindowsX64), // arm64 runs it by emulation
            ("linux", "x86_64") => Some(Target::LinuxX64),
            _ => None,
        }
    }
    /// The binary in `bin/` that this machine runs. Linux arm64 has no released one, only a build of its own.
    pub fn own_binary(&self) -> Option<&'static str> {
        match (self.os.as_str(), self.arch.as_str()) {
            ("linux", "aarch64") => Some("linux-arm64/q"),
            _ => self.target().map(Target::file),
        }
    }
    /// The folder above the running `q` that holds `bin/SHA256SUMS` (the Linux binary sits one folder deeper).
    pub fn root(&self) -> Option<PathBuf> {
        let exe = qfs::realpath(self.exe.as_deref()?);
        exe.ancestors().skip(1).find(|d| d.join("bin").join(SUMS).is_file()).map(Path::to_path_buf)
    }
}

/// Run `f` on this thread as if on `machine` (tests and the golden harness: their output must not depend on where
/// they run).
pub fn with<T>(machine: Machine, f: impl FnOnce() -> T) -> T {
    struct Back(Option<Machine>);
    impl Drop for Back {
        fn drop(&mut self) {
            GIVEN.with(|g| g.replace(self.0.take()));
        }
    }
    let _back = Back(GIVEN.with(|g| g.replace(Some(machine))));
    f()
}

/// (SHA-256, path below `bin/`) of every line of a `SHA256SUMS`.
pub fn sums(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(|l| l.split_once("  "))
        .map(|(sha, name)| (sha, name.trim().trim_start_matches('*').trim_start_matches("bin/")))
}

/// `q.exe` or `linux-*/q`: a file that only its own machine needs.
pub fn is_binary(name: &str) -> bool {
    let linux = name.strip_prefix("linux-").and_then(|n| n.strip_suffix("/q"));
    name == Target::WindowsX64.file() || linux.is_some_and(|n| !n.contains('/'))
}

/// One binary of `bin/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binary {
    pub path: String,
    pub target: Option<Target>,
    /// `SHA256SUMS` has a line for it: it is published for this version.
    pub listed: bool,
    pub present: bool,
    /// Known only for a file that is listed and present.
    pub matches: Option<bool>,
}

/// The released binaries, then any other one that `SHA256SUMS` lists.
pub fn binaries(bin: &Path) -> Vec<Binary> {
    let raw = std::fs::read(bin.join(SUMS)).unwrap_or_default();
    let text = String::from_utf8_lossy(&raw);
    let rows: Vec<(&str, &str)> = sums(&text).filter(|(_, n)| is_binary(n)).collect();
    let mut names: Vec<(&str, Option<Target>)> = Target::ALL.iter().map(|t| (t.file(), Some(*t))).collect();
    for (_, name) in &rows {
        if !names.iter().any(|(n, _)| n == name) {
            names.push((name, None));
        }
    }
    let one = |(name, target): (&str, Option<Target>)| {
        let path = name.split('/').fold(bin.to_path_buf(), |p, part| p.join(part));
        let want = rows.iter().find(|(_, n)| *n == name).map(|(sha, _)| *sha);
        let present = path.is_file();
        let matches = want.filter(|_| present).map(|w| sha256_file(&path).is_ok_and(|h| h == w));
        Binary { path: name.to_owned(), target, listed: want.is_some(), present, matches }
    };
    names.into_iter().map(one).collect()
}

/// `bin/SHA256SUMS` is a copy of `boot/SHA256SUMS`. A plugin updated in place has a new `boot/` next to an old
/// `bin/` until the next session start. `None`: no `boot/` (a folder install).
fn bin_current(root: &Path) -> Option<bool> {
    let boot = std::fs::read(root.join("boot").join(SUMS)).ok()?;
    Some(std::fs::read(root.join("bin").join(SUMS)).is_ok_and(|b| b == boot))
}

fn show_arch(arch: &str) -> &str {
    match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    }
}

const SPEC: Spec = Spec::new("q setup env", &[Opt::flag("json").help("one JSON object")], &[]);

/// `q setup env [--json]`. Exit 0.
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    let m = Machine::current();
    let root = m.root();
    let bin = root.as_ref().map(|r| r.join("bin"));
    let folder = bin.as_ref().is_some_and(|b| b.ends_with(FOLDER_BIN));
    let current = root.as_deref().and_then(bin_current);
    let list = bin.as_deref().map(binaries).unwrap_or_default();
    let shown = bin.as_ref().map(|b| b.to_string_lossy().into_owned());
    let arch = show_arch(&m.arch);
    let target = m.target().map(Target::name);
    if a.flag("json") {
        let or_null = |s: Option<&str>| s.map_or(Value::Null, Value::from);
        let yes_no = |b: Option<bool>| b.map_or(Value::Null, Value::Bool);
        let row = |b: &Binary| {
            obj! {
                "path" => b.path.clone(), "target" => or_null(b.target.map(Target::name)), "listed" => b.listed,
                "present" => b.present, "match" => yes_no(b.matches),
            }
        };
        out::text(&plug::dump(&obj! {
            "os" => m.os.clone(), "arch" => arch, "target" => or_null(target),
            "host" => if m.cloud() { "cloud" } else { "local" },
            "install" => or_null(bin.as_ref().map(|_| if folder { "folder" } else { "plugin" })),
            "bin" => or_null(shown.as_deref()), "bin_current" => yes_no(current),
            "binaries" => Value::Array(list.iter().map(row).collect()),
        }));
        return Ok(0);
    }
    let strings = plug::strings_here(Path::new("."));
    let say = |key: &str, fields: &[(&str, &str)]| out::line(&strings.t(key, fields));
    match target {
        Some(t) => say("setup.env_machine", &[("os", &m.os), ("arch", arch), ("target", t)]),
        None => say("setup.env_no_target", &[("os", &m.os), ("arch", arch)]),
    }
    say(if m.cloud() { "setup.env_cloud" } else { "setup.env_local" }, &[]);
    let Some(shown) = shown else {
        say("setup.env_no_bin", &[]);
        return Ok(0);
    };
    say(if folder { "setup.env_folder" } else { "setup.env_plugin" }, &[("path", &shown)]);
    if current == Some(false) {
        say("setup.env_old_bin", &[]);
    }
    for b in &list {
        let key = match (b.listed, b.present, b.matches) {
            (false, false, _) => "setup.env_unpublished",
            (false, true, _) => "setup.env_unlisted",
            (true, false, _) => "setup.env_missing",
            (true, true, Some(true)) => "setup.env_ok",
            _ => "setup.env_bad",
        };
        say(key, &[("path", &b.path)]);
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(os: &str, arch: &str, remote: Option<&str>) -> Machine {
        Machine { os: os.into(), arch: arch.into(), remote: remote.map(str::to_owned), ..Machine::default() }
    }

    #[test]
    fn targets_and_hosts() {
        let t = |os, arch| machine(os, arch, None).target().map(Target::name);
        assert_eq!(t("windows", "x86_64"), Some("windows-x64"));
        assert_eq!(t("windows", "aarch64"), Some("windows-x64"));
        assert_eq!(t("linux", "x86_64"), Some("linux-x64"));
        for (os, arch) in [("linux", "aarch64"), ("macos", "aarch64"), ("macos", "x86_64"), ("windows", "x86")] {
            assert_eq!(t(os, arch), None, "{os} {arch}");
        }
        for (v, cloud) in [(Some("true"), true), (Some("TRUE"), false), (Some("1"), false), (Some(""), false), (None, false)] {
            assert_eq!(machine("linux", "x86_64", v).cloud(), cloud, "{v:?}");
        }
    }

    #[test]
    fn sums_lines_and_binary_names() {
        let l: Vec<_> = sums("aa  q\r\nbb  *bin/q.exe\n\nnot a line\ncc  linux-x64/q\n").collect();
        assert_eq!(l, [("aa", "q"), ("bb", "q.exe"), ("cc", "linux-x64/q")]);
        for (name, yes) in [("q.exe", true), ("linux-x64/q", true), ("linux-arm64/q", true), ("q", false), ("SOURCE", false)] {
            assert_eq!(is_binary(name), yes, "{name}");
        }
        assert!(!is_binary("linux-x64/a/q") && !is_binary("linux-x64/q.txt"));
    }

    #[test]
    fn with_is_undone() {
        let os = || Machine::current().os;
        let real = os();
        with(machine("a", "", None), || {
            assert_eq!(os(), "a");
            with(machine("b", "", None), || assert_eq!(os(), "b"));
            assert_eq!(os(), "a");
        });
        assert_eq!(os(), real);
    }
}
