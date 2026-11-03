//! Protected-base policy and bounded, identity-free history context.

use serde::Deserialize;

use crate::classification::matches_pattern;
use crate::git::{ChangedFile, ContentLookup, Repository};
use crate::orchestrate::BaseTrust;
use crate::snapshot::{
    Comparison, ComparisonMode, CoverageGap, CoverageGapReason, Evidence, Location, Reliability,
    TrustLevel,
};

const POLICY_PATH: &str = ".prisk-policy.json";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    critical_paths: Vec<String>,
}

pub(crate) struct Context {
    pub evidence: Vec<Evidence>,
    pub critical_paths: Vec<String>,
    pub hotspots: Vec<String>,
    pub gaps: Vec<CoverageGap>,
    pub policy_fingerprint: Vec<u8>,
}

pub(crate) fn assess(
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
    shallow: bool,
    base_trust: BaseTrust,
) -> Context {
    let mut result = Context {
        evidence: Vec::new(),
        critical_paths: Vec::new(),
        hotspots: Vec::new(),
        gaps: Vec::new(),
        policy_fingerprint: b"unavailable".to_vec(),
    };
    if changes.is_empty() {
        return result;
    }

    assess_policy(repo, comparison, changes, base_trust, &mut result);

    if shallow {
        result.gaps.push(gap(
            "(history)",
            "shallow history: no churn or expertise inference",
        ));
        return result;
    }
    if changes.len() > 128 {
        result.gaps.push(gap(
            "(history)",
            "more than 128 changed paths: bounded history analysis skipped",
        ));
        return result;
    }
    let paths = changes
        .iter()
        .map(|change| {
            change
                .old_path
                .clone()
                .unwrap_or_else(|| change.path.clone())
        })
        .collect::<Vec<_>>();
    match repo.prior_path_changes(&comparison.base.resolved_sha, &paths) {
        Ok((counts, true, truncated)) => {
            if truncated {
                result.gaps.push(gap(
                    "(history)",
                    "history window reached 64 commits; older path churn is not included",
                ));
            }
            for change in changes {
                let old_path = change.old_path.as_deref().unwrap_or(&change.path);
                let Some(&count) = counts.get(old_path) else {
                    result.gaps.push(gap(
                        &change.path,
                        "history path was not available; churn unknown",
                    ));
                    continue;
                };
                let path = &change.path;
                result.evidence.push(Evidence {
                    source: "native:history".to_string(),
                    trust: TrustLevel::Native,
                    location: Some(Location { path: path.clone(), line: None }),
                    metric: "prior_path_changes".to_string(),
                    before: None,
                    after: Some(count.to_string()),
                    reliability: Reliability::Measured,
                    limitations: vec!["At most 64 first-parent commits preceding the base revision, local history only; this does not measure expertise or identify contributors.".to_string()],
                });
                if count >= 3 {
                    result.hotspots.push(path.clone());
                    result.evidence.push(Evidence {
                        source: "native:history".to_string(),
                        trust: TrustLevel::Native,
                        location: Some(Location { path: path.clone(), line: None }),
                        metric: "context_expertise_hint".to_string(),
                        before: None,
                        after: Some("frequently changed path; seek domain context during review".to_string()),
                        reliability: Reliability::Heuristic,
                        limitations: vec!["No author ranking or ownership claim; churn is not a defect probability.".to_string()],
                    });
                }
            }
        }
        Ok((_, false, _)) => result.gaps.push(gap(
            "(history)",
            "no prior parent diff available; churn unknown",
        )),
        Err(_) => result
            .gaps
            .push(gap("(history)", "local history walk failed; churn unknown")),
    }
    result
}

fn assess_policy(
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
    base_trust: BaseTrust,
    result: &mut Context,
) {
    if comparison.mode == ComparisonMode::Staged {
        result.gaps.push(gap(POLICY_PATH, "staged HEAD is not an authenticated protected base; critical-path policy is unavailable"));
        return;
    }
    if base_trust != BaseTrust::AttestedProtected {
        result.gaps.push(gap(
            POLICY_PATH,
            "unverified base revision: critical-path policy is not applied",
        ));
        return;
    }
    match repo.blob_content_at_commit(&comparison.base.resolved_sha, POLICY_PATH) {
        Ok(ContentLookup::Content {
            bytes,
            binary: false,
        }) => match serde_json::from_slice::<Policy>(&bytes) {
            Ok(policy) if policy.critical_paths.len() > 128 => result.gaps.push(gap_reason(
                POLICY_PATH,
                CoverageGapReason::Unsupported,
                "critical-path policy exceeds 128 patterns; no criticality inference",
            )),
            Ok(policy)
                if policy
                    .critical_paths
                    .iter()
                    .all(|pattern| valid_pattern(pattern)) =>
            {
                result.policy_fingerprint = b"valid:".to_vec();
                for pattern in &policy.critical_paths {
                    result
                        .policy_fingerprint
                        .extend_from_slice(pattern.as_bytes());
                    result.policy_fingerprint.push(0);
                }
                for change in changes {
                    if policy.critical_paths.iter().any(|pattern| {
                        matches_pattern(pattern, &change.path)
                            || change
                                .old_path
                                .as_deref()
                                .is_some_and(|old| matches_pattern(pattern, old))
                    }) {
                        result.critical_paths.push(change.path.clone());
                        result.evidence.push(Evidence {
                                source: "native:critical-path".to_string(), trust: TrustLevel::Native,
                                location: Some(Location { path: change.path.clone(), line: None }),
                                metric: "critical_path_changed".to_string(), before: None, after: Some("matched base-revision policy".to_string()),
                                reliability: Reliability::Heuristic,
                                limitations: vec!["The caller must supply a protected base revision; a local ref alone does not prove branch protection. Criticality is configured by path, not inferred from code behavior.".to_string()],
                            });
                    }
                }
            }
            _ => result.gaps.push(gap_reason(
                POLICY_PATH,
                CoverageGapReason::ParseFailure,
                "invalid critical-path policy; no criticality inference",
            )),
        },
        Ok(ContentLookup::Missing) => result.gaps.push(gap(
            POLICY_PATH,
            "no critical-path policy in base revision; no criticality inference",
        )),
        Ok(ContentLookup::Symlink) => result.gaps.push(gap_reason(
            POLICY_PATH,
            CoverageGapReason::Symlink,
            "base policy is a symlink; it is not followed",
        )),
        Ok(ContentLookup::Oversized(_)) => result.gaps.push(gap_reason(
            POLICY_PATH,
            CoverageGapReason::SizeExceeded,
            "base policy exceeds the content bound",
        )),
        Ok(ContentLookup::Content { binary: true, .. }) => result.gaps.push(gap_reason(
            POLICY_PATH,
            CoverageGapReason::Binary,
            "base policy is binary",
        )),
        Err(_) => result
            .gaps
            .push(gap(POLICY_PATH, "could not read base policy")),
    }
}

fn valid_pattern(pattern: &str) -> bool {
    !pattern.is_empty()
        && !pattern.starts_with('/')
        && !pattern.contains('\\')
        && !pattern.split('/').any(|part| part == "." || part == "..")
        && (pattern.matches('*').count() == 0
            || (pattern.starts_with("*.") && pattern.matches('*').count() == 1))
}

fn gap(path: &str, detail: &str) -> CoverageGap {
    gap_reason(path, CoverageGapReason::Unsupported, detail)
}

fn gap_reason(path: &str, reason: CoverageGapReason, detail: &str) -> CoverageGap {
    CoverageGap {
        path: path.to_string(),
        reason,
        detail: Some(detail.to_string()),
    }
}
