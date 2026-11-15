//! Rendering an assessment for human consumption.
//!
//! Machine-readable output is just the serialized [`AssessmentSnapshot`]
//! (`serde_json::to_string`); there is no separate machine format to
//! maintain. This module covers the compact text form only.

use std::fmt::Write as _;

use crate::compare::{ComparisonOutcome, DimensionChange};
use crate::indicators::PriorityFinding;
use crate::snapshot::{AssessmentSnapshot, ComparisonMode, LoadTier, Severity};

/// Renders `snapshot` as compact, human-readable text, with at most
/// `max_priorities` entries in the "top priorities" section.
///
/// The bound is enforced here, in code, rather than left as a convention a
/// future change could silently drop: this is a deliberate design point
/// (PRisk reports review effort, not a review essay), not a display nicety.
#[must_use]
pub fn render_text(
    snapshot: &AssessmentSnapshot,
    prioritized_findings: &[PriorityFinding],
    max_priorities: usize,
) -> String {
    let mut out = String::new();

    let _ = writeln!(
        out,
        "PRisk assessment: {} -> {} ({})",
        safe_text(&snapshot.comparison.base.revision),
        safe_text(&snapshot.comparison.head.revision),
        mode_label(snapshot.comparison.mode),
    );
    let _ = writeln!(
        out,
        "Risk: {}",
        safe_text(&snapshot.assessment.risk.summary)
    );
    let _ = writeln!(
        out,
        "Review load: {}",
        safe_text(&snapshot.assessment.review_load.summary)
    );
    let _ = writeln!(
        out,
        "Coherence: {}",
        safe_text(&snapshot.assessment.coherence.summary)
    );
    let _ = writeln!(
        out,
        "Review readiness: {}",
        safe_text(&snapshot.assessment.review_readiness.summary)
    );

    if !snapshot.coverage.gaps.is_empty() {
        let _ = writeln!(
            out,
            "Coverage gaps: {} (see --format json for details)",
            snapshot.coverage.gaps.len()
        );
        if let Some(detail) = snapshot
            .coverage
            .gaps
            .iter()
            .find(|gap| gap.path == ".prisk-policy.json")
            .and_then(|gap| gap.detail.as_deref())
        {
            let _ = writeln!(out, "Critical-path policy: {}", safe_text(detail));
        }
    }

    if snapshot.reports.is_empty()
        && snapshot
            .report_gaps
            .iter()
            .any(|gap| gap.reason == crate::snapshot::ReportGapReason::NotProvided)
    {
        let _ = writeln!(out, "External reports: not provided (status unknown)");
    } else {
        let _ = writeln!(
            out,
            "External reports: {} untrusted supplied",
            snapshot.reports.len()
        );
        if !snapshot.report_gaps.is_empty() {
            let _ = writeln!(
                out,
                "Report gaps: {} (see --format json for details)",
                snapshot.report_gaps.len()
            );
        }
    }

    if !prioritized_findings.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "Top priorities:");
        for (rank, finding) in prioritized_findings.iter().take(max_priorities).enumerate() {
            let _ = writeln!(
                out,
                "  {}. {} — {} ({}){}",
                rank + 1,
                safe_text(&finding.path),
                finding.reason,
                severity_label(finding.severity),
                external_sources(snapshot, &finding.path),
            );
        }
        let remaining = prioritized_findings.len().saturating_sub(max_priorities);
        if remaining > 0 {
            let _ = writeln!(
                out,
                "  ...and {remaining} more; rerun with --max-priorities {} for all ranked findings.",
                prioritized_findings.len()
            );
        }
    }

    out
}

fn safe_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_control() {
            escaped.extend(ch.escape_default());
        } else {
            escaped.push(ch);
        }
    }
    escaped
}

fn external_sources(snapshot: &AssessmentSnapshot, path: &str) -> String {
    let sources: std::collections::BTreeSet<_> = snapshot
        .correlation_groups
        .iter()
        .filter(|group| group.path == path)
        .flat_map(|group| group.evidence_indices.iter())
        .filter_map(|index| snapshot.evidence.get(*index))
        .map(|evidence| evidence.source.as_str())
        .collect();
    if sources.is_empty() {
        return String::new();
    }
    let abbreviated: Vec<String> = sources
        .iter()
        .take(3)
        .filter_map(|source| source.strip_prefix("external:"))
        .filter_map(|source| source.split_once(":sha256:"))
        .map(|(format, digest)| format!("{format}:{}", &digest[..digest.len().min(12)]))
        .collect();
    let remaining = sources.len().saturating_sub(abbreviated.len());
    let extra = if remaining == 0 {
        String::new()
    } else {
        format!(", +{remaining} more")
    };
    format!(
        " [external sources: {}{extra}; unverified]",
        abbreviated.join(", ")
    )
}

