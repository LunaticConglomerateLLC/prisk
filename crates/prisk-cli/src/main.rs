//! The `prisk` command line.

use std::io::Write as _;
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::Duration;

mod cli;
mod render;

/// Held while output is written. The kill switch takes it before exiting, so
/// it can only fire while nothing has been written yet.
static OUTPUT_GATE: Mutex<()> = Mutex::new(());

fn start_kill_switch(milliseconds: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(milliseconds));
        let _gate = OUTPUT_GATE.lock();
        eprintln!("prisk: aborted by --kill-after-ms; no output was written");
        std::process::exit(i32::from(cli::EXIT_KILLED));
    });
}

fn main() -> ExitCode {
    let parsed = match cli::parse(std::env::args_os()) {
        Ok(parsed) => parsed,
        Err(outcome) => return finish(&outcome),
    };
    if let Some(milliseconds) = parsed.kill_after_ms() {
        start_kill_switch(milliseconds);
    }
    let outcome = cli::execute(&parsed);
    let _gate = OUTPUT_GATE.lock();
    finish(&outcome)
}

fn finish(outcome: &cli::Outcome) -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    let wrote = stdout
        .write_all(&outcome.stdout)
        .and_then(|()| stdout.flush());
    let _ = stderr.write_all(outcome.stderr.as_bytes());
    match wrote {
        Ok(()) => ExitCode::from(outcome.code),
        Err(_) => ExitCode::from(cli::EXIT_INTERNAL),
    }
}
