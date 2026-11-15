//! The assessment snapshot: PRisk's versioned, self-contained public output
//! contract.
//!
//! A snapshot is deliberately the only thing a consumer needs: it carries its
//! own schema version, the Git identity of the comparison that produced it,
//! every tool and analyzer version involved, a fingerprint of the effective
//! configuration, what was and was not analyzed, the evidence behind every
//! finding, and four separate assessment dimensions that are never averaged
//! together.
//!
//! See `docs/reference/assessment-snapshot.md` for the narrative contract and
//! `docs/security/threat-model.md` for why coverage gaps and evidence
//! provenance are load-bearing rather than cosmetic.
//!
//! # Version compatibility policy
//!
//! [`SCHEMA_VERSION`] follows Semantic Versioning, **independently of the
//! crate version**: a consumer should pin against the schema, not the tool.
//!
//! - **Major** — a field is removed or renamed, a field's type changes, the
//!   meaning of an existing field changes, or a new assessment dimension is
//!   added. Adding a dimension is major because a consumer that aggregates
//!   dimensions would silently misread the new one.
//! - **Minor** — a field is added, or a new variant appears in one of this
//!   module's open enums (every enum here is marked `#[non_exhaustive]` for
//!   exactly this reason: matching on one outside this crate must always
//!   include a wildcard arm).
//! - **Patch** — documentation only; no change to what a correct consumer
//!   reads.
//!
//! While the crate is pre-`1.0`, the schema may break between minor crate
//! versions; that stops being true once the schema itself reaches `1.0.0`.

use serde::{Deserialize, Serialize};

/// The assessment-snapshot schema version this engine emits and understands.
///
/// `0.1.0`: the first defined shape.
/// `0.2.0`: added [`ComparisonMode::Staged`] — a minor addition, exercising
/// the compatibility policy above for real rather than leaving it
/// theoretical. Nothing before `0.1.0` ever shipped, so there was no prior
/// schema version to be compatible with at that point.
/// `0.3.0`: added [`Assessment::risk_severity`] and
/// [`Assessment::review_load_tier`] — structured, ordinal values alongside
/// `risk` and `review_load`'s free-text summaries, so two snapshots can be
/// compared for a material change without parsing prose (TASK-52). A minor
/// addition: every existing field is untouched.
/// `0.4.0`: added optional external-report provenance, report-level gaps and
/// correlation groups. Missing fields on older snapshots deserialize as empty.
pub const SCHEMA_VERSION: &str = "0.4.0";

/// Git's own "no object" sentinel: forty zeros, the same value Git itself
/// uses (for example in pre-receive hook input) to mean "this ref does not
/// exist as a commit." Reused here for [`ComparisonMode::Staged`], where
/// `head` is the index — not a commit — rather than inventing a new
/// convention for the same idea.
pub const NULL_SHA: &str = "0000000000000000000000000000000000000000";

/// A complete, versioned, self-contained assessment of one changeset
/// comparison.
///
/// Every field here is part of the public contract described in the module
/// documentation. Adding a field is a minor-version change; removing or
/// retyping one is major.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssessmentSnapshot {
    /// The [`SCHEMA_VERSION`] this snapshot was produced against.
    pub schema_version: String,
    /// `prisk-engine`'s own version (`CARGO_PKG_VERSION`), independent of the
    /// schema version. Two snapshots with the same schema version may come
    /// from different engine builds.
    pub tool_version: String,
    /// The Git comparison this snapshot assesses.
    pub comparison: Comparison,
    /// A fingerprint of the effective configuration used to produce this
    /// snapshot. Two snapshots are comparable only when their fingerprints,
    /// tool version and analyzer versions all agree.
    pub configuration_fingerprint: String,
    /// Every analyzer that contributed to this snapshot, with its own
    /// version. An empty list is a valid, if unhelpful, snapshot.
    pub analyzers: Vec<AnalyzerInfo>,
    /// What was and was not analyzed. See [`Coverage`] — absence of coverage
    /// is represented explicitly here, never by a missing finding elsewhere.
    pub coverage: Coverage,
    /// Normalized evidence backing every finding, each with its own source,
    /// trust level and reliability.
    pub evidence: Vec<Evidence>,
    /// External reports explicitly supplied by the caller; never discovered
    /// from candidate-branch configuration. Their IDs identify the raw bytes.
    #[serde(default)]
    pub reports: Vec<ReportProvenance>,
    /// Incomplete or unavailable external reports, separate from repo-relative
    /// file coverage gaps. An empty list does not imply tests passed.
    #[serde(default)]
    pub report_gaps: Vec<ReportGap>,
    /// Conservative groups of equivalent external findings. Raw evidence is
    /// always retained even when a group deduplicates its presentation.
    #[serde(default)]
    pub correlation_groups: Vec<CorrelationGroup>,
    /// The four assessment dimensions, kept separate. They are never
    /// aggregated into a single score.
    pub assessment: Assessment,
}