fn mode_label(mode: ComparisonMode) -> &'static str {
    // `ComparisonMode` is `#[non_exhaustive]` for consumers outside this
    // crate, but within the crate that defines it, matching is exhaustive —
    // a wildcard arm here would be dead code, not forward compatibility, so
    // there is deliberately none. Adding a variant means the compiler forces
    // this match to be updated in the same crate that added it.
    match mode {
        ComparisonMode::MergeBase => "merge-base",
        ComparisonMode::TwoDot => "two-dot",
        ComparisonMode::Staged => "staged",
    }
}

fn severity_label(severity: Severity) -> &'static str {
    severity.label()
}

/// Renders a [`ComparisonOutcome`] — the result of comparing two snapshots
/// across PR revisions (TASK-52) — as compact text.
///
/// Per the task's own acceptance criterion, only what changed is shown: an
/// unchanged dimension is omitted entirely rather than re-printed as
/// "unchanged", and an incompatible-schema comparison says so plainly
/// instead of guessing at a diff it cannot safely produce.
#[must_use]
pub fn render_comparison_text(outcome: &ComparisonOutcome) -> String {
    let mut out = String::new();
    match outcome {
        ComparisonOutcome::IncompatibleSchema {
            previous_schema_version,
            current_schema_version,
        } => {
            let _ = writeln!(
                out,
                "Cannot compare: schema versions {previous_schema_version} and \
                 {current_schema_version} have different major versions and are not \
                 safely comparable."
            );
        }
        ComparisonOutcome::Compared(diff) => {
            if diff.risk.is_none() && diff.review_load.is_none() {
                let _ = writeln!(
                    out,
                    "No material risk or review-load change since the previous snapshot."
                );
            } else {
                if let Some(change) = &diff.risk {
                    render_change(&mut out, "Risk", change, Severity::label);
                }
                if let Some(change) = &diff.review_load {
                    render_change(&mut out, "Review load", change, LoadTier::label);
                }
            }
        }
    }
    out
}

