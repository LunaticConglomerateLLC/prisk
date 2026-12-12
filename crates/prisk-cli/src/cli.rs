//! Argument parsing and command execution, free of process-level effects.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use prisk_core::assess::assess;
use prisk_core::limits::Limits;
use prisk_git::{acquire, AcquireOptions};

use crate::render;

pub const EXIT_OK: u8 = 0;
pub const EXIT_INTERNAL: u8 = 1;
pub const EXIT_USAGE: u8 = 2;
pub const EXIT_INPUT: u8 = 3;
pub const EXIT_KILLED: u8 = 4;
pub const EXIT_GAPS: u8 = 5;

const SCHEMA: &str = include_str!("../../../schema/prisk-facts-1.schema.json");

#[derive(Debug, Parser)]
#[command(
    name = "prisk",
    version,
    about = "Deterministic, offline facts about a Git changeset"
)]
#[command(subcommand_required = true, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Emit the facts about the changes between two Git references
    Facts(FactsArgs),
    /// Print the JSON Schema of the facts document
    Schema,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Json,
    Text,
}

#[derive(Debug, Args)]
struct FactsArgs {
    /// The base reference; the diff starts at its merge base with the head
    #[arg(long)]
    base: String,
    /// The head reference
    #[arg(long)]
    head: String,
    /// The repository (or a directory inside it)
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    /// Output format; `text` is rendered from the JSON document only
    #[arg(long, value_enum, default_value_t = Format::Json)]
    format: Format,
    /// Exit with status 5 when any path was not fully analysed
    #[arg(long)]
    fail_on_gaps: bool,
    /// Abort without output after this many milliseconds
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
    kill_after_ms: Option<u64>,
}

/// What a run produced; nothing is written until the caller decides to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub code: u8,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl Outcome {
    fn ok(stdout: Vec<u8>) -> Self {
        Outcome {
            code: EXIT_OK,
            stdout,
            stderr: String::new(),
        }
    }

    fn failure(code: u8, message: &str) -> Self {
        Outcome {
            code,
            stdout: Vec::new(),
            stderr: format!("prisk: {message}\n"),
        }
    }
}

#[derive(Debug)]
pub struct Parsed(Cli);

impl Parsed {
    pub fn kill_after_ms(&self) -> Option<u64> {
        match &self.0.command {
            Command::Facts(args) => args.kill_after_ms,
            Command::Schema => None,
        }
    }
}

pub fn parse<I, T>(args: I) -> Result<Parsed, Outcome>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match Cli::try_parse_from(args) {
        Ok(cli) => Ok(Parsed(cli)),
        Err(error) => {
            let rendered = error.render().to_string();
            if error.use_stderr() {
                Err(Outcome {
                    code: EXIT_USAGE,
                    stdout: Vec::new(),
                    stderr: rendered,
                })
            } else {
                Err(Outcome::ok(rendered.into_bytes()))
            }
        }
    }
}

pub fn execute(parsed: &Parsed) -> Outcome {
    match &parsed.0.command {
        Command::Schema => Outcome::ok(SCHEMA.as_bytes().to_vec()),
        Command::Facts(args) => facts(args),
    }
}

fn facts(args: &FactsArgs) -> Outcome {
    let options = AcquireOptions::default();
    let changeset = match acquire(&args.repo, &args.base, &args.head, &options) {
        Ok(changeset) => changeset,
        Err(error) => return Outcome::failure(EXIT_INPUT, &error.to_string()),
    };
    let document = match assess(changeset, &Limits::default(), env!("CARGO_PKG_VERSION")) {
        Ok(document) => document,
        Err(error) => return Outcome::failure(EXIT_INPUT, &error.to_string()),
    };
    let json = document.to_json();
    let mut stdout = match args.format {
        Format::Json => json.to_canonical_bytes(),
        Format::Text => render::text(&json).into_bytes(),
    };
    stdout.push(b'\n');
    let code = if args.fail_on_gaps && document.summary_gaps() > 0 {
        EXIT_GAPS
    } else {
        EXIT_OK
    };
    Outcome {
        code,
        stdout,
        stderr: String::new(),
    }
}

#[cfg(test)]
mod tests;
