//! PRisk command-line interface.
//!
//! A thin wrapper over `prisk_engine::orchestrate` — all comparison, analysis
//! and reporting logic lives in the engine, so the CLI and the future GitHub
//! Action adapter stay identical in behavior by construction, not by
//! discipline.

// "PRisk" is the product name, not a code identifier, so the pedantic
// doc_markdown lint's backtick suggestion does not apply here.
#![allow(clippy::doc_markdown)]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{ArgGroup, Parser, Subcommand, ValueEnum};
use prisk_engine::git::RefComparisonMode;
use prisk_engine::orchestrate::{self, ComparisonRequest};

#[derive(Parser)]
#[command(
    name = "prisk",
    version,
    about = "Offline-first change-intelligence for pull requests.",
    long_about = "PRisk assesses a changeset's risk and review load without \
                   requiring network access or an account. See \
                   https://lunaticconglomeratellc.github.io/prisk/ for the \
                   full assessment-snapshot contract."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Assess a changeset and report risk, review load, and priorities.
    Assess(AssessArgs),
}

#[derive(clap::Args)]
#[command(group(
    ArgGroup::new("comparison").required(true).args(["base", "staged"])
))]
struct AssessArgs {
    /// Path to the Git repository to analyze.
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Base revision to compare against. --head defaults to HEAD when only
    /// --base is given.
    #[arg(long)]
    base: Option<String>,

    /// Head revision to compare. Requires --base.
    #[arg(long, requires = "base")]
    head: Option<String>,

    /// Compare the index against HEAD (what would be committed right now)
    /// instead of two explicit revisions.
    #[arg(long, conflicts_with_all = ["base", "head"])]
    staged: bool,

    /// How to compare --base and --head. Ignored with --staged.
    #[arg(long, value_enum, default_value_t = ModeArg::MergeBase)]
    mode: ModeArg,

    /// Output format.
    #[arg(long, value_enum, default_value_t = FormatArg::Text)]
    format: FormatArg,

    /// Maximum number of priorities shown in text output. Has no effect on
    /// JSON output, which includes every finding.
    #[arg(long, default_value_t = 3)]
    max_priorities: usize,
}

#[derive(ValueEnum, Clone, Copy)]
enum ModeArg {
    MergeBase,
    TwoDot,
}

#[derive(ValueEnum, Clone, Copy)]
enum FormatArg {
    Text,
    Json,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Assess(args) => run_assess(&args),
    }
}

fn run_assess(args: &AssessArgs) -> ExitCode {
    let request = if args.staged {
        ComparisonRequest::Staged
    } else {
        // clap's ArgGroup guarantees `base` is present whenever `staged` is
        // false; this is a contract the CLI's own argument parser enforces,
        // not an assumption this code makes independently.
        let Some(base) = &args.base else {
            eprintln!("error: internal: --base missing despite required argument group");
            return ExitCode::FAILURE;
        };
        ComparisonRequest::Refs {
            base: base.clone(),
            head: args.head.clone().unwrap_or_else(|| "HEAD".to_string()),
            mode: match args.mode {
                ModeArg::MergeBase => RefComparisonMode::MergeBase,
                ModeArg::TwoDot => RefComparisonMode::TwoDot,
            },
        }
    };

    // Set automatically on every GitHub-hosted runner; reading it here keeps
    // the engine itself environment-agnostic (it accepts a plain
    // `Option<&str>` and does not know or care where it came from).
    let declared_actor = std::env::var("GITHUB_ACTOR").ok();
    let result = match orchestrate::assess_repository(
        &args.repo,
        &request,
        &[],
        declared_actor.as_deref(),
    ) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };

    match args.format {
        FormatArg::Json => match serde_json::to_string_pretty(&result.snapshot) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: failed to serialize snapshot: {error}");
                ExitCode::FAILURE
            }
        },
        FormatArg::Text => {
            print!(
                "{}",
                prisk_engine::reporting::render_text(
                    &result.snapshot,
                    &result.prioritized_findings,
                    args.max_priorities,
                )
            );
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
use clap::CommandFactory as _;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_without_panicking() {
        Cli::command().debug_assert();
    }
}
