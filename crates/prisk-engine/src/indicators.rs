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
    /// The overall risk severity that produced `risk.summary`, exposed so a
    /// caller (orchestrate.rs, merging in complexity escalation) can combine
    /// it with another severity by maximum rather than re-deriving it by
    /// parsing the summary text.
    pub risk_severity: Severity,
    /// The overall review-load tier that produced `review_load.summary`,
    /// exposed for the same reason.
    pub review_load_tier: LoadTier,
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
            risk_severity: Severity::None,
            review_load_tier: LoadTier::Trivial,
        };
    }

    let mut evidence = Vec::new();
    let ((risk_summary, risk_severity, prioritized_findings), risk_indices) =
        assess_risk(changes, overrides, &mut evidence);
    let (review_load_summary, load_indices, review_load_tier) =
        assess_review_load(changes, &mut evidence);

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
        risk_severity,
        review_load_tier,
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

/// The review-load tier: a five-level scale, distinct from [`Severity`]'s
/// four levels, because "how much effort to review" and "how severe a
/// consequence" are different questions that happen to both be ordinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoadTier {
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

// A floor, not a full exclusion, on the file-count tier for pure zero-diff
// renames. A handful of renames really is mechanical and trivial to review;
// at a large enough scale, skimming the list to confirm nothing unintended
// was swept up in it is itself real review work. Without this floor, a
// rename of 100 files and a rename of 100,000 files score identically
// (`decision-18`/`benchmark.md`'s "Notable finding" — this is the fix).
// Heuristic thresholds, pending empirical calibration like every other tier
// in this module.
fn tier_by_pure_renames(count: usize) -> LoadTier {
    match count {
        0..=50 => LoadTier::Trivial,
        51..=500 => LoadTier::Small,
        _ => LoadTier::Medium,
    }
}

#[allow(clippy::too_many_lines)]
fn assess_review_load(
    changes: &[ChangedFile],
    evidence: &mut Vec<Evidence>,
) -> (String, Vec<usize>, LoadTier) {
    let total_lines: u64 = changes
        .iter()
        .map(|c| u64::from(c.additions) + u64::from(c.deletions))
        .sum();

    // A pure rename with no line-level change (additions == deletions == 0)
    // is mechanical to review — a diff tool shows it as a clean rename, not
    // content to read — so it is excluded from the file-count tier
    // specifically. It still counts toward `total_lines` (trivially, as 0),
    // so it is not hidden from the data, only from this one judgment.
    let is_pure_rename = |c: &&ChangedFile| {
        c.status == ChangeStatus::Renamed && c.additions == 0 && c.deletions == 0
    };
    let substantive_files = changes.iter().filter(|c| !is_pure_rename(c)).count();
    let pure_rename_count = changes.iter().filter(is_pure_rename).count();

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
            "Pure zero-diff renames count toward a separate floor below a threshold \
             rather than this file-count tier, though all changed files are counted here."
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

    if pure_rename_count > 0 {
        let start = evidence.len();
        evidence.push(Evidence {
            source: "native:git-diff".to_string(),
            trust: TrustLevel::Native,
            location: None,
            metric: "pure_renames".to_string(),
            before: None,
            after: Some(pure_rename_count.to_string()),
            reliability: Reliability::Measured,
            limitations: vec![
                "Excluded from the file-count tier below a floor; above it, a large rename \
                 batch still carries a minimum review-load tier rather than reading as \
                 trivial regardless of scale."
                    .to_string(),
            ],
        });
        indices.push(start);
    }

    // Maximum of all three tiers, for the same reason risk uses a maximum: a
    // mechanically small diff spread across many files should not read as
    // light simply because no single file has many changed lines, and a
    // sufficiently large rename batch is not perpetually trivial just
    // because each individual rename is.
    let tier = tier_by_lines(total_lines)
        .max(tier_by_files(substantive_files))
        .max(tier_by_pure_renames(pure_rename_count));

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
    if pure_rename_count > 0 {
        let _ = write!(
            summary,
            " {pure_rename_count} pure rename(s) with no content change."
        );
    }

    (summary, indices, tier)
}

