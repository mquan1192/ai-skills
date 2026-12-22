//! stdout / stderr (Q-7, C-ENC-1, C-EOL-1): UTF-8 and `\n` only, buffered, flushed once by `q`'s `main`.
//! `capture` lets a unit test read what a command printed.

use std::cell::RefCell;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct Bufs {
    out: Vec<u8>,
    err: Vec<u8>,
}

fn bufs() -> &'static Mutex<Bufs> {
    static B: OnceLock<Mutex<Bufs>> = OnceLock::new();
    B.get_or_init(|| Mutex::new(Bufs::default()))
}

thread_local! {
    /// The open `capture` calls of this thread, the innermost last. Per thread: unit tests run side by side, and one
    /// must not read what another prints.
    static CAPTURED: RefCell<Vec<Bufs>> = const { RefCell::new(Vec::new()) };
}

/// The buffer to print to: the innermost `capture` of this thread, else the one of the program.
fn with<F: FnOnce(&mut Bufs)>(f: F) {
    CAPTURED.with_borrow_mut(|open| match open.last_mut() {
        Some(b) => f(b),
        None => {
            // A poisoned lock still holds valid bytes: keep printing (C-EXIT-2, no panic).
            let mut g = match bufs().lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            f(&mut g);
        }
    });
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
    if CAPTURED.with_borrow(|open| !open.is_empty()) {
        return;
    }
    with(|b| {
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

/// Run `f` and return `(stdout, stderr, code)` it printed. For unit tests and for `q setup`, which reads the output of
/// its own sub-commands; calls may nest. Only what this thread prints is caught: no command prints from another one.
pub fn capture<F: FnOnce() -> i32>(f: F) -> (String, String, i32) {
    /// Closes the capture also when `f` panics (a failing assertion of a test).
    struct Open;
    impl Drop for Open {
        fn drop(&mut self) {
            CAPTURED.with_borrow_mut(Vec::pop);
        }
    }
    CAPTURED.with_borrow_mut(|open| open.push(Bufs::default()));
    let open = Open;
    let code = f();
    let mut got = Bufs::default();
    with(|b| got = std::mem::take(b));
    drop(open);
    (String::from_utf8_lossy(&got.out).into_owned(), String::from_utf8_lossy(&got.err).into_owned(), code)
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

    #[test]
    fn capture_is_per_thread() {
        let run = |word: &'static str| {
            std::thread::spawn(move || {
                for _ in 0..500 {
                    let got = capture(|| {
                        line(word);
                        std::thread::yield_now();
                        line(word);
                        0
                    });
                    assert_eq!(got.0, format!("{word}\n{word}\n"));
                }
            })
        };
        let threads: Vec<_> = ["a", "b", "c", "d"].into_iter().map(run).collect();
        assert!(threads.into_iter().all(|t| t.join().is_ok()));
    }

    #[test]
    fn a_panic_closes_the_capture() {
        let failed = std::panic::catch_unwind(|| capture(|| if line_count() == 0 { std::panic::resume_unwind(Box::new(())) } else { 0 }));
        assert!(failed.is_err() && CAPTURED.with_borrow(Vec::is_empty));
    }

    fn line_count() -> usize {
        line("x");
        0
    }
}
