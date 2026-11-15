//! Comparing two assessment snapshots across PR revisions (TASK-52).
//!
//! A single assessment answers "what does this changeset look like right
//! now". This module answers a different question: "has anything material
//! changed since the last time this PR was assessed" — comparing today's
//! snapshot against one persisted from an earlier run (e.g. a prior CI
//! invocation on the same pull request), so a reviewer is not shown the
//! same findings again on every push.
//!
//! # What counts as material
//!
//! Only [`Severity`] and [`LoadTier`] — the structured, ordinal values
//! behind the risk and review-load dimensions — are compared. Free-text
//! summaries are **not** diffed character by character: a summary can
//! change wording (a different file list, a different count) without the
//! underlying severity changing at all, and treating every wording change
//! as "material" would be noisy on nearly every push. Comparing the ordinal
//! value instead means a comparison is exact, not a guess at what changed
//! in a sentence.
//!
//! Coherence and review readiness are out of this comparison's scope today:
//! neither carries a structured ordinal value in the schema, and this
//! task's own acceptance criterion is scoped to risk and review load only.
//!
//! # Schema compatibility
//!
//! Two snapshots may come from different tool versions — a persisted
//! snapshot from an earlier CI run, compared against today's engine build.
//! Per [`crate::snapshot`]'s versioning policy, only a **major** version
//! change can alter an existing field's meaning or type; comparing across a
//! major version difference would mean trusting a value whose shape or
//! meaning this engine no longer guarantees. When the major versions
//! differ, or either version string cannot be parsed, comparison is
//! refused outright — never attempted with an unverified assumption that
//! the shapes still line up.

use serde::Serialize;

use crate::snapshot::{AssessmentSnapshot, LoadTier, Severity};

/// The result of comparing two snapshots.
///
/// This is a derived report, not part of [`crate::snapshot`]'s versioned
/// public contract — it describes a relationship between two snapshots,
/// not a snapshot itself, so it carries no schema version of its own.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonOutcome {
    /// The two snapshots share a compatible schema major version; `diff`
    /// describes what changed.
    Compared(SnapshotDiff),
    /// The two snapshots' schema versions are not safely comparable —
    /// different major versions, or a version string that could not be
    /// parsed. Comparing anyway would mean assuming the shapes still line
    /// up without verifying it; this is never attempted.
    IncompatibleSchema {
        previous_schema_version: String,
        current_schema_version: String,
    },
}

/// What changed between two compatible snapshots. A field is `None` when
/// that dimension's ordinal value did not change — the task's own
/// acceptance criterion is "only changed priorities shown", so an unchanged
/// dimension carries no entry here, rather than an entry recording "no
/// change".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SnapshotDiff {
    pub risk: Option<DimensionChange<Severity>>,
    pub review_load: Option<DimensionChange<LoadTier>>,
}

/// One dimension's change between two snapshots: the ordinal values on
/// both sides, plus each side's free-text summary for display — the
/// ordinal decides *whether* this is material, the summaries say *what*
/// changed in human terms.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DimensionChange<T> {
    pub previous: T,
    pub current: T,
    pub previous_summary: String,
    pub current_summary: String,
}

/// Compares `previous` against `current`, refusing to compare across an
/// incompatible schema major version rather than guessing.
#[must_use]
pub fn compare(previous: &AssessmentSnapshot, current: &AssessmentSnapshot) -> ComparisonOutcome {
    let (Some(previous_major), Some(current_major)) = (
        major_version(&previous.schema_version),
        major_version(&current.schema_version),
    ) else {
        return ComparisonOutcome::IncompatibleSchema {
            previous_schema_version: previous.schema_version.clone(),
            current_schema_version: current.schema_version.clone(),
        };
    };

    if previous_major != current_major {
        return ComparisonOutcome::IncompatibleSchema {
            previous_schema_version: previous.schema_version.clone(),
            current_schema_version: current.schema_version.clone(),
        };
    }

    let risk = dimension_change(
        previous.assessment.risk_severity,
        current.assessment.risk_severity,
        &previous.assessment.risk.summary,
        &current.assessment.risk.summary,
    );
    let review_load = dimension_change(
        previous.assessment.review_load_tier,
        current.assessment.review_load_tier,
        &previous.assessment.review_load.summary,
        &current.assessment.review_load.summary,
    );

    ComparisonOutcome::Compared(SnapshotDiff { risk, review_load })
}

fn dimension_change<T: PartialEq + Copy>(
    previous: T,
    current: T,
    previous_summary: &str,
    current_summary: &str,
) -> Option<DimensionChange<T>> {
    if previous == current {
        return None;
    }
    Some(DimensionChange {
        previous,
        current,
        previous_summary: previous_summary.to_string(),
        current_summary: current_summary.to_string(),
    })
}

