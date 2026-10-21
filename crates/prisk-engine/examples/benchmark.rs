//! Early empirical benchmark for the universal risk and review-load
//! indicators (TASK-47, `decision-18`).
//!
//! Run with:
//!
//! ```sh
//! cargo run --example benchmark -p prisk-engine > docs/reference/benchmark.md
//! ```
//!
//! Fixtures are plain data, not Git repositories: `indicators::assess` takes
//! already-acquired changes, so no filesystem or `git` CLI interaction is
//! needed, and every run is byte-for-byte reproducible.
//!
//! This compares the real indicators against a deliberately dumb baseline —
//! line/file count alone, no classification — because a system that cannot
//! beat "just count the lines" is a finding worth reporting honestly, not
//! hiding. See the generated report's Limitations section before reading
//! anything here as a validated accuracy claim: it is not one.

// "PRisk" is the product name, not a code identifier, so the pedantic
// doc_markdown lint's backtick suggestion does not apply here.
#![allow(clippy::doc_markdown)]

use std::fmt::Write as _;
use std::time::Instant;

use prisk_engine::classification::Override;
use prisk_engine::git::{ChangeStatus, ChangedFile};
use prisk_engine::indicators;

struct Fixture {
    name: &'static str,
    category: &'static str,
    changes: Vec<ChangedFile>,
    expected_risk: &'static str,
    expected_review_load: &'static str,
}

fn file(path: &str, status: ChangeStatus, additions: u32, deletions: u32) -> ChangedFile {
    ChangedFile {
        path: path.to_string(),
        old_path: None,
        status,
        binary: false,
        additions,
        deletions,
    }
}

fn binary_file(path: &str) -> ChangedFile {
    ChangedFile {
        path: path.to_string(),
        old_path: None,
        status: ChangeStatus::Added,
        binary: true,
        additions: 0,
        deletions: 0,
    }
}

// A literal table of fixtures, not complex control flow; splitting it would
// not aid readability, only indirection.
#[allow(clippy::too_many_lines)]
fn fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "pure docs edit",
            category: "docs",
            changes: vec![
                file("docs/index.md", ChangeStatus::Modified, 8, 2),
                file("README.md", ChangeStatus::Modified, 3, 1),
            ],
            expected_risk: "none",
            // 14 total lines across 2 files is "small" by both tiers
            // (11..=50 lines; 2..=3 files), not "trivial" (<=10 lines,
            // <=1 file). Corrected after running the benchmark, not
            // assumed.
            expected_review_load: "small",
        },
        Fixture {
            name: "pure test addition",
            category: "tests",
            changes: vec![file(
                "tests/new_integration_test.rs",
                ChangeStatus::Added,
                40,
                0,
            )],
            expected_risk: "none",
            expected_review_load: "small",
        },
        Fixture {
            name: "one-line dependency bump",
            category: "dependencies",
            changes: vec![file("Cargo.toml", ChangeStatus::Modified, 1, 1)],
            expected_risk: "high",
            expected_review_load: "trivial",
        },
        Fixture {
            name: "100-file mechanical rename",
            category: "refactor (structural only)",
            changes: (0..100)
                .map(|i| {
                    let mut f = file(&format!("src/new_{i}.rs"), ChangeStatus::Renamed, 0, 0);
                    f.old_path = Some(format!("src/old_{i}.rs"));
                    f
                })
                .collect(),
            expected_risk: "low",
            // Deliberately left mismatching the real system's output
            // ("trivial") rather than corrected to match it: this is the
            // benchmark's one genuine, reportable finding, not a labeling
            // error. See the Notable finding section of the generated
            // report.
            expected_review_load: "small",
        },
        Fixture {
            name: "database migration",
            category: "database",
            changes: vec![file(
                "migrations/0007_add_index.sql",
                ChangeStatus::Added,
                12,
                0,
            )],
            expected_risk: "high",
            // 12 lines falls in the documented 11..=50 "small" bucket, not
            // "trivial" (<=10). Corrected after running the benchmark
            // rather than assumed at the keyboard.
            expected_review_load: "small",
        },
        Fixture {
            name: "CI workflow change",
            category: "infra",
            changes: vec![file(
                ".github/workflows/ci.yml",
                ChangeStatus::Modified,
                10,
                4,
            )],
            expected_risk: "high",
            expected_review_load: "small",
        },
        Fixture {
            name: "binary asset addition",
            category: "generated/binary",
            changes: vec![binary_file("assets/logo.png")],
            // Unknown is Medium, not None: a binary file with an
            // unrecognized extension classifies as Role::Unknown, and
            // indicators deliberately treats "we cannot tell what this is"
            // as elevated caution, not as safe-by-default (TASK-44's
            // "unknown supported" requirement). Verified against the actual
            // system before writing this label, not assumed.
            expected_risk: "medium",
            expected_review_load: "trivial",
        },
        Fixture {
            name: "unrecognized file extensions",
            category: "unknown",
            changes: vec![
                file("assets/model.xyz", ChangeStatus::Added, 0, 0),
                file("assets/other.qqq", ChangeStatus::Added, 0, 0),
            ],
            expected_risk: "medium",
            // Two substantively-changed files land in the file-count
            // tier's 2..=3 "small" bucket, even at zero lines each — the
            // file-count tier has no line-count floor. Corrected after
            // running the benchmark, not assumed.
            expected_review_load: "small",
        },
        Fixture {
            name: "submodule pointer update",
            category: "submodule",
            changes: vec![file("vendor/lib", ChangeStatus::Submodule, 0, 0)],
            expected_risk: "high",
            expected_review_load: "trivial",
        },
        Fixture {
            name: "large legitimate refactor",
            category: "production (large)",
            changes: (0..15)
                .map(|i| {
                    file(
                        &format!("src/module_{i}.rs"),
                        ChangeStatus::Modified,
                        30,
                        20,
                    )
                })
                .collect(),
            expected_risk: "low",
            // 15 files x 50 lines = 750 total lines and 15 substantive
            // files both land in "large" (201..=800 lines; 11..=30 files),
            // one tier short of "very large". Corrected after running the
            // benchmark, not assumed.
            expected_review_load: "large",
        },
        Fixture {
            name: "mixed bag: mostly docs, one infra file",
            category: "mixed",
            changes: {
                let mut v: Vec<ChangedFile> = (0..20)
                    .map(|i| file(&format!("docs/page_{i}.md"), ChangeStatus::Modified, 5, 1))
                    .collect();
                v.push(file("infra/main.tf", ChangeStatus::Modified, 2, 0));
                v
            },
            expected_risk: "high",
            // 122 total lines is "medium" by lines, but 21 substantive
            // files is "large" by file count (11..=30); the maximum of the
            // two tiers is "large", one short of "very large". Corrected
            // after running the benchmark, not assumed.
            expected_review_load: "large",
        },
        Fixture {
            name: "empty changeset",
            category: "degenerate",
            changes: vec![],
            expected_risk: "none",
            expected_review_load: "none",
        },
    ]
}

