# Embedded Rust and `no_std`

For a crate that runs on a microcontroller, or a library that must build without `std`. Checked with rustc 1.100.1 on 2026-12-22: targets `thumbv6m`, `thumbv7m` and `thumbv7em`, and a program with `cortex-m`, `cortex-m-rt` and `critical-section` run on an emulated Cortex-M3 (QEMU). No real board, no RISC-V target, no RTIC or Embassy project was used. There is no rule group for this file: the rules of the other topic files apply, `rust-unsafe.md` and `rust-errors.md` most of all. A project rule wins.

## Contents

- Before you start
- Checks
- Crate shape
- Memory and panics
- Hardware
- Interrupts and shared state

## Before you start

- Find the target in `.cargo/config.toml`, the toolchain file, the register and HAL crates, the runtime crate, the framework (RTIC, Embassy, an RTOS binding), the linker script, and whether there is a global allocator.
- Do not change the target, the linker script, the runner or the memory layout without asking. Do not install a target or a tool.

## Checks

The usual commands need changes here:

1. **No `--all-targets` on a bare-metal target.** It also builds the test harness, which needs `std`, and fails with "can't find crate for `test`". Use `cargo check --offline --target <triple>` and `cargo clippy --offline --target <triple> -- -D warnings`.
2. **A host build does not prove `no_std`.** A dependency that uses `std` compiles on the host and fails on the device. Build once for a target that has no `std` (any `thumb*` target installed). If none is installed, say that only the host was checked.
3. A library with a `std` feature: check with the default features, with `--no-default-features`, and with each other feature alone.
4. Logic tests run on the host: `cargo test --offline` in the logic crate. With a default target in `.cargo/config.toml`, add `--target <host triple>`.
5. Flashing, resetting or running on a device writes to real hardware: only when the user asks for it in this conversation.

## Crate shape

- A library has `#![no_std]` at the root and `extern crate alloc;` only if it needs the heap, best behind a feature. With a `std` feature: `#![cfg_attr(not(feature = "std"), no_std)]`.
- A binary also has `#![no_main]`, the entry point of its runtime, and exactly one `#[panic_handler]`. Keep the one the project chose.
- `core` has no `f32::sqrt`, `sin` or `powf`. Use the maths crate that the project has (often `libm`), or ask.
- `core::error::Error` exists from Rust 1.81. Below that, an error type can implement `Error` under the `std` feature only.
- Hardware sits behind traits, `embedded-hal` where the project uses it, so that the logic builds on the host.
- Cargo merges features: one dependency that turns on a `std` feature turns it on for all. Read the features of a new dependency before you propose it, and set `default-features = false`.

## Memory and panics

- No heap by default: arrays, slices and the fixed-capacity collections the project already has.
- The stack is small and an overflow is not caught by default. No large array on the stack, no recursion without a proven bound.
- Formatting text costs code size. Log the way the project does.
- In interrupt handlers and in the steady state, avoid code that can panic: indexing, `unwrap`, division, slice ranges. Use `get` and checked arithmetic.
- `loop {}` fires `clippy::empty_loop` in a `no_std` crate, except inside `#[panic_handler]`: leave that one. Elsewhere put a wait in it (`wfi`, or `core::hint::spin_loop()`).

## Hardware

- Reach registers through the register crate or the HAL. Raw access uses `read_volatile` and `write_volatile` on a raw pointer (`&raw mut`, or `addr_of_mut!` below 1.82). Never make a reference to register memory.
- Peripherals are taken once: the second `Peripherals::take()` returns `None`. A driver owns its pins and its peripheral. No `steal()` without a `// SAFETY:` comment.
- A register that an interrupt handler also writes is changed inside a critical section.
- Every wait on hardware has a timeout.
- A DMA buffer lives until the transfer has ended and is not touched before. Use the transfer types of the HAL. `mem::forget` on a transfer is safe code and still leaves the DMA writing to memory that is reused.

## Interrupts and shared state

- No `static mut`: a reference to one is an error in edition 2024. Use an atomic for one word, a mutex on a critical section for the rest, or the shared resources of the framework.
- `thumbv6m` (Cortex-M0, M0+) has `load` and `store` on atomics only: `fetch_add` and `compare_exchange` do not exist there and do not compile. `thumbv7m` has them up to 32 bit; no `thumb*` target checked here has `AtomicU64`.
- `load` then `store` is not an atomic update. If an interrupt also writes the value, use a critical section.
- A critical section and a handler are short and bounded: no waiting, no formatting, no loop over data of unknown length. The handler clears its flag and hands the work on.
- Before sleep, check the wake-up condition with interrupts masked, or the wake-up can be missed.
- In Embassy, a task never blocks: delays come from the framework's timer.

A counter and one shared value, compiled for `thumbv7m-none-eabi` and run in QEMU:

```rust,ignore
static TICKS: AtomicU32 = AtomicU32::new(0);
static LAST: Mutex<RefCell<Option<u32>>> = Mutex::new(RefCell::new(None)); // critical_section::Mutex

#[exception]
fn SysTick() {
    // Relaxed is enough: one word, and no other data depends on it
    let n = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    critical_section::with(|cs| LAST.borrow(cs).replace(Some(n)));
}
```
