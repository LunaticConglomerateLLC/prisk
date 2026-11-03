//! Change coherence: structural dispersion and relatedness (TASK-54).
//!
//! "How focused is this change" from path structure alone — no semantic
//! analysis (no call graphs, no import resolution; Tree-sitter supplies
//! syntax only, per `decision-19`). Two independent signals are combined by
//! **maximum**, the same rule every other dimension in this engine uses:
//! either signal finding real relatedness is enough to call a changeset
//! focused, since the signals catch different things.
//!
//! # Why not directory count alone
//!
//! A naive "how many directories did this touch" proxy gets two common
//! cases wrong in opposite directions:
//!
//! - `src/payments.rs` and `tests/payments_test.rs` are a focused
//!   feature-and-its-test pair, but share **no** path prefix at all — a
//!   directory-count signal alone would read this as maximally dispersed.
//! - Five unrelated utility functions that happen to live in the same
//!   `src/utils.rs`-adjacent directory are not meaningfully "one feature"
//!   just because they share a folder.
//!
//! So this module measures two things and takes the stronger signal:
//!
//! - **Path-prefix depth ratio** — how much of each file's directory path is
//!   shared with every other changed file, relative to the average path
//!   depth. Catches "everything lives under the same feature directory."
//! - **Filename-stem relatedness** — what fraction of changed files share a
//!   base filename once common test-naming markers (`test_`, `_test`,
//!   `.test`, `_spec`, `.spec`) are stripped. Catches "implementation and
//!   its test," even across directories a path signal alone would miss.
//!
//! # Uncertainty, stated plainly
//!
//! Both signals are heuristics over file **paths**, not over what the code
//! actually does — this is the explicit scope limit, not an oversight:
//!
//! - Two files that happen to share a stem (e.g. two unrelated `README.md`
//!   files in different directories) can score as falsely related.
//! - Two files that are genuinely related through a shared dependency or
//!   concept, but share neither a directory nor a filename stem (e.g. a
//!   constant used across several unrelated-looking modules), produce no
//!   signal and score as dispersed.
//!
//! Thresholds below are heuristic defaults, pending empirical calibration —
//! the same caveat every threshold in this engine carries, and the reason
//! this task requires human-labeled fixtures rather than only self-checked
//! ones.

// Path-depth and file counts cast to `f64` for ratio arithmetic throughout
// this module; a changeset or path nesting anywhere near f64's 52-bit
// mantissa limit is not a real scenario this tool needs to handle exactly.
#![allow(clippy::cast_precision_loss)]

use std::path::Path;

/// The coherence tier: how focused a changeset reads from path structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoherenceTier {
    Mixed,
    Moderate,
    Focused,
}

impl CoherenceTier {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Mixed => "mixed",
            Self::Moderate => "moderate",
            Self::Focused => "focused",
        }
    }
}

/// The measured facts behind a coherence tier, kept separate from the tier
/// itself so a consumer can see exactly what was measured, not just the
/// judgment drawn from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoherenceSignals {
    /// Directory components shared by every changed file's path.
    pub common_prefix_depth: usize,
    /// Mean directory depth (path segments before the filename) across
    /// changed files.
    pub average_path_depth: f64,
    /// Fraction of changed files that share a filename stem (after test-name
    /// normalization) with at least one other changed file.
    pub stem_grouped_fraction: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct CoherenceAssessment {
    pub tier: CoherenceTier,
    pub signals: CoherenceSignals,
}

// Heuristic thresholds for the path-prefix-depth ratio
// (common_prefix_depth / average_path_depth).
const PATH_FOCUSED_RATIO: f64 = 0.7;
const PATH_MODERATE_RATIO: f64 = 0.3;

// Heuristic thresholds for the stem-grouped fraction.
const STEM_FOCUSED_FRACTION: f64 = 0.5;

/// Assesses coherence for a changeset's paths.
///
/// `paths` should be every changed path in the comparison (renames should
/// use the *new* path — coherence is about where the change now lives, not
/// where it used to).
#[must_use]
pub fn assess(paths: &[&str]) -> Option<CoherenceAssessment> {
    if paths.is_empty() {
        return None;
    }
    if paths.len() == 1 {
        // A single file cannot be dispersed from itself; both signals would
        // trivially compute to "fully focused" below, but stating it
        // directly avoids a division or comparison over a one-element case
        // reading as a coincidence rather than the intended behaviour.
        return Some(CoherenceAssessment {
            tier: CoherenceTier::Focused,
            signals: CoherenceSignals {
                common_prefix_depth: directory_components(paths[0]).len(),
                average_path_depth: directory_components(paths[0]).len() as f64,
                stem_grouped_fraction: 1.0,
            },
        });
    }

    let dirs: Vec<Vec<&str>> = paths.iter().map(|p| directory_components(p)).collect();
    let common_prefix_depth = common_prefix_length(&dirs);
    let average_path_depth = dirs.iter().map(Vec::len).sum::<usize>() as f64 / dirs.len() as f64;
    let path_ratio = if average_path_depth > 0.0 {
        common_prefix_depth as f64 / average_path_depth
    } else {
        // Every file lives at the repository root (no directory at all):
        // maximally focused by definition, not a division-by-zero case to
        // treat as "no signal".
        1.0
    };

    let stems: Vec<String> = paths.iter().map(|p| stem(p)).collect();
    let grouped_count = stems
        .iter()
        .filter(|s| stems.iter().filter(|other| other == s).count() > 1)
        .count();
    let stem_grouped_fraction = grouped_count as f64 / stems.len() as f64;

    let path_tier = if path_ratio >= PATH_FOCUSED_RATIO {
        CoherenceTier::Focused
    } else if path_ratio >= PATH_MODERATE_RATIO {
        CoherenceTier::Moderate
    } else {
        CoherenceTier::Mixed
    };
    let stem_tier = if stem_grouped_fraction >= STEM_FOCUSED_FRACTION {
        CoherenceTier::Focused
    } else if stem_grouped_fraction > 0.0 {
        CoherenceTier::Moderate
    } else {
        CoherenceTier::Mixed
    };

    Some(CoherenceAssessment {
        tier: path_tier.max(stem_tier),
        signals: CoherenceSignals {
            common_prefix_depth,
            average_path_depth,
            stem_grouped_fraction,
        },
    })
}