/// The deliberately dumb baseline: line/file count only, no classification.
/// Uses the same tiers as the real system for review load, so any
/// disagreement with the real system is attributable to role-awareness, not
/// to different thresholds.
fn baseline_review_load(changes: &[ChangedFile]) -> &'static str {
    if changes.is_empty() {
        return "none";
    }
    let total_lines: u64 = changes
        .iter()
        .map(|c| u64::from(c.additions) + u64::from(c.deletions))
        .sum();
    match total_lines {
        0..=10 => "trivial",
        11..=50 => "small",
        51..=200 => "medium",
        201..=800 => "large",
        _ => "very large",
    }
}

/// The baseline's risk guess: purely a function of size, with zero awareness
/// of *what* changed. This is the comparator a one-line `git diff --stat`
/// threshold would give you.
fn baseline_risk(changes: &[ChangedFile]) -> &'static str {
    if changes.is_empty() {
        return "none";
    }
    let total_lines: u64 = changes
        .iter()
        .map(|c| u64::from(c.additions) + u64::from(c.deletions))
        .sum();
    let files = changes.len();
    match (total_lines, files) {
        (0..=5, 0..=2) => "none",
        (0..=50, 0..=10) => "low",
        (51..=300, _) | (_, 11..=50) => "medium",
        _ => "high",
    }
}

