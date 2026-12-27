# Stack

## Used

| Tool | Why |
|---|---|
| Rust, edition 2024 | The language of the crate; the library uses only the standard library plus the crates below. |
| notify 8 | Cross-platform file system watcher used by `Watcher`. |
| globset 0.4 | Compiles include and exclude globs with `literal_separator`. |
| ignore 0.4 | Reads `.gitignore` rules of the root. |
| proptest 1 (dev) | Property test comparing the debouncer with a reference model. |
| tempfile 3 (dev) | Temporary folders for the file system tests. |
| cargo test, clippy | Tests, doc tests and lint with warnings denied. |

## Discarded

No alternative tools are recorded for this crate.
