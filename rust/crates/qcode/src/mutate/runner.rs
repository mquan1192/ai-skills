//! One run of the test command of `q code mutate`, and the helper that cleans up when `q` itself is stopped.

use super::copies::PREFIX;
use qlib::fs;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The hidden word that starts the helper: `q code mutate --clean-up`.
pub const CLEAN_UP: &str = "--clean-up";
/// An endless loop that prints fills a disk within seconds.
const MAX_LOG: u64 = 50 * 1024 * 1024;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Code(i64),
    /// Stopped at the time limit.
    Late,
    /// Stopped because of the size of its output.
    Loud,
}

impl End {
    pub fn text(self) -> String {
        match self {
            End::Code(c) => format!("exit code {c}"),
            End::Late => "no end within the time limit".to_owned(),
            End::Loud => format!("more than {} MB of output", MAX_LOG / 1024 / 1024),
        }
    }
}

/// End a command with everything it started: `npm test` starts the runner, and the runner the tests. On Unix the number
/// stands for the group, so it also works when the command itself is gone. `dir`: the copy, with all that works in it.
fn end_all(id: Option<u32>, dir: Option<&Path>) {
    let mut c = if cfg!(windows) {
        let Some(id) = id else { return };
        let mut c = Command::new("taskkill");
        c.args(["/F", "/T", "/PID", &id.to_string()]);
        c
    } else {
        let mut ids: Vec<String> = id.map(|id| format!("-{id}")).into_iter().collect();
        ids.extend(dir.map(living_in).unwrap_or_default().iter().map(u32::to_string));
        if ids.is_empty() {
            return;
        }
        // the `kill` of the shell: a small container image has no program of that name
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "for i; do kill -s KILL -- \"$i\"; done", "sh"]).args(ids);
        c
    };
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// The processes that work in a copy. A program that a test starts in a session of its own (a server with `detached`)
/// is in no group of the test, but it stands in the folder. Only Linux shows this in files.
fn living_in(dir: &Path) -> Vec<u32> {
    // the folder itself is not followed: a test can have put a link in its place
    let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) else { return Vec::new() };
    let real = fs::realpath(parent).join(name);
    let list = if cfg!(target_os = "linux") { std::fs::read_dir("/proc").ok() } else { None };
    let id = |e: std::fs::DirEntry| e.file_name().to_string_lossy().parse::<u32>().ok().map(|id| (id, e.path()));
    let inside = |p: &Path| std::fs::read_link(p.join("cwd")).is_ok_and(|c| c.starts_with(&real));
    list.into_iter().flatten().flatten().filter_map(id).filter(|(id, p)| *id > 1 && inside(p)).map(|(id, _)| id).collect()
}

/// Its own process group: a Ctrl-C reaches `q` alone, and the whole group can be ended.
fn apart(c: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        c.creation_flags(CREATE_NEW_PROCESS_GROUP);
    }
    #[cfg(not(any(unix, windows)))]
    let _ = c;
}

// ---- the helper ----

/// Knows the copies and the running tests, and removes them. A signal ends `q` without a last word, but it also closes
/// the pipe to the helper, and that is the sign to clean up. On a normal end `q` closes the pipe itself.
pub struct Keeper {
    pipe: Mutex<Option<ChildStdin>>,
    dirs: Mutex<Vec<PathBuf>>,
}

impl Keeper {
    pub fn start() -> Keeper {
        let pipe = std::env::current_exe().and_then(|me| Keeper::helper(&me)).ok().flatten();
        Keeper { pipe: Mutex::new(pipe), dirs: Mutex::new(Vec::new()) }
    }

    /// Is there a helper? Without one a stopped run leaves its copies.
    pub fn works(&self) -> bool {
        self.pipe.lock().is_ok_and(|p| p.is_some())
    }

