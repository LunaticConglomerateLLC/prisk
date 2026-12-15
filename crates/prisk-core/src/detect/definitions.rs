//! Added, removed and changed definitions, and export-surface changes.

use std::collections::{BTreeMap, BTreeSet};

use crate::canon::Json;
use crate::facts::FactDraft;
use crate::pack::{Definition, Extracted};

pub const DEFINITIONS_RULES_VERSION: u32 = 2;

const DETECTOR: &str = "definitions";

type Key<'a> = (&'static str, &'a str);

fn index(extracted: Option<&Extracted>) -> BTreeMap<Key<'_>, &Definition> {
    extracted
        .map(|e| {
            e.defs
                .iter()
                .map(|d| ((d.kind, d.name.as_str()), d))
                .collect()
        })
        .unwrap_or_default()
}

fn draft(kind: &'static str, path: &str, def: &Definition) -> FactDraft {
    FactDraft::new(
        DETECTOR,
        DEFINITIONS_RULES_VERSION,
        kind,
        path,
        &format!("{}:{}", def.kind, def.name),
    )
    .value("definition_kind", Json::str(def.kind))
    .value("name", Json::str(def.name.clone()))
}

fn export_draft(kind: &'static str, path: &str, subject: &str) -> FactDraft {
    FactDraft::new(DETECTOR, DEFINITIONS_RULES_VERSION, kind, path, subject)
}

/// Export changes, separating what the file text establishes from what only
/// another file could.
///
/// A name written in an export statement is a *declaration*. It is a change to
/// the public surface only if no wildcard re-export on the other side could have
/// supplied (or could now supply) the same name; resolving a wildcard needs the
/// target module, which is outside this per-file analysis. Where a wildcard is
/// present the name change is reported as `export_declaration_added` or
/// `export_declaration_removed`, and the wildcard itself as `export_wildcard_added`
/// or `export_wildcard_removed`.
fn export_facts(base: Option<&Extracted>, head: Option<&Extracted>, path: &str) -> Vec<FactDraft> {
    let empty = BTreeSet::new();
    let old_names = base.map_or(&empty, |e| &e.exports);
    let new_names = head.map_or(&empty, |e| &e.exports);
    let old_wild = base.map_or(&empty, |e| &e.wildcards);
    let new_wild = head.map_or(&empty, |e| &e.wildcards);
    let added = if old_wild.is_empty() {
        "export_added"
    } else {
        "export_declaration_added"
    };
    let removed = if new_wild.is_empty() {
        "export_removed"
    } else {
        "export_declaration_removed"
    };
    let mut out = Vec::new();
    for name in new_names.difference(old_names) {
        out.push(export_draft(added, path, name));
    }
    for name in old_names.difference(new_names) {
        out.push(export_draft(removed, path, name));
    }
    for source in new_wild.difference(old_wild) {
        out.push(export_draft("export_wildcard_added", path, source));
    }
    for source in old_wild.difference(new_wild) {
        out.push(export_draft("export_wildcard_removed", path, source));
    }
    out
}

#[must_use]
pub fn diff(base: Option<&Extracted>, head: Option<&Extracted>, path: &str) -> Vec<FactDraft> {
    let before = index(base);
    let after = index(head);
    let mut out = Vec::new();
    for (key, new) in &after {
        let (start, end) = new.span;
        match before.get(key) {
            None => out.push(draft("definition_added", path, new).head(start, end)),
            Some(old) => {
                let (old_start, old_end) = old.span;
                if old.signature != new.signature {
                    out.push(
                        draft("definition_signature_changed", path, new)
                            .base(old_start, old_end)
                            .head(start, end),
                    );
                }
                if old.body != new.body {
                    out.push(
                        draft("definition_body_changed", path, new)
                            .base(old_start, old_end)
                            .head(start, end),
                    );
                }
            }
        }
    }
    for (key, old) in &before {
        if !after.contains_key(key) {
            let (start, end) = old.span;
            out.push(draft("definition_removed", path, old).base(start, end));
        }
    }
    out.extend(export_facts(base, head, path));
    out
}

#[cfg(test)]
mod tests;
