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
use prisk_engine::external_reports::ReportInput;
use prisk_engine::git::RefComparisonMode;
use prisk_engine::orchestrate::{self, BaseTrust, ComparisonRequest};
use prisk_engine::snapshot::AssessmentSnapshot;
use prisk_engine::snapshot::ReportFormat;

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
    /// Compare two previously saved assessment snapshots (e.g. across two
    /// CI runs on the same pull request) for a material risk or
    /// review-load change.
    Compare(CompareArgs),
}

#[derive(clap::Args)]
struct CompareArgs {
    /// Path to a previously saved assessment snapshot (`--format json`
    /// output from a prior `prisk assess` run).
    #[arg(long)]
    previous: PathBuf,

    /// Path to the current assessment snapshot to compare against.
    #[arg(long)]
    current: PathBuf,

    /// Output format.
    #[arg(long, value_enum, default_value_t = FormatArg::Text)]
    format: FormatArg,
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

    /// GitHub owner/repo for an optional authenticated protected-base check.
    /// Requires --github-base-branch and --base; never accepts a trust boolean.
    #[arg(long, requires_all = ["base", "github_base_branch"])]
    github_repo: Option<String>,

    /// Name of the protected branch whose current commit must match --base.
    /// Requires --github-repo and --base. Needs gh CLI authentication.
    #[arg(long, requires_all = ["base", "github_repo"])]
    github_base_branch: Option<String>,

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

    /// Maximum number of priorities shown in text output. JSON contains all
    /// evidence but does not serialize the ranked presentation list.
    #[arg(long, default_value_t = 3)]
    max_priorities: usize,

    /// Optional external report (SARIF 2.1.0 by default). Repeat to mix
    /// formats; use --lcov/--junit for explicit coverage/test inputs.
    #[arg(long = "report", value_name = "FILE")]
    reports: Vec<PathBuf>,

    /// Optional LCOV coverage report. Repeat for multiple files.
    #[arg(long = "lcov", value_name = "FILE")]
    lcov: Vec<PathBuf>,

    /// Optional JUnit XML test report. Repeat for multiple files.
    #[arg(long = "junit", value_name = "FILE")]
    junit: Vec<PathBuf>,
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
        Command::Compare(args) => run_compare(&args),
    }
}

fn run_assess(args: &AssessArgs) -> ExitCode {
    let attested_sha = args
        .base
        .as_deref()
        .zip(args.github_repo.as_deref())
        .zip(args.github_base_branch.as_deref())
        .and_then(|((base, repo), branch)| verify_protected_base(&args.repo, base, repo, branch));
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
            // Pin a verified ref to its SHA before assessment: a moving local
            // branch must not change between authentication and policy read.
            base: attested_sha.clone().unwrap_or_else(|| base.clone()),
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
    let reports: Vec<ReportInput> = args
        .reports
        .iter()
        .map(|path| ReportInput::new(path.clone(), ReportFormat::Sarif))
        .chain(
            args.lcov
                .iter()
                .map(|path| ReportInput::new(path.clone(), ReportFormat::Lcov)),
        )
        .chain(
            args.junit
                .iter()
                .map(|path| ReportInput::new(path.clone(), ReportFormat::Junit)),
        )
        .collect();
    let result = match orchestrate::assess_repository_with_reports(
        &args.repo,
        &request,
        &[],
        declared_actor.as_deref(),
        if attested_sha.is_some() {
            BaseTrust::AttestedProtected
        } else {
            BaseTrust::Unverified
        },
        &reports,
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

fn verify_protected_base(
    repo_path: &std::path::Path,
    base: &str,
    repo: &str,
    branch: &str,
) -> Option<String> {
    let (owner, name) = repo.split_once('/')?;
    if ![owner, name].iter().all(|part| {
        !part.is_empty()
            && *part != "."
            && *part != ".."
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    }) || name.contains('/')
        || branch.is_empty()
        || matches!(branch, "." | "..")
    {
        eprintln!(
            "warning: invalid GitHub repository or branch; critical-path policy is not applied"
        );
        return None;
    }
    let Ok((local_sha, checkout_root)) =
        prisk_engine::git::Repository::open(repo_path).and_then(|local| {
            let resolved_sha = local.resolve(base)?.resolved_sha;
            Ok((resolved_sha, local.checkout_path().to_path_buf()))
        })
    else {
        return None; // The assessment reports the revision error itself.
    };
    let encoded_branch = branch
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect::<String>();
    // Never resolve an executable from the analyzed checkout (even via PATH
    // or a symlink). An untrusted PR can add a binary named `gh` there.
    let Some((gh, safe_path)) = trusted_gh(&checkout_root) else {
        eprintln!("warning: trusted gh CLI unavailable; critical-path policy is not applied");
        return None;
    };
    let response = std::process::Command::new(gh)
        // gh must not be able to resolve helper programs from the candidate
        // worktree either, even when the caller's PATH contains that worktree.
        .env("PATH", safe_path)
        .env("GH_PROMPT_DISABLED", "1")
        .args([
            "api",
            "--hostname",
            "github.com",
            &format!("repos/{repo}/branches/{encoded_branch}"),
        ])
        .output();
    let Ok(response) = response else {
        eprintln!(
            "warning: GitHub branch verification unavailable; critical-path policy is not applied"
        );
        return None;
    };
    let branch = if response.status.success() {
        serde_json::from_slice::<serde_json::Value>(&response.stdout).ok()
    } else {
        None
    };
    if branch.is_some_and(|branch| {
        branch.get("protected").and_then(serde_json::Value::as_bool) == Some(true)
            && branch
                .pointer("/commit/sha")
                .and_then(serde_json::Value::as_str)
                == Some(&local_sha)
    }) {
        Some(local_sha)
    } else {
        eprintln!("warning: GitHub branch protection or base SHA not verified; critical-path policy is not applied");
        None
    }
}

fn trusted_gh(checkout_root: &std::path::Path) -> Option<(PathBuf, std::ffi::OsString)> {
    let checkout_root = std::fs::canonicalize(checkout_root).ok()?;
    let safe_dirs: Vec<_> = std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|dir| {
            std::fs::canonicalize(dir).is_ok_and(|path| !path.starts_with(&checkout_root))
        })
        .collect();
    let gh = safe_dirs.iter().find_map(|dir| {
        let candidate = std::fs::canonicalize(dir.join("gh")).ok()?;
        (candidate.is_file() && !candidate.starts_with(&checkout_root)).then_some(candidate)
    })?;
    Some((gh, std::env::join_paths(safe_dirs).ok()?))
}

fn run_compare(args: &CompareArgs) -> ExitCode {
    let previous = match load_snapshot(&args.previous) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            eprintln!("error: reading --previous: {error}");
            return ExitCode::FAILURE;
        }
    };
    let current = match load_snapshot(&args.current) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            eprintln!("error: reading --current: {error}");
            return ExitCode::FAILURE;
        }
    };

    let outcome = prisk_engine::compare::compare(&previous, &current);

    match args.format {
        FormatArg::Json => match serde_json::to_string_pretty(&outcome) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: failed to serialize comparison: {error}");
                ExitCode::FAILURE
            }
        },
        FormatArg::Text => {
            print!(
                "{}",
                prisk_engine::reporting::render_comparison_text(&outcome)
            );
            ExitCode::SUCCESS
        }
    }
}

fn load_snapshot(path: &PathBuf) -> std::io::Result<AssessmentSnapshot> {
    let contents = std::fs::read_to_string(path)?;
    serde_json::from_str(&contents)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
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
