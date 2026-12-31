//! Child processes. Source: `subprocess` (37 calls). A list stays a list (`Command::new` + `args`),
//! never a shell string. The two pipes are read by two threads while `run` waits, as `subprocess.run` with
//! `capture_output` does inside Python. A time limit holds for everything the child started, too.

use crate::err::QErr;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Options of `run` (the keyword arguments of `subprocess.run` in use).
#[derive(Debug, Default, Clone)]
pub struct Opts {
    pub cwd: Option<PathBuf>,
    /// `(name, Some(value))` sets, `(name, None)` removes; the rest of the environment is inherited.
    pub env: Vec<(String, Option<String>)>,
    /// `timeout=`: the child and what it started are killed and `timed_out` is set (the `TimeoutExpired` branch). The time
    /// also ends a wait for a program that the child left behind with an open pipe. With a limit the child runs in a
    /// process group of its own on Unix, so a Ctrl-C reaches `q` alone; a `Guard` then ends that group.
    pub timeout: Option<Duration>,
    /// `input=`; `None` = the child gets no stdin (`DEVNULL`).
    pub stdin: Option<Vec<u8>>,
}

/// Result of `run`.
#[derive(Debug, Default, Clone)]
pub struct Output {
    /// Exit code; `None` when killed (signal) and after the time limit.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub timed_out: bool,
}

/// `subprocess.run([cmd, *args], capture_output=True, …)`. `Err` = the program could not start
/// (`FileNotFoundError` / `OSError` branch).
pub fn run<S: AsRef<std::ffi::OsStr>>(cmd: &Path, args: &[S], o: &Opts) -> Result<Output, QErr> {
    let mut c = Command::new(cmd);
    c.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.stdin(if o.stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    if let Some(d) = &o.cwd {
        c.current_dir(d);
    }
    for (k, v) in &o.env {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    if o.timeout.is_some() {
        apart(&mut c);
    }
    let deadline = o.timeout.and_then(|t| Instant::now().checked_add(t));
    let mut child = c.spawn().map_err(|e| QErr::failed(format!("cannot start {}: {e}", cmd.display())))?;
    if let (Some(data), Some(mut sin)) = (o.stdin.clone(), child.stdin.take()) {
        // a child that exits early closes the pipe: not an error here
        std::thread::spawn(move || sin.write_all(&data));
    }
    let (so, se) = (Pipe::read(child.stdout.take()), Pipe::read(child.stderr.take()));
    let mut out = Output::default();
    let late = |d: &Instant| Instant::now() >= *d;
    // most children are gone at once; only one that stays is worth a guard
    let (started, mut guard) = (Instant::now(), None);
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                out.code = st.code();
                break;
            }
            Ok(None) => {}
            Err(e) => return Err(QErr::from(e)),
        }
        if deadline.as_ref().is_some_and(late) {
            out.timed_out = true;
            break;
        }
        if deadline.is_some() && guard.is_none() && started.elapsed() > Duration::from_millis(300) {
            guard = Some(Guard::start(child.id()));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if !out.timed_out && !(so.ended(deadline) && se.ended(deadline)) {
        out.timed_out = true;
    }
    if out.timed_out {
        out.code = None;
        end_all(&mut child);
        // what was written before the end is already there; a program that left the group may still hold the pipe
        let soon = Some(Instant::now() + Duration::from_millis(200));
        let _ = so.ended(soon) && se.ended(soon);
    }
    (out.stdout, out.stderr) = (so.take(), se.take());
    if let Some(g) = guard {
        g.dismiss();
    }
    Ok(out)
}

/// Ends the group of the child when `q` itself is stopped (Ctrl-C, `kill -9`): that closes the pipe to a small shell, which
/// waits for a word that only a normal end sends. Its parent is gone and it has a group of its own, so whoever stops `q`
/// with all its children does not reach it. Not on Windows, where a stopped `q` leaves a running child as it always did.
struct Guard(Option<ChildStdin>);

impl Guard {
    fn start(id: u32) -> Guard {
        if !cfg!(unix) {
            return Guard(None);
        }
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "exec 3<&0; { read -r x <&3 || kill -s KILL -- \"-$1\"; } &", "sh", &id.to_string()]);
        apart(&mut c);
        c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        let Ok(mut shell) = c.spawn() else { return Guard(None) };
        let pipe = shell.stdin.take();
        let _ = shell.wait();
        Guard(pipe)
    }

    fn dismiss(self) {
        if let Some(mut p) = self.0 {
            let _ = p.write_all(b"done\n");
        }
    }
}

