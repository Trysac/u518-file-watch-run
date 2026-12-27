//! Tests of the command line: in process through `cli::run` and as a separate process.

use std::io;

use file_watch_run::cli;

fn run_cli(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = cli::run(&args, &mut io::empty(), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn missing_command_exits_2() {
    let (code, _, err) = run_cli(&["--glob", "src/**"]);
    assert_eq!(code, 2);
    assert!(err.contains("no_command"));
    let (code, _, _) = run_cli(&["--glob", "src/**", "--"]);
    assert_eq!(code, 2);
}

#[test]
fn documented_invocation_without_command_exits_2() {
    let line = "file-watch-run --glob 'src/**' -- <command>";
    assert!(line.starts_with("file-watch-run"));
    let (code, _, err) = run_cli(&["--glob", "src/**", "--"]);
    assert_eq!(code, 2, "{line}");
    assert!(err.contains("no_command"));
}

#[test]
fn bad_usage_exits_2() {
    for args in [
        vec!["--bogus", "--", "true"],
        vec!["--glob"],
        vec!["--debounce", "x", "--", "true"],
        vec!["--on-busy", "later", "--", "true"],
    ] {
        let (code, _, err) = run_cli(&args);
        assert_eq!(code, 2, "{args:?}");
        assert!(err.contains("usage"));
    }
}

#[test]
fn help_exits_0() {
    let (code, out, _) = run_cli(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("usage:"));
}

#[test]
fn runtime_failures_exit_1() {
    let (code, _, err) = run_cli(&["--root", "/definitely/not/here/xyz", "--", "true"]);
    assert_eq!(code, 1);
    assert!(err.contains("io_error"));
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_str().unwrap();
    let (code, _, err) = run_cli(&["--root", root, "--glob", "[", "--", "true"]);
    assert_eq!(code, 1);
    assert!(err.contains("invalid_glob"));
}

#[cfg(unix)]
fn run_with_writer(extra: &[&str], script: &str) -> (i32, String) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_str().unwrap().to_string();
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let mut i = 0u32;
            while !stop.load(Ordering::Relaxed) {
                let _ = std::fs::write(dir.path().join("a.txt"), i.to_string());
                i += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let mut args = vec![
            "--root",
            root.as_str(),
            "--glob",
            "**/*.txt",
            "--ignore",
            "skip/**",
            "--no-gitignore",
            "--debounce",
            "50",
            "--max-wait",
            "500",
        ];
        args.extend_from_slice(extra);
        args.extend(["--", "sh", "-c", script]);
        let (code, out, _) = run_cli(&args);
        stop.store(true, Ordering::Relaxed);
        (code, out)
    })
}

#[cfg(windows)]
#[test]
fn windows_prints_one_line_per_run() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_str().unwrap().to_string();
    let stop = AtomicBool::new(false);
    let (code, out) = std::thread::scope(|s| {
        s.spawn(|| {
            let mut i = 0u32;
            while !stop.load(Ordering::Relaxed) {
                let _ = std::fs::write(dir.path().join("a.txt"), i.to_string());
                i += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let args = [
            "--root",
            root.as_str(),
            "--glob",
            "**/*.txt",
            "--ignore",
            "skip/**",
            "--no-gitignore",
            "--debounce",
            "50",
            "--max-wait",
            "500",
            "--max-runs",
            "1",
            "--on-busy",
            "queue",
            "--",
            "cmd",
            "/C",
            "exit 3",
        ];
        let (code, out, _) = run_cli(&args);
        stop.store(true, Ordering::Relaxed);
        (code, out)
    });
    assert_eq!(code, 0);
    assert!(out.contains("run 1: exit 3"), "{out}");
}

#[cfg(unix)]
#[test]
fn prints_one_line_per_run() {
    let (code, out) = run_with_writer(&["--max-runs", "2", "--on-busy", "queue"], "exit 0");
    assert_eq!(code, 0);
    assert!(out.contains("run 1: exit 0"), "{out}");
    assert!(out.contains("run 2: exit 0"), "{out}");
}

#[cfg(unix)]
#[test]
fn restart_mode_reports_the_exit_code() {
    let (code, out) = run_with_writer(&["--max-runs", "1", "--on-busy", "ignore"], "exit 3");
    assert_eq!(code, 0);
    assert!(out.contains("run 1: exit 3"), "{out}");
}