/// Severity escalation derived from syntax-aware complexity deltas (TASK-49),
/// combined with the classified role of each affected file.
#[derive(Debug, Clone)]
pub struct ComplexityAssessment {
    /// The review-load tier implied by complexity alone, independent of
    /// role. A function that got significantly more complex is more effort
    /// to review regardless of what kind of file it lives in. Uses
    /// [`LoadTier`] — the same scale `review_load`'s base computation uses —
    /// so the two are directly comparable by maximum, not two different
    /// scales papered over with a lossy conversion.
    pub review_load_tier: LoadTier,
    /// How much the risk severity should be raised by complexity *combined*
    /// with role. A trivial role (tests, docs) getting more complex is
    /// still review effort, but is not treated as risk here — only a role
    /// whose baseline severity is already `Medium` or above escalates risk
    /// when it also gets substantially more complex.
    pub risk_severity: Severity,
    pub evidence: Vec<Evidence>,
}

// Cognitive-complexity-delta thresholds for review-load escalation.
// Heuristic, pending empirical calibration — the same caveat every severity
// threshold in this module carries.
const COMPLEXITY_LOW_THRESHOLD: i64 = 6;
const COMPLEXITY_MEDIUM_THRESHOLD: i64 = 16;
const COMPLEXITY_HIGH_THRESHOLD: i64 = 31;

// The delta above which a complexity increase, combined with an
// already-elevated role, escalates risk rather than only review load.
const COMPLEXITY_RISK_THRESHOLD: i64 = 20;

/// Turns per-function complexity findings into a review-load/risk
/// escalation, given a way to look up each file's classified role.
///
/// Only complexity *increases* are a signal here — a function that got
/// simpler is good news, not elevated effort or risk, so a non-positive
/// delta is skipped entirely rather than contributing a negative severity
/// (`Severity` has no such concept; this keeps the intent explicit instead
/// of relying on the type to prevent a mistake).
#[must_use]
pub fn assess_complexity(
    files: &[crate::syntax::FileFindings],
    role_of: impl Fn(&str) -> Role,
) -> ComplexityAssessment {
    let mut evidence = Vec::new();
    let mut review_load_tier = LoadTier::Trivial;
    let mut risk_severity = Severity::None;

    for file in files {
        let role = role_of(&file.path);
        let role_severity = role_baseline_severity(role);

        for function in &file.functions {
            if function.cognitive_delta <= 0 {
                continue;
            }

            review_load_tier =
                review_load_tier.max(complexity_review_load_tier(function.cognitive_delta));

            if function.cognitive_delta >= COMPLEXITY_RISK_THRESHOLD
                && role_severity >= Severity::Medium
            {
                risk_severity = risk_severity.max(Severity::High);
            }

            evidence.push(Evidence {
                source: "native:syntax".to_string(),
                trust: TrustLevel::Native,
                location: Some(Location {
                    path: file.path.clone(),
                    line: None,
                }),
                metric: format!("cognitive_complexity:{}", function.name),
                before: function.before.map(|c| c.cognitive.to_string()),
                after: function.after.map(|c| c.cognitive.to_string()),
                reliability: Reliability::Heuristic,
                limitations: vec![
                    "Cognitive complexity here is a simplified approximation, not a \
                     certified score; see prisk_engine::syntax for the exact model."
                        .to_string(),
                ],
            });
        }
    }

    ComplexityAssessment {
        review_load_tier,
        risk_severity,
        evidence,
    }
}

fn complexity_review_load_tier(delta: i64) -> LoadTier {
    if delta >= COMPLEXITY_HIGH_THRESHOLD {
        LoadTier::Large
    } else if delta >= COMPLEXITY_MEDIUM_THRESHOLD {
        LoadTier::Medium
    } else if delta >= COMPLEXITY_LOW_THRESHOLD {
        LoadTier::Small
    } else {
        LoadTier::Trivial
    }
}

/// Risk escalation derived from test-weakening findings (TASK-50).
#[derive(Debug, Clone)]
pub struct TestWeakeningAssessment {
    pub risk_severity: Severity,
    pub evidence: Vec<Evidence>,
}

