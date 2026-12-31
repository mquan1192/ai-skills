//! Shared helpers with Python-exact behaviour.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, clippy::todo)]

pub mod args;
pub mod config;
pub mod csv;
pub mod diff;
pub mod enc;
pub mod err;
pub mod exit;
pub mod findings;
pub mod fs;
pub mod glob;
pub mod hash;
pub mod html;
pub mod i18n;
pub mod kbcfg;
pub mod lock;
pub mod num;
pub mod office;
pub mod out;
pub mod proc;
pub mod pyjson;
pub mod pyscan;
pub mod rand;
pub mod re;
pub mod text;
pub mod time;
pub mod totals;
pub mod verdict;
pub mod xml;
pub mod zipx;
mod html_tables;
mod text_tables;

/// The one version string (Python: `aiskills.__init__.VERSION`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
