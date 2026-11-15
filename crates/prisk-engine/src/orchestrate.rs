//! Assembles a complete [`AssessmentSnapshot`] from a repository on disk.
//!
//! This is the one place that ties `git`, `classification`, `indicators` and
//! `snapshot` together into the engine's actual output contract. It is
//! deliberately in the engine, not in the `prisk` CLI crate: the architecture
//! states that one deterministic engine backs both the CLI and the future
//! GitHub Action adapter, and this glue is exactly what both must share
//! rather than each reimplement.

use std::collections::BTreeSet;
use std::path::Path;

use crate::classification::{self, Override};
use crate::correlation;
use crate::external_reports::{self, ReportInput};
use crate::git::{ChangedFile, ContentLookup, GitError, RefComparisonMode, Repository};
use crate::indicators::PriorityFinding;
use crate::provenance;
use crate::snapshot::{
    AnalyzerInfo, Assessment, AssessmentSnapshot, Comparison, ComparisonMode, CoverageGap,
    CoverageGapReason,
};
use crate::syntax::{self, FileFindings};
use crate::test_weakening;

/// What to compare.
#[derive(Debug, Clone)]
pub enum ComparisonRequest {
    /// Compare two revisions under the given mode.
    Refs {
        base: String,
        head: String,
        mode: RefComparisonMode,
    },
    /// Compare the index against `HEAD` (what would be committed right now).
    Staged,
}

/// Trust asserted by an authenticated caller, never inferred from a local Git ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseTrust {
    /// Local refs do not prove branch protection. Critical-path policy is not applied.
    Unverified,
    /// The caller independently verified that the base SHA belongs to a protected branch.
    AttestedProtected,
}

/// The result of [`assess_repository`]: the complete snapshot (the public,
/// serializable contract), plus the ranked per-file findings that produced
/// its risk dimension. The two are returned separately because
/// `prioritized_findings` is a presentation concept — "what should a human
/// look at first" — not part of the versioned snapshot contract itself; a
/// text renderer needs it, a JSON consumer does not.
#[derive(Debug, Clone)]
pub struct AssessmentResult {
    pub snapshot: AssessmentSnapshot,
    pub prioritized_findings: Vec<PriorityFinding>,
}

