# Rust for WebAssembly

For a crate built for a `wasm32` target. The behaviour below was run with rustc 1.100.1 on 2026-12-22: `wasm32-unknown-unknown` under Node 22, raw and with `wasm-bindgen` 0.2.130, and `wasm32-wasip1` under the WASI host of Node 22. Lines marked "not run" are general knowledge. There is no rule group for this file: the rules of the other topic files apply, `rust-unsafe.md` most of all at the boundary. A project rule wins.

## Contents

- Before you start
- What the target lacks
- Numbers and strings at the boundary
- Objects, closures and panics with wasm-bindgen
- Raw exports
- Crate shape and size
- Checks

## Before you start

- Find the target in `.cargo/config.toml`, the build scripts or the CI file: `wasm32-unknown-unknown` (browser or embedding host), `wasm32-wasip1` or `-wasip2` (WASI), `wasm32-unknown-emscripten`. They differ in what `std` can do.
- Find the glue (`wasm-bindgen`, `wit-bindgen`, or plain `extern "C"` exports) and the host that runs the module.
- Do not install a target, a runtime or a tool. If the target is missing, say that the target check could not run.

## What the target lacks

The code compiles in every row. It fails when it runs.

| Call | `wasm32-unknown-unknown` | `wasm32-wasip1` |
|---|---|---|
| `Instant::now`, `SystemTime::now`, `thread::sleep` | **traps** | works |
| `thread::spawn` | **traps** | panics (`Unsupported`) |
| `thread::Builder::spawn` | returns `Err` | returns `Err` |
| `fs`, `TcpStream` | return `Err` | files only in the folders the host opened; no TCP |
| `env::var`, `env::args` | `Err`, empty | what the host passes |
| `println!` | prints nothing, no error | works |
| `catch_unwind` | catches nothing: a panic traps | the same |

- On `wasm32-unknown-unknown`, take the time, random bytes and files from the host as parameters or imported functions. A host test does not find a call that traps, so search the code and the dependencies for them.
- `usize` is 32 bit. Convert a 64-bit length with `try_from`.
- `getrandom` (also below `rand` and `uuid`) needs a browser backend switched on, and the way differs between its versions: read the version in `Cargo.lock` (not run).

## Numbers and strings at the boundary

`wasm-bindgen` does not check a JavaScript number against the Rust type. Each of these calls succeeds with a wrong value:

| JavaScript passes | A `u32` parameter gets |
|---|---|
| `2**32 + 1` | `1` |
| `-1` | `4294967295` |
| `1.9` | `1` |
| `undefined` | `0` |

- A value that a user or a server controls comes in as `f64`, is checked (`is_finite`, no fraction, in range), and is then converted. Return `Result<_, JsError>` for bad input: JavaScript gets an `Error` to catch.
- `u64` and `i64` cross as `BigInt`. Passing a plain number throws a `TypeError`. A plain number is exact only up to 2^53.
- A JavaScript string with a lone surrogate arrives with U+FFFD in its place: a round trip can change text.
- Release builds wrap on overflow here as everywhere: `1u32 - 2` gives `4294967295` to the caller.
- Every call and every string costs a copy. Pass one typed array, not one call for each number.

## Objects, closures and panics with wasm-bindgen

- A panic reaches JavaScript as `RuntimeError: unreachable` with no message, unless the project sets a panic hook. The object that panicked stays borrowed: every later call on it throws "recursive use of an object". Create a new one, or reload the module. Do not catch and go on.
- The same error comes when a `&mut self` method calls a JavaScript function that calls back into the same object. Finish the borrow first, then call out.
- A method that takes `self` by value uses the wrapper up. The next call throws "null pointer passed to rust".
- A wrapper is freed by `free()`, by `using` (`Symbol.dispose`), or some time later by the garbage collector. Free large objects explicitly.
- Return a `Closure` to JavaScript or keep it in a struct that lives long enough. `forget()` leaks it: only for a handler that lives as long as the page, with a comment.
- The `wasm-bindgen` crate in `Cargo.lock` and the command-line tool must have the same version.

## Raw exports

- An export is `#[unsafe(no_mangle)] pub extern "C" fn`. Integers, floats and pointers cross, nothing else.
- A `u64` result arrives as a **signed** `BigInt`: the host needs `BigInt.asUintN(64, x)`. A `u32` above 2^31 - 1 arrives negative: `x >>> 0`.
- When the memory grows, every existing JavaScript view of it gets length 0. Create the view again after any call that may allocate, or copy the data out at once.
- Both sides agree who allocates and who frees: export one function for each. Treat every pointer and length from the host as untrusted (`rust-unsafe.md`).

## Crate shape and size

- `crate-type = ["cdylib"]`, plus `"rlib"` when host tests or another crate use the library. Keep the logic outside `#[cfg(target_arch = "wasm32")]` and test it on the host.
- Size settings (`opt-level = "s"` or `"z"`, `lto`, `codegen-units = 1`, `strip`) change the whole project: propose them with the `.wasm` size before and after.
- No blocking wait on the main thread of a browser. Cut long work into steps or move it to a worker (not run).

## Checks

1. `cargo check --offline --target <target>` and `cargo clippy --offline --target <target> -- -D warnings`.
2. `cargo test --offline` on the host, for the logic.
3. Run the module once in the real host or in Node, for the calls in the first table. If that is not possible, say that only compilation was checked.
4. Tests on the target (`wasm-pack test`, `wasm-bindgen-test`) only if the project already has them.
