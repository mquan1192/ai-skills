# Rust: errors, panics and numbers (`RUST-ERR`)

Rule lines are copies of `shared/rules/rust.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples compiled with rustc 1.100.1 (edition 2024), except blocks marked `ignore` or `compile_fail`.

| Situation | Use |
|---|---|
| Absence is normal (`first()`, `checked_add`) | `Option<T>` |
| The caller may need to know what went wrong | `Result<T, E>` |
| A bug or a broken invariant inside this code | `panic!`, `assert!`, `expect("why")` |

| Who reads the error | Shape |
|---|---|
| A caller that branches on it | An enum with one variant per way to fail |
| A caller that only passes it on | A struct with private fields and a `kind()` |
| The user of an application | One error type for the program; each layer adds what it was doing and on what (path, key, id) |

An error crate is used only if the project already has it. `Display` text is lower case without a final full stop, and does not repeat the cause that `source()` returns: a printed chain would show it twice. Exit codes, closed pipes and `main`: `rust-cli.md`.

## Contents

`## Rules`: the list. `## Examples`: one section for each rule code that has an example.

## Rules

- RUST-ERR-01 [high] No `unwrap()` outside tests: use `?`, or `expect("reason")` where a failure means a broken invariant.
- RUST-ERR-02 [high] A panic reports a bug, never bad input or an I/O failure; a function that returns `Result` does not also panic.
- RUST-ERR-03 [medium] Every `assert!`, `expect` and `panic!` has a message that names the values involved.
- RUST-ERR-04 [medium] A value is taken out by pattern (`if let`, `let … else`), not by `is_some()` followed by `unwrap()`.
- RUST-ERR-05 [high] A library's public error type implements `std::error::Error` and is `Send + Sync + 'static`; never `()`, `String` or `Box<dyn Error>`.
- RUST-ERR-06 [medium] An error that wraps another one returns it from `source()`; the cause is not flattened into text.
- RUST-ERR-07 [high] `Drop` does not fail, panic or block; teardown that can fail is an explicit `close(self) -> Result`.
- RUST-ERR-08 [high] A numeric conversion that can lose data uses `From` or `TryFrom`, not `as`.
- RUST-ERR-09 [high] Arithmetic on untrusted input states its overflow behaviour: `checked_*`, `saturating_*` or `wrapping_*`.
- RUST-ERR-10 [high] An index from untrusted input goes through `get()`; `v[i]` is kept for an index that is proven in range.
- RUST-ERR-11 [medium] An error is not thrown away with `let _ =` or `.ok()` unless a comment says why.
- RUST-ERR-12 [medium] Floating-point values are not compared with `==`; compare against a stated tolerance.
- RUST-ERR-13 [high] `std::process::exit` is not called while a value with `Drop` is alive (a `BufWriter`, a lock, a temp folder); `main` returns `ExitCode` or `Result`.
- RUST-ERR-14 [medium] A command-line program writes with `writeln!` to a locked, buffered stdout and ends quietly on `BrokenPipe`; `println!` panics when the reader closes the pipe.
- RUST-ERR-15 [medium] A path from the command line is read with `args_os()`; `args()` panics on an argument that is not Unicode.
- RUST-ERR-16 [medium] An error that crosses a layer says what was being done and on what (path, key, id); an `io::Error` alone names no file.

`RUST-ERR-08`, `-09`, `-10` apply where the value comes from outside (file, network, user, another process). On values that the code itself proved, `as`, `+` and `v[i]` are a decision, not a finding.

- Retry only a failure that can pass on a second try (a timeout, a busy peer), with a maximum number of attempts and a growing wait. A refused input is returned at once.
- What goes out to a client names the kind of failure, never the inner detail (a path, SQL text, the `source()` chain): that goes to the log.
- Money is an integer count of the smallest unit, or a decimal type the project already has; never `f32` or `f64`.

## Examples

### RUST-ERR-01, RUST-ERR-04

```rust
use std::collections::HashMap;
use std::num::ParseIntError;

// Bad: a wrong value in the file stops the program
fn bad(cfg: &HashMap<String, String>) -> u16 {
    if cfg.get("port").is_some() { cfg.get("port").unwrap().parse().unwrap() } else { 80 }
}

// Good
fn good(cfg: &HashMap<String, String>) -> Result<u16, ParseIntError> {
    let Some(port) = cfg.get("port") else { return Ok(80) };
    port.parse()
}
```

### RUST-ERR-02, RUST-ERR-03

```rust
#[derive(Debug)]
pub struct TooShort { pub len: usize }

// Bad: bad input panics, and the assert does not say what was wrong
fn bad(buf: &[u8]) -> Result<u8, TooShort> {
    assert!(buf.len() >= 4);
    Ok(buf[3])
}

// Good: bad input is an `Err`
fn good(buf: &[u8]) -> Result<u8, TooShort> {
    buf.get(3).copied().ok_or(TooShort { len: buf.len() })
}

// Good: a wrong `month` is a bug of the caller; the message carries the value
fn days(table: &[u32; 12], month: usize) -> u32 {
    assert!((1..=12).contains(&month), "month must be 1..=12, got {month}");
    table[month - 1]
}
```

### RUST-ERR-05, RUST-ERR-06

```rust
use std::{error::Error, fmt, fs, io, path::Path};

#[derive(Debug)]
pub enum LoadError { Read(io::Error), Empty }

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(_) => f.write_str("cannot read the file"),
            Self::Empty => f.write_str("file is empty"),
        }
    }
}
impl Error for LoadError {
    // the cause stays an object; it is not pasted into the message
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self { Self::Read(e) => Some(e), Self::Empty => None }
    }
}
impl From<io::Error> for LoadError { fn from(e: io::Error) -> Self { Self::Read(e) } }

pub fn load(path: &Path) -> Result<String, LoadError> {
    let text = fs::read_to_string(path)?;
    if text.is_empty() { return Err(LoadError::Empty); }
    Ok(text)
}
```

### RUST-ERR-07

```rust
use std::io::{self, Write};

pub struct Log<W: Write> { out: W }
impl<W: Write> Log<W> {
    /// Flushes and reports the error.
    pub fn close(mut self) -> io::Result<()> { self.out.flush() }
}
impl<W: Write> Drop for Log<W> {
    fn drop(&mut self) {
        // best effort: an error here has no receiver, so `close` is the way to see it
        let _ = self.out.flush();
    }
}
```

### RUST-ERR-08, RUST-ERR-09, RUST-ERR-10

```rust
// Bad: `as` cuts the value, `+` can overflow, `v[i]` can panic
fn bad(v: &[u32], i: i64, extra: u32) -> u8 { (v[i as usize] + extra) as u8 }

// Good: each step says what happens when the value does not fit
fn good(v: &[u32], i: i64, extra: u32) -> Option<u8> {
    let i = usize::try_from(i).ok()?;
    let sum = v.get(i)?.checked_add(extra)?;
    u8::try_from(sum).ok()
}
```

### RUST-ERR-11, RUST-ERR-12

```rust
use std::{fs, io, path::Path};

// Bad: a failed write is lost
fn bad(path: &Path) { let _ = fs::write(path, "done"); }

// Good
fn good(path: &Path) -> io::Result<()> { fs::write(path, "done") }

// Good: the tolerance is stated
fn same_length(a_mm: f64, b_mm: f64) -> bool { (a_mm - b_mm).abs() <= 0.001 }
```
