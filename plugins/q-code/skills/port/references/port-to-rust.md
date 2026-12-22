# Port to Rust

Reference for the port skill when the target is Rust: read it at step 3, next to `port-checklist.md`. It adds what each source construct becomes in Rust, how far a port should go, and what the notes hold. Rules for the Rust code itself: the `rust` skill. Adapted from the `rust-port` skill of BeautifulRust 1.6.0 (MIT; notice in `THIRD-PARTY-NOTICES.md`). The values in the JavaScript table were printed by Node 22 and rustc 1.100.1 (2026-12-22).

## Contents
- Design before code
- From C and C++
- From Go
- From JavaScript and TypeScript
- Keep the port in proportion
- Porting notes

## Design before code

- Take the public types and signatures from the inventory (functions, inputs, outputs, every way to fail), not from the shape of the source. Then write the code against the pinned tests.
- What the source has only because of its language does not cross over: manual memory management, out-parameters, null returns, global state, a class that only groups functions, type checks at run time.
- Name each Rust test after the source test it covers.

## From C and C++

| In the source | In Rust |
|---|---|
| `malloc` / `free`, `new` / `delete`, `create` / `destroy` pairs | Owned values; `Drop` for any other resource |
| `NULL` for "no value" | `Option<T>` |
| Error codes, `errno` | `Result<T, E>`; `E` is an enum with one variant per code, with `Display` and `std::error::Error` |
| Out-parameters (`int *err_line`) | Return values, or fields of the error variant |
| Flag bit masks | An options struct with named fields and `Default`; a flags type only if the project has a crate for it |
| Pointer with a count, loop by index | Slices and iterators |
| Fixed-size buffers that cut long input | Growable types; keep the limit only when the limit is behaviour |
| Global or static mutable state | A struct that the caller owns |
| `strtol` and its family | `str::parse` into the chosen type, the failure mapped to your error enum. `strtol` accepts `"12abc"`, `parse` does not |
| A cast to a smaller type | `try_from`. `as` changes the value silently: `300i32 as u8` is 44, `f64::NAN as i32` is 0 |

No `unsafe` and no raw pointer, unless the port must call C. That needs the user's agreement.

## From Go

A `(value, error)` return becomes `Result`; `nil` becomes `Option`; an interface becomes a trait. Goroutines and channels become threads with `std::sync::mpsc::sync_channel`, or async tasks when the project already has a runtime. Port the ordering guarantees, not the primitives. An `mpsc` receiver has one consumer: a pool of workers on one channel shares an `Arc<Mutex<Receiver<T>>>` (the multi-consumer channel of `std` is still unstable).

## From JavaScript and TypeScript

| JavaScript | Rust |
|---|---|
| `null`, `undefined`; a thrown error | `Option`; `Result` |
| A number | A sized integer or `f64`, chosen on purpose |
| `[10, 9, 1].sort()` is `[1, 10, 9]` | `sort()` compares numbers as numbers |
| Strings sort by UTF-16 unit | By code point: `"😀"` and `"Ａ"` change places |
| `"😀".length` is 2 | `len()` is 4, `chars().count()` is 1, `encode_utf16().count()` is 2 |
| `Math.round(-2.5)` is -2 | `round()` is -3 |
| `parseInt("12abc")` is 12 | `parse` is an error |

## Keep the port in proportion

- **Do not rebuild the runtime of the source language.** No hand-written `splitlines`, `int()` or `repr()`. Where Rust differs only on rare input, write the difference into the notes. Write a compatibility function only when the pinned inputs or the user show that such input occurs.
- **Do not grow the API.** Port the public surface of the source, plus the standard traits a Rust caller expects (`Debug`, `Clone`, `Display`, `Error`, `FromStr`, `Default`). No builders or extra iterator types.
- **Keep the algorithm** unless it has a real problem on realistic input; then say so in the notes.
- **Keep the golden inputs as tests of the target** (`tests/`, on the built binary), so that parity holds after the source is gone.
- **Compare in proportion.** A few dozen realistic and edge inputs answer the question.

## Porting notes

Add these parts to the report. Save them as `PORTING.md` beside the Rust code when the user wants them kept.

| Part | Content |
|---|---|
| API map | Each function or type of the source and what it became |
| Test map | Each source test and the Rust test that covers it |
| Deliberate differences | What now behaves differently, and why |
| Preserved quirks | Odd behaviour kept on purpose; the user decides about it |
| Verification | The commands run and their result lines, or that they could not be run |
