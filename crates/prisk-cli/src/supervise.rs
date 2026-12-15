//! The wall-clock limit, enforced from outside the analysis.
//!
//! libgit2 1.9.7 never returns from reading a loose object whose zlib stream is
//! truncated (libgit2/libgit2#7342, fixed only in the 2.0 release candidate). A
//! timer thread cannot interrupt native code, so the analysis runs in a second
//! process, a copy of this very executable, and this process kills it when the
//! deadline passes. Nothing is written until the child has exited by itself.
//!
//! This is the one place the workspace starts a process. The program is
//! `std::env::current_exe`, the arguments are this process's own arguments plus
//! one integer, and nothing read from a repository reaches either. A test
//! (`tests/trust.rs`) fails if any other source file starts a process.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::cli::{Outcome, BACKSTOP_GRACE_MS, EXIT_INTERNAL, EXIT_KILLED};

const NAP_START: Duration = Duration::from_millis(1);
const NAP_MAX: Duration = Duration::from_millis(20);

fn failure(code: u8, message: &str) -> Outcome {
    Outcome {
        code,
        stdout: Vec::new(),
        stderr: format!("prisk: {message}\n"),
    }
}

fn collect<R: Read + Send + 'static>(stream: Option<R>) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stream {
            let _ = stream.read_to_end(&mut bytes);
        }
        bytes
    })
}

/// Runs `prisk` again with the same arguments and returns what it produced, or
/// an exit-4 outcome with no output if it has not finished within
/// `deadline_ms`.
pub fn run(deadline_ms: u64, explicit: bool) -> Outcome {
    let Ok(exe) = std::env::current_exe() else {
        return failure(
            EXIT_INTERNAL,
            "cannot locate the prisk executable to supervise the analysis",
        );
    };
    let backstop = deadline_ms.saturating_add(BACKSTOP_GRACE_MS);
    let spawned = Command::new(exe)
        .args(std::env::args_os().skip(1))
        .arg("--backstop-ms")
        .arg(backstop.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            return failure(
                EXIT_INTERNAL,
                &format!(
                    "cannot start the supervised analysis ({:?}); nothing was analysed",
                    error.kind()
                ),
            )
        }
    };
    let stdout = collect(child.stdout.take());
    let stderr = collect(child.stderr.take());
    let deadline = Duration::from_millis(deadline_ms);
    let started = Instant::now();
    let mut nap = NAP_START;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return failure(EXIT_INTERNAL, "cannot observe the supervised analysis");
            }
        }
        if started.elapsed() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let reason = if explicit {
                format!("--kill-after-ms {deadline_ms} elapsed")
            } else {
                format!(
                    "the default limit of {deadline_ms} ms elapsed; raise it with --kill-after-ms"
                )
            };
            return failure(
                EXIT_KILLED,
                &format!("the analysis did not finish ({reason}) and was terminated; no output was written"),
            );
        }
        std::thread::sleep(nap);
        nap = (nap * 2).min(NAP_MAX);
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    match status.code().and_then(|code| u8::try_from(code).ok()) {
        Some(code) => Outcome {
            code,
            stdout,
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
        },
        None => failure(
            EXIT_INTERNAL,
            "the analysis process ended without an exit status; no output was used",
        ),
    }
}
