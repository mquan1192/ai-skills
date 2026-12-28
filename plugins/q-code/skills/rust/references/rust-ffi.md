# Rust: FFI (examples for `RUST-UNSAFE`)

Examples for `RUST-UNSAFE-09`, `-10`, `-12`, `-18`, `-19`, `-20`, `-23`, `-24` and `-27`. The rule lines are in `rust-unsafe.md`; raw pointers are in `rust-unsafe-ptr.md`. Examples compiled with rustc 1.100.1 (edition 2024), except blocks marked `compile_fail`. `-09` and `-18` to `-20` were run under Miri (nightly, Linux) with the C side written in Rust; only the call to the C function `abs` in `-09` was left out, because Miri cannot run it. `-18` to `-20` were also linked against C code built with gcc and run, also under AddressSanitizer.

## Contents

`## What the compiler reports, and what it does not`. `## Examples`: one section for each rule code.

## What the compiler reports, and what it does not

- `-18`: `improper_ctypes` and `improper_ctypes_definitions` only warn. They accept `Option<NonNull<T>>`, `Option<&T>`, `Option<extern "C" fn>`, `Option<NonZeroU32>`, `bool`, a `repr(transparent)` struct and a `repr(u8)` enum. They refuse `Result`, `String`, `Vec`, `&str`, a tuple, `*const dyn Trait`, `Option<*mut T>` and a struct without `repr(C)`. A failure is an integer code; the value goes out through a pointer.
- `-19`: a pointer to a closure on the stack, registered as `user_data`, compiles and dangles once the function returns.
- `-20`: `Copy` on a type with `Drop` is `E0184`. `#[derive(Clone)]` on it compiles and frees the resource twice; nothing reports it.
- `-24`: a handle of the wrong opaque type is `E0308`; with `*mut c_void` the same call compiles.
- `-27`: sending the handle to another thread is `E0277`. A test of this must use the whole value in the closure (`h.id()`): a closure that reads one field captures only that field.

## Examples

### RUST-UNSAFE-09, RUST-UNSAFE-10, RUST-UNSAFE-12

```rust
use std::ffi::{c_char, c_int, CStr};

#[repr(C)]
pub struct Point { pub x: c_int, pub y: c_int }

// edition 2024 form; accepted from Rust 1.82 in older editions too
unsafe extern "C" {
    pub safe fn abs(x: c_int) -> c_int;
}

/// Returns the length of `name` in bytes, or -1 for a null pointer, invalid UTF-8 or an internal panic.
///
/// # Safety
/// `name` is null, or points to a NUL-terminated string that stays valid during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn qk_name_len(name: *const c_char) -> c_int {
    if name.is_null() { return -1; }
    let result = std::panic::catch_unwind(|| {
        // SAFETY: not null (checked above); the caller guarantees NUL termination and validity.
        let text = unsafe { CStr::from_ptr(name) };
        text.to_str().ok().and_then(|s| c_int::try_from(s.len()).ok())
    });
    match result { Ok(Some(n)) => n, _ => -1 }
}
```

A buffer that C allocated is freed by the C function made for it, from a wrapper type's `Drop`; a `Box` or `CString` handed to C comes back to Rust to be freed.

### RUST-UNSAFE-18

```rust
#![deny(improper_ctypes, improper_ctypes_definitions)]
use std::ffi::c_int;

#[repr(C)]
pub struct Size { pub w: c_int, pub h: c_int }

// Bad: `extern "C" fn size_of_item(id: c_int) -> Result<Size, String>` is refused by the lint above.
/// Writes the size of item `id` through `out`; returns 0, or -1 for a null `out` or an unknown `id`.
///
/// # Safety
/// `out` is null or valid for one write.
pub unsafe extern "C" fn size_of_item(id: c_int, out: *mut Size) -> c_int {
    if out.is_null() || id != 1 { return -1; }
    // SAFETY: not null (checked); the caller guarantees it is valid for a write.
    unsafe { out.write(Size { w: 4, h: 3 }) };
    0
}
```

### RUST-UNSAFE-19