/// Produces a complete assessment for `repo_path` under `request`,
/// classifying changed paths with `overrides`.
///
/// `declared_actor` is an optional identity supplied by the caller — e.g.
/// GitHub Actions' `GITHUB_ACTOR` — used only for declared-provenance
/// evidence (TASK-53). The engine never reads the environment itself, so
/// the same logic serves the CLI and any future adapter identically; pass
/// `None` when no such identity is available.
///
/// All four assessment dimensions — risk, review load, coherence, and
/// review readiness — are implemented as of this version; none carries a
/// placeholder value.
///
/// # Errors
///
/// Returns [`GitError`] if `repo_path` is not a Git repository, or a
/// requested revision cannot be resolved.
#[allow(clippy::too_many_lines)]
pub fn assess_repository(
    repo_path: &Path,
    request: &ComparisonRequest,
    overrides: &[Override<'_>],
    declared_actor: Option<&str>,
) -> Result<AssessmentResult, GitError> {
    assess_repository_with_base_trust(
        repo_path,
        request,
        overrides,
        declared_actor,
        BaseTrust::Unverified,
    )
}

/// Like [`assess_repository`], but permits an authenticated integration to
/// attest that the supplied base revision is from a protected branch.
/// Local CLI arguments, branch names and candidate repository files are never
/// sufficient evidence for [`BaseTrust::AttestedProtected`].
///
/// # Errors
///
/// Returns [`GitError`] if repository acquisition fails.
#[allow(clippy::too_many_lines)]
pub fn assess_repository_with_base_trust(
    repo_path: &Path,
    request: &ComparisonRequest,
    overrides: &[Override<'_>],
    declared_actor: Option<&str>,
    base_trust: BaseTrust,
) -> Result<AssessmentResult, GitError> {
    assess_repository_with_reports(
        repo_path,
        request,
        overrides,
        declared_actor,
        base_trust,
        &[],
    )
}

/// Assesses a comparison with optional, explicitly supplied untrusted reports.
/// Missing or invalid reports are recorded as report-level gaps, not as clean
/// verification evidence. A caller cannot turn external data into policy.
///
/// # Errors
/// Returns [`GitError`] if repository acquisition fails.
#[allow(clippy::too_many_lines)]
pub fn assess_repository_with_reports(
    repo_path: &Path,
    request: &ComparisonRequest,
    overrides: &[Override<'_>],
    declared_actor: Option<&str>,
    base_trust: BaseTrust,
    reports: &[ReportInput],
) -> Result<AssessmentResult, GitError> {
    let repo = Repository::open(repo_path)?;

    let acquisition = match request {
        ComparisonRequest::Refs { base, head, mode } => repo.acquire(base, head, *mode)?,
        ComparisonRequest::Staged => repo.acquire_staged()?,
    };

    let mut indicators = crate::indicators::assess(&acquisition.changes, overrides);
    let context = crate::contextual::assess(
        &repo,
        &acquisition.comparison,
        &acquisition.changes,
        acquisition.shallow,
        base_trust,
    );

    let ContentFindings {
        syntax: syntax_findings,
        tests: test_findings,
        reversibility: reversibility_findings,
        contracts: contract_findings,
        mut gaps,
    } = run_content_analysis(&repo, &acquisition.comparison, &acquisition.changes);

    let complexity = crate::indicators::assess_complexity(&syntax_findings, |path| {
        classification::classify(path, overrides)
    });
    let test_weakening_assessment = crate::indicators::assess_test_weakening(&test_findings);

    // Merge by maximum, the same rule every dimension in this engine uses:
    // complexity and test weakening can only raise the final severity/tier
    // above what role- and size-based indicators alone computed, never
    // override it with a lower value and never average the two together.
    let final_risk_severity = indicators
        .risk_severity
        .max(complexity.risk_severity)
        .max(test_weakening_assessment.risk_severity);
    if final_risk_severity > indicators.risk_severity {
        if test_weakening_assessment.risk_severity >= complexity.risk_severity {
            indicators
                .risk
                .summary
                .push_str(" Escalated by a weakened or removed test.");
        } else {
            indicators.risk.summary.push_str(
                " Escalated by a large syntax-aware complexity increase in an already-sensitive file.",
            );
        }
    }
    let final_review_load_tier = indicators.review_load_tier.max(complexity.review_load_tier);
    if final_review_load_tier > indicators.review_load_tier {
        indicators
            .review_load
            .summary
            .push_str(" Escalated by syntax-aware complexity increases.");
    }

    let mut evidence = indicators.evidence;
    let risk_evidence_start = evidence.len();
    evidence.extend(complexity.evidence);
    evidence.extend(test_weakening_assessment.evidence);
    if final_risk_severity > indicators.risk_severity
        || final_review_load_tier > indicators.review_load_tier
    {
        indicators
            .risk
            .evidence_indices
            .extend(risk_evidence_start..evidence.len());
        indicators
            .review_load
            .evidence_indices
            .extend(risk_evidence_start..evidence.len());
    }

    let has_reversibility_findings = !reversibility_findings.is_empty();
    if has_reversibility_findings {
        for finding in &reversibility_findings {
            if let Some(location) = &finding.location {
                promote_priority(
                    &mut indicators.prioritized_findings,
                    &location.path,
                    crate::snapshot::Severity::High,
                    "destructive persistent-state change",
                );
            }
        }
        let start = evidence.len();
        evidence.extend(reversibility_findings);
        indicators
            .risk
            .evidence_indices
            .extend(start..evidence.len());
        indicators.risk.summary.push_str(" Destructive change may affect persistent state; a Git revert cannot restore deleted data or resources.");
    }

    let has_contract_findings = !contract_findings.is_empty();
    if has_contract_findings {
        for finding in &contract_findings {
            if let Some(location) = &finding.location {
                promote_priority(
                    &mut indicators.prioritized_findings,
                    &location.path,
                    crate::snapshot::Severity::High,
                    "public contract shape change",
                );
            }
        }
        let start = evidence.len();
        evidence.extend(contract_findings);
        indicators
            .risk
            .evidence_indices
            .extend(start..evidence.len());
        indicators.risk.summary.push_str(" Exported API, JSON schema or event contract shape changed; review downstream consumers.");
    }

    let contextual_severity = if !context.critical_paths.is_empty() {
        crate::snapshot::Severity::High
    } else if !context.hotspots.is_empty() {
        crate::snapshot::Severity::Medium
    } else {
        crate::snapshot::Severity::None
    };
    if !context.critical_paths.is_empty() {
        indicators
            .risk
            .summary
            .push_str(" Protected-base critical path changed.");
    }
    if !context.hotspots.is_empty() {
        indicators.risk.summary.push_str(" Historical path churn suggests extra domain context during review; this does not rank contributors.");
    }
    for (paths, severity, reason) in [
        (
            &context.critical_paths,
            crate::snapshot::Severity::High,
            "configured critical path",
        ),
        (
            &context.hotspots,
            crate::snapshot::Severity::Medium,
            "historical hotspot",
        ),
    ] {
        for path in paths {
            promote_priority(&mut indicators.prioritized_findings, path, severity, reason);
        }
    }
    indicators.prioritized_findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.path.cmp(&b.path))
    });
    let start = evidence.len();
    evidence.extend(context.evidence);
    indicators
        .risk
        .evidence_indices
        .extend(start..evidence.len());
    gaps.extend(context.gaps);

    let assessed_risk_severity = final_risk_severity
        .max(if has_reversibility_findings || has_contract_findings {
            crate::snapshot::Severity::High
        } else {
            crate::snapshot::Severity::None
        })
        .max(contextual_severity);
    if assessed_risk_severity > indicators.risk_severity {
        let baseline_prefix = if indicators.risk_severity == crate::snapshot::Severity::None {
            "No elevated risk indicators found.".to_string()
        } else {
            format!("{:?} risk:", indicators.risk_severity)
        };
        let details = indicators
            .risk
            .summary
            .strip_prefix(&baseline_prefix)
            .unwrap_or(&indicators.risk.summary)
            .trim();
        indicators.risk.summary = format!(
            "{assessed_risk_severity:?} risk: {}",
            if details.is_empty() {
                "elevated indicators found."
            } else {
                details
            }
        );
    }

    gaps.sort_by(|a, b| a.path.cmp(&b.path));

    let review_readiness = crate::indicators::assess_review_readiness(
        &acquisition.changes,
        overrides,
        &test_findings,
        &mut evidence,
    );

    // `Staged` has no commit range at all — nothing is committed yet, so
    // there is no commit history to declare anything. Ref-to-ref modes walk
    // the same commits the comparison itself is defined over: the merge
    // base for `MergeBase` mode, `base` directly for `TwoDot`.
    if acquisition.comparison.mode != ComparisonMode::Staged {
        let provenance_base = acquisition
            .comparison
            .merge_base
            .as_deref()
            .unwrap_or(acquisition.comparison.base.resolved_sha.as_str());
        if let Ok(commits) =
            repo.commits_between(provenance_base, &acquisition.comparison.head.resolved_sha)
        {
            if let Some((_finding, provenance_evidence)) =
                provenance::assess(&commits, declared_actor)
            {
                evidence.extend(provenance_evidence);
            }
        }
        // A `GitError` here is deliberately swallowed, not propagated: this
        // is supplementary metadata, not a core dimension, so a history-walk
        // failure (e.g. a shallow clone without the relevant history) should
        // not abort an otherwise-successful assessment.
    } else if let Some((_finding, provenance_evidence)) = provenance::assess(&[], declared_actor) {
        evidence.extend(provenance_evidence);
    }

    let coherence = crate::indicators::assess_coherence(&acquisition.changes, &mut evidence);

    let imported = external_reports::ingest(
        &repo,
        &acquisition.comparison,
        &acquisition.changes,
        reports,
    );
    evidence.extend(imported.evidence);
    let correlated = correlation::correlate(&evidence);
    for path in &correlated.concerning_paths {
        if !indicators
            .prioritized_findings
            .iter()
            .any(|finding| &finding.path == path)
        {
            // External findings alone cannot raise the native risk severity.
            // A zero-severity presentation priority makes the unverified
            // follow-up visible without presenting it as measured risk.
            indicators.prioritized_findings.push(PriorityFinding {
                path: path.clone(),
                severity: crate::snapshot::Severity::None,
                reason: "unverified external report finding",
            });
        }
    }
    indicators.prioritized_findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.path.cmp(&b.path))
    });
    let mut report_gaps = imported.gaps;
    if correlated.truncated {
        report_gaps.push(crate::snapshot::ReportGap {
            report_id: None,
            reason: crate::snapshot::ReportGapReason::BoundExceeded,
            detail: "correlation group limit exceeded (4096); additional findings remain ungrouped"
                .to_string(),
        });
    }

    let libgit2 = git2::Version::get();
    let (major, minor, rev) = libgit2.libgit2_version();

    // A changed file is fully analyzed only when no native file-scoped gap
    // names its path. Assessment-wide gaps (history or unavailable base
    // policy) stay visible, but do not subtract unrelated changed files.
    let incomplete_paths: BTreeSet<_> = gaps.iter().map(|gap| gap.path.as_str()).collect();
    let analyzed_files = acquisition
        .changes
        .iter()
        .filter(|change| !incomplete_paths.contains(change.path.as_str()))
        .count();

    let snapshot = AssessmentSnapshot {
        schema_version: crate::snapshot::SCHEMA_VERSION.to_string(),
        tool_version: crate::engine_version().to_string(),
        comparison: acquisition.comparison,
        configuration_fingerprint: fingerprint(overrides, &context.policy_fingerprint),
        analyzers: vec![
            AnalyzerInfo {
                name: "libgit2".to_string(),
                version: format!("{major}.{minor}.{rev}"),
            },
            AnalyzerInfo {
                // tree-sitter's crate release version is not introspectable
                // at runtime; `LANGUAGE_VERSION` is the grammar ABI number
                // instead — a real, meaningful compatibility figure, just a
                // different kind of version. Named explicitly so it is never
                // mistaken for a crates.io release like "0.27.1".
                name: "tree-sitter-grammar-abi".to_string(),
                version: tree_sitter::LANGUAGE_VERSION.to_string(),
            },
        ],
        coverage: crate::snapshot::Coverage {
            analyzed_files: u64::try_from(analyzed_files).unwrap_or(u64::MAX),
            gaps,
        },
        evidence,
        reports: imported.reports,
        report_gaps,
        correlation_groups: correlated.groups,
        assessment: Assessment {
            risk: indicators.risk,
            risk_severity: assessed_risk_severity,
            review_load: indicators.review_load,
            review_load_tier: final_review_load_tier,
            coherence,
            review_readiness,
        },
    };

    Ok(AssessmentResult {
        snapshot,
        prioritized_findings: indicators.prioritized_findings,
    })
}

