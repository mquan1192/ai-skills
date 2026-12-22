# Rust newer than you may remember

Easily missed items up to Rust 1.100, with the lowest version of each. The items under the first three headings were compiled and run with Rust 1.100.1. The "From" columns and the Cargo table follow the release notes. The items from 1.97 on are the ones you are least likely to know. Use an item only when `rust-version` in `Cargo.toml` allows it. With no `rust-version`, the installed toolchain is the limit: say so in the report.

## Contents

- Standard library
- Language
- Easy to get wrong
- Cargo
- Edition 2021 or 2024
- Moving a crate to edition 2024

## Standard library

Prefer these to a hand-written helper or a small crate.

| Need | Use | From |
|---|---|---|
| Value built on first use, global or in a struct (in place of `lazy_static`, `once_cell`) | `LazyLock`, `OnceLock::get_or_init` | 1.80, 1.70 |
| Look at an error and pass it on | `Result::inspect_err` | 1.76 |
| `None`, or a value that passes a test | `Option::is_none_or` | 1.82 |
| Take the value only if it passes a test | `Option::take_if` | 1.80 |
| Remove the last item if it passes a test | `Vec::pop_if` | 1.86 |
| Several `&mut` into one slice or map | `get_disjoint_mut` | 1.86 |
| Remove matching items and keep them | `extract_if`: `Vec` 1.87, `HashMap` 1.88, `BTreeMap` 1.91 | |
| Runs of equal items | `chunk_by` | 1.77 |
| Fixed-size chunks or windows as arrays | `as_chunks`, `array_windows` | 1.88, 1.94 |
| Round up a division, test a multiple (unsigned types only) | `div_ceil`, `is_multiple_of` | 1.73, 1.87 |
| Same bits, other sign | `cast_signed`, `cast_unsigned` | 1.87 |
| Overflow that panics in release too | `strict_add` and its family | 1.91 |
| Round half to even | `f64::round_ties_even` | 1.77 |
| Cut a `str` at a byte limit without a panic | `floor_char_boundary` | 1.91 |
| Remove a prefix and a suffix together | `str::strip_circumfix` | 1.98 |
| File name without any extension, add an extension | `Path::file_prefix`, `with_added_extension` | 1.91 |
| Lock a file between processes | `File::lock`, `try_lock` | 1.89 |
| Join stdout and stderr of a child process | `std::io::pipe` | 1.87 |
| `Result<Result<T, E>, E>` | `Result::flatten` | 1.89 |
| `Display` from a closure | `std::fmt::from_fn` | 1.93 |
| In place of `num_cpus`, `atty` or `is-terminal` | `std::thread::available_parallelism`, `std::io::IsTerminal` | 1.59, 1.70 |
| An absolute path without following links (no `\\?\` prefix on Windows) | `std::path::absolute` | 1.79 |
| Run code at scope exit | `std::mem::DropGuard` | 1.100 |

## Language

- `let` chains, `if let Some(x) = a && x > 0`: from 1.88, in **edition 2024 only**. In a match guard, `if let` works in edition 2021 too, from 1.95.
- Async closures, `async \|x\| …`, with the `AsyncFn` traits: 1.85.
- `&dyn Sub` converts to `&dyn Super` without a helper method: 1.86.
- `cfg_select!` in place of the `cfg-if` crate: 1.95.
- `assert_matches!`: 1.96. It is not in the prelude: `use std::assert_matches;`.

## Easy to get wrong

- `extract_if` is lazy: an iterator that is dropped unused removes nothing. `Vec` and `BTreeMap` take a range first, `extract_if(.., |x| …)`; `HashMap` takes the closure only.
- `async fn` in a trait works from 1.75, but the trait cannot be used as `dyn Trait` (E0038). Return a boxed future, or keep the crate the project already uses.
- `1..3` is still `std::ops::Range`, which is not `Copy`. The `Copy` ranges are in `std::range` (1.96) and come by `.into()`.
- `clippy::incompatible_msrv` (on by default) reports a standard-library item newer than `rust-version`. It does **not** report newer syntax: `let … else` in a crate with `rust-version = "1.60"` passes. Only a build with that toolchain proves the claim.

## Cargo

| Item | From |
|---|---|
| `CARGO_BUILD_WARNINGS=deny`, or `build.warnings = "deny"` in `config.toml`: lint warnings of the local packages fail the build, and the cache stays valid, unlike `RUSTFLAGS="-D warnings"`. It fails on `unused_dependencies` too | 1.97 |
| `[lints.cargo] unused_dependencies`: warns by default and sees only the target and features of this build. Never remove a dependency on this warning alone. Dev-dependencies are not checked | 1.100 |
| `[registry] global-min-publish-age = "7 days"` in `config.toml`: a new release waits before it is resolved | 1.100 |
| `default-features = false` on a dependency inherited from the workspace: honoured in edition 2024 from 1.99; ignored with a warning in edition 2021. Write it in the workspace table | 1.99 |
| The build directory has a new layout: read artifact paths from `--message-format=json`, never from a guessed path | 1.100 |
| `cargo install` uses the lock file of the crate by default | 1.100 |

## Edition 2021 or 2024

Write the syntax of the edition in `Cargo.toml`.

| Item | 2021 | 2024 |
|---|---|---|
| `if let … && …` | Error | Allowed (1.88) |
| `extern "C" { }`, `#[no_mangle]` | Accepted | Error: `unsafe extern "C" { }`, `#[unsafe(no_mangle)]` |
| A reference to a `static mut` | Warning | Error |
| `std::env::set_var` | Safe to call | `unsafe` |
| `gen` as a name | Accepted | Reserved: `r#gen` |
| `Future`, `IntoFuture` | Need `use` | In the prelude |
| `rust-version` below 1.85 | Allowed | Error in the manifest |

## Moving a crate to edition 2024

Only when the user asks. It needs Rust 1.85, so it can raise `rust-version`: say so.

1. `cargo fix --edition` once for each feature set and target the crate has: it skips code behind an inactive `cfg`, and most macro bodies.
2. Change `edition`, then build and run every test.
3. Read by hand what compiles in both editions and behaves differently:
   - A temporary in `if let` drops before `else`; one in the last expression of a block drops before the locals. Look at every lock guard, `RefCell` borrow and type with `Drop` there.
   - `-> impl Trait` captures every lifetime in scope. Add `+ use<…>` to keep the old public contract.
   - `$x:expr` in an exported macro also matches `const { … }` and `_`. `expr_2021` keeps the old match.
4. `std::env::set_var` and `remove_var` are `unsafe`. A block around the call does not make a safe public wrapper sound: report it as a decision for the user.
5. Keep the reformatting (`style_edition` follows the edition) in its own commit.
