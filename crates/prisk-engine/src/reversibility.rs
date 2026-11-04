//! Bounded, static indicators of changes that a Git revert cannot undo.
//! These are warning heuristics, not predictions of deployment behavior.

use crate::git::{ChangeStatus, ContentLookup};
use crate::snapshot::{
    CoverageGap, CoverageGapReason, Evidence, Location, Reliability, TrustLevel,
};
use std::path::Path;

pub(crate) fn assess(
    path: &str,
    status: ChangeStatus,
    before: &ContentLookup,
    after: &ContentLookup,
) -> (Vec<Evidence>, Option<CoverageGap>) {
    let extension = Path::new(path).extension();
    let sql = extension.is_some_and(|ext| ext.eq_ignore_ascii_case("sql"));
    let terraform = extension.is_some_and(|ext| ext.eq_ignore_ascii_case("tf"));
    if !sql && !terraform {
        return (Vec::new(), None);
    }
    if [before, after].iter().any(|side| {
        matches!(side, ContentLookup::Content { bytes, binary: false }
            if std::str::from_utf8(bytes).is_err())
    }) {
        return (
            Vec::new(),
            Some(CoverageGap {
                path: path.to_string(),
                reason: CoverageGapReason::ParseFailure,
                detail: Some("reversibility source is not UTF-8".to_string()),
            }),
        );
    }
    (
        if sql {
            sql_signals(path, before, after)
        } else {
            terraform_signals(path, status, before, after)
        },
        None,
    )
}

fn text(content: &ContentLookup) -> Option<&str> {
    match content {
        ContentLookup::Content {
            bytes,
            binary: false,
        } => std::str::from_utf8(bytes).ok(),
        _ => None,
    }
}

fn evidence(path: &str, line: Option<u32>, metric: &str, consequence: &str) -> Evidence {
    Evidence {
        source: "native:reversibility".to_string(),
        trust: TrustLevel::Native,
        location: Some(Location { path: path.to_string(), line }),
        metric: metric.to_string(),
        before: None,
        after: Some(consequence.to_string()),
        reliability: Reliability::Heuristic,
        limitations: vec![
            "Static pattern matching cannot determine whether a migration or infrastructure plan runs; reverting Git does not restore persistent data or deleted resources.".to_string(),
        ],
    }
}

fn sql_statements(source: &str) -> Vec<(usize, String, &'static str)> {
    let mut in_comment = false;
    source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let mut line = line;
            let mut clean = String::new();
            while !line.is_empty() {
                if in_comment {
                    if let Some(end) = line.find("*/") {
                        line = &line[end + 2..];
                        in_comment = false;
                    } else {
                        break;
                    }
                } else if let Some(start) = line.find("/*") {
                    clean.push_str(&line[..start]);
                    line = &line[start + 2..];
                    in_comment = true;
                } else {
                    clean.push_str(line);
                    break;
                }
            }
            let statement = clean
                .split("--")
                .next()?
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_uppercase();
            let words: Vec<_> = statement.split_whitespace().collect();
            let metric = match words.as_slice() {
                ["DROP", "TABLE", ..] => "table_dropped",
                ["TRUNCATE", "TABLE", ..] => "table_truncated",
                ["DELETE", "FROM", ..] => "rows_deleted",
                ["ALTER", "TABLE", _, "DROP", "COLUMN", ..] => "column_dropped",
                _ => return None,
            };
            Some((index + 1, statement, metric))
        })
        .collect()
}

fn sql_signals(path: &str, before: &ContentLookup, after: &ContentLookup) -> Vec<Evidence> {
    let Some(source) = text(after) else {
        return Vec::new();
    };
    let mut old = match before {
        ContentLookup::Missing => Vec::new(),
        _ => match text(before) {
            Some(source) => sql_statements(source),
            None => return Vec::new(),
        },
    };
    sql_statements(source).into_iter().filter_map(|(line, statement, metric)| {
        if let Some(index) = old.iter().position(|(_, previous, _)| previous == &statement) {
            old.remove(index);
            return None;
        }
        Some(evidence(path, u32::try_from(line).ok(), metric,
            "This statement may remove persistent data; reverting the source change does not restore it."))
    }).collect()
}

fn resources(source: &str) -> Vec<(String, String)> {
    let mut in_comment = false;
    source
        .lines()
        .filter_map(|line| {
            let mut line = line;
            let mut clean = String::new();
            while !line.is_empty() {
                if in_comment {
                    if let Some(end) = line.find("*/") {
                        line = &line[end + 2..];
                        in_comment = false;
                    } else {
                        break;
                    }
                } else if let Some(start) = line.find("/*") {
                    clean.push_str(&line[..start]);
                    line = &line[start + 2..];
                    in_comment = true;
                } else {
                    clean.push_str(line);
                    break;
                }
            }
            let line = clean.trim_start();
            if line.starts_with('#') || line.starts_with("//") {
                return None;
            }
            let declaration = line.strip_prefix("resource ")?;
            let parts: Vec<_> = declaration.split('"').collect();
            if parts.len() >= 4 && !parts[1].is_empty() && !parts[3].is_empty() {
                Some((parts[1].to_string(), parts[3].to_string()))
            } else {
                None
            }
        })
        .collect()
}

fn terraform_signals(
    path: &str,
    status: ChangeStatus,
    before: &ContentLookup,
    after: &ContentLookup,
) -> Vec<Evidence> {
    let (Some(old), new) = (text(before), text(after)) else {
        return Vec::new();
    };
    if new.is_none() && status != ChangeStatus::Deleted {
        return Vec::new();
    }
    let new_resources = new.map(resources).unwrap_or_default();
    resources(old).into_iter().filter(|old_resource| !new_resources.contains(old_resource)).map(|_| {
        evidence(path, None, "resource_removed", "Removing an infrastructure resource declaration may destroy deployed state; reverting the source change does not restore it.")
    }).collect()
}