/// One output of the child, read by a thread that `run` does not have to wait for.
struct Pipe {
    data: Arc<Mutex<Vec<u8>>>,
    end: Receiver<()>,
}

impl Pipe {
    fn read<R: Read + Send + 'static>(from: Option<R>) -> Pipe {
        let (data, (tell, end)) = (Arc::new(Mutex::new(Vec::new())), mpsc::channel());
        let to = Arc::clone(&data);
        std::thread::spawn(move || {
            let mut part = [0; 65536];
            let mut from = from;
            while let Some(p) = from.as_mut() {
                match p.read(&mut part) {
                    Ok(n) if n > 0 => {
                        if let (Ok(mut all), Some(new)) = (to.lock(), part.get(..n)) {
                            all.extend_from_slice(new);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    _ => break,
                }
            }
            let _ = tell.send(());
        });
        Pipe { data, end }
    }

    /// Waits for the end of the pipe, until `deadline`. The thread that is gone counts as the end.
    fn ended(&self, deadline: Option<Instant>) -> bool {
        match deadline {
            None => {
                let _ = self.end.recv();
                true
            }
            Some(d) => !matches!(self.end.recv_timeout(d.saturating_duration_since(Instant::now())), Err(mpsc::RecvTimeoutError::Timeout)),
        }
    }

    fn take(&self) -> Vec<u8> {
        self.data.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default()
    }
}

/// A process group of its own: only then can `end_all` reach what the child starts.
fn apart(c: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    #[cfg(not(unix))]
    let _ = c;
}

/// Ends the child with everything it started. On Unix the group is still there when the child itself is gone; `taskkill`
/// needs the child alive.
fn end_all(child: &mut Child) {
    let id = child.id();
    let mut c = if cfg!(windows) {
        let mut c = Command::new("taskkill");
        c.args(["/F", "/T", "/PID", &id.to_string()]);
        c
    } else {
        // the `kill` of the shell: a small container image has no program of that name
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "kill -s KILL -- \"$1\"", "sh", &format!("-{id}")]);
        c
    };
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = child.kill();
    let _ = child.wait();
}

/// `shutil.which(name)`: PATH search; on Windows with the extensions of PATHEXT.
pub fn which(name: &str) -> Option<PathBuf> {
    let has_sep = name.contains('/') || (cfg!(windows) && name.contains('\\'));
    let exts: Vec<String> = if cfg!(windows) {
        let pe = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        let mut v: Vec<String> = pe.split(';').filter(|e| !e.is_empty()).map(str::to_owned).collect();
        if v.iter().any(|e| name.to_lowercase().ends_with(&e.to_lowercase())) {
            v.insert(0, String::new());
        }
        v
    } else {
        vec![String::new()]
    };
    let ok = |p: &Path| p.is_file();
    if has_sep {
        return exts.iter().map(|e| PathBuf::from(format!("{name}{e}"))).find(|p| ok(p));
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for e in &exts {
            let p = dir.join(format!("{name}{e}"));
            if ok(&p) {
                return Some(p);
            }
        }
    }
    None
}