/// Turns per-test weakening findings into a risk escalation.
///
/// This detects **weakening**, never **inadequacy**: a removed test, a
/// newly disabled test, or fewer assertions is recorded as a measured fact
/// about a change in verification coverage, never as a claim that the
/// remaining tests are insufficient — the same distinction this engine
/// draws everywhere else between evidence and judgment.
#[must_use]
pub fn assess_test_weakening(
    files: &[crate::test_weakening::FileFindings],
) -> TestWeakeningAssessment {
    let mut evidence = Vec::new();
    let mut risk_severity = Severity::None;

    for file in files {
        for test in &file.tests {
            let (metric, severity, note): (&str, Severity, &str) =
                if test.existed_before && !test.existed_after {
                    (
                        "test_removed",
                        Severity::Medium,
                        "A test that existed before this change is gone. This is a measured fact \
                     about verification coverage, not a claim that the test was unnecessary or \
                     that remaining tests are inadequate.",
                    )
                } else if test.newly_disabled {
                    (
                    "test_newly_disabled",
                    Severity::Medium,
                    "A test that ran before this change is now marked to skip. Disabling a test \
                     has the same effect on verification coverage as removing it, whatever the \
                     reason.",
                )
                } else if test.assertion_delta < 0 {
                    (
                    "assertions_decreased",
                    Severity::Low,
                    "This test still runs but checks fewer things than before. Not a claim that \
                     it now checks too little — only that it checks less than it did.",
                )
                } else {
                    continue;
                };

            risk_severity = risk_severity.max(severity);
            evidence.push(Evidence {
                source: "native:test-weakening".to_string(),
                trust: TrustLevel::Native,
                location: Some(Location {
                    path: file.path.clone(),
                    line: None,
                }),
                metric: format!("{metric}:{}", test.name),
                before: test.assertions_before.map(|a| a.to_string()),
                after: test.assertions_after.map(|a| a.to_string()),
                reliability: Reliability::Measured,
                limitations: vec![note.to_string()],
            });
        }
    }

    TestWeakeningAssessment {
        risk_severity,
        evidence,
    }
}

