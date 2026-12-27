//! Tests of the command runner. They use `sh`, so they run on Unix only.
#![cfg(unix)]

use std::fs;

use file_watch_run::{Batch, OnBusy, Runner};

fn sh(script: &str) -> Vec<String> {
    vec!["sh".to_string(), "-c".to_string(), script.to_string()]
}

fn batch(paths: &[&str]) -> Batch {
    Batch {
        paths: paths.iter().map(|s| (*s).to_string()).collect(),
    }
}

#[test]
fn environment_has_the_paths_joined_by_newlines() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let script = format!(
        "printf '%s' \"$FILE_WATCH_RUN_PATHS\" > '{}'",
        out.display()
    );
    let mut runner = Runner::new(&sh(&script), OnBusy::Ignore).unwrap();
    runner.submit(&batch(&["a.rs", "b.rs"])).unwrap();
    let reports = runner.wait().unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].code, Some(0));
    assert_eq!(reports[0].run, 1);
    assert_eq!(fs::read_to_string(out).unwrap(), "a.rs\nb.rs");
}

#[test]
fn exit_code_and_working_directory() {
    let dir = tempfile::tempdir().unwrap();
    let mut runner = Runner::new(&sh("pwd > here; exit 3"), OnBusy::Ignore)
        .unwrap()
        .current_dir(dir.path());
    runner.submit(&batch(&["a"])).unwrap();
    let reports = runner.wait().unwrap();
    assert_eq!(reports[0].code, Some(3));
    assert!(!reports[0].killed);
    assert!(dir.path().join("here").exists());
}

#[test]
fn restart_ends_the_old_command_first() {
    let mut runner = Runner::new(&sh("sleep 30"), OnBusy::Restart).unwrap();
    assert_eq!(runner.submit(&batch(&["a"])).unwrap().len(), 0);
    assert!(runner.is_busy());
    let reports = runner.submit(&batch(&["b"])).unwrap();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].killed);
    assert_eq!(reports[0].run, 1);
    let last = runner.stop().unwrap().unwrap();
    assert_eq!(last.run, 2);
    assert!(last.killed);
    assert!(!runner.is_busy());
    assert_eq!(runner.stop().unwrap(), None);
}

#[test]
fn queue_runs_once_more_at_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("log");
    let script = format!(
        "printf '%s\\n--\\n' \"$FILE_WATCH_RUN_PATHS\" >> '{}'; sleep 0.3",
        log.display()
    );
    let mut runner = Runner::new(&sh(&script), OnBusy::Queue).unwrap();
    runner.submit(&batch(&["a"])).unwrap();
    runner.submit(&batch(&["b"])).unwrap();
    runner.submit(&batch(&["c", "b"])).unwrap();
    let reports = runner.wait().unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(fs::read_to_string(log).unwrap(), "a\n--\nb\nc\n--\n");
}

#[test]
fn ignore_drops_the_batch() {
    let mut runner = Runner::new(&sh("sleep 0.3"), OnBusy::Ignore).unwrap();
    runner.submit(&batch(&["a"])).unwrap();
    runner.submit(&batch(&["b"])).unwrap();
    let reports = runner.wait().unwrap();
    assert_eq!(reports.len(), 1);
}

#[test]
fn command_errors_are_typed() {
    let err = Runner::new(&[], OnBusy::Restart).err().unwrap();
    assert_eq!(err.code(), "no_command");
    let missing = vec!["definitely-not-a-program-xyz".to_string()];
    let mut runner = Runner::new(&missing, OnBusy::Restart).unwrap();
    let err = runner.submit(&batch(&["a"])).unwrap_err();
    assert_eq!(err.code(), "spawn_failed");
}

#[test]
fn dropping_the_runner_ends_the_command() {
    let mut runner = Runner::new(&sh("sleep 30"), OnBusy::Restart).unwrap();
    runner.submit(&batch(&["a"])).unwrap();
    drop(runner);
}