fn promote_priority(
    priorities: &mut Vec<PriorityFinding>,
    path: &str,
    severity: crate::snapshot::Severity,
    reason: &'static str,
) {
    if let Some(priority) = priorities.iter_mut().find(|f| f.path == path) {
        if priority.severity <= severity {
            priority.severity = severity;
            priority.reason = reason;
        }
    } else {
        priorities.push(PriorityFinding {
            path: path.to_string(),
            severity,
            reason,
        });
    }
}

// Runs syntax and test-weakening analysis over every changed file, sharing
// one content lookup between both — they read the same "before"/"after"
// bytes for entirely different purposes, so fetching twice would be pure
// waste. Content lookups route through a commit tree or the index depending
// on the comparison mode. A `GitError` reading one file's content becomes a
// coverage gap for that file, not a fatal error for the whole assessment —
// consistent with "absence of analysis is never absence of risk": one
// unreadable file must not silently abort analysis of every other file.
struct ContentFindings {
    syntax: Vec<FileFindings>,
    tests: Vec<test_weakening::FileFindings>,
    reversibility: Vec<crate::snapshot::Evidence>,
    contracts: Vec<crate::snapshot::Evidence>,
    gaps: Vec<CoverageGap>,
}

fn run_content_analysis(
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
) -> ContentFindings {
    let mut syntax_findings = Vec::new();
    let mut test_findings = Vec::new();
    let mut reversibility_findings = Vec::new();
    let mut contract_findings = Vec::new();
    let mut gaps = Vec::new();

    for change in changes {
        let (before, after) = match content_lookup(repo, comparison, change) {
            Ok(sides) => sides,
            Err(error) => {
                gaps.push(CoverageGap {
                    path: change.path.clone(),
                    reason: CoverageGapReason::ParseFailure,
                    detail: Some(error.to_string()),
                });
                continue;
            }
        };

        let (found, reversibility_gap) =
            crate::reversibility::assess(&change.path, change.status, &before, &after);
        reversibility_findings.extend(found);
        gaps.extend(reversibility_gap);
        match crate::contracts::assess(&change.path, change.old_path.as_deref(), &before, &after) {
            Ok(found) => {
                contract_findings.extend(found.evidence);
                gaps.extend(found.gaps);
            }
            Err(gap) => gaps.push(gap),
        }

        match syntax::analyze_file(&change.path, &before, &after) {
            syntax::FileOutcome::Analyzed(file_findings) => syntax_findings.push(file_findings),
            syntax::FileOutcome::Gap(gap) => gaps.push(gap),
            syntax::FileOutcome::NotApplicable => {}
        }

        // Test-weakening gaps are not additionally recorded here: the same
        // extension/binary/size/symlink conditions were already reported as
        // a gap by the syntax pass above for this path, and a second,
        // identical gap entry for the same reason would not add information.
        if let test_weakening::FileOutcome::Analyzed(file_findings) =
            test_weakening::analyze_file(&change.path, &before, &after)
        {
            test_findings.push(file_findings);
        }
    }

    ContentFindings {
        syntax: syntax_findings,
        tests: test_findings,
        reversibility: reversibility_findings,
        contracts: contract_findings,
        gaps,
    }
}