/// Assesses review readiness (TASK-51): whether verification evidence
/// accompanies the sensitive parts of this changeset.
///
/// **Never a merge-readiness claim.** This reports whether evidence is
/// present, missing, or beyond what PRisk can determine natively — never
/// whether the change is safe to merge, and never whether existing tests
/// are adequate. Risk is computed entirely independently (role,
/// complexity, test weakening); a changeset can be low risk with missing
/// evidence, or high risk with evidence present, and neither implies the
/// other.
///
/// # Scope, stated plainly
///
/// This correlates at the level of the whole changeset — "was any test
/// touched at all" — not file-to-file ("does `src/foo.rs` have a
/// corresponding test file"). Precise correlation would require guessing a
/// project's test-naming convention, which varies too much across
/// languages and projects to claim confidently; a wrong guess here would be
/// a false "missing" finding, exactly the kind of overclaim this engine is
/// built to avoid. The coarser, honest signal is kept instead.
///
/// # Missing versus unavailable
///
/// - **Missing**: a sensitive file changed and *no* test-related change
///   exists anywhere in the changeset — a direct, measured fact PRisk can
///   stand behind.
/// - **Unavailable**: a sensitive file changed and tests *were* touched,
///   but whether those tests exercise the changed code, or whether they
///   pass, is not something PRisk can determine from Git content alone —
///   that needs CI or coverage evidence, which is not ingested yet. This is
///   reported as unavailable, never silently upgraded to "satisfied".
#[must_use]
pub fn assess_review_readiness(
    changes: &[ChangedFile],
    overrides: &[Override<'_>],
    test_findings: &[crate::test_weakening::FileFindings],
    evidence: &mut Vec<Evidence>,
) -> Dimension {
    let sensitive_count = changes
        .iter()
        .filter(|c| {
            role_baseline_severity(classification::classify(&c.path, overrides)) > Severity::None
        })
        .count();

    if sensitive_count == 0 {
        return Dimension {
            summary: "No sensitive changes in this changeset; review readiness is not \
                      applicable."
                .to_string(),
            evidence_indices: vec![],
        };
    }

    let tests_role_touched = changes
        .iter()
        .any(|c| classification::classify(&c.path, overrides) == Role::Tests);
    // `test_findings` contains an entry for every analyzed file, whether or
    // not any test function was actually found in it — `analyze_file`
    // returns `Analyzed` with an empty `tests` list for an ordinary file
    // with no tests at all. Checking the outer Vec's emptiness here would
    // make this true for nearly any changed Rust/Python/JS file, which is
    // not what "tests were touched" means.
    let test_functions_touched = test_findings.iter().any(|f| !f.tests.is_empty());
    let test_evidence_present = tests_role_touched || test_functions_touched;

    let start = evidence.len();
    evidence.push(Evidence {
        source: "native:indicators".to_string(),
        trust: TrustLevel::Native,
        location: None,
        metric: "sensitive_files_changed".to_string(),
        before: None,
        after: Some(sensitive_count.to_string()),
        reliability: Reliability::Measured,
        limitations: vec![
            "Sensitive means a classified role with baseline severity above none \
             (production, config, database, infra, dependencies, or unclassified); \
             the threshold itself is a heuristic judgment, stated in `decision-*` records."
                .to_string(),
        ],
    });
    let indices = vec![start];

    let summary = if test_evidence_present {
        format!(
            "Unavailable: {sensitive_count} sensitive file(s) changed and this changeset \
             does touch tests, but whether those tests exercise the changed code, or whether \
             they pass, cannot be determined from Git content alone. This is not a \
             merge-readiness claim."
        )
    } else {
        format!(
            "Missing: {sensitive_count} sensitive file(s) changed with no test-related \
             change anywhere in this changeset. This is not a claim that the change is unsafe \
             or that a test is required — only that none accompanies it here."
        )
    };

    Dimension {
        summary,
        evidence_indices: indices,
    }
}

/// Assesses change coherence (TASK-54): how focused a changeset is,
/// structurally — never a claim about whether the code is logically
/// related, only about what its paths suggest.
#[must_use]
pub fn assess_coherence(changes: &[ChangedFile], evidence: &mut Vec<Evidence>) -> Dimension {
    let paths: Vec<&str> = changes.iter().map(|c| c.path.as_str()).collect();
    let Some(result) = crate::coherence::assess(&paths) else {
        return Dimension {
            summary: "No changes to assess; coherence is not applicable.".to_string(),
            evidence_indices: vec![],
        };
    };

    let start = evidence.len();
    evidence.push(Evidence {
        source: "native:coherence".to_string(),
        trust: TrustLevel::Native,
        location: None,
        metric: "coherence_tier".to_string(),
        before: None,
        after: Some(result.tier.label().to_string()),
        reliability: Reliability::Heuristic,
        limitations: vec![
            "A path-structure heuristic, not a semantic relatedness claim: files that share a \
             directory or filename stem can be unrelated, and genuinely related files that share \
             neither can read as dispersed. Thresholds are heuristic defaults pending empirical \
             calibration."
                .to_string(),
        ],
    });
    evidence.push(Evidence {
        source: "native:coherence".to_string(),
        trust: TrustLevel::Native,
        location: None,
        metric: "common_directory_prefix_depth".to_string(),
        before: None,
        after: Some(result.signals.common_prefix_depth.to_string()),
        reliability: Reliability::Measured,
        limitations: vec![],
    });
    evidence.push(Evidence {
        source: "native:coherence".to_string(),
        trust: TrustLevel::Native,
        location: None,
        metric: "stem_grouped_fraction".to_string(),
        before: None,
        after: Some(format!("{:.2}", result.signals.stem_grouped_fraction)),
        reliability: Reliability::Measured,
        limitations: vec![
            "A shared filename stem (after test-naming normalization) is treated as a \
             relatedness signal; two unrelated files that coincidentally share a name are a \
             known false-positive case."
                .to_string(),
        ],
    });
    let indices: Vec<usize> = (start..evidence.len()).collect();

    Dimension {
        summary: format!(
            "{}: {} file(s) changed, sharing a {}-level common directory prefix \
             (average path depth {:.1}); {:.0}% share a filename stem with another changed \
             file.",
            capitalize(result.tier.label()),
            changes.len(),
            result.signals.common_prefix_depth,
            result.signals.average_path_depth,
            result.signals.stem_grouped_fraction * 100.0,
        ),
        evidence_indices: indices,
    }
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

    fn pure_renames(count: usize) -> Vec<ChangedFile> {
        (0..count)
            .map(|i| {
                let mut f = file(&format!("src/new_{i}.rs"), ChangeStatus::Renamed, 0, 0);
                f.old_path = Some(format!("src/old_{i}.rs"));
                f
            })
            .collect()
    }

    #[test]
    fn pure_rename_floor_is_trivial_below_the_threshold() {
        let result = assess(&pure_renames(50), &[]);
        assert_eq!(result.review_load_tier, LoadTier::Trivial);
    }

    #[test]
    fn pure_rename_floor_raises_a_mid_size_batch_to_small() {
        // This is the regression test for the gap `benchmark.md` originally
        // documented: before the floor existed, this scored `trivial`
        // identically to a 50-file rename and a 100,000-file rename alike.
        let result = assess(&pure_renames(100), &[]);
        assert_eq!(result.review_load_tier, LoadTier::Small);
    }

    #[test]
    fn pure_rename_floor_raises_a_very_large_batch_to_medium_not_unbounded() {
        let result = assess(&pure_renames(10_000), &[]);
        assert_eq!(
            result.review_load_tier,
            LoadTier::Medium,
            "a huge rename batch is still mechanical, not Large/VeryLarge like a genuine \
             equivalent amount of real content change would be"
        );
    }

    #[test]
    fn pure_rename_floor_does_not_apply_to_renames_with_real_content_change() {
        // A rename *with* a content change is already covered by the normal
        // file-count tier; the floor exists only for the zero-diff case.
        let changes: Vec<ChangedFile> = (0..60)
            .map(|i| {
                let mut f = file(&format!("src/new_{i}.rs"), ChangeStatus::Renamed, 5, 2);
                f.old_path = Some(format!("src/old_{i}.rs"));
                f
            })
            .collect();
        let result = assess(&changes, &[]);
        // 60 substantive files alone already lands in VeryLarge via
        // `tier_by_files`; the floor contributes nothing extra, nor does it
        // cap it back down.
        assert_eq!(result.review_load_tier, LoadTier::VeryLarge);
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

    // --- Complexity escalation (TASK-49 integration) ---------------------

    fn complexity_file(path: &str, cognitive_delta: i64) -> crate::syntax::FileFindings {
        crate::syntax::FileFindings {
            path: path.to_string(),
            language: "rust",
            functions: vec![crate::syntax::FunctionFinding {
                name: "f".to_string(),
                before: Some(crate::syntax::Complexity {
                    cyclomatic: 1,
                    cognitive: 0,
                }),
                after: Some(crate::syntax::Complexity {
                    cyclomatic: 1,
                    cognitive: u32::try_from(cognitive_delta.max(0)).unwrap_or(0),
                }),
                cyclomatic_delta: 0,
                cognitive_delta,
            }],
        }
    }

    #[test]
    fn complexity_below_the_low_threshold_escalates_nothing() {
        let files = [complexity_file("a.rs", 3)];
        let result = assess_complexity(&files, |_| Role::Production);
        assert_eq!(result.review_load_tier, LoadTier::Trivial);
        assert_eq!(result.risk_severity, Severity::None);
    }

    #[test]
    fn complexity_tiers_escalate_review_load_regardless_of_role() {
        for (delta, expected) in [
            (6, LoadTier::Small),
            (16, LoadTier::Medium),
            (31, LoadTier::Large),
        ] {
            let files = [complexity_file("a.rs", delta)];
            // Tests role has None baseline severity — proves the review-load
            // escalation does not depend on role at all.
            let result = assess_complexity(&files, |_| Role::Tests);
            assert_eq!(
                result.review_load_tier, expected,
                "delta {delta} should escalate review load to {expected:?}"
            );
        }
    }

    #[test]
    fn large_complexity_increase_escalates_risk_only_with_an_elevated_role() {
        let files = [complexity_file("config.yaml", 20)];
        let elevated = assess_complexity(&files, |_| Role::Config);
        assert_eq!(elevated.risk_severity, Severity::High);

        let trivial_role = assess_complexity(&files, |_| Role::Production);
        assert_eq!(
            trivial_role.risk_severity,
            Severity::None,
            "Production has baseline severity Low, below the Medium floor for risk escalation"
        );
    }

    #[test]
    fn complexity_below_the_risk_threshold_does_not_escalate_risk_even_with_an_elevated_role() {
        let files = [complexity_file("db/migrate.sql", 19)];
        let result = assess_complexity(&files, |_| Role::Database);
        assert_eq!(result.risk_severity, Severity::None);
    }

    #[test]
    fn a_function_that_got_simpler_is_skipped_entirely() {
        let files = [complexity_file("a.rs", -10)];
        let result = assess_complexity(&files, |_| Role::Database);
        assert_eq!(result.review_load_tier, LoadTier::Trivial);
        assert_eq!(result.risk_severity, Severity::None);
        assert!(result.evidence.is_empty());
    }

    #[test]
    fn severity_is_the_maximum_across_functions_not_a_sum() {
        let files = [crate::syntax::FileFindings {
            path: "a.rs".to_string(),
            language: "rust",
            functions: vec![
                crate::syntax::FunctionFinding {
                    name: "small".to_string(),
                    before: None,
                    after: Some(crate::syntax::Complexity {
                        cyclomatic: 1,
                        cognitive: 5,
                    }),
                    cyclomatic_delta: 1,
                    cognitive_delta: 5,
                },
                crate::syntax::FunctionFinding {
                    name: "medium".to_string(),
                    before: None,
                    after: Some(crate::syntax::Complexity {
                        cyclomatic: 1,
                        cognitive: 16,
                    }),
                    cyclomatic_delta: 1,
                    cognitive_delta: 16,
                },
            ],
        }];
        let result = assess_complexity(&files, |_| Role::Tests);
        // If this summed (5 + 16 = 21) it would read Large; the maximum is
        // Medium (16 alone), which is the correct "worst single function"
        // signal, not an inflated aggregate.
        assert_eq!(result.review_load_tier, LoadTier::Medium);
        assert_eq!(result.evidence.len(), 2);
    }

    // --- Test weakening (TASK-50 integration) -----------------------------

    fn test_finding(
        name: &str,
        existed_before: bool,
        existed_after: bool,
        newly_disabled: bool,
        before: Option<u32>,
        after: Option<u32>,
    ) -> crate::test_weakening::TestFinding {
        crate::test_weakening::TestFinding {
            name: name.to_string(),
            existed_before,
            existed_after,
            newly_disabled,
            assertions_before: before,
            assertions_after: after,
            assertion_delta: i64::from(after.unwrap_or(0)) - i64::from(before.unwrap_or(0)),
        }
    }

    #[test]
    fn removed_test_escalates_risk_to_medium() {
        let files = [crate::test_weakening::FileFindings {
            path: "src/lib.rs".to_string(),
            tests: vec![test_finding("it_works", true, false, false, Some(2), None)],
        }];
        let result = assess_test_weakening(&files);
        assert_eq!(result.risk_severity, Severity::Medium);
        assert_eq!(result.evidence.len(), 1);
        assert!(result.evidence[0].metric.starts_with("test_removed:"));
    }

    #[test]
    fn newly_disabled_test_escalates_risk_to_medium() {
        let files = [crate::test_weakening::FileFindings {
            path: "src/lib.rs".to_string(),
            tests: vec![test_finding("slow", true, true, true, Some(1), Some(1))],
        }];
        let result = assess_test_weakening(&files);
        assert_eq!(result.risk_severity, Severity::Medium);
    }

    #[test]
    fn fewer_assertions_escalates_risk_to_low_only() {
        let files = [crate::test_weakening::FileFindings {
            path: "src/lib.rs".to_string(),
            tests: vec![test_finding("f", true, true, false, Some(3), Some(1))],
        }];
        let result = assess_test_weakening(&files);
        assert_eq!(result.risk_severity, Severity::Low);
    }

    #[test]
    fn a_new_test_or_more_assertions_escalates_nothing() {
        let files = [crate::test_weakening::FileFindings {
            path: "src/lib.rs".to_string(),
            tests: vec![
                test_finding("brand_new", false, true, false, None, Some(2)),
                test_finding("strengthened", true, true, false, Some(1), Some(3)),
            ],
        }];
        let result = assess_test_weakening(&files);
        assert_eq!(result.risk_severity, Severity::None);
        assert!(result.evidence.is_empty());
    }

    #[test]
    fn removal_outranks_a_mere_assertion_decrease_by_maximum() {
        let files = [crate::test_weakening::FileFindings {
            path: "src/lib.rs".to_string(),
            tests: vec![
                test_finding("weakened", true, true, false, Some(3), Some(1)),
                test_finding("removed", true, false, false, Some(2), None),
            ],
        }];
        let result = assess_test_weakening(&files);
        assert_eq!(result.risk_severity, Severity::Medium);
        assert_eq!(result.evidence.len(), 2);
    }

    // --- Review readiness (TASK-51) ---------------------------------------

    #[test]
    fn no_sensitive_changes_is_not_applicable() {
        let changes = vec![
            file("README.md", ChangeStatus::Modified, 3, 1),
            file("docs/guide.md", ChangeStatus::Modified, 5, 0),
        ];
        let mut evidence = Vec::new();
        let dimension = assess_review_readiness(&changes, &[], &[], &mut evidence);
        assert!(dimension.summary.contains("not applicable"));
        assert!(dimension.evidence_indices.is_empty());
        assert!(evidence.is_empty());
    }

    #[test]
    fn sensitive_change_with_no_test_touch_anywhere_is_missing() {
        let changes = vec![file("src/payments.rs", ChangeStatus::Modified, 20, 5)];
        let mut evidence = Vec::new();
        let dimension = assess_review_readiness(&changes, &[], &[], &mut evidence);
        assert!(
            dimension.summary.starts_with("Missing:"),
            "got: {}",
            dimension.summary
        );
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].after.as_deref(), Some("1"));
    }

    #[test]
    fn sensitive_change_with_a_tests_role_file_touched_is_unavailable_not_missing() {
        let changes = vec![
            file("src/payments.rs", ChangeStatus::Modified, 20, 5),
            file("tests/payments_test.rs", ChangeStatus::Modified, 10, 2),
        ];
        let mut evidence = Vec::new();
        let dimension = assess_review_readiness(&changes, &[], &[], &mut evidence);
        assert!(
            dimension.summary.starts_with("Unavailable:"),
            "got: {}",
            dimension.summary
        );
    }

    #[test]
    fn sensitive_change_with_only_an_inline_test_function_touched_is_unavailable() {
        // No file classified Role::Tests at all — the only evidence is a
        // test function found inline in a production file, exactly the
        // idiomatic Rust case that drove removing the role gate elsewhere.
        let changes = vec![file("src/payments.rs", ChangeStatus::Modified, 20, 5)];
        let test_findings = [crate::test_weakening::FileFindings {
            path: "src/payments.rs".to_string(),
            tests: vec![crate::test_weakening::TestFinding {
                name: "it_works".to_string(),
                existed_before: true,
                existed_after: true,
                newly_disabled: false,
                assertions_before: Some(1),
                assertions_after: Some(1),
                assertion_delta: 0,
            }],
        }];
        let mut evidence = Vec::new();
        let dimension = assess_review_readiness(&changes, &[], &test_findings, &mut evidence);
        assert!(
            dimension.summary.starts_with("Unavailable:"),
            "got: {}",
            dimension.summary
        );
    }

    #[test]
    fn docs_and_test_role_files_are_never_counted_as_sensitive() {
        let changes = vec![
            file("docs/guide.md", ChangeStatus::Modified, 50, 0),
            file("tests/fixture_data.rs", ChangeStatus::Added, 200, 0),
        ];
        let mut evidence = Vec::new();
        let dimension = assess_review_readiness(&changes, &[], &[], &mut evidence);
        assert!(dimension.summary.contains("not applicable"));
    }

    // --- Coherence (TASK-54) -----------------------------------------------

    #[test]
    fn coherence_dimension_reports_focused_for_a_tight_cluster() {
        let changes = vec![
            file("src/auth/login.rs", ChangeStatus::Modified, 5, 1),
            file("src/auth/session.rs", ChangeStatus::Modified, 3, 0),
        ];
        let mut evidence = Vec::new();
        let dimension = assess_coherence(&changes, &mut evidence);
        assert!(
            dimension.summary.starts_with("Focused:"),
            "got: {}",
            dimension.summary
        );
        assert_eq!(evidence.len(), 3);
    }

    #[test]
    fn coherence_dimension_reports_mixed_for_scattered_files() {
        let changes = vec![
            file("src/auth/login.rs", ChangeStatus::Modified, 5, 1),
            file("src/billing/invoice.rs", ChangeStatus::Modified, 3, 0),
            file("docs/README.md", ChangeStatus::Modified, 1, 0),
        ];
        let mut evidence = Vec::new();
        let dimension = assess_coherence(&changes, &mut evidence);
        assert!(
            dimension.summary.starts_with("Mixed:"),
            "got: {}",
            dimension.summary
        );
    }

    #[test]
    fn coherence_is_not_applicable_for_an_empty_changeset() {
        let mut evidence = Vec::new();
        let dimension = assess_coherence(&[], &mut evidence);
        assert!(dimension.summary.contains("not applicable"));
        assert!(evidence.is_empty());
    }
}
