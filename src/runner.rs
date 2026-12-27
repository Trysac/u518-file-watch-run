//! Starts the command (no shell) and applies the busy policy.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread;
use std::time::Duration;

use crate::debounce::Batch;
use crate::error::WatchError;

/// Name of the environment variable that holds the changed paths, joined by newlines.
pub const ENV_PATHS: &str = "FILE_WATCH_RUN_PATHS";

const MAX_QUEUED: usize = 100_000;

/// What to do with a batch while the command is still running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnBusy {
    /// End the running command, wait for it, then start the next.
    Restart,
    /// Run once more when the current run ends, with the merged paths.
    Queue,
    /// Drop the batch.
    Ignore,
}

/// How one run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunReport {
    /// Sequence number of the run, from 1.
    pub run: u64,
    /// Exit code, `None` when ended by a signal.
    pub code: Option<i32>,
    /// True when the runner ended the command.
    pub killed: bool,
}

struct Running {
    child: Child,
    run: u64,
}

/// Runs a command for each batch.
pub struct Runner {
    program: String,
    args: Vec<String>,
    on_busy: OnBusy,
    cwd: Option<PathBuf>,
    current: Option<Running>,
    queued: Option<BTreeSet<String>>,
    started: u64,
}

impl Runner {
    /// Creates a runner for `command` (program followed by its arguments).
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::NoCommand`] when the list is empty.
    pub fn new(command: &[String], on_busy: OnBusy) -> Result<Self, WatchError> {
        let (program, args) = command.split_first().ok_or(WatchError::NoCommand)?;
        Ok(Self {
            program: program.clone(),
            args: args.to_vec(),
            on_busy,
            cwd: None,
            current: None,
            queued: None,
            started: 0,
        })
    }

    /// Sets the working directory of the command.
    #[must_use]
    pub fn current_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cwd = Some(dir.into());
        self
    }

    /// True while a command runs or a run is queued.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.current.is_some() || self.queued.is_some()
    }

    fn start(&mut self, paths: &[String]) -> Result<(), WatchError> {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args).env(ENV_PATHS, paths.join("\n"));
        if let Some(dir) = &self.cwd {
            cmd.current_dir(dir);
        }
        let child = cmd
            .spawn()
            .map_err(|e| WatchError::Spawn(WatchError::clip(&format!("{}: {e}", self.program))))?;
        self.started += 1;
        self.current = Some(Running {
            child,
            run: self.started,
        });
        Ok(())
    }

    fn kill_current(&mut self) -> Result<Option<RunReport>, WatchError> {
        let Some(mut running) = self.current.take() else {
            return Ok(None);
        };
        let _ = running.child.kill();
        let status = running.child.wait().map_err(|e| WatchError::io(&e))?;
        Ok(Some(RunReport {
            run: running.run,
            code: status.code(),
            killed: true,
        }))
    }

    fn enqueue(&mut self, paths: &[String]) -> Result<(), WatchError> {
        let set = self.queued.get_or_insert_default();
        for path in paths {
            set.insert(path.clone());
            if set.len() > MAX_QUEUED {
                return Err(WatchError::LimitExceeded("too many queued paths"));
            }
        }
        Ok(())
    }

    /// Handles a batch according to the busy policy. Returns the runs this call ended.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::Spawn`] when the command cannot start, [`WatchError::Io`] when
    /// waiting fails and [`WatchError::LimitExceeded`] when the queue is too large.
    pub fn submit(&mut self, batch: &Batch) -> Result<Vec<RunReport>, WatchError> {
        let mut reports = self.poll()?;
        if self.current.is_none() {
            self.start(&batch.paths)?;
            return Ok(reports);
        }
        match self.on_busy {
            OnBusy::Restart => {
                reports.extend(self.kill_current()?);
                self.queued = None;
                self.start(&batch.paths)?;
            }
            OnBusy::Queue => self.enqueue(&batch.paths)?,
            OnBusy::Ignore => {}
        }
        Ok(reports)
    }

    /// Collects a finished run and starts the queued one, if any.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::Io`] or [`WatchError::Spawn`] on failure.
    pub fn poll(&mut self) -> Result<Vec<RunReport>, WatchError> {
        let mut out = Vec::new();
        let finished = match self.current.as_mut() {
            Some(r) => r
                .child
                .try_wait()
                .map_err(|e| WatchError::io(&e))?
                .map(|status| RunReport {
                    run: r.run,
                    code: status.code(),
                    killed: false,
                }),
            None => None,
        };
        if let Some(report) = finished {
            out.push(report);
            self.current = None;
        }
        let next = if self.current.is_none() {
            self.queued.take()
        } else {
            None
        };
        if let Some(set) = next {
            let paths: Vec<String> = set.into_iter().collect();
            self.start(&paths)?;
        }
        Ok(out)
    }

    /// Blocks until the command and the queue are done.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Runner::poll`].
    pub fn wait(&mut self) -> Result<Vec<RunReport>, WatchError> {
        let mut out = Vec::new();
        loop {
            out.extend(self.poll()?);
            if !self.is_busy() {
                return Ok(out);
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Ends the running command, drops the queue and waits for the process.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::Io`] when waiting fails.
    pub fn stop(&mut self) -> Result<Option<RunReport>, WatchError> {
        self.queued = None;
        self.kill_current()
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        if let Some(mut running) = self.current.take() {
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
    }
}
