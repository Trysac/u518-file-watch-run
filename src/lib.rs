// The README is the crate documentation, so its usage example runs as a doc test.
#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

pub mod cli;
pub mod debounce;
pub mod error;
pub mod rules;
pub mod runner;
pub mod watcher;

pub use debounce::{Batch, Debouncer, EventKind};
pub use error::WatchError;
pub use rules::Rules;
pub use runner::{ENV_PATHS, OnBusy, RunReport, Runner};
pub use watcher::Watcher;
