# Rust patterns and review points

Reference for the rust skill. Short rules with the reason; the project's own conventions override them.

## Contents
- Ownership and borrowing
- Errors
- Types and API shape
- Concurrency
- Unsafe
- Clippy and warnings
- Review checklist

## Ownership and borrowing

- Parameters: `&str` over `&String`, `&[T]` over `&Vec<T>`, `impl AsRef<Path>` for paths. Return owned data when the caller will keep it.
- Clone when the data must outlive the borrow or the clone is cheap (`Rc`, `Arc`, small `Copy` types). Otherwise restructure: split a struct, shorten a borrow, pass an index instead of a reference.
- Iterate with iterators; collect only at the end. `for x in &v` borrows, `for x in v` moves.
- `Option<&T>` from `get`; use `as_deref`, `map`, `ok_or` instead of nested `match` when it reads better.

## Errors

- `Result<T, E>` with `?`. Add context where the failure crosses a layer (file name, input id).
- Library crates: an `enum Error` implementing `std::error::Error` and `Display`; implement `From` for the errors it wraps.
- Binaries: `main` may return `Result<(), Box<dyn std::error::Error>>`; print one clear line and a non-zero exit.
- `unwrap()` is acceptable in tests and in code where the value was just checked; give `expect("reason")` otherwise.
- Do not swallow errors with `let _ =` unless a comment says why.

## Types and API shape

- Make invalid states unrepresentable: enums over several booleans, newtypes over bare integers for ids and units.
- Derive `Debug` on public types; `Clone`, `PartialEq` only when used.
- Keep `pub` surface small; `pub(crate)` first.
- Builders or a config struct once a function takes more than about 4 parameters.

## Concurrency

- Prefer message passing or immutable shared data; `Arc<Mutex<T>>` is the fallback. Hold a lock for the shortest time; never across `.await`.
- `Send` / `Sync` errors point at a real sharing problem: do not "fix" by wrapping everything in `Arc<Mutex<_>>`.

## Unsafe

Allowed only with the user's agreement. Requirements: smallest block; a `// SAFETY:` comment with the invariant and why it holds; a safe function around it; a test (a Miri run if installed). Review any `unsafe` for: aliasing, lifetimes, alignment, uninitialized memory, `Send` / `Sync` claims. FFI: validate pointers and lengths at the boundary.

## Clippy and warnings

- Treat warnings as errors in the check order (`-D warnings`). Fix the cause; use `#[allow(clippy::lint_name)]` on the smallest item with a reason only for a false positive.
- Unused code: delete it rather than `#[allow(dead_code)]`, unless the user wants it kept.

## Review checklist

- [ ] Builds, clippy clean, tests pass (four checks, results quoted).
- [ ] No new crate / feature / edition change, or approved.
- [ ] No new `unsafe`, or approved with `SAFETY:` comments.
- [ ] No `unwrap()` on input-dependent values in non-test code.
- [ ] Public API changes listed.
- [ ] A test covers the change (a failing one first for a bug).
