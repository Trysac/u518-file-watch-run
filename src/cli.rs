//! The command line, as a function over its streams.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::slice::Iter;
use std::time::Duration;

use crate::debounce::Debouncer;
use crate::error::WatchError;
use crate::rules::Rules;
use crate::runner::{OnBusy, RunReport, Runner};
use crate::watcher::Watcher;

const USAGE: &str = "usage: trysac-file-watch-run [--glob GLOB]... [--ignore GLOB]... [--no-gitignore] [--root DIR] [--debounce MS] [--max-wait MS] [--on-busy restart|queue|ignore] [--max-runs N] -- COMMAND [ARGS]...";

struct Options {
    globs: Vec<String>,
    ignores: Vec<String>,
    gitignore: bool,
    root: PathBuf,
    debounce: Duration,
    max_wait: Option<Duration>,
    on_busy: OnBusy,
    max_runs: Option<u64>,
    command: Vec<String>,
}

fn next_value<'a>(it: &mut Iter<'a, String>, name: &str) -> Result<&'a str, WatchError> {
    it.next()
        .map(String::as_str)
        .ok_or_else(|| WatchError::Usage(format!("{name} needs a value")))
}

fn number(value: &str, name: &str) -> Result<u64, WatchError> {
    value.parse::<u64>().map_err(|_| {
        WatchError::Usage(WatchError::clip(&format!(
            "{name} needs a whole number, got {value}"
        )))
    })
}

fn parse(args: &[String]) -> Result<Option<Options>, WatchError> {
    let mut o = Options {
        globs: Vec::new(),
        ignores: Vec::new(),
        gitignore: true,
        root: PathBuf::from("."),
        debounce: Duration::from_millis(200),
        max_wait: None,
        on_busy: OnBusy::Restart,
        max_runs: None,
        command: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--" => {
                o.command = it.by_ref().cloned().collect();
                break;
            }
            "--glob" => o.globs.push(next_value(&mut it, "--glob")?.to_string()),
            "--ignore" => o.ignores.push(next_value(&mut it, "--ignore")?.to_string()),
            "--no-gitignore" => o.gitignore = false,
            "--root" => o.root = PathBuf::from(next_value(&mut it, "--root")?),
            "--debounce" => {
                let ms = number(next_value(&mut it, "--debounce")?, "--debounce")?;
                o.debounce = Duration::from_millis(ms);
            }
            "--max-wait" => {
                let ms = number(next_value(&mut it, "--max-wait")?, "--max-wait")?;
                o.max_wait = Some(Duration::from_millis(ms));
            }
            "--max-runs" => {
                o.max_runs = Some(number(next_value(&mut it, "--max-runs")?, "--max-runs")?);
            }
            "--on-busy" => {
                o.on_busy = match next_value(&mut it, "--on-busy")? {
                    "restart" => OnBusy::Restart,
                    "queue" => OnBusy::Queue,
                    "ignore" => OnBusy::Ignore,
                    other => {
                        return Err(WatchError::Usage(WatchError::clip(&format!(
                            "unknown --on-busy value {other}"
                        ))));
                    }
                };
            }
            other => {
                return Err(WatchError::Usage(WatchError::clip(&format!(
                    "unknown option {other}"
                ))));
            }
        }
    }
    if o.command.is_empty() {
        return Err(WatchError::NoCommand);
    }
    Ok(Some(o))
}

fn describe(report: &RunReport) -> String {
    if report.killed {
        format!("run {}: killed", report.run)
    } else if let Some(code) = report.code {
        format!("run {}: exit {code}", report.run)
    } else {
        format!("run {}: signal", report.run)
    }
}

fn execute(o: &Options, stdout: &mut dyn Write) -> Result<(), WatchError> {
    let mut rules = Rules::new().respect_gitignore(o.gitignore);
    for glob in &o.globs {
        rules = rules.include(glob);
    }
    for glob in &o.ignores {
        rules = rules.exclude(glob);
    }
    let mut debouncer = Debouncer::new(o.debounce);
    if let Some(max_wait) = o.max_wait {
        debouncer = debouncer.with_max_wait(max_wait);
    }
    let mut watcher = Watcher::new(&o.root, rules, debouncer)?;
    let mut runner = Runner::new(&o.command, o.on_busy)?;
    let mut finished = 0u64;
    loop {
        let mut reports = Vec::new();
        if let Some(batch) = watcher.next_batch(Duration::from_millis(50))? {
            reports.extend(runner.submit(&batch)?);
        }
        reports.extend(runner.poll()?);
        for report in &reports {
            writeln!(stdout, "{}", describe(report)).map_err(|e| WatchError::io(&e))?;
            stdout.flush().map_err(|e| WatchError::io(&e))?;
            finished += 1;
        }
        if o.max_runs.is_some_and(|m| finished >= m) {
            return Ok(());
        }
    }
}

/// Runs the program and returns its exit code: 0 on success, 1 on a runtime failure and
/// 2 on a usage error such as a missing command.
pub fn run(
    args: &[String],
    _stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let options = match parse(args) {
        Ok(Some(o)) => o,
        Ok(None) => {
            let _ = writeln!(stdout, "{USAGE}");
            return 0;
        }
        Err(e) => {
            let _ = writeln!(stderr, "error: {e}\n{USAGE}");
            return 2;
        }
    };
    match execute(&options, stdout) {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(stderr, "error: {e}");
            1
        }
    }
}
