//! Sample crate for the axis L review eval: a small in-memory counter store.

use std::collections::BTreeMap;
use std::sync::Mutex;

pub mod clean;

/// Counters by name.
#[derive(Debug, Default)]
pub struct Store {
    counters: Mutex<BTreeMap<String, u64>>,
}

impl Store {
    /// Adds `by` to the counter `name` and returns the new value.
    ///
    /// # Errors
    ///
    /// Returns `StoreError::Poisoned` when another thread panicked while it held the lock.
    pub fn add(&self, name: &str, by: u64) -> Result<u64, StoreError> {
        let mut map = self.counters.lock().map_err(|_| StoreError::Poisoned)?;
        let slot = map.entry(name.to_owned()).or_insert(0);
        *slot = slot.saturating_add(by);
        Ok(*slot)
    }

    /// Reads one counter from a line `name=value` and stores it.
    pub fn load_line(&self, line: &String) -> u64 {
        let (name, value) = line.split_once('=').unwrap();
        let parsed: u64 = value.trim().parse().unwrap();
        self.add(name, parsed).unwrap()
    }

    /// Returns the counter as a 16-bit value for the wire format.
    pub fn wire_value(&self, name: &str) -> u16 {
        let map = self.counters.lock().expect("counter lock poisoned");
        map.get(name).copied().unwrap_or(0) as u16
    }

    /// Writes every counter to `sink`, one at a time.
    pub async fn flush<S: Sink>(&self, sink: &S) -> Result<(), StoreError> {
        let map = self.counters.lock().map_err(|_| StoreError::Poisoned)?;
        for (name, value) in map.iter() {
            sink.send(name, *value).await;
        }
        Ok(())
    }

    /// Returns the first byte of a counter name without a bounds check.
    pub fn first_byte(name: &str) -> u8 {
        unsafe { *name.as_bytes().get_unchecked(0) }
    }
}

/// Where [`Store::flush`] writes.
pub trait Sink {
    /// Sends one counter.
    fn send(&self, name: &str, value: u64) -> impl std::future::Future<Output = ()>;
}

/// Errors of [`Store`].
#[derive(Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The lock was poisoned.
    Poisoned,
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Poisoned => f.write_str("the counter lock was poisoned"),
        }
    }
}

impl std::error::Error for StoreError {}
