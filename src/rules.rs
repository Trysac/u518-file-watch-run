//! Include, exclude and `.gitignore` rules over root-relative paths.

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::error::WatchError;

const MAX_PATTERNS: usize = 1024;
const MAX_PATTERN_LEN: usize = 1024;

#[derive(Debug, Clone)]
struct Compiled {
    include: GlobSet,
    exclude: GlobSet,
    git: Option<Gitignore>,
}

/// Decides which paths are watched. Paths are compared relative to the root with `/` separators.
#[derive(Debug, Clone)]
pub struct Rules {
    include: Vec<String>,
    exclude: Vec<String>,
    gitignore: bool,
    root: PathBuf,
    compiled: OnceLock<Result<Compiled, WatchError>>,
}

impl Default for Rules {
    fn default() -> Self {
        Self::new()
    }
}

fn build_set(patterns: &[String]) -> Result<GlobSet, WatchError> {
    if patterns.len() > MAX_PATTERNS {
        return Err(WatchError::InvalidGlob("too many patterns".to_string()));
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        if pattern.len() > MAX_PATTERN_LEN {
            return Err(WatchError::InvalidGlob("pattern too long".to_string()));
        }
        let glob = GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .map_err(|e| WatchError::InvalidGlob(WatchError::clip(&format!("{pattern}: {e}"))))?;
        builder.add(glob);
    }
    builder
        .build()
        .map_err(|e| WatchError::InvalidGlob(WatchError::clip(&e.to_string())))
}

impl Rules {
    /// Empty rules: every path matches, `.gitignore` of the root is respected.
    #[must_use]
    pub fn new() -> Self {
        Self {
            include: Vec::new(),
            exclude: Vec::new(),
            gitignore: true,
            root: PathBuf::from("."),
            compiled: OnceLock::new(),
        }
    }

    /// Adds an include glob. When there is none, every path is included.
    #[must_use]
    pub fn include(mut self, pattern: &str) -> Self {
        self.include.push(pattern.to_string());
        self.compiled = OnceLock::new();
        self
    }

    /// Adds an exclude glob; it wins over includes.
    #[must_use]
    pub fn exclude(mut self, pattern: &str) -> Self {
        self.exclude.push(pattern.to_string());
        self.compiled = OnceLock::new();
        self
    }

    /// Turns the use of the `.gitignore` in the root on or off (default on).
    #[must_use]
    pub fn respect_gitignore(mut self, yes: bool) -> Self {
        self.gitignore = yes;
        self.compiled = OnceLock::new();
        self
    }

    /// Sets the root that paths are made relative to (default `.`).
    #[must_use]
    pub fn root(mut self, root: impl Into<PathBuf>) -> Self {
        self.root = root.into();
        self.compiled = OnceLock::new();
        self
    }

    fn compile(&self) -> Result<Compiled, WatchError> {
        let git = if self.gitignore {
            let mut builder = GitignoreBuilder::new(&self.root);
            let _ = builder.add_line(None, ".git/");
            let _ = builder.add(self.root.join(".gitignore"));
            builder.build().ok()
        } else {
            None
        };
        Ok(Compiled {
            include: build_set(&self.include)?,
            exclude: build_set(&self.exclude)?,
            git,
        })
    }

    /// Checks that every glob is valid.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::InvalidGlob`] for a bad or oversized pattern.
    pub fn check(&self) -> Result<(), WatchError> {
        self.compiled
            .get_or_init(|| self.compile())
            .clone()
            .map(|_| ())
    }

    /// The path relative to the root, with `/` on every system.
    #[must_use]
    pub fn relative(&self, path: &Path) -> String {
        let rel = path.strip_prefix(&self.root).unwrap_or(path);
        rel.components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/")
    }

    /// True when the path is included, not excluded and not ignored by `.gitignore`.
    /// Invalid globs never match; see [`Rules::check`].
    #[must_use]
    pub fn matches<P: AsRef<Path>>(&self, path: P) -> bool {
        let Ok(compiled) = self.compiled.get_or_init(|| self.compile()).as_ref() else {
            return false;
        };
        let rel = self.relative(path.as_ref());
        if rel.is_empty() || compiled.exclude.is_match(&rel) {
            return false;
        }
        if compiled
            .git
            .as_ref()
            .is_some_and(|g| g.matched_path_or_any_parents(&rel, false).is_ignore())
        {
            return false;
        }
        compiled.include.is_empty() || compiled.include.is_match(&rel)
    }
}