fn directory_components(path: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop(); // drop the filename itself; only directory segments count.
    parts
}

fn common_prefix_length(paths: &[Vec<&str>]) -> usize {
    let Some(first) = paths.first() else { return 0 };
    let mut depth = 0;
    for component in first {
        if paths.iter().all(|p| p.get(depth) == Some(component)) {
            depth += 1;
        } else {
            break;
        }
    }
    depth
}

// Strips common test-naming markers so an implementation and its test are
// recognized as the same stem: `payments.rs`, `payments_test.rs`, and
// `test_payments.py` all normalize to `payments`.
fn stem(path: &str) -> String {
    let filename = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(path);
    let mut normalized = filename.to_lowercase();
    for suffix in ["_test", "_spec", ".test", ".spec"] {
        if let Some(stripped) = normalized.strip_suffix(suffix) {
            normalized = stripped.to_string();
            break;
        }
    }
    if let Some(stripped) = normalized.strip_prefix("test_") {
        normalized = stripped.to_string();
    }
    normalized
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn no_changes_is_none() {
        assert!(assess(&[]).is_none());
    }

    #[test]
    fn a_single_file_is_trivially_focused() {
        let result = assess(&["src/payments.rs"]).expect("some result");
        assert_eq!(result.tier, CoherenceTier::Focused);
    }

    #[test]
    fn files_in_the_same_directory_are_focused_by_path_prefix() {
        let result = assess(&[
            "src/auth/login.rs",
            "src/auth/session.rs",
            "src/auth/mod.rs",
        ])
        .expect("some result");
        assert_eq!(result.tier, CoherenceTier::Focused);
        assert_eq!(result.signals.common_prefix_depth, 2);
    }

    #[test]
    fn implementation_and_test_in_different_top_level_dirs_are_focused_by_stem() {
        // No shared directory prefix at all (`src` vs `tests`); only the
        // stem signal catches this — the case directory-count-alone gets
        // wrong in the "falsely dispersed" direction.
        let result = assess(&["src/payments.rs", "tests/payments_test.rs"]).expect("some result");
        assert_eq!(
            result.signals.common_prefix_depth, 0,
            "no shared directory prefix"
        );
        assert_eq!(
            result.tier,
            CoherenceTier::Focused,
            "stem signal must rescue this case"
        );
        assert!((result.signals.stem_grouped_fraction - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn unrelated_files_across_the_tree_are_mixed() {
        let result = assess(&[
            "src/auth/login.rs",
            "src/billing/invoice.rs",
            "docs/README.md",
            ".github/workflows/ci.yml",
        ])
        .expect("some result");
        assert_eq!(result.tier, CoherenceTier::Mixed);
        assert_eq!(result.signals.common_prefix_depth, 0);
        assert!((result.signals.stem_grouped_fraction - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_partial_directory_overlap_is_moderate_not_focused_or_mixed() {
        // Two of three files share `src/`, the third does not; no two
        // files share a stem.
        let result = assess(&[
            "src/auth/login.rs",
            "src/auth/session.rs",
            "src/billing/invoice.rs",
        ])
        .expect("some result");
        assert_eq!(result.tier, CoherenceTier::Moderate);
    }

    #[test]
    fn javascript_dot_test_suffix_is_recognized_as_the_same_stem() {
        let result = assess(&["src/widget.js", "src/widget.test.js"]).expect("some result");
        assert_eq!(result.tier, CoherenceTier::Focused);
    }

    #[test]
    fn python_test_prefix_is_recognized_as_the_same_stem() {
        let result = assess(&["payments.py", "test_payments.py"]).expect("some result");
        assert_eq!(result.tier, CoherenceTier::Focused);
    }

    #[test]
    fn files_at_the_repository_root_are_not_a_division_by_zero() {
        let result = assess(&["README.md", "LICENSE"]).expect("some result");
        // Both at depth 0; the ratio branch for average_path_depth == 0.0
        // must not panic and must read as fully focused (everything already
        // lives in the same place: the root).
        assert!((result.signals.average_path_depth - 0.0).abs() < f64::EPSILON);
        assert_eq!(result.tier, CoherenceTier::Focused);
    }
}
