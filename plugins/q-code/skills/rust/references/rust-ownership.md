# Rust: ownership and borrowing (`RUST-OWN`)

Rule lines are copies of `shared/rules/rust.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples compiled with rustc 1.100.1 (edition 2024), except blocks marked `ignore` or `compile_fail`.

## Contents

`## Rules`: the list. `## When the borrow checker refuses`. `## Examples`: one section for each rule code that has an example.

## Rules

- RUST-OWN-01 [high] A `clone()` is not added only to end a borrow; shorten the borrow, split the value or move it out first.
- RUST-OWN-02 [medium] A parameter takes the borrowed form: `&str`, `&[T]`, `&T`, `Option<&T>`; not `&String`, `&Vec<T>`, `&Box<T>`, `&Option<T>`.
- RUST-OWN-03 [medium] A function that stores or consumes its argument takes it by value; it does not take `&T` and clone inside.
- RUST-OWN-04 [medium] A value is moved out of `&mut` with `mem::take`, `mem::replace` or `Option::take`, not cloned out.
- RUST-OWN-05 [medium] `Rc`, `Arc`, `Box` and `RefCell` stay out of public signatures; a shared service is a cheap `Clone` over an inner `Arc`.
- RUST-OWN-06 [medium] A handle copy is written `Rc::clone(&x)` or `Arc::clone(&x)`, so a cheap copy is told apart from a deep one.
- RUST-OWN-07 [medium] A shared read-only buffer is `Rc<str>` or `Arc<[T]>`, not `Rc<String>` or `Arc<Vec<T>>`.
- RUST-OWN-08 [high] A guard that must live to the end of the scope is bound to a name (`let _guard = …`); `let _ = …` drops it at once.

## When the borrow checker refuses

The error code tells the first thing to try:

| Code | Meaning | First try |
|---|---|---|
| `E0382` | Used after a move | Borrow (`&x`), or return the value; clone only when two owners are needed |
| `E0499`, `E0502` | Two borrows overlap | End the first one earlier; `split_at_mut` or `get_disjoint_mut` for two parts of a slice |
| `E0505` | Moved while borrowed | Finish with the reference first |
| `E0506` | Assigned while borrowed | Use the reference for the last time before the assignment |
| `E0507` | Moved out of a reference | `mem::take`, `Option::take`, `.as_ref()` |
| `E0515`, `E0597`, `E0716` | The value dies before the reference | Return an owned value; bind the temporary with `let` in the outer scope |
| `E0373` | A closure outlives what it borrows | `move`, or `std::thread::scope` |
| `E0277`, "cannot be sent between threads" | A value that is not `Send` lives across an `.await` or moves to a thread | `rust-async.md`; `Arc` for `Rc` |
| `E0106` | A lifetime is missing | Return an owned type before you add a lifetime parameter |
| `E0793` | A reference to a field of a `repr(packed)` struct | Copy the field out (`let v = s.f;`), or `(&raw const s.f).read_unaligned()` |

Then, in this order, before a `clone()`:

1. Give a temporary a name with `let`, or end a borrow early with a block.
2. Split a long expression into named steps, so the failing step shows.
3. Move the field out of `&mut self`: `mem::take` (needs `Default`), `mem::replace`, `Option::take`.
4. Split a large struct: the compiler tracks separate field borrows inside one function, not across method calls.
5. Clone small, read-only data on purpose, and say so in a comment.
6. Last: indices into an owning `Vec`, or `Rc<RefCell<_>>` with `Weak` back-pointers. No self-referential struct.

Shared ownership (`Rc`, `Arc`) and interior mutability (`RefCell`, `Mutex`) are design decisions: they move a check from compile time to run time. A struct owns its data (`String`, `Vec<u8>`) unless a measurement shows the borrow is needed.

## Examples

### RUST-OWN-01, RUST-OWN-04

```rust
#[derive(Default)]
struct Job { name: String, log: Vec<String> }

// Bad: the clone is there only because `job` is borrowed mutably
fn bad(job: &mut Job) -> String {
    let name = job.name.clone();
    job.log.clear();
    name
}

// Good: move the field out; `job.name` is left empty
fn good(job: &mut Job) -> String {
    let name = std::mem::take(&mut job.name);
    job.log.clear();
    name
}
```

### RUST-OWN-02, RUST-OWN-03

```rust
struct User { name: String }

// Bad: callers must own a `Vec` and a `String`; `store` hides a copy
fn bad_join(names: &Vec<String>, sep: &String) -> String { names.join(sep) }
fn bad_store(name: &String) -> User { User { name: name.clone() } }

// Good: slices, arrays and literals are accepted; the caller decides about the copy
fn good_join(names: &[String], sep: &str) -> String { names.join(sep) }
fn good_store(name: String) -> User { User { name } }
```

### RUST-OWN-05

```rust
use std::sync::{Arc, Mutex};

// Bad: every caller must build and name the wrappers
pub fn bad(store: Arc<Mutex<Vec<u8>>>) -> usize { store.lock().expect("lock poisoned").len() }

// Good: the handle hides how the state is shared; `clone()` copies one pointer
#[derive(Clone)]
pub struct Store { inner: Arc<Mutex<Vec<u8>>> }
impl Store {
    pub fn size(&self) -> usize { self.inner.lock().expect("lock poisoned").len() }
}
```

### RUST-OWN-06, RUST-OWN-07

```rust
use std::sync::Arc;

// Bad: `a.clone()` reads like a deep copy; `Arc<String>` costs two allocations
fn bad(a: &Arc<String>) -> Arc<String> { a.clone() }

// Good
fn good(a: &Arc<str>) -> Arc<str> { Arc::clone(a) }
```

### RUST-OWN-08

rustc refuses `let _ = …` for a lock of `std` (`let_underscore_lock`, an error by default). It says nothing for other guards: a `tracing` span, a temporary folder, your own type.

```rust
use std::sync::Mutex;

struct Restore;
impl Drop for Restore { fn drop(&mut self) { /* puts the old setting back */ } }

// Bad: the setting is put back before `work` starts
fn bad(work: fn()) {
    let _ = Restore;
    work();
}

// Good: the guard lives until the end of the function
fn good(lock: &Mutex<()>, total: &mut u64) {
    let _guard = lock.lock().expect("lock poisoned");
    *total += 1;
}
```
