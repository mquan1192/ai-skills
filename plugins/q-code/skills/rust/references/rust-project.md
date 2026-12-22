# Rust: project, lints, docs and tests (`RUST-PROJ`)

Rule lines are copies of `shared/rules/rust.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples compiled with rustc 1.100.1 (edition 2024), except blocks marked `ignore` or `compile_fail`.

## Contents

`## Rules`: the list. `## Lints`. `## Examples`: one section for each rule code that has an example.

## Rules

- RUST-PROJ-01 [medium] A lint is silenced with `#[expect(lint, reason = "…")]` on the narrowest item; `#[allow]` only in generated code.
- RUST-PROJ-02 [medium] No `#![deny(warnings)]` in source; the build command makes warnings errors (`-D warnings`).
- RUST-PROJ-03 [medium] Lint levels are set once in `Cargo.toml` (`[lints]` or `[workspace.lints]`), not by crate attributes in many files.
- RUST-PROJ-04 [medium] A public function documents `# Errors` when it returns `Result` and `# Panics` when it can panic.
- RUST-PROJ-05 [medium] In a library every public item has a doc comment whose first line is a one-sentence summary.
- RUST-PROJ-06 [medium] No `dbg!` or `todo!` is left in code, and library code does not print to stdout or stderr.
- RUST-PROJ-07 [medium] A string is built with `format!`, `write!` or `push_str`, not with `+`.
- RUST-PROJ-08 [high, beta] Cargo features only add: no feature removes or changes a public item, and none has a negative name such as `no-std`.
- RUST-PROJ-09 [medium, beta] A dependency version is a range (`"1"`, `"1.4"`), never `"*"`; a binary commits `Cargo.lock`.
- RUST-PROJ-10 [high] A bug fix starts with a test that fails before the fix.
- RUST-PROJ-11 [medium] A doc example uses `?`, not `unwrap()`, because readers copy it.
- RUST-PROJ-12 [high] Output for people or files does not depend on `HashMap` or `HashSet` order: sort, or use `BTreeMap`.
- RUST-PROJ-13 [medium, beta] Code that does I/O or uses time, randomness or the network can be tested without them.
- RUST-PROJ-14 [high] Code uses only the syntax of the crate's edition and the std items of its rust-version; the edition and rust-version are not raised unasked.

`RUST-PROJ-04`, `-05` and the printing half of `-06` are for libraries; a command-line program prints its own output. A change to `Cargo.toml` (lints, features, dependencies, edition) is asked first, as the `rust` skill says.

## Lints

`assets/lints.toml` is a ready `[lints]` block and `assets/clippy.toml` its settings; both come from BeautifulRust (MIT) and set everything to `warn`. Offer them when a project has no lint configuration; do not paste them unasked. Run them with the check order of the skill, not with the command in their header. The two suppression lints need `rust-version` 1.81 or later.

```toml
# Cargo.toml of the workspace root; each member then has:  [lints] workspace = true
[workspace.lints.clippy]
unwrap_used = "warn"
undocumented_unsafe_blocks = "warn"
```

## Examples

### RUST-PROJ-01

```rust
// Bad: stays for ever and says nothing
#[allow(dead_code)]
fn bad() {}

// Good: warns on the day the lint stops firing here
#[expect(dead_code, reason = "called from the build script only")]
fn good() {}
```

### RUST-PROJ-04, RUST-PROJ-05, RUST-PROJ-11

````rust
/// Parses a TCP port number.
///
/// # Errors
/// Returns the parse error when `text` is not a number from 0 to 65535.
///
/// # Examples
/// ```
/// # use my_crate::parse_port;
/// # fn main() -> Result<(), std::num::ParseIntError> {
/// assert_eq!(parse_port("8080")?, 8080);
/// # Ok(())
/// # }
/// ```
pub fn parse_port(text: &str) -> Result<u16, std::num::ParseIntError> { text.trim().parse() }
````

Document what the signature cannot say: preconditions, side effects, cost, who owns what afterwards. Do not repeat the name or the type.

### RUST-PROJ-08, RUST-PROJ-09

```toml
[features]
default = ["std"]
std = []                 # adds items; never a `no-std` feature that takes items away
serde = ["dep:serde"]

[dependencies]
serde = { version = "1", optional = true }   # a range; never "*"
```

With two crates in one build, one asking for a feature and one not, both must still compile: Cargo turns a feature on for everyone.

### RUST-PROJ-10, RUST-PROJ-13

Unit tests for private parts sit next to the code in `#[cfg(test)] mod tests`; tests of the public interface go to `tests/`. A test checks behaviour that a caller can see (a round trip, an order, a result that does not change on a second call), not a copy of the code's constants. To test code that reads a clock, a file or a socket, pass that dependency in (a trait, a closure, a reader), so the test supplies its own.

More on tests: `rust-testing.md`.

### RUST-PROJ-12

```rust
use std::collections::HashMap;

// Bad: the order of the lines changes from run to run
fn bad(m: &HashMap<String, u32>) -> String {
    let mut out = String::new();
    for (k, v) in m { out.push_str(&format!("{k}={v}\n")); }
    out
}

// Good
fn good(m: &HashMap<String, u32>) -> String {
    let mut rows: Vec<_> = m.iter().collect();
    rows.sort();
    rows.iter().map(|(k, v)| format!("{k}={v}\n")).collect()
}
```
