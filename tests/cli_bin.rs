//! Starts the built executable as a separate process.

use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_trysac-file-watch-run");

#[test]
fn exits_2_when_no_command_is_given() {
    let output = Command::new(BIN)
        .args(["--glob", "src/**"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("no_command"), "{err}");
}

#[test]
fn help_prints_usage() {
    let output = Command::new(BIN).arg("--help").output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("usage:"));
}

#[cfg(unix)]
#[test]
fn prints_the_exit_code_of_a_run() {
    use std::io::Read;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_str().unwrap();
    let mut child = Command::new(BIN)
        .args([
            "--glob",
            "**/*.txt",
            "--root",
            root,
            "--debounce",
            "50",
            "--max-runs",
            "1",
            "--",
            "sh",
            "-c",
            "exit 3",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let mut i = 0u32;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if start.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            panic!("the program did not finish in 10 s");
        }
        std::fs::write(dir.path().join("a.txt"), i.to_string()).unwrap();
        i += 1;
        std::thread::sleep(Duration::from_millis(100));
    };
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert!(out.contains("run 1: exit 3"), "{out}");
}