fn render_change<T: Copy>(
    out: &mut String,
    label: &str,
    change: &DimensionChange<T>,
    level_label: impl Fn(T) -> &'static str,
) {
    let _ = writeln!(
        out,
        "{label} changed: {} -> {}",
        level_label(change.previous),
        level_label(change.current),
    );
    let _ = writeln!(out, "  previous: {}", change.previous_summary);
    let _ = writeln!(out, "  current:  {}", change.current_summary);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::compare::{self, DimensionChange};
    use crate::snapshot::{Assessment, Comparison, Coverage, Dimension, GitRef};

    fn sample_snapshot() -> AssessmentSnapshot {
        AssessmentSnapshot {
            schema_version: crate::snapshot::SCHEMA_VERSION.to_string(),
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
                analyzed_files: 2,
                gaps: vec![],
            },
            evidence: vec![],
            assessment: Assessment {
                risk: Dimension {
                    summary: "High risk: Cargo.toml (dependency role).".to_string(),
                    evidence_indices: vec![],
                },
                risk_severity: Severity::High,
                review_load: Dimension {
                    summary: "Small review load: 2 line(s) across 1 file(s) (1 substantive)."
                        .to_string(),
                    evidence_indices: vec![],
                },
                review_load_tier: LoadTier::Small,
                coherence: Dimension {
                    summary: "Coherence is not implemented yet.".to_string(),
                    evidence_indices: vec![],
                },
                review_readiness: Dimension {
                    summary: "Review readiness is not implemented yet.".to_string(),
                    evidence_indices: vec![],
                },
            },
        }
    }

    #[test]
    fn renders_comparison_risk_and_review_load() {
        let snapshot = sample_snapshot();
        let text = render_text(&snapshot, &[], 3);
        assert!(text.contains("main -> feature (merge-base)"));
        assert!(text.contains("High risk: Cargo.toml"));
        assert!(text.contains("Small review load"));
    }

    #[test]
    fn renders_review_readiness() {
        let snapshot = sample_snapshot();
        let text = render_text(&snapshot, &[], 3);
        assert!(text.contains("Review readiness: Review readiness is not implemented yet."));
    }

    #[test]
    fn renders_coherence() {
        let snapshot = sample_snapshot();
        let text = render_text(&snapshot, &[], 3);
        assert!(text.contains("Coherence: Coherence is not implemented yet."));
    }

    #[test]
    fn omits_priorities_section_when_there_are_none() {
        let snapshot = sample_snapshot();
        let text = render_text(&snapshot, &[], 3);
        assert!(!text.contains("Top priorities"));
    }

    #[test]
    fn caps_priorities_at_the_given_limit_and_says_how_many_more_exist() {
        let snapshot = sample_snapshot();
        let findings: Vec<PriorityFinding> = (0..5)
            .map(|i| PriorityFinding {
                path: format!("file_{i}.rs"),
                severity: Severity::High,
                reason: "test reason",
            })
            .collect();
        let text = render_text(&snapshot, &findings, 3);
        assert_eq!(text.matches("file_").count(), 3, "{text}");
        assert!(text.contains("and 2 more"), "{text}");
        assert!(text.contains("--max-priorities 5"), "{text}");
        assert!(!text.contains("--format json for all findings"), "{text}");
    }

    #[test]
    fn does_not_mention_more_when_findings_fit_within_the_limit() {
        let snapshot = sample_snapshot();
        let findings = vec![PriorityFinding {
            path: "file.rs".to_string(),
            severity: Severity::High,
            reason: "test reason",
        }];
        let text = render_text(&snapshot, &findings, 3);
        assert!(!text.contains("more"), "{text}");
    }

    #[test]
    fn text_output_does_not_emit_control_characters_from_untrusted_paths_or_labels() {
        let mut snapshot = sample_snapshot();
        snapshot.comparison.head.revision = "candidate\n::error::spoof".to_string();
        snapshot.assessment.risk.summary = "Low: docs/a\r::error::spoof".to_string();
        let findings = vec![PriorityFinding {
            path: "docs/a\n::error::spoof".to_string(),
            severity: Severity::None,
            reason: "unverified external report finding",
        }];
        let text = render_text(&snapshot, &findings, 3);
        assert!(!text.contains("\n::error::"), "{text}");
        assert!(!text.contains("\r::error::"), "{text}");
        assert!(text.contains("docs/a\\n::error::spoof"), "{text}");
    }

    #[test]
    fn staged_mode_renders_a_staged_label() {
        let mut snapshot = sample_snapshot();
        snapshot.comparison.mode = ComparisonMode::Staged;
        snapshot.comparison.head.revision = "(staged)".to_string();
        let text = render_text(&snapshot, &[], 3);
        assert!(text.contains("(staged)"));
    }

    #[test]
    fn comparison_incompatible_schema_says_so_plainly() {
        let outcome = ComparisonOutcome::IncompatibleSchema {
            previous_schema_version: "0.2.0".to_string(),
            current_schema_version: "1.0.0".to_string(),
        };
        let text = render_comparison_text(&outcome);
        assert!(text.contains("Cannot compare"), "{text}");
        assert!(text.contains("0.2.0"), "{text}");
        assert!(text.contains("1.0.0"), "{text}");
    }

    #[test]
    fn comparison_with_no_change_says_so_and_omits_both_dimensions() {
        let outcome = ComparisonOutcome::Compared(compare::SnapshotDiff {
            risk: None,
            review_load: None,
        });
        let text = render_comparison_text(&outcome);
        assert!(
            text.contains("No material risk or review-load change"),
            "{text}"
        );
        assert!(!text.contains("Risk changed"), "{text}");
        assert!(!text.contains("Review load changed"), "{text}");
    }

    #[test]
    fn comparison_only_shows_the_dimension_that_changed() {
        let outcome = ComparisonOutcome::Compared(compare::SnapshotDiff {
            risk: Some(DimensionChange {
                previous: Severity::Low,
                current: Severity::High,
                previous_summary: "Low risk: isolated.".to_string(),
                current_summary: "High risk: Cargo.toml.".to_string(),
            }),
            review_load: None,
        });
        let text = render_comparison_text(&outcome);
        assert!(text.contains("Risk changed: low -> high"), "{text}");
        assert!(text.contains("Low risk: isolated."), "{text}");
        assert!(text.contains("High risk: Cargo.toml."), "{text}");
        assert!(
            !text.contains("Review load changed"),
            "an unchanged dimension must not be shown: {text}"
        );
    }
}
