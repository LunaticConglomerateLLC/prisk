//! The `prisk` command line.

use std::io::Write as _;
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::Duration;

mod cli;
mod render;
mod supervise;

/// Held while output is written. The backstop takes it before exiting, so it
/// can only fire while nothing has been written yet.
static OUTPUT_GATE: Mutex<()> = Mutex::new(());

/// The analysis process ends itself shortly after its supervisor's deadline, so
/// that it cannot outlive a supervisor that was itself killed. The supervisor
/// is what enforces the limit; this is only the backstop.
fn start_backstop(milliseconds: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(milliseconds));
        let _gate = OUTPUT_GATE.lock();
        eprintln!("prisk: abandoned by the backstop timer; no output was written");
        std::process::exit(i32::from(cli::EXIT_KILLED));
    });
}

fn main() -> ExitCode {
    let parsed = match cli::parse(std::env::args_os()) {
        Ok(parsed) => parsed,
        Err(outcome) => return finish(&outcome),
    };
    let outcome = match parsed.role() {
        cli::Role::Supervisor {
            deadline_ms,
            explicit,
        } => supervise::run(deadline_ms, explicit),
        cli::Role::Analysis { backstop_ms } => {
            start_backstop(backstop_ms);
            cli::execute(&parsed)
        }
        cli::Role::Unsupervised => cli::execute(&parsed),
    };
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
