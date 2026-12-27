//! The real file system watcher feeding a [`Debouncer`].

use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::{EventKind as NotifyKind, RecommendedWatcher, RecursiveMode, Watcher as _};

use crate::debounce::{Batch, Debouncer, EventKind};
use crate::error::WatchError;
use crate::rules::Rules;

/// Watches a folder recursively and yields debounced batches.
pub struct Watcher {
    _inner: RecommendedWatcher,
    rx: Receiver<notify::Result<notify::Event>>,
    rules: Rules,
    debouncer: Debouncer,
    origin: Instant,
}

fn classify(kind: NotifyKind) -> Option<EventKind> {
    match kind {
        NotifyKind::Create(_) => Some(EventKind::Create),
        NotifyKind::Modify(_) => Some(EventKind::Modify),
        NotifyKind::Remove(_) => Some(EventKind::Remove),
        _ => None,
    }
}

impl Watcher {
    /// Starts watching `root`.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::InvalidGlob`] for bad rules, [`WatchError::Io`] when the root
    /// cannot be resolved and [`WatchError::Watch`] when the system watcher fails.
    pub fn new(root: &Path, rules: Rules, debouncer: Debouncer) -> Result<Self, WatchError> {
        rules.check()?;
        let root = root.canonicalize().map_err(|e| WatchError::io(&e))?;
        let rules = rules.root(root.clone());
        let (tx, rx) = mpsc::channel();
        let mut inner = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let _ = tx.send(res);
        })
        .map_err(|e| WatchError::Watch(WatchError::clip(&e.to_string())))?;
        inner
            .watch(&root, RecursiveMode::Recursive)
            .map_err(|e| WatchError::Watch(WatchError::clip(&e.to_string())))?;
        Ok(Self {
            _inner: inner,
            rx,
            rules,
            debouncer,
            origin: Instant::now(),
        })
    }

    fn ingest(&mut self, event: &notify::Event, now: Duration) -> Result<(), WatchError> {
        let Some(kind) = classify(event.kind) else {
            return Ok(());
        };
        for path in &event.paths {
            if !self.rules.matches(path) || (kind != EventKind::Remove && path.is_dir()) {
                continue;
            }
            let kind = if kind == EventKind::Modify && !path.exists() {
                EventKind::Remove
            } else {
                kind
            };
            self.debouncer.push(&self.rules.relative(path), kind, now)?;
        }
        Ok(())
    }

    /// Waits up to `timeout` for the next batch.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::Watch`] when the system watcher fails and
    /// [`WatchError::LimitExceeded`] when too many paths are pending.
    pub fn next_batch(&mut self, timeout: Duration) -> Result<Option<Batch>, WatchError> {
        let deadline = Instant::now() + timeout;
        loop {
            let now = self.origin.elapsed();
            if let Some(batch) = self.debouncer.poll(now) {
                return Ok(Some(batch));
            }
            let real = Instant::now();
            if real >= deadline {
                return Ok(None);
            }
            let mut wait = deadline - real;
            if let Some(due) = self.debouncer.next_deadline() {
                wait = wait.min(due.saturating_sub(now));
            }
            match self.rx.recv_timeout(wait) {
                Ok(Ok(event)) => self.ingest(&event, self.origin.elapsed())?,
                Ok(Err(e)) => {
                    return Err(WatchError::Watch(WatchError::clip(&e.to_string())));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(WatchError::Watch("watcher stopped".to_string()));
                }
            }
        }
    }
}
