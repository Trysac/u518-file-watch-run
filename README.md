# trysac-file-watch-run

Watches files with globs and ignore rules, groups bursts of changes and restarts a command without leaving the old one running.

An editor that saves a file in three steps no longer starts three builds: events are grouped by a debouncer, and the busy policy decides what happens to a running command (`Restart`, `Queue` or `Ignore`).

## Installation

The package is not published; install the executable from the repository:

```sh
cargo install --git https://github.com/Trysac/u518-file-watch-run
```

The executable is named `trysac-file-watch-run`. As a library, add the repository as a git dependency; the library name is `file_watch_run`.

## Usage

```sh
trysac-file-watch-run --glob 'src/**' --ignore 'target/**' --on-busy restart -- cargo test
```

The program prints one line per run (`run 1: exit 0`, `run 1: killed` or `run 1: signal`). It exits 0 on success, 1 on a runtime failure and 2 on a usage error such as a missing command after `--`. The command is started without a shell and receives `FILE_WATCH_RUN_PATHS`, the changed paths joined by newlines.

As a library, the debouncer is a pure state machine: the caller passes the time in.

```rust
use std::time::Duration;
use file_watch_run::{Debouncer, EventKind, Rules};

let rules = Rules::new().include("src/**/*.rs").exclude("target/**").respect_gitignore(false);
assert!(rules.matches("src/lib.rs"));
let mut debouncer = Debouncer::new(Duration::from_millis(200));
debouncer.push("src/lib.rs", EventKind::Modify, Duration::from_millis(0)).unwrap();
let batch = debouncer.poll(Duration::from_millis(200)).unwrap();
assert_eq!(batch.paths, ["src/lib.rs"]);
```

## Public API

- `Rules`: `new`, `include`, `exclude`, `respect_gitignore`, `root`, `relative`, `matches(path)`, `check`. Paths are compared relative to the root with `/` separators. Lines of the root `.gitignore` apply, including `!` exceptions, unless `respect_gitignore(false)` is set. `matches` returns false for an invalid glob; `check` reports it.
- `Debouncer`: `new(window)`, `with_max_wait`, `with_max_paths`, `push(path, kind, now)`, `poll(now)`, `next_deadline`. A burst of events closer together than the window becomes one `Batch` with each path once, sorted. A path created and removed inside the same window is left out. A batch with nothing left is not emitted.
- `Batch`: `paths: Vec<String>` and `joined()`. `EventKind` is `Create`, `Modify` or `Remove`.
- `Runner`: `new(command, on_busy)`, `current_dir`, `submit(batch)`, `poll`, `wait`, `stop`, `is_busy`. `OnBusy::Restart` ends the running command and waits for it before starting the next; `OnBusy::Queue` runs once more at the end with the merged paths; `OnBusy::Ignore` drops the batch. `RunReport` holds `run`, `code` and `killed`.
- `Watcher`: `new(root, rules, debouncer)` and `next_batch(timeout)`, a recursive watch of a folder using the system file watcher.
- `cli::run(args, stdin, stdout, stderr) -> i32`.
- `ENV_PATHS` is the name of the environment variable, `FILE_WATCH_RUN_PATHS`.

Errors are `WatchError` values with a stable `code()`: `invalid_glob`, `no_command`, `spawn_failed`, `io_error`, `watch_failed`, `limit_exceeded` and `usage`.

Limits: at most 1024 glob patterns, each at most 1024 bytes; at most 100000 distinct pending paths in the debouncer and 100000 queued paths in the runner; error messages are cut to 200 characters.

Command line options: `--glob GLOB` and `--ignore GLOB` (repeatable), `--no-gitignore`, `--root DIR` (default `.`), `--debounce MS` (default 200), `--max-wait MS`, `--on-busy restart|queue|ignore` (default `restart`), `--max-runs N`, `-h` or `--help`. Everything after `--` is the command.

## Why not entr

No comparison is made in this document.

## How to verify

```sh
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

The tests use the real file system watcher in temporary folders and need no network. Runner tests use `sh` on Unix and `cmd` on Windows.

See [docs/SECURITY.md](docs/SECURITY.md) for the threat model and its limits.
