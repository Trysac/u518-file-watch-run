//! A pure debouncing state machine: time is always passed in, never read.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::error::WatchError;

/// What happened to a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// The path was created.
    Create,
    /// The path was modified.
    Modify,
    /// The path was removed.
    Remove,
}

/// A group of changed paths, each once, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    /// Changed paths, sorted and unique.
    pub paths: Vec<String>,
}

impl Batch {
    /// The paths joined by newlines, as given to the command.
    #[must_use]
    pub fn joined(&self) -> String {
        self.paths.join("\n")
    }
}

#[derive(Debug, Clone, Copy)]
struct State {
    created: bool,
    last: EventKind,
}

/// Groups bursts of events. Times are durations since any fixed origin chosen by the caller.
#[derive(Debug, Clone)]
pub struct Debouncer {
    window: Duration,
    max_wait: Option<Duration>,
    max_paths: usize,
    pending: BTreeMap<String, State>,
    first: Duration,
    last: Duration,
}

impl Debouncer {
    /// A debouncer that emits a batch after `window` without events.
    #[must_use]
    pub fn new(window: Duration) -> Self {
        Self {
            window,
            max_wait: None,
            max_paths: 100_000,
            pending: BTreeMap::new(),
            first: Duration::ZERO,
            last: Duration::ZERO,
        }
    }

    /// Forces a batch when the first pending event is `max_wait` old, even if events continue.
    #[must_use]
    pub fn with_max_wait(mut self, max_wait: Duration) -> Self {
        self.max_wait = Some(max_wait);
        self
    }

    /// Caps the number of distinct pending paths (default 100000).
    #[must_use]
    pub fn with_max_paths(mut self, max_paths: usize) -> Self {
        self.max_paths = max_paths;
        self
    }

    /// Records an event seen at `now`.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::LimitExceeded`] when too many distinct paths are pending.
    pub fn push(&mut self, path: &str, kind: EventKind, now: Duration) -> Result<(), WatchError> {
        if let Some(state) = self.pending.get_mut(path) {
            state.last = kind;
        } else {
            if self.pending.len() >= self.max_paths {
                return Err(WatchError::LimitExceeded("too many pending paths"));
            }
            if self.pending.is_empty() {
                self.first = now;
            }
            self.pending.insert(
                path.to_string(),
                State {
                    created: kind == EventKind::Create,
                    last: kind,
                },
            );
        }
        self.last = now;
        Ok(())
    }

    fn ready(&self, now: Duration) -> bool {
        now.saturating_sub(self.last) >= self.window
            || self
                .max_wait
                .is_some_and(|m| now.saturating_sub(self.first) >= m)
    }

    /// Returns the batch when it is due at `now`. Paths created and removed inside the
    /// window are left out; a batch with nothing left is not emitted.
    pub fn poll(&mut self, now: Duration) -> Option<Batch> {
        if self.pending.is_empty() || !self.ready(now) {
            return None;
        }
        let pending = std::mem::take(&mut self.pending);
        let paths: Vec<String> = pending
            .into_iter()
            .filter(|(_, s)| !(s.created && s.last == EventKind::Remove))
            .map(|(p, _)| p)
            .collect();
        if paths.is_empty() {
            None
        } else {
            Some(Batch { paths })
        }
    }

    /// The time at which [`Debouncer::poll`] will next return a batch, if events are pending.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Duration> {
        if self.pending.is_empty() {
            return None;
        }
        let quiet = self.last + self.window;
        Some(match self.max_wait {
            Some(m) => quiet.min(self.first + m),
            None => quiet,
        })
    }
}
