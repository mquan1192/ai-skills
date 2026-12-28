# Rust: async and concurrency (`RUST-ASYNC`)

Rule lines are copies of `shared/rules/rust.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples compiled with rustc 1.100.1 (edition 2024), except blocks marked `ignore` or `compile_fail`; the two that use a runtime with tokio 1.55.

Prefer message passing to shared state. `RUST-ASYNC-01` names the `std::sync` and `parking_lot` guards only: an async-aware lock (for example `tokio::sync::Mutex`) may be held across `.await` when the design needs it.

## Contents

`## Rules`: the list. `## What goes wrong most`. `## Examples`: one section for each rule code that has an example.

## Rules

- RUST-ASYNC-01 [high] A guard of a `std::sync` or `parking_lot` lock is not held across `.await`.
- RUST-ASYNC-02 [high] A `RefCell` borrow or an `Rc` is not held across `.await` in a future that must be `Send`.
- RUST-ASYNC-03 [high, beta] No blocking call runs on an async worker thread: long CPU work, `std::fs` and other blocking I/O, `std::thread::sleep`, a blocking lock or channel receive.
- RUST-ASYNC-04 [high, beta] A future in a `select!` branch is cancellation-safe, or the code keeps the future and polls it again so that no data is lost.
- RUST-ASYNC-05 [high] A channel between tasks or threads is bounded, so a slow receiver slows the sender instead of growing memory.
- RUST-ASYNC-06 [medium] A public type and the futures it returns are `Send`; a compile-time assertion pins this.
- RUST-ASYNC-07 [high] No callback or caller-supplied closure runs while a lock is held.
- RUST-ASYNC-08 [high] Values that must change together sit under one lock, and the lock is held for a few lines only.
- RUST-ASYNC-09 [high] An atomic `Ordering` weaker than `SeqCst` has a comment that says why it is enough.
- RUST-ASYNC-10 [medium] A thread that borrows stack data runs in `std::thread::scope`; no `'static` workaround through extra `Arc` or `unsafe`.
- RUST-ASYNC-11 [medium, beta] Library code does not spawn raw threads or assume a runtime; the caller passes the executor or the spawn function.
- RUST-ASYNC-12 [high, beta] A spawned task has an owner that awaits or aborts it and handles its error or panic; dropping the handle leaves the task running, and nobody sees it fail.
- RUST-ASYNC-13 [medium, beta] An await on something outside the process (network, child process, peer) has a timeout or a cancellation path.
- RUST-ASYNC-14 [high, beta] Code that holds two locks takes them in one fixed, documented order on every path.

## What goes wrong most

- **Cancellation is a drop at any `.await`**: `select!`, a timeout and an aborted task all do it. Read each function that can be cancelled and ask at every `.await` what is lost if it ends there. `read_exact`, `write_all` and your own multi-step reads are not cancellation-safe; keep the bytes read so far outside the future.
- **End a guard with a block, not with `drop(guard)`.** Once the guard was used, `drop` before the `.await` still leaves the future not `Send`; a block works.
- **Acknowledge after the effect.** A reply that says "stored" is sent when the data is stored, not when it is queued: a runtime that shuts down drops what is still in the queue. When the write failed, no such reply goes out; a line in the log is not enough.
- **Shutdown is part of the job**: stop the intake, let the queue drain, flush, then join. A bounded queue between two tasks that wait for each other can deadlock at shutdown.
- **Bound the work too**: `spawn_blocking` queues without a limit. Put a semaphore in front of it when a client decides how much arrives. Cap a length prefix before you allocate for it.
- In a public trait write `fn f(&self) -> impl Future<Output = T> + Send`: with `async fn` a caller cannot ask for `Send`.
- **Two locks, one order** (`RUST-ASYNC-14`): sort by something stable such as an index; no lint reports a wrong order. A `for x in rx` loop ends only when every `Sender` is gone: drop the original after cloning one for each worker.

## Examples

### RUST-ASYNC-01

