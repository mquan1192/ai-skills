//! stdout / stderr (Q-7, C-ENC-1, C-EOL-1): UTF-8 and `\n` only, buffered, flushed once by `q`'s `main`.
//! `capture` lets a unit test read what a command printed.

use std::io::Write;
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct Bufs {
    out: Vec<u8>,
    err: Vec<u8>,
    capturing: bool,
}

fn bufs() -> &'static Mutex<Bufs> {
    static B: OnceLock<Mutex<Bufs>> = OnceLock::new();
    B.get_or_init(|| Mutex::new(Bufs::default()))
}

fn with<F: FnOnce(&mut Bufs)>(f: F) {
    // A poisoned lock still holds valid bytes: keep printing (C-EXIT-2, no panic).
    let mut g = match bufs().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    f(&mut g);
}

/// `print(s)`: text + `\n` on stdout.
pub fn line(s: &str) {
    with(|b| {
        b.out.extend_from_slice(s.as_bytes());
        b.out.push(b'\n');
    });
}

/// `sys.stdout.write(s)`: text as is.
pub fn text(s: &str) {
    with(|b| b.out.extend_from_slice(s.as_bytes()));
}

/// Raw bytes on stdout (a command that copies file content).
pub fn bytes(s: &[u8]) {
    with(|b| b.out.extend_from_slice(s));
}

/// `print(s, file=sys.stderr)`.
pub fn err_line(s: &str) {
    with(|b| {
        b.err.extend_from_slice(s.as_bytes());
        b.err.push(b'\n');
    });
}

/// `sys.stderr.write(s)`.
pub fn err_text(s: &str) {
    with(|b| b.err.extend_from_slice(s.as_bytes()));
}

/// Write both buffers to the real streams (stdout first). Errors are dropped: a closed pipe ends the
/// command quietly, as Python did with `BrokenPipeError` suppressed in the hooks.
pub fn flush() {
    with(|b| {
        if b.capturing {
            return;
        }
        let o = std::mem::take(&mut b.out);
        let e = std::mem::take(&mut b.err);
        let mut so = std::io::stdout().lock();
        let _ = so.write_all(&o);
        let _ = so.flush();
        let mut se = std::io::stderr().lock();
        let _ = se.write_all(&e);
        let _ = se.flush();
    });
}

/// Run `f` and return `(stdout, stderr, code)` it printed. For unit tests and for
/// `q setup`, which reads the output of its own sub-commands; calls may nest.
pub fn capture<F: FnOnce() -> i32>(f: F) -> (String, String, i32) {
    let mut saved = (Vec::new(), Vec::new(), false);
    with(|b| {
        saved = (std::mem::take(&mut b.out), std::mem::take(&mut b.err), b.capturing);
        b.capturing = true;
    });
    let code = f();
    let mut got = (Vec::new(), Vec::new());
    with(|b| {
        got = (std::mem::replace(&mut b.out, saved.0.clone()), std::mem::replace(&mut b.err, saved.1.clone()));
        b.capturing = saved.2;
    });
    (String::from_utf8_lossy(&got.0).into_owned(), String::from_utf8_lossy(&got.1).into_owned(), code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_lines() {
        let (o, e, c) = capture(|| {
            line("a");
            text("b");
            err_line("REFUSED: x");
            // nested: the inner text goes to the inner caller only
            assert_eq!(capture(|| { line("in"); 3 }), ("in\n".to_owned(), String::new(), 3));
            text("c");
            1
        });
        assert_eq!((o.as_str(), e.as_str(), c), ("a\nbc", "REFUSED: x\n", 1));
    }
}