fn content_lookup(
    repo: &Repository,
    comparison: &Comparison,
    change: &ChangedFile,
) -> Result<(ContentLookup, ContentLookup), GitError> {
    let before_path = change.old_path.as_deref().unwrap_or(&change.path);
    // For every mode including `Staged`, the "before" side is a real commit:
    // `acquire_staged` resolves `comparison.base` to `HEAD` itself, so this
    // one computation is correct for ref-to-ref and staged comparisons
    // alike — no mode-specific branch needed on this side.
    let before_sha = comparison
        .merge_base
        .as_deref()
        .unwrap_or(comparison.base.resolved_sha.as_str());
    let before = repo.blob_content_at_commit(before_sha, before_path)?;

    let after = if comparison.mode == ComparisonMode::Staged {
        repo.blob_content_in_index(&change.path)?
    } else {
        repo.blob_content_at_commit(&comparison.head.resolved_sha, &change.path)?
    };

    Ok((before, after))
}

/// A fingerprint of the effective configuration for this run.
///
/// V0 has no configuration *file* yet — classification overrides are the
/// only effective configuration, supplied directly by the caller — so this
/// covers exactly that, and nothing else. It will be extended once file-based
/// configuration loading exists.
///
/// Uses FNV-1a rather than `std::collections::hash_map::DefaultHasher`:
/// `DefaultHasher`'s algorithm is explicitly not guaranteed stable across Rust
/// versions, which would silently break the one property a fingerprint
/// exists to provide — that identical configuration produces an identical
/// value. FNV-1a is a fixed, public-domain algorithm with no such caveat.
fn fingerprint(overrides: &[Override<'_>], policy: &[u8]) -> String {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

    let mut hash = FNV_OFFSET_BASIS;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    };

    for over in overrides {
        feed(over.pattern.as_bytes());
        feed(&[0]); // separator, so "ab","c" cannot collide with "a","bc"
        feed(format!("{:?}", over.role).as_bytes());
        feed(&[0]);
    }
    feed(b"policy:");
    feed(policy);

    format!("fnv1a:{hash:016x}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::classification::Role;

    #[test]
    fn fingerprint_is_deterministic_for_the_same_overrides() {
        let overrides = [Override {
            pattern: "*.proto",
            role: Role::Generated,
        }];
        assert_eq!(
            fingerprint(&overrides, b"base"),
            fingerprint(&overrides, b"base")
        );
    }

    #[test]
    fn fingerprint_differs_for_different_overrides() {
        let a = [Override {
            pattern: "*.proto",
            role: Role::Generated,
        }];
        let b = [Override {
            pattern: "*.proto",
            role: Role::Database,
        }];
        assert_ne!(fingerprint(&a, b"base"), fingerprint(&b, b"base"));
    }

    #[test]
    fn fingerprint_of_no_overrides_is_stable() {
        assert_eq!(fingerprint(&[], b"base"), fingerprint(&[], b"base"));
    }

    #[test]
    fn fingerprint_tracks_effective_base_policy() {
        assert_ne!(
            fingerprint(&[], b"unavailable"),
            fingerprint(&[], b"valid:")
        );
        assert_ne!(
            fingerprint(&[], b"valid:src/auth/"),
            fingerprint(&[], b"valid:src/payments/")
        );
    }
}