/// Supported optional report input formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ReportFormat {
    Sarif,
    Lcov,
    Junit,
}

/// The content-derived identity and acceptance count of one untrusted report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportProvenance {
    pub id: String,
    pub format: ReportFormat,
    pub sha256: String,
    pub accepted_records: u32,
}

/// Why an optional report or individual result could not be used. No host
/// paths or report-controlled text are echoed in the detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportGap {
    pub report_id: Option<String>,
    pub reason: ReportGapReason,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ReportGapReason {
    NotProvided,
    Unreadable,
    SizeExceeded,
    BoundExceeded,
    ParseFailure,
    Unsupported,
    InvalidPath,
}

/// A conservatively matched issue; indices always refer to raw `evidence`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrelationGroup {
    pub path: String,
    pub identity: String,
    pub line: Option<u32>,
    pub evidence_indices: Vec<usize>,
}

/// The Git comparison a snapshot was produced from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    /// The base side of the comparison, as supplied by the caller.
    pub base: GitRef,
    /// The head side of the comparison, as supplied by the caller.
    pub head: GitRef,
    /// The merge-base commit, when the comparison mode uses one.
    pub merge_base: Option<String>,
    /// How `base` and `head` were compared.
    pub mode: ComparisonMode,
}

/// One side of a [`Comparison`]: the revision as given, and what it resolved
/// to. Keeping both lets a consumer detect that a branch has since moved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GitRef {
    /// The revision exactly as supplied (a branch name, tag, or SHA).
    pub revision: String,
    /// The commit SHA that `revision` resolved to at analysis time.
    pub resolved_sha: String,
}

/// How a [`Comparison`]'s two sides were compared.
///
/// `#[non_exhaustive]`: a new comparison strategy is a minor-version
/// addition, and consumers must already handle unknown modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ComparisonMode {
    /// Changes between the merge base of `base` and `head`, and `head`.
    MergeBase,
    /// A direct, two-dot diff between `base` and `head` with no merge-base
    /// resolution.
    TwoDot,
    /// The index compared against `HEAD` — what would be committed right
    /// now. Not a ref-to-ref comparison: `head` on the [`Comparison`] has no
    /// real commit SHA, since the index is not a commit, and uses Git's own
    /// "no object" convention (forty zeros) rather than an invented one.
    Staged,
}

/// One analyzer's identity and version, recorded so a snapshot is
/// self-describing without needing the producing environment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalyzerInfo {
    /// The analyzer's name, e.g. `"git"`, `"tree-sitter-rust"`.
    pub name: String,
    /// The analyzer's version string.
    pub version: String,
}

/// What a snapshot did and did not analyze.
///
/// Per the threat model's third invariant, absence of analysis is never
/// absence of risk: every skip, timeout, bound breach and parse failure must
/// appear in `gaps`, never be silently omitted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Coverage {
    /// The number of changed files with no native file-specific coverage gap.
    /// Assessment-wide gaps remain in `gaps` but cannot be attributed to an
    /// individual changed file.
    pub analyzed_files: u64,
    /// Every file, or class of files, that was not fully analyzed, with the
    /// reason. An empty vector is a positive claim — "nothing was
    /// skipped" — not the absence of information.
    pub gaps: Vec<CoverageGap>,
}

/// One file, or group of files, that coverage could not reach, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoverageGap {
    /// The path affected, relative to the repository root.
    pub path: String,
    /// Why this path was not analyzed.
    pub reason: CoverageGapReason,
    /// Free-text detail, e.g. the resource bound that was exceeded.
    pub detail: Option<String>,
}

/// Why a [`CoverageGap`] exists.
///
/// `#[non_exhaustive]`: new reasons are added as analysis grows; consumers
/// must already handle a reason they do not recognize as "some gap exists",
/// never as "no gap exists".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CoverageGapReason {
    /// The per-file or total wall-clock bound was exceeded.
    Timeout,
    /// The file exceeded the maximum size analyzed for content.
    SizeExceeded,
    /// The changed-file count bound was exceeded; this path was beyond it.
    FileCountExceeded,
    /// A parser failed on this file's content.
    ParseFailure,
    /// The path is a symlink and was classified by metadata only, per the
    /// threat model's "never follow symlinks" safeguard.
    Symlink,
    /// The content was identified as binary and was not parsed.
    Binary,
    /// No analyzer currently supports this file's language or format.
    Unsupported,
}

