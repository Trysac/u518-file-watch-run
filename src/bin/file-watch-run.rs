//! Thin executable wrapper over [`file_watch_run::cli::run`].

use std::io;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = file_watch_run::cli::run(
        &args,
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    std::process::exit(code);
}
