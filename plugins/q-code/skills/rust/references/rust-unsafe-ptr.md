# Rust: raw pointers and invariants (examples for `RUST-UNSAFE`)

Examples for `RUST-UNSAFE-07`, `-08`, `-15`, `-16`, `-17`, `-21`, `-22`, `-25` and `-26`. The rule lines are in `rust-unsafe.md`; FFI is in `rust-ffi.md`. Examples compiled with rustc 1.100.1 (edition 2024). All but `-07`, which has nothing to call, were run with asserts, also under Miri (nightly, Linux).

## Contents

`## What the compiler reports, and what it does not`. `## Examples`: one section for each rule code.

## What the compiler reports, and what it does not

- `-15`: a write through `r as *const T as *mut T` and `transmute::<&T, &mut T>` are errors when written directly (`invalid_reference_casting`, `mutable_transmutes`). The same cast through a variable or a function is not reported.
- `-16`: without the `PhantomData` field the lifetime is unused (`E0392`); with it, dropping the source while the type lives is `E0505`. A `PhantomData<T>` only for drop order is not needed. The `Cursor` below does not support zero-sized `T` such as `()`: its `const` assert stops the build (`E0080`); `cargo check` does not run it.
- `-17`: `clippy::cast_ptr_alignment` reports the cast; rustc alone does not.
- `-21`, `-25`, `-26`: nothing reports a count raised before the write, a `debug_assert!` that an `unsafe` block relies on, or a `union` read of bytes that are not valid for the field. Inside an `unsafe fn` the condition is the caller's duty, and `debug_assert!` is right there.
- `-26`: a `union` with a `String` field outside `ManuallyDrop` is `E0740`.

## Examples

### RUST-UNSAFE-07

```rust
pub struct Handle { raw: *mut u8 }

// Bad: `unsafe impl Send` on a struct with an `Rc` field: two threads then race on the count.
// Good: the claim is written down and can be reviewed
// SAFETY: `raw` belongs to this `Handle` alone, and the C library accepts calls from any thread, one at a time.
unsafe impl Send for Handle {}
```

### RUST-UNSAFE-08

```rust
use std::mem::MaybeUninit;

// Bad: `let r: &u32 = unsafe { std::mem::zeroed() };` is undefined behaviour at once (a reference is never null).
// Good
fn zeros() -> [u32; 4] {
    let mut a = MaybeUninit::<[u32; 4]>::uninit();
    a.write([0; 4]);
    // SAFETY: `write` initialised the whole array on the line above.
    unsafe { a.assume_init() }
}
```

### RUST-UNSAFE-15

```rust
use std::cell::UnsafeCell;

// Bad: `let p = r as *const i32 as *mut i32; unsafe { *p += 1 }` writes through `&i32`.
// Good: the write goes through `UnsafeCell`, which also makes `Slot` `!Sync`.
// (`Cell<i32>` does this without `unsafe`; the example shows what it is built on.)
pub struct Slot { value: UnsafeCell<i32> }

impl Slot {
    pub fn new(v: i32) -> Self { Self { value: UnsafeCell::new(v) } }
    pub fn set(&self, v: i32) {
        // SAFETY: `Slot` is not `Sync`, and no reference to the inside ever leaves this type.
        unsafe { *self.value.get() = v; }
    }
    pub fn get(&self) -> i32 {
        // SAFETY: as in `set`.
        unsafe { *self.value.get() }
    }
}
```

### RUST-UNSAFE-16

```rust
use std::marker::PhantomData;

pub struct Cursor<'a, T> { ptr: *const T, end: *const T, _borrow: PhantomData<&'a T> }

impl<'a, T> Cursor<'a, T> {
    pub fn new(s: &'a [T]) -> Self {
        // `ptr == end` marks the end, which holds only when one step moves the pointer.
        const { assert!(size_of::<T>() != 0) };
        let r = s.as_ptr_range();
        Self { ptr: r.start, end: r.end, _borrow: PhantomData }
    }
}

impl<'a, T> Iterator for Cursor<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        if self.ptr == self.end { return None; }
        // SAFETY: `ptr` is inside the slice borrowed for `'a` and before `end`.
        let item = unsafe { &*self.ptr };
        // SAFETY: `ptr < end`, so one step stays inside the slice or one past its end.
        self.ptr = unsafe { self.ptr.add(1) };
        Some(item)
    }
}
```

### RUST-UNSAFE-17

```rust
// Bad: `unsafe { *(bytes.as_ptr() as *const u32) }` reads through a pointer that may be misaligned.
pub fn read_u32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.first_chunk::<4>()?))
}