/// A single piece of normalized evidence behind a finding.
///
/// Every analyzer, native or external, produces evidence in this shape so
/// aggregation never has to special-case a source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    /// The analyzer or report that produced this evidence, e.g.
    /// `"native:git-diff"` or `"external:sarif"`.
    pub source: String,
    /// Whether this evidence came from PRisk's own measurement or from an
    /// ingested external report.
    pub trust: TrustLevel,
    /// Where in the changeset this evidence applies, when applicable.
    pub location: Option<Location>,
    /// The metric this evidence reports, e.g. `"cyclomatic_complexity"`.
    pub metric: String,
    /// The metric's value before the change, when applicable.
    pub before: Option<String>,
    /// The metric's value after the change.
    pub after: Option<String>,
    /// Whether this evidence is a direct measurement or an inferred
    /// heuristic. Consumers must not treat a heuristic as a measured fact.
    pub reliability: Reliability,
    /// Known limitations of this evidence, stated rather than implied.
    pub limitations: Vec<String>,
}

/// A location within the changeset that a piece of [`Evidence`] applies to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Location {
    /// The path, relative to the repository root.
    pub path: String,
    /// The line number, when the evidence is line-specific.
    pub line: Option<u32>,
}

/// Where a piece of [`Evidence`] came from.
///
/// `#[non_exhaustive]`: a finer-grained trust taxonomy is a minor-version
/// addition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TrustLevel {
    /// Produced directly by PRisk's own analyzers.
    Native,
    /// Ingested from an external report. Per the threat model, external
    /// evidence never silently acquires the authority of a native
    /// measurement — this field is how a consumer tells them apart.
    External,
}

/// Whether a piece of [`Evidence`] is a direct measurement or an inferred
/// heuristic.
///
/// `#[non_exhaustive]`: a reliability taxonomy is expected to grow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Reliability {
    /// Directly measured from the changeset.
    Measured,
    /// Inferred by a heuristic rather than directly measured.
    Heuristic,
}

/// An ordinal severity level. Deliberately not a numeric score: ordinal
/// categories cannot be averaged into a false precision the way numbers
/// invite being averaged.
///
/// `#[non_exhaustive]`: a finer-grained severity scale is a minor-version
/// addition; consumers must already handle a level they do not recognize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Severity {
    /// No indication of elevated risk or load.
    None,
    Low,
    Medium,
    High,
}

impl Severity {
    /// A short, human-readable label, e.g. `"high"`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// The review-load tier: a five-level scale, distinct from [`Severity`]'s
/// four levels, because "how much effort to review" and "how severe a
/// consequence" are different questions that happen to both be ordinal.
///
/// `#[non_exhaustive]`: see [`Severity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LoadTier {
    Trivial,
    Small,
    Medium,
    Large,
    VeryLarge,
}

impl LoadTier {
    /// A short, human-readable label, e.g. `"very large"`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Trivial => "trivial",
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::VeryLarge => "very large",
        }
    }
}

/// The four assessment dimensions, kept separate by design. See the
/// project's architecture decisions: risk, review load, coherence and review
/// readiness must never be averaged into a single score, and review
/// readiness is never a merge-readiness claim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assessment {
    /// The potential consequence of the change.
    pub risk: Dimension,
    /// The ordinal severity behind `risk.summary`. Exposed as a structured
    /// value, alongside the free-text summary, so two snapshots can be
    /// compared for a material change without parsing prose — see
    /// [`crate::compare`].
    pub risk_severity: Severity,
    /// The cognitive effort required to review the change.
    pub review_load: Dimension,
    /// The ordinal tier behind `review_load.summary`, for the same reason
    /// as [`Self::risk_severity`].
    pub review_load_tier: LoadTier,
    /// How focused the change is.
    pub coherence: Dimension,
    /// The availability of verification evidence for the changed surfaces.
    /// This is a statement about evidence, never a merge-readiness claim.
    pub review_readiness: Dimension,
}

/// One assessment dimension's result: a human-readable summary plus the
/// evidence that supports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dimension {
    /// A short, human-readable summary of this dimension's result.
    pub summary: String,
    /// Indices into [`AssessmentSnapshot::evidence`] supporting this
    /// dimension's summary, so a consumer can trace a conclusion back to
    /// measured or inferred facts rather than take the summary on faith.
    pub evidence_indices: Vec<usize>,
}

