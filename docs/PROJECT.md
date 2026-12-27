# Project record

## Objective

Watch files with globs and ignore rules, group bursts of changes into batches, and restart a command without leaving the old one running.

## Scope

- In scope: the public API documented in [README.md](../README.md): glob and gitignore rules, a debouncer that groups events, a runner with the `Restart`, `Queue` and `Ignore` busy policies, a recursive file system watcher, and the `trysac-file-watch-run` command line.
- The library depends only on `notify`, `globset` and `ignore` at run time; `proptest` and `tempfile` are development dependencies.

## Out of scope

- A configuration file.
- Network file systems.
- Killing processes that the command detaches from itself.

## Timeline

| Date | Event                                                 |
| ---- | ----------------------------------------------------- |
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric                  | Value               |
| ----------------------- | ------------------- |
| Tokens (input / output) | 519060 / 64034      |
| Hours (human)           | pending measurement |
| Cost (USD)              | 0.5689              |