pub fn read_u32_raw(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < 4 { return None; }
    // SAFETY: 4 readable bytes (checked); `read_unaligned` has no alignment requirement.
    Some(u32::from_le(unsafe { bytes.as_ptr().cast::<u32>().read_unaligned() }))
}
```

### RUST-UNSAFE-21

```rust
use std::mem::MaybeUninit;

/// Builds `[T; N]` from `make`; if `make` panics, the elements already built are dropped once.
pub fn build<T, const N: usize>(mut make: impl FnMut(usize) -> T) -> [T; N] {
    struct Guard<'a, T> { slots: &'a mut [MaybeUninit<T>], done: usize }
    impl<T> Drop for Guard<'_, T> {
        fn drop(&mut self) {
            for slot in &mut self.slots[..self.done] {
                // SAFETY: the first `done` slots were written and not yet moved out.
                unsafe { slot.assume_init_drop() };
            }
        }
    }
    let mut slots = [const { MaybeUninit::<T>::uninit() }; N];
    let mut guard = Guard { slots: &mut slots, done: 0 };
    for i in 0..N {
        let value = make(i); // may panic: `done` still counts only written slots
        guard.slots[i].write(value);
        guard.done = i + 1; // Bad: raising `done` before the write drops an unwritten slot
    }
    std::mem::forget(guard);
    // SAFETY: all `N` slots are initialised, and the guard will not drop them.
    unsafe { std::mem::transmute_copy::<[MaybeUninit<T>; N], [T; N]>(&slots) }
}
```

### RUST-UNSAFE-22

```rust
use std::ptr::NonNull;

// `Option<NonNull<T>>` has the size of one pointer; `NonNull::new(null)` is `None`
pub struct OwnedBox<T> { ptr: NonNull<T> }

impl<T> OwnedBox<T> {
    pub fn new(value: T) -> Self { Self { ptr: NonNull::from(Box::leak(Box::new(value))) } }
    pub fn get(&self) -> &T {
        // SAFETY: `ptr` comes from `Box::leak` in `new` and is freed only in `drop`.
        unsafe { self.ptr.as_ref() }
    }
}

impl<T> Drop for OwnedBox<T> {
    fn drop(&mut self) {
        // SAFETY: `ptr` came from a `Box`, and this is the only place that frees it.
        drop(unsafe { Box::from_raw(self.ptr.as_ptr()) });
    }
}
```

### RUST-UNSAFE-25

```rust
pub fn at(v: &[u8], i: usize) -> u8 {
    // Bad: `debug_assert!(i < v.len());` is gone in a release build; the read is then out of bounds.
    assert!(i < v.len(), "index {i} out of range for length {}", v.len());
    // SAFETY: `i < v.len()`, checked on the line above in every build.
    unsafe { *v.get_unchecked(i) }
}
```

### RUST-UNSAFE-26

```rust
#[repr(C)]
pub union Bits { pub i: u32, pub f: f32 }

pub fn to_f32(u: Bits) -> f32 {
    // SAFETY: every 32-bit pattern is a valid `f32`; a union read is a transmute.
    unsafe { u.f }
}

#[repr(C)]
pub union Flag { pub byte: u8, pub flag: bool }

pub fn to_bool(u: Flag) -> Option<bool> {
    // SAFETY: every byte is a valid `u8`. Reading `flag` when the byte is 2 would be undefined behaviour.
    match unsafe { u.byte } { 0 => Some(false), 1 => Some(true), _ => None }
}
```