/// The running `q` executable (used by `q setup`, `q doctor`, `q selftest` only).
pub fn self_exe() -> Result<PathBuf, QErr> {
    Ok(std::env::current_exe()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_and_timeout() -> Result<(), QErr> {
        let Some(sh) = which(if cfg!(windows) { "cmd" } else { "sh" }) else { return Ok(()) };
        let (a, b): (Vec<&str>, Vec<&str>) = if cfg!(windows) {
            (vec!["/C", "echo hi& exit 3"], vec!["/C", "ping -n 5 127.0.0.1 >NUL"])
        } else {
            (vec!["-c", "echo hi; exit 3"], vec!["-c", "sleep 5"])
        };
        let o = run(&sh, &a, &Opts::default())?;
        assert_eq!(o.code, Some(3));
        assert!(String::from_utf8_lossy(&o.stdout).starts_with("hi"));
        let o = run(&sh, &b, &Opts { timeout: Some(Duration::from_millis(200)), ..Opts::default() })?;
        assert!(o.timed_out);
        assert!(run(Path::new("no-such-program-qkit"), &["x"], &Opts::default()).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn the_limit_holds_for_what_the_child_started() -> Result<(), QErr> {
        let sh = Path::new("/bin/sh");
        let half = Opts { timeout: Some(Duration::from_millis(500)), ..Opts::default() };
        // the child waits for its own child; the child is gone and left one behind that holds the pipes; nobody reads the input
        let big = Opts { stdin: Some(vec![b'x'; 1 << 20]), ..half.clone() };
        for (script, o) in [("echo hi; sleep 41 & echo $!; wait", &half), ("echo hi; sleep 42 & echo $!", &half), ("echo hi; echo 0; sleep 43", &big)] {
            let start = Instant::now();
            let got = run(sh, &["-c", script], o)?;
            assert!(start.elapsed() < Duration::from_secs(5), "{script}: {:?}", start.elapsed());
            assert!(got.timed_out && got.code.is_none(), "{script}: {got:?}");
            let text = String::from_utf8_lossy(&got.stdout).into_owned();
            let id = text.strip_prefix("hi\n").map(|t| t.trim().to_owned());
            let id = id.ok_or_else(|| QErr::failed(format!("what was written is lost: {text:?}")))?;
            if id != "0" {
                // gone, or only waiting for its parent to ask
                let left = std::process::Command::new(sh).args(["-c", "ps -o stat= -p \"$1\" 2>/dev/null | grep -v Z", "sh", &id]).output()?;
                assert!(left.stdout.is_empty(), "{script}: process {id} lives on");
            }
        }
        // a program that is left behind without the pipes is no reason to wait
        let start = Instant::now();
        let got = run(sh, &["-c", "echo hi; sleep 3 >/dev/null 2>&1 & exit 4"], &Opts { timeout: Some(Duration::from_secs(20)), ..Opts::default() })?;
        assert!(start.elapsed() < Duration::from_secs(2) && got.code == Some(4) && !got.timed_out);
        Ok(())
    }

    /// Not a test of its own: the program that the next test starts and kills.
    #[cfg(unix)]
    #[test]
    fn a_run_that_gets_stopped() -> Result<(), QErr> {
        let Some(file) = std::env::var_os("QLIB_STOPPED_RUN") else { return Ok(()) };
        let o = Opts { timeout: Some(Duration::from_secs(60)), ..Opts::default() };
        run(Path::new("/bin/sh"), &["-c".into(), "sleep 44 & echo $! > \"$1\"; wait".into(), "sh".into(), file], &o)?;
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_stopped_run_leaves_no_child() -> Result<(), QErr> {
        let file = std::env::temp_dir().join(format!("qlib-stopped-{}", std::process::id()));
        let mut me = Command::new(std::env::current_exe()?);
        me.args(["--exact", "proc::tests::a_run_that_gets_stopped"]).env("QLIB_STOPPED_RUN", &file);
        let mut me = me.stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        std::thread::sleep(Duration::from_millis(1500));
        let id = std::fs::read_to_string(&file)?.trim().to_owned();
        let lives = || Command::new("/bin/sh").args(["-c", "ps -o stat= -p \"$1\" 2>/dev/null | grep -v Z", "sh", &id]).output();
        assert!(!lives()?.stdout.is_empty(), "the child does not run yet");
        me.kill()?;
        me.wait()?;
        std::thread::sleep(Duration::from_millis(500));
        let left = lives()?;
        std::fs::remove_file(&file)?;
        assert!(left.stdout.is_empty(), "process {id} lives on");
        Ok(())
    }

    #[test]
    fn long_output_and_input_come_through() -> Result<(), QErr> {
        let Some(cat) = which("cat") else { return Ok(()) };
        let data: Vec<u8> = (0..3_000_000_u32).map(|i| (i % 251) as u8).collect();
        for timeout in [None, Some(Duration::from_secs(60))] {
            let got = run(&cat, &["-"], &Opts { stdin: Some(data.clone()), timeout, ..Opts::default() })?;
            assert!(got.stdout == data && got.code == Some(0));
        }
        Ok(())
    }
}
