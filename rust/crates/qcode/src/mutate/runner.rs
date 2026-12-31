//! One run of the test command of `q code mutate`, and the helper that cleans up when `q` itself is stopped.

use super::copies::PREFIX;
use qlib::fs;
use std::io::{BufRead, Write};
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
/// stands for the group, so it also works when the command itself is gone.
fn end_all(id: u32) {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("taskkill");
        c.args(["/F", "/T", "/PID", &id.to_string()]);
        c
    } else {
        // the `kill` of the shell: a small container image has no program of that name
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "kill -s KILL -- \"-$1\"", "sh", &id.to_string()]);
        c
    };
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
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
        let dir = fs::temp_dir(name)?;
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

/// The helper: remember what `q` tells, and clean up when it is gone.
pub fn clean_up(told: impl BufRead) -> i32 {
    let (mut dirs, mut runs): (Vec<PathBuf>, Vec<u32>) = (Vec::new(), Vec::new());
    for line in told.lines().map_while(Result::ok) {
        match line.split_once(' ') {
            // only what this command makes itself
            Some(("dir", d)) if Path::new(d).file_name().is_some_and(|n| n.to_string_lossy().starts_with(PREFIX)) => {
                dirs.push(d.into())
            }
            Some(("run", id)) => runs.extend(id.parse::<u32>().ok().filter(|id| *id > 1)),
            Some(("end", id)) => runs.retain(|r| r.to_string() != id),
            _ => {}
        }
    }
    runs.into_iter().for_each(end_all);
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

pub struct Runner<'a> {
    pub command: Vec<String>,
    pub timeout: f64,
    pub keeper: &'a Keeper,
}

impl Runner<'_> {
    fn start(&self, program: &str, dir: &Path, log: &Path) -> std::io::Result<Child> {
        let out = std::fs::File::create(log)?;
        let mut c = Command::new(program);
        c.args(self.command.iter().skip(1)).current_dir(dir).stdin(Stdio::null());
        c.env("PYTHONDONTWRITEBYTECODE", "1").env("CI", "1").env("PWD", dir);
        // copies that share one build folder run each other's programs: Cargo compares times, not contents
        c.env("CARGO_TARGET_DIR", dir.join("target"));
        // git in a test must not find a repository around the copy, nor the one that a git hook names
        if let Some(above) = dir.parent() {
            c.env("GIT_CEILING_DIRECTORIES", above);
        }
        for name in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY",
            "GIT_PREFIX",
            "OLDPWD",
        ] {
            c.env_remove(name);
        }
        c.stderr(out.try_clone()?).stdout(out);
        apart(&mut c);
        c.spawn()
    }

    /// One run in `dir`; the output goes to `log`. Nothing that it started runs on (Windows: only after a stop).
    pub fn run(&self, dir: &Path, log: &Path) -> std::io::Result<End> {
        let program = self.command.first().map_or("", String::as_str);
        let mut child = match self.start(program, dir, log) {
            // npm, npx and others are `.cmd` files on Windows
            Err(e) if cfg!(windows) && e.kind() == std::io::ErrorKind::NotFound => {
                self.start(&format!("{program}.cmd"), dir, log)?
            }
            r => r?,
        };
        let id = child.id();
        self.keeper.tell(&format!("run {id}"));
        let end = self.wait(&mut child, log);
        // what the command left running still belongs to its group; Windows has no such number once it has ended
        if cfg!(unix) || !matches!(end, Ok(End::Code(_))) {
            end_all(id);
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
            if started.elapsed().as_secs_f64() > self.timeout {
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
            clean_up(std::io::stdin().lock());
        }
    }

    #[test]
    fn removes_only_its_own_folders() {
        let (mine, other) = (fs::temp_dir(PREFIX).unwrap(), Lab::new(&[("keep", "")]));
        let told = format!("dir {}\ndir {}\nrun 1\nrun x\nend 5\n", mine.display(), other.text());
        assert_eq!(clean_up(told.as_bytes()), 0);
        assert!(!mine.exists() && other.path().join("keep").exists());
    }

    #[cfg(unix)]
    mod unix {
        use super::*;

        fn runner<'a>(keeper: &'a Keeper, script: &str, timeout: f64) -> Runner<'a> {
            Runner { command: ["sh", "-c", script].map(str::to_owned).to_vec(), timeout, keeper }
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
