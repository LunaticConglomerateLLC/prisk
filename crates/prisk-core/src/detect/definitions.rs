//! Added, removed and changed definitions, and export-surface changes.

use std::collections::BTreeMap;

use crate::canon::Json;
use crate::facts::FactDraft;
use crate::pack::{Definition, Extracted};

pub const DEFINITIONS_RULES_VERSION: u32 = 1;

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
    let empty = std::collections::BTreeSet::new();
    let old_exports = base.map_or(&empty, |e| &e.exports);
    let new_exports = head.map_or(&empty, |e| &e.exports);
    for name in new_exports.difference(old_exports) {
        out.push(FactDraft::new(
            DETECTOR,
            DEFINITIONS_RULES_VERSION,
            "export_added",
            path,
            name,
        ));
    }
    for name in old_exports.difference(new_exports) {
        out.push(FactDraft::new(
            DETECTOR,
            DEFINITIONS_RULES_VERSION,
            "export_removed",
            path,
            name,
        ));
    }
    out
}

#[cfg(test)]
mod tests;
