# Security notes

## Threat model

`trysac-file-watch-run` runs a command chosen by its user and watches a folder on the local file system. It opens no network connections itself. The crate contains no `unsafe` block.

Defended:

- **Shell injection**: the command is started from an argument list without a shell, so file names in `FILE_WATCH_RUN_PATHS` are never parsed by a shell inside this crate.
- **Path escape in rules**: paths are made relative to the root, and empty or root-only paths never match. Patterns are compiled with `literal_separator(true)`, so `*` does not cross `/`.
- **Resource exhaustion from input**: globs are limited to 1024 patterns of 1024 bytes each; the debouncer keeps at most 100000 distinct pending paths and the runner at most 100000 queued paths; error text is cut to 200 characters.
- **Panics on bad input**: invalid globs and bad command lines return `WatchError` values.
- **Orphaned processes on restart**: `Restart` waits for the old process before starting the next, and dropping a `Runner` kills a running command.

Not defended:

- **Commands chosen by the user**: the program runs whatever command is given, with the same privileges as the user; it does not sandbox it.
- **Detached grandchildren**: processes that the command starts and detaches from it are not killed.
- **Hostile file names**: a file name that contains a newline is joined into `FILE_WATCH_RUN_PATHS` without escaping, so the receiving command cannot tell it apart from two paths.
- **Symbolic links and network file systems**: behaviour depends on the system watcher (`notify`); network file systems are not supported.
- **Denial of service through the file system**: a process that changes many files quickly can make the watcher report many paths up to the limits above, and then fail with `limit_exceeded`.

## Reporting

To report a vulnerability, open a private security advisory on the repository.
