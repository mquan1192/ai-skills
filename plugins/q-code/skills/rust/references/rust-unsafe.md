# Rust: unsafe and FFI (`RUST-UNSAFE`)

Rule lines are copies of `shared/rules/rust.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples compiled with rustc 1.100.1 (edition 2024), except blocks marked `ignore` or `compile_fail`; the functions that can be called were run under Miri.

**No new `unsafe` without the user's agreement** (working rule of the `rust` skill). Reasons that can justify it: an abstraction that safe code cannot express, a measured speed need, FFI or a platform call. Look in `std` and in crates the project already has first: they hold the reviewed `unsafe`.

## Contents

`## Rules`: the list. `## Examples`: `RUST-UNSAFE-01` to `-06`. The other examples: `rust-unsafe-ptr.md` (raw pointers, invariants) and `rust-ffi.md` (FFI).

## Rules

- RUST-UNSAFE-01 [high] Every `unsafe` block and `unsafe impl` has a `// SAFETY:` comment directly above it that says why the invariants hold.
- RUST-UNSAFE-02 [high] Every `unsafe fn` has a `# Safety` doc section that lists what the caller must uphold.
- RUST-UNSAFE-03 [high] Inside an `unsafe fn` each unsafe operation sits in its own `unsafe` block.
- RUST-UNSAFE-04 [critical] No sequence of safe calls can cause undefined behaviour; `unsafe` stays in the smallest module that upholds its invariant.
- RUST-UNSAFE-05 [medium] A function is `unsafe` only when misuse can cause undefined behaviour, not because it is dangerous.
- RUST-UNSAFE-06 [critical] No `transmute` to turn an integer into an enum or to change a lifetime.
- RUST-UNSAFE-07 [critical] `unsafe impl Send` or `Sync` states the invariant that makes it true; it is never added to silence the compiler.
- RUST-UNSAFE-08 [critical] Uninitialised memory goes through `MaybeUninit<T>`; never `mem::uninitialized()`, and no `mem::zeroed()` for a type with invalid bit patterns.
- RUST-UNSAFE-09 [high] FFI: shared structs are `#[repr(C)]`, strings are `CStr` / `CString`, pointers are checked for null, and memory is freed on the side that allocated it.
- RUST-UNSAFE-10 [high] A panic does not cross an `extern "C"` boundary: it is caught there and turned into an error value.
- RUST-UNSAFE-11 [medium, beta] Code with `unsafe` has tests with hostile inputs, and runs under Miri where Miri is installed.
- RUST-UNSAFE-12 [high] In edition 2024 an `extern` block is `unsafe extern`, and `no_mangle`, `export_name` and `link_section` are written `#[unsafe(…)]`.
- RUST-UNSAFE-13 [high] No `static mut`: shared state is an atomic, a `Mutex`, a `OnceLock` or a `LazyLock`.
- RUST-UNSAFE-14 [high] `std::env::set_var` and `remove_var` run only before a second thread exists.
- RUST-UNSAFE-15 [critical] No `&mut T` and no write comes from a `&T` by cast or `transmute`; shared mutation goes through `UnsafeCell` or a type built on it.
- RUST-UNSAFE-16 [high, beta] A type that keeps a raw pointer into borrowed data has a `PhantomData<&'a T>` field, so the borrow checker ties it to the source.
- RUST-UNSAFE-17 [high] Bytes become a wider value through `from_le_bytes` and its kin or `read_unaligned`, never through a `*const u8` cast to a more aligned pointer.
- RUST-UNSAFE-18 [high] An `extern "C"` signature and a `repr(C)` struct hold only FFI-safe types; the `improper_ctypes` lints are never silenced.
- RUST-UNSAFE-19 [high, beta] A closure goes to C as an `extern "C"` trampoline and a `user_data` pointer to the boxed closure; the box is freed after the callback is unregistered.
- RUST-UNSAFE-20 [high, beta] A type that owns a foreign resource frees it in `Drop` and is not `Clone`; a handle that depends on another borrows it, so the parent cannot go first.
- RUST-UNSAFE-21 [high, beta] Code that breaks an invariant for a moment restores it if caller code panics in between: bookkeeping changes after the write, or a drop guard cleans up.
- RUST-UNSAFE-22 [high, beta] A pointer field that is never null is `NonNull<T>`; one that may be absent is `Option<NonNull<T>>`, which has the size of one pointer.
- RUST-UNSAFE-23 [medium, beta] A struct shared with C has `const` assertions on its size, alignment and field offsets (`offset_of!`), taken from the C header.
- RUST-UNSAFE-24 [medium, beta] Each kind of foreign handle is its own opaque type, not `*mut c_void`, so one handle cannot be passed where another is expected.
- RUST-UNSAFE-25 [medium, beta] In a safe function, a check that an `unsafe` block relies on is an `if` or `assert!`, never `debug_assert!`: a release build removes it.
- RUST-UNSAFE-26 [medium, beta] A `union` field is read only when the bytes are a valid value of its type; a field with a destructor sits in `ManuallyDrop`.
- RUST-UNSAFE-27 [medium, beta] A handle that must stay on the thread that created it has a `PhantomData<*const ()>` field, which makes it `!Send` and `!Sync`.