```rust
use std::sync::Mutex;
async fn send(_n: usize) {}

// Bad: the guard lives across the await; a task on the same thread that needs `m` never gets it
async fn bad(m: &Mutex<Vec<u8>>) {
    let guard = m.lock().expect("lock poisoned");
    send(guard.len()).await;
}

// Good: copy what is needed, let the guard go, then await
async fn good(m: &Mutex<Vec<u8>>) {
    let n = m.lock().expect("lock poisoned").len();
    send(n).await;
}
```

### RUST-ASYNC-03 (tokio)

Where the work goes depends on what the project already has: the runtime's blocking pool, a thread pool, or one dedicated thread with a channel. A long loop made of short steps may instead yield to the runtime between steps.

```rust,ignore
// Bad: the hash blocks the worker thread and every task that waits on it
async fn bad(data: Vec<u8>) -> u64 { slow_hash(&data) }

// Good (the project already uses tokio)
async fn good(data: Vec<u8>) -> u64 {
    tokio::task::spawn_blocking(move || slow_hash(&data)).await.expect("hash task panicked")
}
```

### RUST-ASYNC-04 (tokio)

```rust,ignore
// Bad: when the timer wins, `read_frame` is dropped half-way; bytes it already took are lost
loop {
    tokio::select! {
        frame = read_frame(&mut sock) => handle(frame),
        _ = tick.tick() => flush(),
    }
}

// Good: the future is created once and survives the timer branch
let mut frame = std::pin::pin!(read_frame(&mut sock));
loop {
    tokio::select! {
        f = &mut frame => { handle(f); break }
        _ = tick.tick() => flush(),
    }
}
```

The Good form reads one frame. For the next one, create and pin a new future after `handle`. For a connection that lives long, one task that only reads and sends frames over a channel is simpler: `recv()` on a tokio channel is cancellation-safe.

### RUST-ASYNC-05

```rust
use std::sync::mpsc;

// Bad: a slow receiver lets the queue grow without limit
fn bad() -> (mpsc::Sender<Vec<u8>>, mpsc::Receiver<Vec<u8>>) { mpsc::channel() }

// Good: `send` waits once 64 items are queued
fn good() -> (mpsc::SyncSender<Vec<u8>>, mpsc::Receiver<Vec<u8>>) { mpsc::sync_channel(64) }
```

### RUST-ASYNC-06

```rust
pub struct Client { pub name: String }

// fails to compile the day someone adds an `Rc` field
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<Client>();
};
```

### RUST-ASYNC-07, RUST-ASYNC-08

```rust
use std::sync::Mutex;

// Bad: two locks for one invariant; a reader can see `count` updated and `sum` not
pub struct BadStats { count: Mutex<u64>, sum: Mutex<u64> }

// Good: one lock for the values that change together
struct Totals { count: u64, sum: u64 }
pub struct Stats { totals: Mutex<Totals>, subscribers: Mutex<Vec<fn(u64)>> }

impl Stats {
    // Bad: a subscriber that calls back into `Stats` waits for a lock this thread holds
    pub fn bad_notify(&self, v: u64) {
        for f in self.subscribers.lock().expect("lock poisoned").iter() { f(v); }
    }

    // Good: copy the list, release the lock, then call
    pub fn notify(&self, v: u64) {
        let subscribers = self.subscribers.lock().expect("lock poisoned").clone();
        for f in subscribers { f(v); }
    }

    pub fn add(&self, v: u64) {
        let mut t = self.totals.lock().expect("lock poisoned");
        t.count += 1;
        t.sum += v;
    }
}
```

### RUST-ASYNC-09

```rust
use std::sync::atomic::{AtomicU64, Ordering};

static HITS: AtomicU64 = AtomicU64::new(0);

fn hit() {
    // Relaxed is enough: a statistics counter; no other memory access depends on its value.
    HITS.fetch_add(1, Ordering::Relaxed);
}
```

### RUST-ASYNC-10

```rust
// Both threads borrow `data`; the scope joins the worker before it returns
fn sum(data: &[u64]) -> u64 {
    let (a, b) = data.split_at(data.len() / 2);
    std::thread::scope(|s| {
        let left = s.spawn(|| a.iter().sum::<u64>());
        let right: u64 = b.iter().sum();
        left.join().expect("worker panicked") + right
    })
}
```
