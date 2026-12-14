//! Facts that a test file became weaker: fewer assertions, looser
//! expectations, new skip or focus markers, or a deleted test file.
//!
//! A skip or expected-failure marker in a file that did not exist before is
//! reported as `skip_marker_in_new_file`: it describes a new test, and no
//! existing test lost coverage. Focus markers keep one kind everywhere because
//! they suppress the rest of the suite wherever they appear.

use crate::canon::Json;
use crate::facts::FactDraft;
use crate::pack::{MarkerClass, Signals};

pub const TEST_WEAKENING_RULES_VERSION: u32 = 3;

const DETECTOR: &str = "test_weakening";

fn draft(kind: &'static str, path: &str, subject: &str) -> FactDraft {
    FactDraft::new(DETECTOR, TEST_WEAKENING_RULES_VERSION, kind, path, subject)
}

fn counts(draft: FactDraft, before: u64, after: u64) -> FactDraft {
    draft
        .value("before", Json::uint(before))
        .value("after", Json::uint(after))
}

#[must_use]
pub fn diff(base: Option<&Signals>, head: Option<&Signals>, path: &str) -> Vec<FactDraft> {
    let Some(head) = head else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(base) = base {
        if head.assertions < base.assertions {
            out.push(counts(
                draft("assertions_removed", path, "assertions"),
                base.assertions,
                head.assertions,
            ));
        }
        if head.weak > base.weak {
            out.push(counts(
                draft("expectation_loosened", path, "weak_expectations"),
                base.weak,
                head.weak,
            ));
        }
    }
    for (name, marker) in &head.markers {
        let before = base
            .and_then(|b| b.markers.get(name))
            .map_or(0, |m| m.count);
        if marker.count > before {
            let kind = match (marker.class, base.is_some()) {
                (MarkerClass::Skip, true) => "skip_marker_added",
                (MarkerClass::Skip, false) => "skip_marker_in_new_file",
                (MarkerClass::Focus, _) => "focus_marker_added",
            };
            let mut fact = draft(kind, path, name);
            if before == 0 {
                let (start, end) = marker.first;
                fact = fact.head(start, end);
            }
            out.push(counts(fact, before, marker.count));
        }
    }
    out
}

#[must_use]
pub fn deleted_test_file(path: &str) -> FactDraft {
    draft("test_file_deleted", path, "file")
}

#[cfg(test)]
mod tests;
