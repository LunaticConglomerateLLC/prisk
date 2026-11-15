//! Conservative grouping of untrusted external findings.
//!
//! An exact validated path, report-specific identity and compatible line are
//! required. Co-location by itself cannot make a coverage line, a test result
//! and a scanner diagnostic the same issue. Raw evidence is never discarded.

use std::collections::{BTreeMap, BTreeSet};

use crate::snapshot::{CorrelationGroup, Evidence, TrustLevel};

const MAX_GROUPS: usize = 4096;

pub(crate) struct Correlated {
    pub groups: Vec<CorrelationGroup>,
    pub concerning_paths: BTreeSet<String>,
    pub truncated: bool,
}

pub(crate) fn correlate(evidence: &[Evidence]) -> Correlated {
    // The source is a content-derived report ID. A repeated result in the
    // same report contributes only one representative, but every original
    // record remains available at its own index in the snapshot.
    let mut matched: BTreeMap<(String, String, Option<u32>), BTreeMap<String, usize>> =
        BTreeMap::new();
    for (index, item) in evidence.iter().enumerate() {
        if item.trust != TrustLevel::External {
            continue;
        }
        let Some(location) = item.location.as_ref() else {
            continue;
        };
        let Some(identity) = identity(item) else {
            continue;
        };
        let sources = matched
            .entry((location.path.clone(), identity, location.line))
            .or_default();
        let current = sources.entry(item.source.clone()).or_insert(index);
        if preferred(item, &evidence[*current]) {
            *current = index;
        }
    }
    let truncated = matched.len() > MAX_GROUPS;
    let mut concerning_paths = BTreeSet::new();
    let groups = matched
        .into_iter()
        .take(MAX_GROUPS)
        .map(|((path, identity, line), sources)| {
            let evidence_indices: Vec<_> = sources.into_values().collect();
            if evidence_indices
                .iter()
                .any(|index| concerning(&evidence[*index]))
            {
                concerning_paths.insert(path.clone());
            }
            CorrelationGroup {
                path,
                identity,
                line,
                evidence_indices,
            }
        })
        .collect();
    Correlated {
        groups,
        concerning_paths,
        truncated,
    }
}

fn identity(evidence: &Evidence) -> Option<String> {
    if evidence.metric.starts_with("sarif:") {
        // A scanner rule without a line can identify several independent
        // findings in one file. Keep those raw, but do not merge ambiguously.
        evidence.location.as_ref()?.line?;
        Some(evidence.metric.clone())
    } else if evidence.metric.starts_with("lcov:") {
        evidence.location.as_ref()?.line?;
        Some("lcov:line".to_string())
    } else if let Some((_, test)) = evidence.metric.split_once(':') {
        let (_, digest) = test.split_once(':')?;
        evidence
            .metric
            .starts_with("junit:")
            .then(|| format!("junit:{digest}"))
    } else {
        None
    }
}

fn concerning(evidence: &Evidence) -> bool {
    concern_rank(evidence) > 0
}

fn concern_rank(evidence: &Evidence) -> u8 {
    match (evidence.metric.as_str(), evidence.after.as_deref()) {
        ("lcov:uncovered_line", _) => 2,
        (metric, Some("failure" | "error")) if metric.starts_with("junit:") => 3,
        (metric, Some("fail:error" | "review:error")) if metric.starts_with("sarif:") => 3,
        (metric, Some("fail:warning" | "review:warning")) if metric.starts_with("sarif:") => 2,
        (metric, Some("fail:none" | "fail:note" | "review:none" | "review:note"))
            if metric.starts_with("sarif:") =>
        {
            1
        }
        _ => 0,
    }
}

fn preferred(new: &Evidence, old: &Evidence) -> bool {
    concern_rank(new)
        .cmp(&concern_rank(old))
        .then_with(|| new.after.cmp(&old.after))
        .then_with(|| new.metric.cmp(&old.metric))
        .is_gt()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::snapshot::{Location, Reliability};

    fn item(source: &str, metric: &str, after: &str, line: Option<u32>) -> Evidence {
        Evidence {
            source: source.to_string(),
            trust: TrustLevel::External,
            location: Some(Location {
                path: "docs/guide.md".to_string(),
                line,
            }),
            metric: metric.to_string(),
            before: None,
            after: Some(after.to_string()),
            reliability: Reliability::Heuristic,
            limitations: vec![],
        }
    }

    #[test]
    fn locationless_scanner_records_are_not_assumed_equivalent() {
        let evidence = [
            item("a", "sarif:7:scanner:R1", "fail:warning", None),
            item("b", "sarif:7:scanner:R1", "fail:error", None),
        ];
        assert!(correlate(&evidence).groups.is_empty());
    }

    #[test]
    fn conflicting_records_from_one_source_keep_the_concerning_representative() {
        let evidence = [
            item("a", "junit:passed:testhash", "passed", None),
            item("a", "junit:failure:testhash", "failure", None),
        ];
        let correlated = correlate(&evidence);
        assert_eq!(correlated.groups[0].evidence_indices, vec![1]);
        assert!(correlated.concerning_paths.contains("docs/guide.md"));
    }

    #[test]
    fn error_is_preferred_over_warning_within_one_scanner_source() {
        let evidence = [
            item("a", "sarif:7:scanner:R1", "fail:error", Some(10)),
            item("a", "sarif:7:scanner:R1", "fail:warning", Some(10)),
        ];
        assert_eq!(correlate(&evidence).groups[0].evidence_indices, vec![0]);
    }

    #[test]
    fn passing_scanner_result_cannot_replace_a_failed_result_from_the_same_source() {
        let evidence = [
            item("a", "sarif:7:scanner:R1", "pass:warning", Some(10)),
            item("a", "sarif:7:scanner:R1", "fail:none", Some(10)),
        ];
        let result = correlate(&evidence);
        assert_eq!(result.groups[0].evidence_indices, vec![1]);
        assert!(result.concerning_paths.contains("docs/guide.md"));
    }

    #[test]
    fn correlation_is_bounded_even_with_many_distinct_rule_identities() {
        let evidence: Vec<_> = (0..4097)
            .map(|n| {
                item(
                    "a",
                    &format!("sarif:7:scanner:R{n}"),
                    "fail:warning",
                    Some(10),
                )
            })
            .collect();
        let result = correlate(&evidence);
        assert!(result.truncated);
        assert_eq!(result.groups.len(), MAX_GROUPS);
    }
}