Review any `unsafe` for: aliasing, lifetimes, alignment, uninitialised memory, `Send` / `Sync` claims. For FFI, generate bindings in a `-sys` crate if the project has that layout, and keep the logic in safe code.

- A panic that reaches an `extern "C"` boundary aborts the process. With `panic = "abort"`, `catch_unwind` catches nothing: keep the body free of panics.
- `CString::new(s)?.as_ptr()` on a temporary dangles, and no lint reports the `?` form (`dangling_pointers_from_temporaries` sees `.unwrap().as_ptr()` only). Bind the `CString` first.
- `std::env::set_var` is sound only while no other thread runs (Windows excepted). A safe public function that calls it is unsound, with or without an `unsafe` block.
- Assume that every generic `T` can have a destructor, no size, padding, or a `Drop` or closure that panics in the middle. Test `String`, `()`, a type that counts its drops, and a panic.
- A safe function that is undefined behaviour for some `T` is not repaired by a doc comment. Bound `T`, make the function `unsafe`, or replace it, and say which callers break.
- Miri (`cargo +nightly miri test`) needs a nightly toolchain and does not run foreign code. A clean run covers the paths that the tests take, and no more.

## Examples

### RUST-UNSAFE-01, RUST-UNSAFE-02, RUST-UNSAFE-03

```rust
/// Reads the value behind `p`.
///
/// # Safety
/// `p` is non-null and aligned, and points to an initialised `u32` that nobody writes during the call.
pub unsafe fn read(p: *const u32) -> u32 {
    // SAFETY: the caller upholds the contract above.
    unsafe { *p }
}

pub fn first(v: &[u32]) -> Option<u32> {
    if v.is_empty() { return None; }
    // SAFETY: `v` is not empty, so its pointer is valid for one aligned, initialised `u32`.
    Some(unsafe { read(v.as_ptr()) })
}
```

### RUST-UNSAFE-04

```rust
pub struct Buf { data: Vec<u8>, len: usize }

impl Buf {
    // Bad: `pub fn set_len(&mut self, len: usize) { self.len = len; }`
    // A safe call could then make `last` read out of bounds: the type would be unsound.

    // Good: the only writer of `len` checks the invariant `len <= data.len()`
    pub fn set_len(&mut self, len: usize) -> bool {
        let ok = len <= self.data.len();
        if ok { self.len = len; }
        ok
    }

    pub fn last(&self) -> Option<u8> {
        if self.len == 0 { return None; }
        // SAFETY: `len <= data.len()`: `len` is private and `set_len` checks every write.
        Some(unsafe { *self.data.get_unchecked(self.len - 1) })
    }
}
```

### RUST-UNSAFE-06

```rust
#[repr(u8)]
#[derive(Clone, Copy, Debug)]
pub enum Mode { Off = 0, On = 1 }

// Bad: `unsafe { std::mem::transmute::<u8, Mode>(b) }` is undefined behaviour for any byte but 0 and 1.
// Good
impl TryFrom<u8> for Mode {
    type Error = u8;
    fn try_from(b: u8) -> Result<Self, u8> {
        match b { 0 => Ok(Mode::Off), 1 => Ok(Mode::On), other => Err(other) }
    }
}
```
