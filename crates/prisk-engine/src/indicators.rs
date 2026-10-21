//! Universal risk and review-load indicators.
//!
//! "Universal" means language-independent: these rules work from Git
//! acquisition ([`crate::git`]) and path classification
//! ([`crate::classification`]) alone, with no syntax analysis. Language-aware
//! metrics (complexity, structural analysis) are a separate, later layer.
//!
//! Every numeric fact — a line count, a file count — is recorded as
//! [`Reliability::Measured`] evidence. Every judgment that turns a fact into
//! a severity (a role implying elevated risk, a line count implying review
//! burden) is recorded as [`Reliability::Heuristic`]. **The severity
//! thresholds below are heuristic defaults pending empirical calibration**
//! (`decision-18`), not validated probabilities — nothing here claims a
//! defect likelihood.
//!
//! # Aggregation principle
//!
//! Both risk and review load aggregate by **maximum**, never by average or
//! weighted blend. One `Database`-role file among a hundred `Docs` files
//! still reads as elevated risk; that is a property of the aggregation rule,
//! not an incidental outcome.

use std::fmt::Write as _;

use crate::classification::{self, Override, Role};
use crate::git::{ChangeStatus, ChangedFile};
use crate::snapshot::{Dimension, Evidence, Location, Reliability, TrustLevel};

/// An ordinal severity level. Deliberately not a numeric score: ordinal
/// categories cannot be averaged into a false precision the way numbers
/// invite being averaged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// No indication of elevated risk or load.
    None,
    Low,
    Medium,
    High,
}

impl Severity {
    fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// The result of running universal indicators over a set of changes:
/// the risk and review-load dimensions, plus the evidence that supports
/// them. `evidence` is returned alongside rather than embedded in each
/// `Dimension`, matching how [`crate::snapshot::AssessmentSnapshot`] itself
/// is shaped — a `Dimension`'s `evidence_indices` point into this vector.
#[derive(Debug, Clone)]
pub struct Indicators {
    pub risk: Dimension,
    pub review_load: Dimension,
    pub evidence: Vec<Evidence>,
    /// Every file with a non-[`Severity::None`] risk signal, sorted most
    /// severe first with ties broken by path for deterministic output.
    /// Callers presenting a bounded list (a CLI's "top N priorities") take a
    /// prefix of this rather than re-deriving severity from evidence text.
    pub prioritized_findings: Vec<PriorityFinding>,
}

/// One file's risk contribution, ranked for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorityFinding {
    pub path: String,
    pub severity: Severity,
    pub reason: &'static str,
}

