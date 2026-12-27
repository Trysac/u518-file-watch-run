//! Tests of the command runner on Windows, using `cmd`.
#![cfg(windows)]

use file_watch_run::{Batch, OnBusy, Runner};

fn cmd(script: &str) -> Vec<String> {
    vec!["cmd".to_string(), "/C".to_string(), script.to_string()]
}

fn batch(paths: &[&str]) -> Batch {
    Batch {
        paths: paths.iter().map(|s| (*s).to_string()).collect(),
    }
}

#[test]
fn exit_code_is_reported() {
    let mut runner = Runner::new(&cmd("exit 3"), OnBusy::Ignore).unwrap();
    runner.submit(&batch(&["a"])).unwrap();
    let reports = runner.wait().unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].code, Some(3));
    assert_eq!(reports[0].run, 1);
    assert!(!reports[0].killed);
}

#[test]
fn restart_ends_the_old_command_first() {
    let mut runner = Runner::new(&cmd("ping -n 30 127.0.0.1 > nul"), OnBusy::Restart).unwrap();
    assert_eq!(runner.submit(&batch(&["a"])).unwrap().len(), 0);
    assert!(runner.is_busy());
    let reports = runner.submit(&batch(&["b"])).unwrap();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].killed);
    let last = runner.stop().unwrap().unwrap();
    assert_eq!(last.run, 2);
    assert_eq!(runner.stop().unwrap(), None);
}

#[test]
fn queue_runs_once_more_and_ignore_drops() {
    let mut runner = Runner::new(&cmd("ping -n 2 127.0.0.1 > nul"), OnBusy::Queue).unwrap();
    runner.submit(&batch(&["a"])).unwrap();
    runner.submit(&batch(&["b"])).unwrap();
    runner.submit(&batch(&["c"])).unwrap();
    assert_eq!(runner.wait().unwrap().len(), 2);
    let mut runner = Runner::new(&cmd("ping -n 2 127.0.0.1 > nul"), OnBusy::Ignore).unwrap();
    runner.submit(&batch(&["a"])).unwrap();
    runner.submit(&batch(&["b"])).unwrap();
    assert_eq!(runner.wait().unwrap().len(), 1);
}

#[test]
fn command_errors_are_typed() {
    let err = Runner::new(&[], OnBusy::Restart).err().unwrap();
    assert_eq!(err.code(), "no_command");
    let missing = vec!["definitely-not-a-program-xyz".to_string()];
    let mut runner = Runner::new(&missing, OnBusy::Restart).unwrap();
    assert_eq!(
        runner.submit(&batch(&["a"])).unwrap_err().code(),
        "spawn_failed"
    );
    let mut runner = Runner::new(&cmd("exit 0"), OnBusy::Restart)
        .unwrap()
        .current_dir(".");
    runner.submit(&batch(&["a"])).unwrap();
    drop(runner);
}