```rust
use std::ffi::{c_int, c_void};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub type Callback = unsafe extern "C" fn(value: c_int, user_data: *mut c_void) -> c_int;

unsafe extern "C" {
    fn lib_register(cb: Callback, user_data: *mut c_void);
    fn lib_unregister();
}

unsafe extern "C" fn trampoline<F: FnMut(c_int) -> c_int>(value: c_int, user_data: *mut c_void) -> c_int {
    // SAFETY: `user_data` is the `Box<F>` of `Registration::new`, alive until `lib_unregister`;
    // the library calls back from one thread, one call at a time.
    let closure = unsafe { &mut *user_data.cast::<F>() };
    catch_unwind(AssertUnwindSafe(|| closure(value))).unwrap_or(-1)
}

pub struct Registration<F> { data: *mut F }

impl<F: FnMut(c_int) -> c_int + 'static> Registration<F> {
    pub fn new(closure: F) -> Self {
        let data = Box::into_raw(Box::new(closure));
        // SAFETY: `trampoline::<F>` and `data` have the same `F`; `data` lives until `drop`.
        unsafe { lib_register(trampoline::<F>, data.cast()) };
        Self { data }
    }
}

impl<F> Drop for Registration<F> {
    fn drop(&mut self) {
        // SAFETY: after this call the library no longer holds `data`.
        unsafe { lib_unregister() };
        // SAFETY: `data` came from `Box::into_raw` and is freed only here.
        drop(unsafe { Box::from_raw(self.data) });
    }
}
```

### RUST-UNSAFE-20

```rust
use std::marker::{PhantomData, PhantomPinned};
use std::ptr::NonNull;

#[repr(C)]
pub struct RawDb { _data: [u8; 0], _marker: PhantomData<(*mut u8, PhantomPinned)> }
#[repr(C)]
pub struct RawStmt { _data: [u8; 0], _marker: PhantomData<(*mut u8, PhantomPinned)> }

unsafe extern "C" {
    fn db_open() -> *mut RawDb;
    fn db_close(db: *mut RawDb);
    fn db_prepare(db: *mut RawDb) -> *mut RawStmt;
    fn stmt_close(stmt: *mut RawStmt);
}

/// Owns the connection: not `Clone`, closed once in `Drop`.
pub struct Db { raw: NonNull<RawDb> }
/// Borrows its `Db`, so the `Db` cannot be dropped first.
pub struct Stmt<'db> { raw: NonNull<RawStmt>, _db: PhantomData<&'db Db> }

impl Db {
    pub fn open() -> Option<Self> {
        // SAFETY: `db_open` has no precondition; null means failure.
        NonNull::new(unsafe { db_open() }).map(|raw| Self { raw })
    }
    pub fn prepare(&self) -> Option<Stmt<'_>> {
        // SAFETY: `raw` is an open connection until `drop`.
        NonNull::new(unsafe { db_prepare(self.raw.as_ptr()) }).map(|raw| Stmt { raw, _db: PhantomData })
    }
}

impl Drop for Db {
    fn drop(&mut self) {
        // SAFETY: `raw` came from `db_open` and is closed only here.
        unsafe { db_close(self.raw.as_ptr()) }
    }
}

impl Drop for Stmt<'_> {
    fn drop(&mut self) {
        // SAFETY: `raw` came from `db_prepare` and is closed only here.
        unsafe { stmt_close(self.raw.as_ptr()) }
    }
}
```

### RUST-UNSAFE-23

```rust
use std::mem::offset_of;

#[repr(C)]
pub struct Header { pub tag: u8, pub len: u32, pub kind: u8 }

// the numbers come from the C header; a field added on one side only stops the build
const _: () = {
    assert!(size_of::<Header>() == 12);
    assert!(align_of::<Header>() == 4);
    assert!(offset_of!(Header, len) == 4);
    assert!(offset_of!(Header, kind) == 8);
};
```

### RUST-UNSAFE-24

One opaque type for each kind of handle, as `RawDb` and `RawStmt` in the example of `RUST-UNSAFE-20`: the type holds no data, code outside its module cannot build one, and the marker makes it `!Send`, `!Sync` and `!Unpin`.

```rust,compile_fail
#[repr(C)] pub struct RawDb { _data: [u8; 0] }
#[repr(C)] pub struct RawStmt { _data: [u8; 0] }
unsafe extern "C" {
    fn db_open() -> *mut RawDb;
    fn stmt_close(stmt: *mut RawStmt);
}
pub fn bad() { unsafe { stmt_close(db_open()) } } // E0308: expected `*mut RawStmt`, found `*mut RawDb`
```

### RUST-UNSAFE-27

```rust,compile_fail
use std::marker::PhantomData;

pub struct UiHandle { id: u32, _not_send: PhantomData<*const ()> }
impl UiHandle { pub fn id(&self) -> u32 { self.id } }

pub fn bad(h: UiHandle) -> u32 {
    std::thread::spawn(move || h.id()).join().unwrap_or(0) // E0277: `*const ()` cannot be sent between threads
}
```