    fn helper(me: &Path) -> std::io::Result<Option<ChildStdin>> {
        // a program that stops `q` with all its children must not reach the helper: the shell starts it and is gone
        let mut c = if cfg!(unix) {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", "exec 3<&0; \"$@\" <&3 3<&- &", "sh"]).arg(me);
            c
        } else {
            Command::new(me)
        };
        if cfg!(test) {
            // in a unit test the program at hand is the test program
            c.args(["--exact", "mutate::runner::tests::helper"]).env("Q_MUTATE_HELPER", "1");
        } else {
            c.args(["code", "mutate", CLEAN_UP]);
        }
        apart(&mut c);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // a console of its own, never shown: closing the window of `q` ends every program on that one
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            c.creation_flags(CREATE_NO_WINDOW);
        }
        c.current_dir(std::env::temp_dir()).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = c.spawn()?;
        let pipe = child.stdin.take();
        if cfg!(unix) {
            child.wait()?;
        }
        Ok(pipe)
    }

    fn tell(&self, line: &str) {
        if let Ok(mut pipe) = self.pipe.lock()
            && let Some(p) = pipe.as_mut()
        {
            let _ = p.write_all(format!("{line}\n").as_bytes()).and_then(|()| p.flush());
        }
    }

    /// A new folder that goes with the end of `q`.
    pub fn folder(&self, name: &str) -> Result<PathBuf, qlib::err::QErr> {
        // the helper stands in another folder: a relative TMPDIR would lead it astray
        let dir = fs::abspath(&fs::temp_dir(name)?);
        self.tell(&format!("dir {}", dir.display()));
        if let Ok(mut dirs) = self.dirs.lock() {
            dirs.push(dir.clone());
        }
        Ok(dir)
    }

    pub fn drop_folder(&self, dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        for dir in self.dirs.lock().map(|d| d.clone()).unwrap_or_default() {
            let _ = std::fs::remove_dir_all(dir);
        }
        drop(self.pipe.lock().map(|mut p| p.take()));
    }
}

/// Is this a folder that `Keeper::folder` made in `temp`? Nothing else is ever removed.
fn made_here(dir: &Path, temp: &Path) -> bool {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mark = name.strip_prefix(PREFIX).map(|n| n.strip_prefix("log-").unwrap_or(n));
    mark.is_some_and(|m| m.len() == 8 && m.chars().all(|c| c.is_ascii_hexdigit()))
        && dir.parent().is_some_and(|p| fs::realpath(p) == fs::realpath(temp))
}

/// The helper: remember what `q` tells, and clean up when it is gone. `temp`: the temporary folder.
pub fn clean_up(told: impl BufRead, temp: &Path) -> i32 {
    let (mut dirs, mut runs): (Vec<PathBuf>, Vec<u32>) = (Vec::new(), Vec::new());
    for line in told.lines().map_while(Result::ok) {
        match line.split_once(' ') {
            Some(("dir", d)) if made_here(Path::new(d), temp) => dirs.push(d.into()),
            Some(("run", id)) => runs.extend(id.parse::<u32>().ok().filter(|id| *id > 1)),
            Some(("end", id)) => runs.retain(|r| r.to_string() != id),
            _ => {}
        }
    }
    runs.into_iter().for_each(|id| end_all(Some(id), None));
    // also a run that `q` had no time to report
    dirs.iter().for_each(|d| end_all(None, Some(d)));
    // a process that is just ending can still write, and on Windows it still holds its files
    for _ in 0..50 {
        dirs.retain(|d| std::fs::remove_dir_all(d).is_err() && d.exists());
        if dirs.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    0
}

// ---- a run ----

/// The hidden word that starts the gate: `q code mutate --gate <test command>`.
pub const GATE: &str = "--gate";
/// The command of the gate in a unit test.
const IN_TEST: &str = "Q_MUTATE_GATE";
/// The start of the line in the log when the command could not be started.
pub const NO_START: &str = "q code mutate: cannot start the test command: ";
const GIT_NAMES: [&str; 7] = [
    "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY", "GIT_PREFIX", "OLDPWD",
];

/// The gate: wait for the word of `q`, then become the test command. When `q` is stopped before the helper knows the
/// number of the run, no word comes and nothing is started.
pub fn gate(command: &[String]) -> i32 {
    if !matches!(std::io::stdin().read(&mut [0]), Ok(1)) {
        return 0;
    }
    let program = command.first().map_or("", String::as_str);
    let ready = |program: &str| {
        let mut c = Command::new(program);
        c.args(command.iter().skip(1)).stdin(Stdio::null()).env_remove(IN_TEST);
        c
    };
    #[cfg(unix)]
    let e = std::os::unix::process::CommandExt::exec(&mut ready(program));
    #[cfg(not(unix))]
    let e = {
        let child = match ready(program).spawn() {
            // npm, npx and others are `.cmd` files on Windows
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => ready(&format!("{program}.cmd")).spawn().map_err(|_| e),
            r => r,
        };
        match child.and_then(|mut c| c.wait()) {
            Ok(end) => return end.code().unwrap_or(1),
            Err(e) => e,
        }
    };
    let _ = writeln!(std::io::stderr(), "{NO_START}{}", crate::go_check::spawn_error_text(&e, program));
    127
}

/// A number of seconds that the first run sets, for runs in several threads.
pub struct Limit(std::sync::atomic::AtomicU64);

impl From<f64> for Limit {
    fn from(seconds: f64) -> Self {
        Limit(seconds.to_bits().into())
    }
}

impl Limit {
    pub fn set(&self, seconds: f64) {
        self.0.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
    }

    fn get(&self) -> f64 {
        f64::from_bits(self.0.load(std::sync::atomic::Ordering::Relaxed))
    }
}

pub struct Runner<'a> {
    pub command: Vec<String>,
    /// Seconds; known only after the first run.
    pub timeout: Limit,
    pub keeper: &'a Keeper,
}

