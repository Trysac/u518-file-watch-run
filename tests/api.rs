//! Tests of rules, debouncer, runner and watcher through the public API.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use proptest::prelude::*;

use file_watch_run::{Batch, Debouncer, EventKind, Rules, WatchError, Watcher};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn rules_use_forward_slashes() {
    let rules = Rules::new()
        .include("src/**/*.rs")
        .exclude("target/**")
        .respect_gitignore(false);
    let nested = Path::new("src").join("a").join("b.rs");
    assert!(rules.matches(&nested));
    assert!(rules.matches("src/a/b.rs"));
    assert!(rules.matches("src/b.rs"));
    assert!(!rules.matches("target/debug/x.rs"));
    assert!(!rules.matches("docs/a.rs"));
    assert!(!rules.matches("src/a.txt"));
    assert!(!rules.matches(""));
    assert_eq!(rules.relative(&nested), "src/a/b.rs");
}

#[test]
fn rules_are_relative_to_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let rules = Rules::new().root(dir.path()).include("src/**");
    assert!(rules.matches(dir.path().join("src").join("x.rs")));
    assert!(!rules.matches(dir.path().join("other").join("x.rs")));
}

#[test]
fn gitignore_lines_apply_with_exceptions() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(".gitignore"), "*.log\n!keep.log\nbuild/\n").unwrap();
    let rules = Rules::new().root(dir.path());
    assert!(!rules.matches("a.log"));
    assert!(rules.matches("keep.log"));
    assert!(!rules.matches("build/x.o"));
    assert!(!rules.matches(".git/config"));
    assert!(rules.matches("src/a.rs"));
    let off = Rules::new().root(dir.path()).respect_gitignore(false);
    assert!(off.matches("a.log"));
}

#[test]
fn invalid_glob_is_reported() {
    let rules = Rules::new().include("[");
    let err = rules.check().unwrap_err();
    assert_eq!(err.code(), "invalid_glob");
    assert!(!rules.matches("a"));
    let long = "a".repeat(5000);
    assert!(Rules::new().include(&long).check().is_err());
    let mut many = Rules::new();
    for i in 0..1100 {
        many = many.exclude(&format!("p{i}"));
    }
    assert!(many.check().is_err());
    assert!(Rules::default().check().is_ok());
}

#[test]
fn debouncer_never_reads_the_clock() {
    let mut d = Debouncer::new(Duration::from_millis(200));
    d.push("a.rs", EventKind::Modify, ms(0)).unwrap();
    assert_eq!(d.poll(ms(199)), None);
    assert_eq!(d.next_deadline(), Some(ms(200)));
    let batch = d.poll(ms(200)).unwrap();
    assert_eq!(batch.paths, strings(&["a.rs"]));
    assert_eq!(d.next_deadline(), None);
    d.push("b.rs", EventKind::Modify, Duration::from_secs(10_000_000))
        .unwrap();
    assert!(d.poll(Duration::from_secs(20_000_000)).is_some());
}

#[test]
fn burst_gives_one_sorted_batch() {
    let mut d = Debouncer::new(ms(200));
    d.push("b.rs", EventKind::Modify, ms(0)).unwrap();
    d.push("a.rs", EventKind::Create, ms(100)).unwrap();
    d.push("b.rs", EventKind::Modify, ms(150)).unwrap();
    assert_eq!(d.poll(ms(349)), None);
    let batch = d.poll(ms(350)).unwrap();
    assert_eq!(batch.paths, strings(&["a.rs", "b.rs"]));
    assert_eq!(batch.joined(), "a.rs\nb.rs");
    assert_eq!(d.poll(ms(1000)), None);
}

#[test]
fn max_wait_forces_a_batch() {
    let mut d = Debouncer::new(ms(200)).with_max_wait(ms(1000));
    let mut got = None;
    for t in (0..=1000).step_by(100) {
        d.push("a.rs", EventKind::Modify, ms(t)).unwrap();
        if d.poll(ms(t)).is_some() {
            got = Some(t);
        }
    }
    assert_eq!(got, Some(1000));
    d.push("a.rs", EventKind::Modify, ms(2000)).unwrap();
    assert_eq!(d.next_deadline(), Some(ms(2200)));
    d.push("a.rs", EventKind::Modify, ms(2150)).unwrap();
    assert_eq!(d.next_deadline(), Some(ms(3000).min(ms(2350))));
}

#[test]
fn created_then_deleted_in_one_window_is_dropped() {
    let mut d = Debouncer::new(ms(200));
    d.push("tmp.rs", EventKind::Create, ms(0)).unwrap();
    d.push("tmp.rs", EventKind::Remove, ms(10)).unwrap();
    d.push("keep.rs", EventKind::Modify, ms(20)).unwrap();
    let batch = d.poll(ms(300)).unwrap();
    assert_eq!(batch.paths, strings(&["keep.rs"]));

    d.push("tmp.rs", EventKind::Create, ms(400)).unwrap();
    d.push("tmp.rs", EventKind::Remove, ms(410)).unwrap();
    assert_eq!(d.poll(ms(700)), None);

    d.push("old.rs", EventKind::Remove, ms(800)).unwrap();
    d.push("old.rs", EventKind::Create, ms(810)).unwrap();
    assert_eq!(d.poll(ms(1100)).unwrap().paths, strings(&["old.rs"]));

    d.push("n.rs", EventKind::Create, ms(1200)).unwrap();
    d.push("n.rs", EventKind::Remove, ms(1210)).unwrap();
    d.push("n.rs", EventKind::Create, ms(1220)).unwrap();
    assert_eq!(d.poll(ms(1500)).unwrap().paths, strings(&["n.rs"]));
}