/// Parses the leading `major` component out of a `major.minor.patch`
/// schema-version string. Returns `None` for anything that does not start
/// with a valid integer followed by a `.` — malformed input is a reason to
/// refuse comparison, never a reason to assume compatibility.
fn major_version(schema_version: &str) -> Option<u64> {
    schema_version.split('.').next()?.parse().ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::snapshot::{Assessment, Comparison, ComparisonMode, Coverage, Dimension, GitRef};

    fn snapshot(
        schema_version: &str,
        risk_severity: Severity,
        review_load_tier: LoadTier,
    ) -> AssessmentSnapshot {
        AssessmentSnapshot {
            schema_version: schema_version.to_string(),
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
            configuration_fingerprint: "fnv1a:0".to_string(),
            analyzers: vec![],
            reports: vec![],
            report_gaps: vec![],
            correlation_groups: vec![],
            coverage: Coverage {
                analyzed_files: 1,
                gaps: vec![],
            },
            evidence: vec![],
            assessment: Assessment {
                risk: Dimension {
                    summary: format!("{risk_severity:?} risk: fixture."),
                    evidence_indices: vec![],
                },
                risk_severity,
                review_load: Dimension {
                    summary: format!("{review_load_tier:?} review load: fixture."),
                    evidence_indices: vec![],
                },
                review_load_tier,
                coherence: Dimension {
                    summary: "Focused: a single concern.".to_string(),
                    evidence_indices: vec![],
                },
                review_readiness: Dimension {
                    summary: "Not applicable.".to_string(),
                    evidence_indices: vec![],
                },
            },
        }
    }

    #[test]
    fn identical_snapshots_produce_no_changes() {
        let previous = snapshot("0.3.0", Severity::Low, LoadTier::Small);
        let current = snapshot("0.3.0", Severity::Low, LoadTier::Small);
        let outcome = compare(&previous, &current);
        assert_eq!(
            outcome,
            ComparisonOutcome::Compared(SnapshotDiff {
                risk: None,
                review_load: None,
            })
        );
    }

    #[test]
    fn a_risk_escalation_is_reported_as_a_change() {
        let previous = snapshot("0.3.0", Severity::Low, LoadTier::Small);
        let current = snapshot("0.3.0", Severity::High, LoadTier::Small);
        let outcome = compare(&previous, &current);
        let ComparisonOutcome::Compared(diff) = outcome else {
            panic!("expected a compared outcome");
        };
        assert_eq!(diff.risk.unwrap().current, Severity::High);
        assert!(diff.review_load.is_none(), "review load did not change");
    }

    #[test]
    fn a_review_load_change_alone_does_not_report_risk_as_changed() {
        let previous = snapshot("0.3.0", Severity::Medium, LoadTier::Small);
        let current = snapshot("0.3.0", Severity::Medium, LoadTier::VeryLarge);
        let outcome = compare(&previous, &current);
        let ComparisonOutcome::Compared(diff) = outcome else {
            panic!("expected a compared outcome");
        };
        assert!(diff.risk.is_none(), "risk did not change");
        assert_eq!(diff.review_load.unwrap().current, LoadTier::VeryLarge);
    }

    #[test]
    fn a_risk_drop_is_reported_too_not_only_an_escalation() {
        // Comparison is symmetric: getting better is still a material
        // change worth surfacing, not only getting worse.
        let previous = snapshot("0.3.0", Severity::High, LoadTier::Small);
        let current = snapshot("0.3.0", Severity::None, LoadTier::Small);
        let outcome = compare(&previous, &current);
        let ComparisonOutcome::Compared(diff) = outcome else {
            panic!("expected a compared outcome");
        };
        assert_eq!(diff.risk.unwrap().current, Severity::None);
    }

    #[test]
    fn differing_major_versions_are_not_compared() {
        let previous = snapshot("0.3.0", Severity::High, LoadTier::Small);
        let mut current = snapshot("1.0.0", Severity::None, LoadTier::Small);
        current.schema_version = "1.0.0".to_string();
        let outcome = compare(&previous, &current);
        assert_eq!(
            outcome,
            ComparisonOutcome::IncompatibleSchema {
                previous_schema_version: "0.3.0".to_string(),
                current_schema_version: "1.0.0".to_string(),
            }
        );
    }

    #[test]
    fn same_major_different_minor_is_still_compared() {
        // Per the schema's own versioning policy, a minor version only adds
        // fields or enum variants — it never changes an existing field's
        // meaning, so comparison across a minor difference is safe.
        let previous = snapshot("0.2.0", Severity::Low, LoadTier::Small);
        let current = snapshot("0.3.0", Severity::High, LoadTier::Small);
        let outcome = compare(&previous, &current);
        assert!(matches!(outcome, ComparisonOutcome::Compared(_)));
    }

    #[test]
    fn a_malformed_schema_version_is_refused_not_assumed_compatible() {
        let previous = snapshot("not-a-version", Severity::Low, LoadTier::Small);
        let current = snapshot("0.3.0", Severity::High, LoadTier::Small);
        let outcome = compare(&previous, &current);
        assert!(matches!(
            outcome,
            ComparisonOutcome::IncompatibleSchema { .. }
        ));
    }

    #[test]
    fn major_version_parses_the_leading_integer() {
        assert_eq!(major_version("0.3.0"), Some(0));
        assert_eq!(major_version("2.10.1"), Some(2));
        assert_eq!(major_version(""), None);
        assert_eq!(major_version("v1.0.0"), None);
    }
}
