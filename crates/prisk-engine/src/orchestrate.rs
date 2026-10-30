//! Assembles a complete [`AssessmentSnapshot`] from a repository on disk.
//!
//! This is the one place that ties `git`, `classification`, `indicators` and
//! `snapshot` together into the engine's actual output contract. It is
//! deliberately in the engine, not in the `prisk` CLI crate: the architecture
//! states that one deterministic engine backs both the CLI and the future
//! GitHub Action adapter, and this glue is exactly what both must share
//! rather than each reimplement.

use std::path::Path;

use crate::classification::Override;
use crate::git::{GitError, RefComparisonMode, Repository};
use crate::indicators::PriorityFinding;
use crate::snapshot::{AnalyzerInfo, Assessment, AssessmentSnapshot, Dimension};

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
/// Coherence and review readiness are not implemented yet — their
/// [`Dimension`] fields say so explicitly rather than carrying a fabricated
/// value, consistent with the engine never reporting a clean result for
/// analysis that did not happen.
///
/// # Errors
///
/// Returns [`GitError`] if `repo_path` is not a Git repository, or a
/// requested revision cannot be resolved.
pub fn assess_repository(
    repo_path: &Path,
    request: &ComparisonRequest,
    overrides: &[Override<'_>],
) -> Result<AssessmentResult, GitError> {
    let repo = Repository::open(repo_path)?;

    let acquisition = match request {
        ComparisonRequest::Refs { base, head, mode } => repo.acquire(base, head, *mode)?,
        ComparisonRequest::Staged => repo.acquire_staged()?,
    };

    let indicators = crate::indicators::assess(&acquisition.changes, overrides);

    let not_yet_implemented = |what: &str| Dimension {
        summary: format!("{what} is not implemented yet."),
        evidence_indices: vec![],
    };

    let libgit2 = git2::Version::get();
    let (major, minor, rev) = libgit2.libgit2_version();

    let snapshot = AssessmentSnapshot {
        schema_version: crate::snapshot::SCHEMA_VERSION.to_string(),
        tool_version: crate::engine_version().to_string(),
        comparison: acquisition.comparison,
        configuration_fingerprint: fingerprint(overrides),
        analyzers: vec![AnalyzerInfo {
            name: "libgit2".to_string(),
            version: format!("{major}.{minor}.{rev}"),
        }],
        coverage: crate::snapshot::Coverage {
            analyzed_files: u64::try_from(acquisition.changes.len()).unwrap_or(u64::MAX),
            gaps: vec![],
        },
        evidence: indicators.evidence,
        assessment: Assessment {
            risk: indicators.risk,
            review_load: indicators.review_load,
            coherence: not_yet_implemented("Coherence"),
            review_readiness: not_yet_implemented("Review readiness"),
        },
    };

    Ok(AssessmentResult {
        snapshot,
        prioritized_findings: indicators.prioritized_findings,
    })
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
fn fingerprint(overrides: &[Override<'_>]) -> String {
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
        assert_eq!(fingerprint(&overrides), fingerprint(&overrides));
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
        assert_ne!(fingerprint(&a), fingerprint(&b));
    }

    #[test]
    fn fingerprint_of_no_overrides_is_stable() {
        assert_eq!(fingerprint(&[]), fingerprint(&[]));
    }
}
