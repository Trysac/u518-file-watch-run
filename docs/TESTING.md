# Testing

## Running

```sh
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

The README example is compiled and run as a doc test, because `src/lib.rs` includes the README as crate documentation.

## Test files

- `tests/api.rs`: rules (`rules_use_forward_slashes`, `rules_are_relative_to_the_root`, `gitignore_lines_apply_with_exceptions`, `invalid_glob_is_reported`); the debouncer (`debouncer_never_reads_the_clock`, `burst_gives_one_sorted_batch`, `max_wait_forces_a_batch`, `created_then_deleted_in_one_window_is_dropped`, `remove_create_remove_of_existing_file_is_a_removal`, `pending_paths_are_capped`); error codes (`error_codes_are_stable`); a property test comparing the debouncer with a reference model that sorts events and splits them by gaps; and the real watcher (`real_watcher_sees_a_written_file`, `watcher_rejects_bad_input`).
- `tests/cli.rs`: the command line in process through `cli::run`: missing command and bad usage exit 2, `--help` exits 0, runtime failures exit 1, and runs print one line each, with `restart` and `ignore` modes on Unix.
- `tests/cli_bin.rs`: the built executable started as a separate process, checking exit 2 without a command, `--help` output and the exit code line of a run (Unix).
- `tests/runner.rs` (Unix only, uses `sh`): the environment variable with the paths, exit code and working directory, `Restart` killing the old command, `Queue` running once more, `Ignore` dropping batches, typed errors, and dropping a runner.
- `tests/runner_windows.rs` (Windows only, uses `cmd`): exit code, `Restart`, `Queue` and `Ignore`, and typed errors.

## Practices

- Integration tests use only the public API and assert returned values and error codes.
- Tests that need time pass it in to the debouncer; the file system tests use temporary folders and the real watcher with a 10 s limit.
- Tests use no network and no remote service.
