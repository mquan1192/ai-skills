# Rust: performance (`RUST-PERF`)

Rule lines are copies of `shared/rules/rust.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples compiled with rustc 1.100.1 (edition 2024), except blocks marked `ignore` or `compile_fail`. No example here was timed: the "Good" forms do less work by construction, and the gain in a real program is for the measurement of `RUST-PERF-01` to show.

Design for clear use first; measure **a release build**; then change the hot spot. How to measure: the `perf` skill (`/q-code:perf`).

## Rules

- RUST-PERF-01 [high] An optimisation follows a measurement of a release build on a realistic workload, and a second measurement confirms it.
- RUST-PERF-02 [medium] A collection whose size is known is created with `with_capacity` or by `collect()`.
- RUST-PERF-03 [medium] A hot path writes into a reused buffer (`write!`, `clear()` and reuse), not a new `String` or `Vec` per item.
- RUST-PERF-04 [high] Many small reads or writes, stdout included (lock it once), go through `BufReader` / `BufWriter`; a `BufWriter` is flushed before it is dropped.
- RUST-PERF-05 [medium] Insert-or-update on a map uses the entry API: one lookup, not two.
- RUST-PERF-06 [medium] A much larger variant of an enum is boxed.
- RUST-PERF-07 [high, beta] A faster hasher without flooding protection is used only for keys that an attacker cannot choose.

Not in this pack, because the gain depends on the program and must be measured each time: release profile keys (`lto`, `codegen-units`, `panic`), inline and branch hints, a different global allocator, target CPU flags. Propose one only with a before / after number.

## Examples

### RUST-PERF-02, RUST-PERF-03

```rust
use std::fmt::Write;

// Bad: one temporary `String` per item, and `out` grows by reallocation
fn bad(ids: &[u32]) -> String {
    let mut out = String::new();
    for id in ids { out.push_str(&format!("{id},")); }
    out
}

// Good: one allocation, written in place
fn good(ids: &[u32]) -> String {
    let mut out = String::with_capacity(ids.len() * 6);
    for id in ids { write!(out, "{id},").expect("writing to a String cannot fail"); }
    out
}
```

Without a benchmark crate: time a loop with `Instant`, and pass inputs and results through `std::hint::black_box`, or the compiler removes the work.

Reading lines: `read_line` into one reused `String` instead of `lines()`, which allocates a `String` for each line. `read_line` appends: `clear()` first.

A function called in a loop can take the buffer from its caller (`fn render(&self, out: &mut String)`), so that one allocation serves all calls.

### RUST-PERF-04

```rust
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

// Bad: `File` alone makes one system call per `writeln!`
// Good
fn save(path: &Path, rows: &[u32]) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    for row in rows { writeln!(out, "{row}")?; }
    out.flush() // without this line, a write error at drop is lost
}
```

### RUST-PERF-05

```rust
use std::collections::HashMap;

// Bad: up to three lookups
fn bad(counts: &mut HashMap<String, u32>, key: &str) {
    if !counts.contains_key(key) { counts.insert(key.to_owned(), 0); }
    *counts.get_mut(key).expect("inserted above") += 1;
}

// Good: one lookup
fn good(counts: &mut HashMap<String, u32>, key: &str) {
    *counts.entry(key.to_owned()).or_insert(0) += 1;
}
```

`entry` needs an owned key, so this allocates on every call. When most keys exist already, try `get_mut` first and insert only on `None`.

### RUST-PERF-06

```rust
// Bad: every value, a `Ping` too, takes more than 4 KiB
pub enum Bad { Ping, Frame([u8; 4096]) }

// Good: the large variant lives on the heap
pub enum Good { Ping, Frame(Box<[u8; 4096]>) }
```

### RUST-PERF-07

The standard `HashMap` hasher resists an attacker who picks keys to make every lookup slow. A faster hasher gives that up. It fits keys the program makes itself (indices, interned ids); it does not fit keys read from a request, a file from outside or a user. Use one only if the project already has the crate.