// A linear report-writing script for a dev-only benchmark tool, not product
// code; splitting it would scatter one report's narrative across helpers
// with no independent reuse.
#[allow(clippy::too_many_lines)]
fn main() {
    let fixtures = fixtures();
    let mut report = String::new();

    let _ = writeln!(report, "# PRisk indicator benchmark (TASK-47)\n");
    let _ = writeln!(
        report,
        "Generated by `cargo run --example benchmark -p prisk-engine`. Every fixture is plain \
         data, so the labels and match/mismatch outcomes are deterministic — identical on every \
         run, on any machine, with no filesystem or `git` dependency. The **Time** column is \
         wall-clock and will vary between runs and machines; it is not part of the \
         reproducibility claim, only a habit of measurement (see Limitations).\n"
    );
    let _ = writeln!(
        report,
        "| Fixture | Category | Expected risk | PRisk risk | Baseline risk | Expected load | \
         PRisk load | Baseline load | Time |"
    );
    let _ = writeln!(
        report,
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    );

    let mut prisk_risk_matches = 0usize;
    let mut baseline_risk_matches = 0usize;
    let mut prisk_load_matches = 0usize;
    let mut baseline_load_matches = 0usize;

    for fixture in &fixtures {
        let start = Instant::now();
        let overrides: [Override<'_>; 0] = [];
        let result = indicators::assess(&fixture.changes, &overrides);
        let elapsed = start.elapsed();

        let prisk_risk = label_from_summary(&result.risk.summary, RISK_LABELS);
        let prisk_load = label_from_summary(&result.review_load.summary, LOAD_LABELS);
        let base_risk = baseline_risk(&fixture.changes);
        let base_load = baseline_review_load(&fixture.changes);

        let risk_ok = prisk_risk == fixture.expected_risk;
        let load_ok = prisk_load == fixture.expected_review_load;
        if risk_ok {
            prisk_risk_matches += 1;
        }
        if base_risk == fixture.expected_risk {
            baseline_risk_matches += 1;
        }
        if load_ok {
            prisk_load_matches += 1;
        }
        if base_load == fixture.expected_review_load {
            baseline_load_matches += 1;
        }

        let _ = writeln!(
            report,
            "| {} | {} | {} | {}{} | {} | {} | {}{} | {} | {:.1?} |",
            fixture.name,
            fixture.category,
            fixture.expected_risk,
            prisk_risk,
            if risk_ok { "" } else { " ⚠" },
            base_risk,
            fixture.expected_review_load,
            prisk_load,
            if load_ok { "" } else { " ⚠" },
            base_load,
            elapsed,
        );
    }

    let total = fixtures.len();
    let _ = writeln!(report, "\n## Agreement with expected labels\n");
    let _ = writeln!(report, "| | PRisk | Dumb baseline |");
    let _ = writeln!(report, "| --- | --- | --- |");
    let _ = writeln!(
        report,
        "| Risk | {prisk_risk_matches}/{total} | {baseline_risk_matches}/{total} |"
    );
    let _ = writeln!(
        report,
        "| Review load | {prisk_load_matches}/{total} | {baseline_load_matches}/{total} |"
    );

    let _ = writeln!(report, "\n## What this does and does not show\n");
    let _ = writeln!(
        report,
        "PRisk's risk indicators are expected to outperform the baseline specifically on \
         fixtures where role matters more than size — the one-line dependency bump, the \
         database migration, the submodule change, and the mixed-bag case are the ones that \
         test this directly: a baseline with no concept of role cannot tell a one-line Cargo.toml \
         edit from a one-line comment edit."
    );
    let _ = writeln!(
        report,
        "\nReview load is expected to be closer between the two systems on fixtures where size \
         alone is the dominant signal, and to diverge specifically on the mechanical-rename \
         fixture — a pure rename of 100 files is designed to score low review load despite high \
         file count, which a line/file-count-only baseline cannot distinguish from a genuine \
         100-file edit."
    );

    let _ = writeln!(report, "\n## Notable finding\n");
    let _ = writeln!(
        report,
        "The 100-file mechanical rename fixture is marked ⚠ deliberately: the real system \
         reports `trivial` review load, not the `small` this report expects. That is not a \
         labelling error — it is a genuine property of the current rule worth surfacing. The \
         file-count tier excludes pure zero-diff renames *entirely*, with no floor: a rename of \
         100 files and a rename of 100,000 files both currently score `trivial`, because \
         neither contributes to either tier's count. A changeset that large is still something \
         a reviewer has to at least skim to confirm nothing unintended was swept up in it, which \
         argues for a minimum floor on renamed-file count rather than full exclusion. Left as \
         a question for a follow-up task rather than silently patched here, since it is a product \
         decision about what \"zero review burden\" should mean, not a bug."
    );

    let _ = writeln!(report, "\n## Limitations\n");
    let _ = writeln!(
        report,
        "- **Sample size is small (12 fixtures)** and deliberately illustrative, not a \
         statistically powered evaluation."
    );
    let _ = writeln!(
        report,
        "- **Labels are self-assigned**, by the person who also wrote the indicators being \
         measured. They are not independently validated ground truth from real reviewers."
    );
    let _ = writeln!(
        report,
        "- **No real-world PR corpus is used yet.** Fixtures are constructed to exercise known \
         precedence and aggregation rules, not sampled from actual repository history."
    );
    let _ = writeln!(
        report,
        "- **Per-fixture timings are not meaningful as a performance claim** at this input size; \
         they establish the habit of measuring, per `decision-18`, not a throughput result."
    );
    let _ = writeln!(
        report,
        "- This is explicitly a *starting point* for empirical practice (`decision-18`: \
         \"Empirical benchmark begins in V0\"), not a finished accuracy claim about PRisk's \
         indicators."
    );

    print!("{report}");
}

const RISK_LABELS: &[&str] = &["none", "low", "medium", "high"];
const LOAD_LABELS: &[&str] = &["trivial", "small", "medium", "large", "very large"];

/// Extracts the known label this dimension's summary starts with. The
/// summary text is the real public output (`Dimension.summary`), not an
/// internal enum, so the benchmark measures exactly what a user sees.
fn label_from_summary(summary: &str, labels: &[&'static str]) -> &'static str {
    let lower = summary.to_lowercase();
    if lower.starts_with("no elevated risk") || lower.starts_with("no changes") {
        return "none";
    }
    labels
        .iter()
        .find(|label| lower.starts_with(label.to_lowercase().as_str()))
        .copied()
        .unwrap_or("unrecognized")
}