#[cfg(test)]
// A failed `unwrap`/`expect` in a test is the test failing loudly, which is
// exactly the desired behaviour — the workspace-wide lint exists for product
// code, not assertions.
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct ReasonOnly {
        #[allow(dead_code)]
        reason: CoverageGapReason,
    }

    fn sample() -> AssessmentSnapshot {
        AssessmentSnapshot {
            schema_version: SCHEMA_VERSION.to_string(),
            tool_version: "0.0.0".to_string(),
            comparison: Comparison {
                base: GitRef {
                    revision: "main".to_string(),
                    resolved_sha: "a".repeat(40),
                },
                head: GitRef {
                    revision: "feature".to_string(),
                    resolved_sha: "b".repeat(40),
                },
                merge_base: Some("c".repeat(40)),
                mode: ComparisonMode::MergeBase,
            },
            configuration_fingerprint: "d".repeat(64),
            analyzers: vec![AnalyzerInfo {
                name: "git".to_string(),
                version: "1.0.0".to_string(),
            }],
            coverage: Coverage {
                analyzed_files: 3,
                gaps: vec![CoverageGap {
                    path: "vendor/blob.bin".to_string(),
                    reason: CoverageGapReason::Binary,
                    detail: None,
                }],
            },
            evidence: vec![Evidence {
                source: "native:git-diff".to_string(),
                trust: TrustLevel::Native,
                location: Some(Location {
                    path: "src/lib.rs".to_string(),
                    line: Some(42),
                }),
                metric: "lines_changed".to_string(),
                before: Some("10".to_string()),
                after: Some("25".to_string()),
                reliability: Reliability::Measured,
                limitations: vec![],
            }],
            reports: vec![],
            report_gaps: vec![],
            correlation_groups: vec![],
            assessment: Assessment {
                risk: Dimension {
                    summary: "Low: isolated change to a single module.".to_string(),
                    evidence_indices: vec![0],
                },
                risk_severity: Severity::Low,
                review_load: Dimension {
                    summary: "Small: one file, fifteen lines changed.".to_string(),
                    evidence_indices: vec![0],
                },
                review_load_tier: LoadTier::Small,
                coherence: Dimension {
                    summary: "Focused: a single concern.".to_string(),
                    evidence_indices: vec![],
                },
                review_readiness: Dimension {
                    summary: "No verification evidence found for this change.".to_string(),
                    evidence_indices: vec![],
                },
            },
        }
    }

    #[test]
    fn schema_version_is_defined() {
        assert_eq!(SCHEMA_VERSION, "0.4.0");
    }

    #[test]
    fn snapshot_round_trips_through_json() {
        let original = sample();
        let json = serde_json::to_string_pretty(&original).expect("snapshot must serialize");
        let decoded: AssessmentSnapshot =
            serde_json::from_str(&json).expect("snapshot must deserialize");
        assert_eq!(original, decoded);
    }

    #[test]
    fn older_snapshots_without_report_fields_remain_readable() {
        let mut previous = serde_json::to_value(sample()).expect("serialize");
        previous["schema_version"] = "0.3.0".into();
        for field in ["reports", "report_gaps", "correlation_groups"] {
            previous.as_object_mut().expect("object").remove(field);
        }
        let decoded: AssessmentSnapshot = serde_json::from_value(previous).expect("old snapshot");
        assert!(decoded.reports.is_empty());
        assert!(decoded.report_gaps.is_empty());
        assert!(decoded.correlation_groups.is_empty());
    }

    #[test]
    fn unknown_enum_variants_are_rejected_rather_than_silently_coerced() {
        // A field renamed via #[serde(rename_all)] must not accept its Rust
        // identifier casing; this guards against the rename silently
        // reverting.
        let bad = r#"{"reason":"Binary"}"#;
        assert!(serde_json::from_str::<ReasonOnly>(bad).is_err());
    }

    #[test]
    fn coverage_gap_reason_serializes_as_snake_case() {
        let json = serde_json::to_string(&CoverageGapReason::FileCountExceeded).unwrap();
        assert_eq!(json, "\"file_count_exceeded\"");
    }

    #[test]
    fn severity_serializes_as_snake_case() {
        let json = serde_json::to_string(&Severity::High).unwrap();
        assert_eq!(json, "\"high\"");
    }

    #[test]
    fn load_tier_serializes_as_snake_case() {
        let json = serde_json::to_string(&LoadTier::VeryLarge).unwrap();
        assert_eq!(json, "\"very_large\"");
    }

    #[test]
    fn severity_ordinal_comparison_runs_from_none_to_high() {
        assert!(Severity::None < Severity::Low);
        assert!(Severity::Low < Severity::Medium);
        assert!(Severity::Medium < Severity::High);
    }

    #[test]
    fn load_tier_ordinal_comparison_runs_from_trivial_to_very_large() {
        assert!(LoadTier::Trivial < LoadTier::Small);
        assert!(LoadTier::Small < LoadTier::Medium);
        assert!(LoadTier::Medium < LoadTier::Large);
        assert!(LoadTier::Large < LoadTier::VeryLarge);
    }

    #[test]
    fn evidence_indices_reference_a_valid_position_in_the_sample() {
        let snap = sample();
        for idx in &snap.assessment.risk.evidence_indices {
            assert!(snap.evidence.get(*idx).is_some());
        }
    }
}
