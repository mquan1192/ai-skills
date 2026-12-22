//! Child processes (C-PROC-1). Source: `subprocess` (37 calls). A list stays a list (`Command::new` + `args`),
//! never a shell string. Reading the two pipes while waiting uses two scoped threads, as `subprocess.run` with
//! `capture_output` does inside Python (RS-04 CHOICE-8).

use crate::err::QErr;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Options of `run` (the keyword arguments of `subprocess.run` in use).
#[derive(Debug, Default, Clone)]
pub struct Opts {
    pub cwd: Option<PathBuf>,
    /// `(name, Some(value))` sets, `(name, None)` removes; the rest of the environment is inherited.
    pub env: Vec<(String, Option<String>)>,
    /// `timeout=`: the child is killed and `timed_out` is set (the `TimeoutExpired` branch).
    pub timeout: Option<Duration>,
    /// `input=`; `None` = the child gets no stdin (`DEVNULL`).
    pub stdin: Option<Vec<u8>>,
}

/// Result of `run`.
#[derive(Debug, Default, Clone)]
pub struct Output {
    /// Exit code; `None` when killed (time limit, signal).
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
    let mut child = c.spawn().map_err(|e| QErr::failed(format!("cannot start {}: {e}", cmd.display())))?;
    if let (Some(data), Some(mut sin)) = (o.stdin.as_ref(), child.stdin.take()) {
        let _ = sin.write_all(data); // a child that exits early closes the pipe: not an error here
    }
    let mut so = child.stdout.take();
    let mut se = child.stderr.take();
    let deadline = o.timeout.map(|t| Instant::now() + t);
    std::thread::scope(|s| {
        let ho = s.spawn(move || {
            let mut b = Vec::new();
            if let Some(p) = so.as_mut() {
                let _ = p.read_to_end(&mut b);
            }
            b
        });
        let he = s.spawn(move || {
            let mut b = Vec::new();
            if let Some(p) = se.as_mut() {
                let _ = p.read_to_end(&mut b);
            }
            b
        });
        let mut out = Output::default();
        loop {
            match child.try_wait() {
                Ok(Some(st)) => {
                    out.code = st.code();
                    break;
                }
                Ok(None) => {}
                Err(e) => return Err(QErr::from(e)),
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                let _ = child.kill();
                let _ = child.wait();
                out.timed_out = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        out.stdout = ho.join().unwrap_or_default();
        out.stderr = he.join().unwrap_or_default();
        Ok(out)
    })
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

/// The running `q` executable (used by `q setup`, `q doctor`, `q selftest` only; Q-8).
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
}