/// Runs universal risk and review-load indicators over `changes`,
/// classifying each path with `overrides` applied.
#[must_use]
pub fn assess(changes: &[ChangedFile], overrides: &[Override<'_>]) -> Indicators {
    if changes.is_empty() {
        return Indicators {
            risk: Dimension {
                summary: "No changes to assess.".to_string(),
                evidence_indices: vec![],
            },
            review_load: Dimension {
                summary: "No changes to review.".to_string(),
                evidence_indices: vec![],
            },
            evidence: vec![],
            prioritized_findings: vec![],
        };
    }

    let mut evidence = Vec::new();
    let ((risk_summary, _overall_severity, prioritized_findings), risk_indices) =
        assess_risk(changes, overrides, &mut evidence);
    let (review_load_summary, load_indices) = assess_review_load(changes, &mut evidence);

    Indicators {
        risk: Dimension {
            summary: risk_summary,
            evidence_indices: risk_indices,
        },
        review_load: Dimension {
            summary: review_load_summary,
            evidence_indices: load_indices,
        },
        evidence,
        prioritized_findings,
    }
}

fn role_baseline_severity(role: Role) -> Severity {
    match role {
        Role::Database | Role::Infra | Role::Dependencies => Severity::High,
        // Config and Unknown share a severity today, but are kept as
        // separate arms deliberately: an unclassified path is flagged
        // because we lack information, while Config is flagged because of
        // what it is. They are likely to diverge once calibrated.
        Role::Config | Role::Unknown => Severity::Medium,
        Role::Production | Role::Generated => Severity::Low,
        Role::Tests | Role::Docs => Severity::None,
    }
}

struct FileRisk {
    path: String,
    severity: Severity,
    reason: &'static str,
    role: Role,
}

#[allow(clippy::too_many_lines)]
fn assess_risk(
    changes: &[ChangedFile],
    overrides: &[Override<'_>],
    evidence: &mut Vec<Evidence>,
) -> ((String, Severity, Vec<PriorityFinding>), Vec<usize>) {
    let mut per_file = Vec::with_capacity(changes.len());

    for change in changes {
        let role = classification::classify(&change.path, overrides);
        let mut severity = role_baseline_severity(role);
        let mut reason: &'static str = match role {
            Role::Database => "database role",
            Role::Infra => "infrastructure role",
            Role::Dependencies => "dependency role",
            Role::Config => "configuration role",
            Role::Unknown => "unclassified path",
            Role::Production | Role::Generated => "production code",
            Role::Tests | Role::Docs => "non-production role",
        };

        if change.status == ChangeStatus::Submodule && severity < Severity::High {
            severity = Severity::High;
            reason = "submodule boundary change";
        }
        if change.status == ChangeStatus::Deleted && severity < Severity::Low {
            severity = Severity::Low;
            reason = "file deleted";
        }

        per_file.push(FileRisk {
            path: change.path.clone(),
            severity,
            reason,
            role,
        });
    }

    // Maximum, not average: the overall severity is whatever the single
    // riskiest file contributes. This is what keeps a critical finding from
    // being diluted by surrounding low-risk changes.
    let overall = per_file
        .iter()
        .map(|f| f.severity)
        .max()
        .unwrap_or(Severity::None);

    let mut indices = Vec::new();
    let mut contributing_at_overall = Vec::new();
    let mut unknown_count = 0usize;

    for file in &per_file {
        if file.role == Role::Unknown {
            unknown_count += 1;
        }
        if file.severity == Severity::None {
            continue;
        }
        let start = evidence.len();
        evidence.push(Evidence {
            source: "native:classification".to_string(),
            trust: TrustLevel::Native,
            location: Some(Location {
                path: file.path.clone(),
                line: None,
            }),
            metric: "risk_role".to_string(),
            before: None,
            after: Some(format!("{:?}", file.role)),
            reliability: Reliability::Heuristic,
            limitations: vec![
                "Role-to-severity mapping is a heuristic default pending empirical calibration."
                    .to_string(),
            ],
        });
        indices.push(start);
        if file.severity == overall {
            contributing_at_overall.push((file.path.clone(), file.reason));
        }
    }

    if unknown_count > 0 {
        let start = evidence.len();
        evidence.push(Evidence {
            source: "native:classification".to_string(),
            trust: TrustLevel::Native,
            location: None,
            metric: "unclassified_file_count".to_string(),
            before: None,
            after: Some(unknown_count.to_string()),
            reliability: Reliability::Measured,
            limitations: vec![
                "A path not matching any known classification rule is a coverage gap, not a \
                 clean result; it is treated as at least medium risk rather than ignored."
                    .to_string(),
            ],
        });
        indices.push(start);
    }

    let summary = if overall == Severity::None {
        "No elevated risk indicators found.".to_string()
    } else {
        let mut clauses: Vec<String> = contributing_at_overall
            .iter()
            .take(3)
            .map(|(path, reason)| format!("{path} ({reason})"))
            .collect();
        if contributing_at_overall.len() > 3 {
            clauses.push(format!("and {} more", contributing_at_overall.len() - 3));
        }
        let mut summary = format!(
            "{} risk: {}.",
            capitalize(overall.label()),
            clauses.join(", ")
        );
        if unknown_count > 0 {
            let _ = write!(
                summary,
                " {unknown_count} file(s) could not be classified; treated as at least \
                 medium risk rather than assumed safe."
            );
        }
        summary
    };

    let mut prioritized_findings: Vec<PriorityFinding> = per_file
        .iter()
        .filter(|f| f.severity != Severity::None)
        .map(|f| PriorityFinding {
            path: f.path.clone(),
            severity: f.severity,
            reason: f.reason,
        })
        .collect();
    // Most severe first; ties broken by path so output is deterministic
    // regardless of iteration order, which matters for reproducible fixtures
    // (the CLI's deterministic-output requirement).
    prioritized_findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.path.cmp(&b.path))
    });

    ((summary, overall, prioritized_findings), indices)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum LoadTier {
    Trivial,
    Small,
    Medium,
    Large,
    VeryLarge,
}

