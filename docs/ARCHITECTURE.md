# Architecture

`file_watch_run` is split by responsibility:

- `rules`: include and exclude globs (globset) and the `.gitignore` of the root (ignore), over root-relative paths with `/` separators. The compiled rules are built once and cached; invalid globs never match.
- `debounce`: a pure state machine. `push(path, kind, now)` and `poll(now)` receive the time as a `Duration`, so the code never reads a clock. Times are durations since an origin chosen by the caller. A path created and removed inside one window is dropped; a path removed, created and removed again is reported as removed. The pending set is capped.
- `watcher`: the `notify` recursive watcher. It filters events with `Rules`, skips directories for create and modify events, turns a modify of a missing path into a removal, feeds the debouncer with real elapsed time and returns `Batch` values from `next_batch(timeout)`.
- `runner`: starts the command from an argument list (no shell) with `FILE_WATCH_RUN_PATHS` set. `Restart` kills the old process and waits for it before starting the next, so two copies are not left running. `Queue` merges paths into a sorted set that runs once the current process ends. `Ignore` drops the batch. Dropping a `Runner` kills a running command.
- `cli`: `run(args, stdin, stdout, stderr) -> i32`. The main loop waits 50 ms for a batch, submits it to the runner, polls for finished runs and prints one line per run. `--max-runs` stops the loop after that many finished runs.
- `src/bin/file-watch-run.rs`: a thin wrapper that collects the arguments and calls `cli::run`.

Public re-exports are in `src/lib.rs`: `Batch`, `Debouncer`, `EventKind`, `WatchError`, `Rules`, `ENV_PATHS`, `OnBusy`, `RunReport`, `Runner` and `Watcher`.

Limits: 1024 glob patterns of at most 1024 bytes each, 100000 pending or queued paths, error messages cut to 200 characters. Processes that the command starts and that detach from it are not killed.