#[test]
fn remove_create_remove_of_existing_file_is_a_removal() {
    let mut d = Debouncer::new(ms(200));
    d.push("p.rs", EventKind::Remove, ms(0)).unwrap();
    d.push("p.rs", EventKind::Create, ms(10)).unwrap();
    d.push("p.rs", EventKind::Remove, ms(20)).unwrap();
    assert_eq!(d.poll(ms(300)).unwrap().paths, strings(&["p.rs"]));
}

#[test]
fn pending_paths_are_capped() {
    let mut d = Debouncer::new(ms(200)).with_max_paths(2);
    d.push("a", EventKind::Modify, ms(0)).unwrap();
    d.push("b", EventKind::Modify, ms(0)).unwrap();
    d.push("a", EventKind::Modify, ms(1)).unwrap();
    let err = d.push("c", EventKind::Modify, ms(1)).unwrap_err();
    assert_eq!(err, WatchError::LimitExceeded("too many pending paths"));
    assert_eq!(err.code(), "limit_exceeded");
    assert!(err.to_string().starts_with("limit_exceeded"));
}

#[test]
fn error_codes_are_stable() {
    let cases = [
        (WatchError::InvalidGlob(String::new()), "invalid_glob"),
        (WatchError::NoCommand, "no_command"),
        (WatchError::Spawn(String::new()), "spawn_failed"),
        (WatchError::Io(String::new()), "io_error"),
        (WatchError::Watch(String::new()), "watch_failed"),
        (WatchError::Usage(String::new()), "usage"),
    ];
    for (err, code) in cases {
        assert_eq!(err.code(), code);
        assert!(err.to_string().starts_with(code));
    }
}

proptest! {
    #[test]
    fn debouncer_matches_the_model(events in proptest::collection::vec((0u64..400, 0usize..5), 0..40)) {
        let window = 200u64;
        let mut t = 0u64;
        let mut evs = Vec::new();
        for (gap, idx) in events {
            t += gap;
            evs.push((t, idx));
        }
        let mut d = Debouncer::new(ms(window));
        let mut got: Vec<Vec<String>> = Vec::new();
        for &(at, idx) in &evs {
            if let Some(b) = d.poll(ms(at)) {
                got.push(b.paths);
            }
            d.push(&format!("f{idx}"), EventKind::Modify, ms(at)).unwrap();
        }
        if let Some(b) = d.poll(ms(t + window)) {
            got.push(b.paths);
        }
        let want = reference_model(&evs, window);
        prop_assert_eq!(got, want);
    }
}

/// Simple, obviously correct reference implementation: sort all events and split by gaps.
fn reference_model(evs: &[(u64, usize)], window: u64) -> Vec<Vec<String>> {
    let mut want: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut prev: Option<u64> = None;
    for &(at, idx) in evs {
        if prev.is_some_and(|p| at - p >= window) {
            cur.sort();
            cur.dedup();
            want.push(std::mem::take(&mut cur));
        }
        cur.push(format!("f{idx}"));
        prev = Some(at);
    }
    if !cur.is_empty() {
        cur.sort();
        cur.dedup();
        want.push(cur);
    }
    want
}

#[test]
fn real_watcher_sees_a_written_file() {
    let dir = tempfile::tempdir().unwrap();
    let rules = Rules::new().include("**/*.txt").respect_gitignore(false);
    let mut watcher = Watcher::new(dir.path(), rules, Debouncer::new(ms(100))).unwrap();
    fs::write(dir.path().join("a.txt"), "x").unwrap();
    fs::write(dir.path().join("ignored.md"), "x").unwrap();
    let start = Instant::now();
    let mut got: Option<Batch> = None;
    while start.elapsed() < Duration::from_secs(10) {
        if let Some(batch) = watcher.next_batch(ms(200)).unwrap() {
            got = Some(batch);
            break;
        }
    }
    assert_eq!(got.unwrap().paths, strings(&["a.txt"]));
    // One write must yield one batch: no second batch naming a.txt in a further wait.
    let quiet_until = Instant::now() + Duration::from_secs(1);
    while Instant::now() < quiet_until {
        if let Some(batch) = watcher.next_batch(ms(100)).unwrap() {
            assert!(
                !batch.paths.iter().any(|p| p == "a.txt"),
                "second batch for a.txt: {:?}",
                batch.paths
            );
        }
    }
}

#[test]
fn watcher_rejects_bad_input() {
    let missing = Path::new("/definitely/not/here/xyz");
    let err = Watcher::new(missing, Rules::new(), Debouncer::new(ms(10)))
        .err()
        .unwrap();
    assert_eq!(err.code(), "io_error");
    let dir = tempfile::tempdir().unwrap();
    let bad = Rules::new().include("[");
    let err = Watcher::new(dir.path(), bad, Debouncer::new(ms(10)))
        .err()
        .unwrap();
    assert_eq!(err.code(), "invalid_glob");
}