impl LoadTier {
    fn label(self) -> &'static str {
        match self {
            Self::Trivial => "trivial",
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::VeryLarge => "very large",
        }
    }
}

fn tier_by_lines(lines: u64) -> LoadTier {
    match lines {
        0..=10 => LoadTier::Trivial,
        11..=50 => LoadTier::Small,
        51..=200 => LoadTier::Medium,
        201..=800 => LoadTier::Large,
        _ => LoadTier::VeryLarge,
    }
}

fn tier_by_files(files: usize) -> LoadTier {
    match files {
        0..=1 => LoadTier::Trivial,
        2..=3 => LoadTier::Small,
        4..=10 => LoadTier::Medium,
        11..=30 => LoadTier::Large,
        _ => LoadTier::VeryLarge,
    }
}

fn assess_review_load(
    changes: &[ChangedFile],
    evidence: &mut Vec<Evidence>,
) -> (String, Vec<usize>) {
    let total_lines: u64 = changes
        .iter()
        .map(|c| u64::from(c.additions) + u64::from(c.deletions))
        .sum();

    // A pure rename with no line-level change (additions == deletions == 0)
    // is mechanical to review — a diff tool shows it as a clean rename, not
    // content to read — so it is excluded from the file-count tier
    // specifically. It still counts toward `total_lines` (trivially, as 0),
    // so it is not hidden from the data, only from this one judgment.
    let substantive_files = changes
        .iter()
        .filter(|c| !(c.status == ChangeStatus::Renamed && c.additions == 0 && c.deletions == 0))
        .count();

    let binary_count = changes.iter().filter(|c| c.binary).count();

    let mut indices = Vec::new();

    let start = evidence.len();
    evidence.push(Evidence {
        source: "native:git-diff".to_string(),
        trust: TrustLevel::Native,
        location: None,
        metric: "total_lines_changed".to_string(),
        before: None,
        after: Some(total_lines.to_string()),
        reliability: Reliability::Measured,
        limitations: vec![],
    });
    indices.push(start);

    let start = evidence.len();
    evidence.push(Evidence {
        source: "native:git-diff".to_string(),
        trust: TrustLevel::Native,
        location: None,
        metric: "files_changed".to_string(),
        before: None,
        after: Some(changes.len().to_string()),
        reliability: Reliability::Measured,
        limitations: vec![
            "Excludes pure zero-diff renames from the review-load tier, though \
                            all changed files are counted here."
                .to_string(),
        ],
    });
    indices.push(start);

    if binary_count > 0 {
        let start = evidence.len();
        evidence.push(Evidence {
            source: "native:git-diff".to_string(),
            trust: TrustLevel::Native,
            location: None,
            metric: "binary_files_changed".to_string(),
            before: None,
            after: Some(binary_count.to_string()),
            reliability: Reliability::Measured,
            limitations: vec![
                "Binary content has no line-level diff; its contribution to review load is not \
                 measured, only its presence."
                    .to_string(),
            ],
        });
        indices.push(start);
    }

    // Maximum of the two tiers, for the same reason risk uses a maximum: a
    // mechanically small diff spread across many files should not read as
    // light simply because no single file has many changed lines, and vice
    // versa.
    let tier = tier_by_lines(total_lines).max(tier_by_files(substantive_files));

    let start = evidence.len();
    evidence.push(Evidence {
        source: "native:indicators".to_string(),
        trust: TrustLevel::Native,
        location: None,
        metric: "review_load_tier".to_string(),
        before: None,
        after: Some(tier.label().to_string()),
        reliability: Reliability::Heuristic,
        limitations: vec![
            "Tier thresholds are heuristic defaults pending empirical calibration.".to_string(),
        ],
    });
    indices.push(start);

    let mut summary = format!(
        "{} review load: {total_lines} line(s) across {} file(s) ({} substantive).",
        capitalize(tier.label()),
        changes.len(),
        substantive_files
    );
    if binary_count > 0 {
        let _ = write!(
            summary,
            " {binary_count} binary file(s) changed; their diff size could not be measured."
        );
    }

    (summary, indices)
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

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

    // --- Sample PR scenarios, named per the task's acceptance criteria ---

    #[test]
    fn scenario_pure_docs_change_has_no_elevated_risk() {
        let changes = vec![
            file("docs/index.md", ChangeStatus::Modified, 8, 2),
            file("README.md", ChangeStatus::Modified, 3, 1),
        ];
        let result = assess(&changes, &[]);
        assert!(
            result.risk.summary.contains("No elevated risk"),
            "{}",
            result.risk.summary
        );
    }

    #[test]
    fn scenario_one_line_dependency_bump_is_high_risk_despite_trivial_diff() {
        // The critical-finding-not-diluted case: a one-line Cargo.toml edit
        // must not read as low risk merely because the diff is tiny.
        let changes = vec![file("Cargo.toml", ChangeStatus::Modified, 1, 1)];
        let result = assess(&changes, &[]);
        assert!(
            result.risk.summary.starts_with("High risk"),
            "{}",
            result.risk.summary
        );
        assert!(
            result.review_load.summary.starts_with("Trivial")
                || result.review_load.summary.starts_with("Small"),
            "a 2-line change must not read as a large review burden: {}",
            result.review_load.summary
        );
    }

    #[test]
    fn scenario_large_mechanical_rename_has_low_review_load() {
        // 100 files renamed with zero content change must not read as a
        // large review burden purely on file count.
        let changes: Vec<ChangedFile> = (0..100)
            .map(|i| {
                let mut f = file(&format!("src/new_{i}.rs"), ChangeStatus::Renamed, 0, 0);
                f.old_path = Some(format!("src/old_{i}.rs"));
                f
            })
            .collect();
        let result = assess(&changes, &[]);
        assert!(
            !result.review_load.summary.starts_with("Very large"),
            "a pure rename of 100 files must not score very-large review load: {}",
            result.review_load.summary
        );
    }

    #[test]
    fn scenario_migration_addition_separates_risk_from_review_load() {
        // Risk and review load must move independently (decision-12): a
        // small, high-risk change stays small in review-load terms.
        let changes = vec![
            file("migrations/0001_add_users.sql", ChangeStatus::Added, 15, 0),
            file("tests/migration_test.rs", ChangeStatus::Added, 10, 0),
        ];
        let result = assess(&changes, &[]);
        assert!(
            result.risk.summary.starts_with("High risk"),
            "{}",
            result.risk.summary
        );
        assert!(
            result.review_load.summary.starts_with("Trivial")
                || result.review_load.summary.starts_with("Small"),
            "{}",
            result.review_load.summary
        );
    }

    #[test]
    fn scenario_unrecognized_extensions_are_flagged_not_ignored() {
        let changes = vec![
            file("assets/model.xyz", ChangeStatus::Added, 0, 0),
            file("assets/other.qqq", ChangeStatus::Added, 0, 0),
        ];
        let result = assess(&changes, &[]);
        assert!(
            !result.risk.summary.contains("No elevated risk"),
            "unclassified paths must not silently read as safe: {}",
            result.risk.summary
        );
        assert!(
            result.risk.summary.contains("could not be classified"),
            "{}",
            result.risk.summary
        );
    }

    #[test]
    fn scenario_empty_changeset_does_not_panic_or_fabricate_a_signal() {
        let result = assess(&[], &[]);
        assert_eq!(result.risk.summary, "No changes to assess.");
        assert_eq!(result.review_load.summary, "No changes to review.");
        assert!(result.evidence.is_empty());
    }

    // --- Focused unit tests on the aggregation rules themselves ---

    #[test]
    fn overall_risk_is_the_maximum_not_an_average() {
        let mut changes: Vec<ChangedFile> = (0..20)
            .map(|i| file(&format!("docs/page_{i}.md"), ChangeStatus::Modified, 5, 1))
            .collect();
        changes.push(file("infra/main.tf", ChangeStatus::Modified, 2, 0));
        let result = assess(&changes, &[]);
        assert!(
            result.risk.summary.starts_with("High risk"),
            "one infra file among 20 docs files must still read as high risk: {}",
            result.risk.summary
        );
    }

    #[test]
    fn submodule_change_is_always_high_risk() {
        let changes = vec![file("vendor/lib", ChangeStatus::Submodule, 0, 0)];
        let result = assess(&changes, &[]);
        assert!(result.risk.summary.starts_with("High risk"));
    }

    #[test]
    fn deletion_is_at_least_low_risk_even_for_a_docs_file() {
        let changes = vec![file("docs/old-page.md", ChangeStatus::Deleted, 0, 40)];
        let result = assess(&changes, &[]);
        assert!(
            result.risk.summary.starts_with("Low risk"),
            "{}",
            result.risk.summary
        );
    }

    #[test]
    fn overrides_reach_indicators_through_classification() {
        let changes = vec![file("vendor.custom", ChangeStatus::Modified, 1, 1)];
        let overrides = [Override {
            pattern: "vendor.custom",
            role: Role::Database,
        }];
        let result = assess(&changes, &overrides);
        assert!(
            result.risk.summary.starts_with("High risk"),
            "an override must change the classification indicators see: {}",
            result.risk.summary
        );
    }

    #[test]
    fn binary_files_are_measured_as_present_not_silently_dropped() {
        let changes = vec![binary_file("assets/logo.png")];
        let result = assess(&changes, &[]);
        assert!(
            result.review_load.summary.contains("binary file"),
            "{}",
            result.review_load.summary
        );
        assert!(result
            .evidence
            .iter()
            .any(|e| e.metric == "binary_files_changed"));
    }

    #[test]
    fn every_evidence_entry_has_a_location_or_is_explicitly_aggregate() {
        // Per-file evidence (risk_role) must be locatable; aggregate
        // evidence (totals) is deliberately unlocated. A location that is
        // neither — present but meaningless — is not something this design
        // should ever produce, so this pins the two intended shapes.
        let changes = vec![file("Cargo.toml", ChangeStatus::Modified, 1, 1)];
        let result = assess(&changes, &[]);
        assert!(!result.evidence.is_empty());
        for e in &result.evidence {
            match e.metric.as_str() {
                "risk_role" => assert!(e.location.is_some(), "{e:?}"),
                _ => assert!(e.location.is_none(), "{e:?}"),
            }
        }
    }

    #[test]
    fn prioritized_findings_rank_most_severe_first() {
        let changes = vec![
            file("docs/page.md", ChangeStatus::Deleted, 0, 5), // Low (deletion)
            file("vendor/lib", ChangeStatus::Submodule, 0, 0), // High
            file("Cargo.toml", ChangeStatus::Modified, 1, 1),  // High (dependency role)
            file("config/app.yaml", ChangeStatus::Modified, 2, 1), // Medium
        ];
        let result = assess(&changes, &[]);
        let severities: Vec<Severity> = result
            .prioritized_findings
            .iter()
            .map(|f| f.severity)
            .collect();
        assert!(
            severities.windows(2).all(|w| w[0] >= w[1]),
            "{severities:?} is not sorted most-severe-first"
        );
        // Deterministic tie-break: both High-severity entries are ordered by
        // path, not by input order.
        let high_paths: Vec<&str> = result
            .prioritized_findings
            .iter()
            .filter(|f| f.severity == Severity::High)
            .map(|f| f.path.as_str())
            .collect();
        assert_eq!(high_paths, vec!["Cargo.toml", "vendor/lib"]);
    }

    #[test]
    fn prioritized_findings_excludes_files_with_no_risk_signal() {
        let changes = vec![
            file("docs/page.md", ChangeStatus::Modified, 3, 1),
            file("Cargo.toml", ChangeStatus::Modified, 1, 1),
        ];
        let result = assess(&changes, &[]);
        assert_eq!(result.prioritized_findings.len(), 1);
        assert_eq!(result.prioritized_findings[0].path, "Cargo.toml");
    }

    #[test]
    fn caller_can_bound_priorities_to_three_as_the_cli_will() {
        let changes: Vec<ChangedFile> = (0..5)
            .map(|i| file(&format!("db/migrate/{i}.sql"), ChangeStatus::Added, 5, 0))
            .collect();
        let result = assess(&changes, &[]);
        assert_eq!(result.prioritized_findings.len(), 5);
        let top_three: Vec<_> = result.prioritized_findings.iter().take(3).collect();
        assert_eq!(top_three.len(), 3);
    }

    #[test]
    fn dimension_evidence_indices_point_into_the_returned_evidence_vector() {
        let changes = vec![file("src/lib.rs", ChangeStatus::Modified, 20, 5)];
        let result = assess(&changes, &[]);
        for idx in result
            .risk
            .evidence_indices
            .iter()
            .chain(&result.review_load.evidence_indices)
        {
            assert!(result.evidence.get(*idx).is_some());
        }
    }
}
