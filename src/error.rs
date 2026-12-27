//! The library error type.

use std::fmt;

/// Every failure of this crate, with a stable machine-readable [`WatchError::code`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WatchError {
    /// A glob pattern is invalid or too large.
    InvalidGlob(String),
    /// No command was given.
    NoCommand,
    /// The command could not be started.
    Spawn(String),
    /// An I/O operation failed.
    Io(String),
    /// The file system watcher failed.
    Watch(String),
    /// A size limit was exceeded.
    LimitExceeded(&'static str),
    /// The command line is wrong.
    Usage(String),
}

impl WatchError {
    /// Stable machine-readable code of the error.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidGlob(_) => "invalid_glob",
            Self::NoCommand => "no_command",
            Self::Spawn(_) => "spawn_failed",
            Self::Io(_) => "io_error",
            Self::Watch(_) => "watch_failed",
            Self::LimitExceeded(_) => "limit_exceeded",
            Self::Usage(_) => "usage",
        }
    }

    /// Keeps at most 200 characters of a message.
    pub(crate) fn clip(text: &str) -> String {
        text.chars().take(200).collect()
    }

    pub(crate) fn io(err: &std::io::Error) -> Self {
        Self::Io(Self::clip(&err.to_string()))
    }
}

impl fmt::Display for WatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let detail: &str = match self {
            Self::InvalidGlob(s)
            | Self::Spawn(s)
            | Self::Io(s)
            | Self::Watch(s)
            | Self::Usage(s) => s,
            Self::NoCommand => "no command given",
            Self::LimitExceeded(what) => what,
        };
        write!(f, "{}: {detail}", self.code())
    }
}

impl std::error::Error for WatchError {}