impl Runner<'_> {
    /// Start the gate in `dir`; it holds the command back until it is told to go.
    fn start(&self, dir: &Path, log: &Path) -> std::io::Result<Child> {
        let out = std::fs::File::create(log)?;
        let mut c = Command::new(std::env::current_exe()?);
        if cfg!(test) {
            c.args(["--exact", "mutate::runner::tests::gate_process"]).env(IN_TEST, self.command.join("\x1f"));
        } else {
            c.args(["code", "mutate", GATE]).args(&self.command);
        }
        c.current_dir(dir).stdin(Stdio::piped());
        c.env("PYTHONDONTWRITEBYTECODE", "1").env("CI", "1").env("PWD", dir);
        // copies that share one build folder run each other's programs: Cargo compares times, not contents
        c.env("CARGO_TARGET_DIR", dir.join("target"));
        // git in a test must not find a repository around the copy, nor the one that a git hook names
        if let Some(above) = dir.parent() {
            c.env("GIT_CEILING_DIRECTORIES", above);
        }
        for name in GIT_NAMES {
            c.env_remove(name);
        }
        c.stderr(out.try_clone()?).stdout(out);
        apart(&mut c);
        c.spawn()
    }

    /// One run in `dir`; the output goes to `log`. What it started ends with it, as far as it can be found.
    pub fn run(&self, dir: &Path, log: &Path) -> std::io::Result<End> {
        let mut child = self.start(dir, log)?;
        let id = child.id();
        self.keeper.tell(&format!("run {id}"));
        // from here on the helper knows the number, whatever happens to `q`: what stands in a pipe is still read
        if let Some(mut gate) = child.stdin.take() {
            let _ = gate.write_all(b"\n");
        }
        let end = self.wait(&mut child, log);
        // what the command left running still belongs to its group; Windows has no such number once it has ended
        if cfg!(unix) || !matches!(end, Ok(End::Code(_))) {
            end_all(Some(id), Some(dir));
        }
        if !matches!(end, Ok(End::Code(_))) {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.keeper.tell(&format!("end {id}"));
        end
    }

    fn wait(&self, child: &mut Child, log: &Path) -> std::io::Result<End> {
        let started = Instant::now();
        loop {
            if let Some(st) = child.try_wait()? {
                return Ok(End::Code(crate::go_check::return_code(st)));
            }
            if started.elapsed().as_secs_f64() > self.timeout.get() {
                return Ok(End::Late);
            }
            if std::fs::metadata(log).is_ok_and(|m| m.len() > MAX_LOG) {
                return Ok(End::Loud);
            }
            std::thread::sleep((started.elapsed() / 100).clamp(Duration::from_micros(500), Duration::from_millis(20)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Lab;

    /// The helper process of the other tests; nothing in a normal run.
    #[test]
    fn helper() {
        if std::env::var_os("Q_MUTATE_HELPER").is_some() {
            clean_up(std::io::stdin().lock(), &std::env::current_dir().unwrap());
        }
    }

    /// The gate of the other tests; nothing in a normal run.
    #[test]
    fn gate_process() {
        if let Ok(command) = std::env::var(IN_TEST) {
            std::process::exit(gate(&command.split('\x1f').map(str::to_owned).collect::<Vec<_>>()));
        }
    }

    /// `q` is stopped between the start of a run and the word to the helper: the command must not start.
    #[test]
    fn without_a_word_nothing_starts() {
        let (keeper, lab, me) = (Keeper::start(), Lab::new(&[]), std::env::current_exe().unwrap());
        let command = [me.to_str().unwrap(), "--exact", "mutate::runner::tests::leaves_a_mark"].map(str::to_owned).to_vec();
        let r = Runner { command, timeout: 60.0.into(), keeper: &keeper };
        let mut child = r.start(lab.path(), &lab.path().join("log")).unwrap();
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
        assert!(!lab.path().join(MARK).exists());
        assert_eq!(r.run(lab.path(), &lab.path().join("log")).unwrap(), End::Code(0));
        assert!(lab.path().join(MARK).exists(), "with the word it does");
    }

    const MARK: &str = "q-mutate-mark";

    #[test]
    fn leaves_a_mark() {
        // only as the command of the test above: its folder has a log
        if Path::new("log").exists() {
            std::fs::write(MARK, "").unwrap();
        }
    }

    #[test]
    fn removes_only_its_own_folders() {
        let temp = std::env::temp_dir();
        let (mine, other) = (fs::temp_dir(PREFIX).unwrap(), Lab::new(&[("keep", ""), ("q-mutate-0123abcd/keep", "")]));
        let named = fs::temp_dir("q-mutate-data-").unwrap();
        let inside = other.path().join("q-mutate-0123abcd");
        let told: String = [&mine, &named, &inside, other.path()].map(|d: &Path| format!("dir {}\n", d.display())).concat();
        assert_eq!(clean_up(format!("{told}run 1\nrun x\nend 5\n").as_bytes(), &temp), 0);
        assert!(!mine.exists() && named.exists() && inside.join("keep").exists() && other.path().join("keep").exists());
        std::fs::remove_dir_all(named).unwrap();
    }

    #[cfg(unix)]
    mod unix {
        use super::*;

        fn runner<'a>(keeper: &'a Keeper, script: &str, timeout: f64) -> Runner<'a> {
            Runner { command: ["sh", "-c", script].map(str::to_owned).to_vec(), timeout: timeout.into(), keeper }
        }

        #[test]
        fn ends_what_the_command_started() {
            let keeper = Keeper::start();
            for (script, timeout, end) in [
                ("(sleep 1; echo x > late) & wait", 0.2, End::Late),
                ("(sleep 1; echo x > late) & exit 3", 9.0, End::Code(3)),
                ("(sleep 1; echo x > late) & exit 0", 9.0, End::Code(0)),
            ] {
                let lab = Lab::new(&[]);
                assert_eq!(runner(&keeper, script, timeout).run(lab.path(), &lab.path().join("log")).unwrap(), end);
                std::thread::sleep(Duration::from_millis(1300));
                assert!(!lab.path().join("late").exists(), "{script}");
            }
        }

        /// A server that a test starts in a session of its own is in no group of the test.
        #[cfg(target_os = "linux")]
        #[test]
        fn ends_a_session_of_its_own() {
            if Command::new("setsid").arg("true").status().is_err() {
                return;
            }
            let (keeper, away) = (Keeper::start(), Lab::new(&[]));
            let (lab, late) = (Lab::new(&[]), away.path().join("late"));
            let script = format!("setsid sh -c 'echo x > up; sleep 1; echo x > {}' & while [ ! -e up ]; do :; done", late.display());
            assert_eq!(runner(&keeper, &script, 9.0).run(lab.path(), &away.path().join("log")).unwrap(), End::Code(0));
            std::thread::sleep(Duration::from_millis(1300));
            assert!(!late.exists());
        }

        #[test]
        fn stops_a_run_that_prints_without_end() {
            let (keeper, lab) = (Keeper::start(), Lab::new(&[]));
            let r = runner(&keeper, "yes 'a line that is printed again and again'", 60.0);
            assert_eq!(r.run(lab.path(), &lab.path().join("log")).unwrap(), End::Loud);
        }

        #[test]
        fn git_finds_no_repository_around_the_copy() {
            let (keeper, lab) = (Keeper::start(), Lab::new(&[("copy/a", "")]));
            let git = |args: &[&str]| Command::new("git").args(args).current_dir(lab.path()).output();
            if !git(&["init", "-q"]).is_ok_and(|o| o.status.success()) {
                return;
            }
            let copy = fs::realpath(&lab.path().join("copy"));
            let end = runner(&keeper, "git rev-parse --git-dir", 30.0).run(&copy, &lab.path().join("log")).unwrap();
            assert_eq!(end, End::Code(128));
        }
    }
}
