//! Sample crate for the axis L review eval: a small in-memory counter store.

use std::collections::BTreeMap;
use std::sync::Mutex;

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
