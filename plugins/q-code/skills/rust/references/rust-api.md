# Rust: types and API shape (`RUST-API`)

Rule lines are copies of `shared/rules/rust.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples compiled with rustc 1.100.1 (edition 2024), except blocks marked `ignore` or `compile_fail`.

Library code (anything with users outside the crate) follows these rules strictly. Application code stays simple: concrete types, `&str` or `String`, no generality that nobody asked for. Naming, import style and module layout are not rules here: `rustfmt` and clippy cover them, and `guides/rust-api-guidelines.md` lists the conventions.

## Contents

`## Rules`: the list. `## A published API`. `## Constructors`. `## Examples`: one section for each rule code that has an example.

## Rules

- RUST-API-01 [medium] A public or shared function has no `bool` parameter; it takes a two-variant enum or is split into two functions.
- RUST-API-02 [medium] A state that is one of several cases is an enum, not a set of `bool` fields.
- RUST-API-03 [medium] A public enum or public-field struct that may grow is `#[non_exhaustive]`.
- RUST-API-04 [medium] Every public type implements `Debug`; a type that holds a secret writes `Debug` by hand and hides the secret.
- RUST-API-05 [medium] An item is `pub` only when the crate exports it; otherwise it is private or `pub(crate)`.
- RUST-API-06 [medium] No glob import and no glob re-export, except `use super::*` in tests and a framework prelude.
- RUST-API-07 [high] A hand-written `Ord` has `PartialEq`, `PartialOrd` and `Hash` that compare the same fields.
- RUST-API-08 [medium] A conversion is implemented as `From` or `TryFrom`, never as `Into` or `TryInto`.
- RUST-API-09 [high] A newtype with an invariant is built only by a fallible constructor (`TryFrom`, `FromStr`, `try_new`); it has no `From` of the raw type.
- RUST-API-10 [medium] Absence is `Option`, not a sentinel such as `-1` or `""`; a field that is valid in one state only lives in that enum variant.
- RUST-API-11 [medium] `Deref` is implemented only for smart pointers and owning collections, never to imitate inheritance.
- RUST-API-12 [medium] A trait that downstream crates must not implement is sealed with a private supertrait, and its docs say so.
- RUST-API-13 [medium, beta] A type of another crate appears in a public signature only when this crate re-exports it.
- RUST-API-14 [medium] A type with `len()` also has `is_empty()`.
- RUST-API-15 [medium] A method that returns `Self` or a new value and has no side effect is `#[must_use]`, and so is a guard type.

Clippy reports `RUST-API-01` only with the pedantic lint `clippy::fn_params_excessive_bools` on and `max-fn-params-bools = 0` in `clippy.toml` (both in `assets/`); the lint alone starts at four `bool` parameters. `RUST-API-03`, `-04`, `-05` matter for libraries; in a binary the lints are quiet or can be dropped.

## A published API

These break code that compiled before, so they need a new major version (or `0.x`), and the user's agreement:

- a new variant of an enum, or a new public field of a struct, without `#[non_exhaustive]`; adding `#[non_exhaustive]` itself;
- a new trait method without a default; a new bound on a type parameter;
- a type that stops being `Send`, `Sync`, `Copy`, `Clone` or unwinding-safe, also through a private field;
- a higher `rust-version`, a removed or renamed feature, a public type from a dependency whose major version changes.

Without that agreement, add a new name beside the old one. A new method with a default that keeps the old behaviour is quiet: say in the report who must act to get the new behaviour. To prove it, build a small crate that uses the old API against the new code.

## Constructors

No option: `new`. An invariant: `try_new` or `TryFrom`. Every field has a default: `Default`. From about four options: a builder whose `build()` returns `Result` when it checks something. A method that returns a changed `Self` and a guard type are `#[must_use]`.

## Examples

### RUST-API-01

```rust
// Bad: `bad(true)` says nothing at the call site and cannot grow a third mode
pub fn bad(full: bool) -> &'static str { if full { "full" } else { "summary" } }

// Good
pub enum Verbosity { Summary, Full }
pub fn good(v: Verbosity) -> &'static str {
    match v { Verbosity::Summary => "summary", Verbosity::Full => "full" }
}
```

### RUST-API-02, RUST-API-10

```rust
use std::time::Duration;

// Bad: `connected` and `failed` can both be true; `retry_after_ms` uses -1 for "none"
pub struct Bad { pub connected: bool, pub failed: bool, pub retry_after_ms: i64 }

// Good: one state at a time; the delay exists only in the state that has one
pub enum Link { Idle, Connected, Failed { retry_after: Option<Duration> } }
```

### RUST-API-07

```rust
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

// Bad: the derived `PartialEq` compares `note` too; the hand-written `Ord` does not.
// `BTreeMap`, `sort` and `dedup` then misbehave.
#[derive(PartialEq, Eq, PartialOrd)]
pub struct Bad { id: u32, note: String }
impl Ord for Bad { fn cmp(&self, o: &Self) -> Ordering { self.id.cmp(&o.id) } }

// Good: all four agree on `id`; the docs say that `note` is ignored
pub struct Good { id: u32, note: String }
impl PartialEq for Good { fn eq(&self, o: &Self) -> bool { self.id == o.id } }
impl Eq for Good {}
impl PartialOrd for Good { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Good { fn cmp(&self, o: &Self) -> Ordering { self.id.cmp(&o.id) } }
impl Hash for Good { fn hash<H: Hasher>(&self, h: &mut H) { self.id.hash(h); } }
```

### RUST-API-08, RUST-API-09

```rust
pub struct Month(u8);
#[derive(Debug)]
pub struct MonthOutOfRange(pub u8);

// Bad: `impl From<u8> for Month` would build month 13.
// Bad: `impl Into<u8> for Month` gives callers no `u8::from(month)`.

// Good: the only way in checks the invariant; `Into` comes for free from `From`
impl TryFrom<u8> for Month {
    type Error = MonthOutOfRange;
    fn try_from(n: u8) -> Result<Self, Self::Error> {
        if (1..=12).contains(&n) { Ok(Month(n)) } else { Err(MonthOutOfRange(n)) }
    }
}
impl From<Month> for u8 { fn from(m: Month) -> u8 { m.0 } }
```

### RUST-API-11

```rust
pub struct Base { pub id: u32 }

// Bad: `impl Deref for Child { type Target = Base; … }` to "inherit" the methods of `Base`.
// Good: hold the part and forward what callers need
pub struct Child { base: Base }
impl Child {
    pub fn id(&self) -> u32 { self.base.id }
}
```

### RUST-API-12

```rust
mod private { pub trait Sealed {} }

/// A supported output format. This trait is sealed: other crates cannot implement it.
pub trait Format: private::Sealed { fn ext(&self) -> &'static str; }

pub struct Json;
impl private::Sealed for Json {}
impl Format for Json { fn ext(&self) -> &'static str { "json" } }
```
