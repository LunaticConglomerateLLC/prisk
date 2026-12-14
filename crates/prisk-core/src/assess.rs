//! Turns a changeset into a facts document.

use std::collections::{BTreeMap, BTreeSet};

use crate::canon::Json;
use crate::changeset::{encode_path, is_binary, Blob, ChangeSet, ChangedFile, ContextFile, Side};
use crate::detect::definitions::{diff as definition_diff, DEFINITIONS_RULES_VERSION};
use crate::detect::lockpair::{ecosystem_of, pairing, Content, Pairing, Touched, Tree};
use crate::detect::manifest::{delta, format_of, Delta, MANIFEST_RULES_VERSION};
use crate::detect::surface::{surfaces_of, EXECUTION_SURFACE_RULES_VERSION};
use crate::detect::test_weakening::{
    deleted_test_file, diff as weakening_diff, TEST_WEAKENING_RULES_VERSION,
};
use crate::document::{Fact, FactsDocument, Input, LedgerEntry, Tool};
use crate::facts::{finalize, FactDraft};
use crate::limits::{Budget, Limits};
use crate::model::{Disposition, Reason, Role, Status};
use crate::pack::{extract, lang_of, Extracted, PackError, PACKS};
use crate::roles::{classify, language_of, ROLE_RULES_VERSION};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssessError {
    DuplicatePath(String),
    TooManyPaths { count: usize, limit: usize },
}

impl std::fmt::Display for AssessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AssessError::DuplicatePath(path) => {
                write!(f, "path appears twice in the changeset: {path}")
            }
            AssessError::TooManyPaths { count, limit } => {
                write!(f, "{count} changed paths exceed the limit of {limit}")
            }
        }
    }
}

impl std::error::Error for AssessError {}

pub fn assess(
    set: ChangeSet,
    limits: &Limits,
    tool_version: &str,
) -> Result<FactsDocument, AssessError> {
    if set.files.len() > limits.max_paths {
        return Err(AssessError::TooManyPaths {
            count: set.files.len(),
            limit: limits.max_paths,
        });
    }
    let mut files = set.files;
    let context = set.context;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let mut seen = BTreeSet::new();
    for file in &files {
        if !seen.insert(file.path.clone()) {
            return Err(AssessError::DuplicatePath(encode_path(&file.path).text));
        }
    }
    let mut budget = Budget::new(limits);
    let mut analyses: Vec<Analysis> = files.iter().map(|f| analyse(f, &mut budget)).collect();
    attach_pairing(&mut analyses, &context);
    let facts = apply_fact_budget(&mut analyses, limits.max_facts);
    let ledger = analyses.into_iter().map(|a| a.entry).collect();
    Ok(FactsDocument {
        tool: Tool {
            version: tool_version.to_owned(),
            rules: vec![
                ("definitions".to_owned(), DEFINITIONS_RULES_VERSION),
                (
                    "execution_surface".to_owned(),
                    EXECUTION_SURFACE_RULES_VERSION,
                ),
                ("manifest".to_owned(), MANIFEST_RULES_VERSION),
                ("roles".to_owned(), ROLE_RULES_VERSION),
                ("test_weakening".to_owned(), TEST_WEAKENING_RULES_VERSION),
            ],
            packs: PACKS
                .iter()
                .map(|(name, version)| ((*name).to_owned(), (*version).to_owned()))
                .collect(),
            limits: *limits,
        },
        input: Input {
            base: set.base,
            head: set.head,
            merge_base: set.merge_base,
            diff: set.diff,
        },
        ledger,
        facts,
    })
}

const MANIFEST: &str = "manifest";
const SURFACE: &str = "execution_surface";

struct Analysis {
    entry: LedgerEntry,
    drafts: Vec<FactDraft>,
    deps_changed: Option<bool>,
}

fn analyse(file: &ChangedFile, budget: &mut Budget) -> Analysis {
    let mut entry = ledger_entry(file);
    let mut drafts = path_facts(&entry);
    let mut deps_changed = None;
    if entry.role == Role::Test && entry.status == Status::Deleted {
        drafts.push(deleted_test_file(&entry.path));
    }
    if entry.disposition == Disposition::UnsupportedLanguage {
        if let Some(lang) = lang_of(&entry.path) {
            analyse_source(file, lang, &mut entry, &mut drafts, budget);
        }
    }
    if entry.disposition == Disposition::InventoryOnly {
        if let Some(format) = format_of(&entry.path) {
            if let Ok(mut found) = delta(format, bytes_of(&file.old), bytes_of(&file.new)) {
                if file.status == Status::Copied {
                    // The copy source is untouched, so what only it declared was not removed.
                    found.deps.retain(|d| d.kind != "dependency_removed");
                    found.scripts.retain(|s| s.kind != "install_script_removed");
                }
                entry.disposition = Disposition::Analysed;
                entry.reason = None;
                deps_changed = Some(!found.deps.is_empty());
                drafts.extend(content_facts(&entry.path, &found));
            } else {
                entry.disposition = Disposition::ParseError;
                entry.reason = Some(Reason::ManifestInvalid);
                entry.added = None;
                entry.deleted = None;
            }
        }
    }
    Analysis {
        entry,
        drafts,
        deps_changed,
    }
}

fn analyse_source(
    file: &ChangedFile,
    lang: crate::pack::Lang,
    entry: &mut LedgerEntry,
    drafts: &mut Vec<FactDraft>,
    budget: &mut Budget,
) {
    let is_test = entry.role == Role::Test;
    let parse = |side: &Side, budget: &mut Budget| -> Result<Option<Extracted>, PackError> {
        bytes_of(side)
            .map(|bytes| extract(lang, bytes, is_test, budget))
            .transpose()
    };
    let result = parse(&file.old, budget)
        .map_err(|e| (e, Reason::SyntaxErrorBase))
        .and_then(|base| {
            parse(&file.new, budget)
                .map_err(|e| (e, Reason::SyntaxErrorHead))
                .map(|head| (base, head))
        });
    match result {
        Ok((base, head)) => {
            entry.disposition = Disposition::Analysed;
            entry.reason = None;
            drafts.extend(definition_diff(base.as_ref(), head.as_ref(), &entry.path));
            if is_test {
                let signals =
                    |side: &Option<Extracted>| side.as_ref().and_then(|e| e.signals.clone());
                drafts.extend(weakening_diff(
                    signals(&base).as_ref(),
                    signals(&head).as_ref(),
                    &entry.path,
                ));
            }
        }
        Err((error, side)) => {
            let (disposition, reason) = match error {
                PackError::Syntax => (Disposition::ParseError, side),
                PackError::Nodes => (Disposition::BudgetExhausted, Reason::NodeBudget),
            };
            entry.disposition = disposition;
            entry.reason = Some(reason);
            entry.added = None;
            entry.deleted = None;
        }
    }
}

fn bytes_of(side: &Side) -> Option<&[u8]> {
    match side {
        Side::File(Blob::Bytes(bytes)) => Some(bytes),
        _ => None,
    }
}

fn path_facts(entry: &LedgerEntry) -> Vec<FactDraft> {
    let mut drafts: Vec<FactDraft> = surfaces_of(&entry.path)
        .into_iter()
        .map(|surface| {
            FactDraft::new(
                SURFACE,
                EXECUTION_SURFACE_RULES_VERSION,
                "execution_surface_touched",
                &entry.path,
                surface,
            )
        })
        .collect();
    let ecosystem = ecosystem_of(&entry.path).map_or("other", |(eco, _)| eco.name());
    let kind = if entry.role == Role::Lockfile {
        Some("lockfile_touched")
    } else if entry.role == Role::Manifest || format_of(&entry.path).is_some() {
        Some("manifest_touched")
    } else {
        None
    };
    if let Some(kind) = kind {
        drafts.push(FactDraft::new(
            MANIFEST,
            MANIFEST_RULES_VERSION,
            kind,
            &entry.path,
            ecosystem,
        ));
    }
    drafts
}

fn content_facts(path: &str, found: &Delta) -> Vec<FactDraft> {
    let mut drafts = Vec::new();
    for dep in &found.deps {
        drafts.push(
            FactDraft::new(
                MANIFEST,
                MANIFEST_RULES_VERSION,
                dep.kind,
                path,
                &format!("{}:{}", dep.section, dep.name),
            )
            .value("section", Json::str(dep.section.as_str()))
            .value("name", Json::str(dep.name.as_str()))
            .value("version_before", Json::opt_str(dep.before.as_deref()))
            .value("version_after", Json::opt_str(dep.after.as_deref())),
        );
    }
    for script in &found.scripts {
        drafts.push(FactDraft::new(
            SURFACE,
            EXECUTION_SURFACE_RULES_VERSION,
            script.kind,
            path,
            &script.name,
        ));
    }
    drafts
}

fn attach_pairing(analyses: &mut [Analysis], context: &[ContextFile]) {
    let tree = Tree::new(context.iter().filter_map(|file| {
        let path = std::str::from_utf8(&file.path).ok()?;
        let held = match &file.content {
            Some(Blob::Bytes(bytes)) => Content::Bytes(bytes),
            _ => Content::Unreadable,
        };
        Some((path, held))
    }));
    let found = {
        let touched: Vec<Touched<'_>> = analyses
            .iter()
            .map(|a| Touched {
                path: &a.entry.path,
                deps_changed: a.deps_changed,
            })
            .collect();
        pairing(&touched, &tree)
    };
    let index: BTreeMap<String, usize> = analyses
        .iter()
        .enumerate()
        .map(|(i, a)| (a.entry.path.clone(), i))
        .collect();
    for item in found {
        let (path, kind, ecosystem, governance) = match &item {
            Pairing::LockfileWithoutManifest { path, ecosystem } => (
                path,
                "lockfile_changed_manifest_unchanged",
                *ecosystem,
                None,
            ),
            Pairing::ManifestWithoutLockfile {
                path,
                ecosystem,
                governance,
            } => (
                path,
                "manifest_changed_lockfile_unchanged",
                *ecosystem,
                Some(*governance),
            ),
        };
        if let Some(analysis) = index.get(path).and_then(|i| analyses.get_mut(*i)) {
            let mut draft = FactDraft::new(
                MANIFEST,
                MANIFEST_RULES_VERSION,
                kind,
                path,
                ecosystem.name(),
            );
            if let Some(governance) = governance {
                draft = draft.value("governance", Json::str(governance.name()));
            }
            analysis.drafts.push(draft);
        }
    }
}

/// Keeps whole files' facts in path order until the budget is spent. A file
/// whose facts do not fit is withheld entirely and recorded as a gap.
fn apply_fact_budget(analyses: &mut [Analysis], max_facts: usize) -> Vec<Fact> {
    let mut kept = Vec::new();
    for analysis in analyses {
        let drafts = std::mem::take(&mut analysis.drafts);
        if kept.len() + drafts.len() > max_facts {
            let entry = &mut analysis.entry;
            entry.disposition = Disposition::BudgetExhausted;
            entry.reason = Some(Reason::FactBudget);
            entry.added = None;
            entry.deleted = None;
            continue;
        }
        kept.extend(drafts);
    }
    finalize(kept)
}

fn ledger_entry(file: &ChangedFile) -> LedgerEntry {
    let path = encode_path(&file.path);
    let old_path = file.old_path.as_deref().map(encode_path);
    let path_escaped = path.escaped || old_path.as_ref().is_some_and(|p| p.escaped);
    let role = classify(&path.text);
    let language = language_of(&path.text);
    let (disposition, reason) = decide(file, role, language);
    let counts = file.stats.filter(|_| {
        matches!(
            disposition,
            Disposition::Analysed
                | Disposition::InventoryOnly
                | Disposition::RoleExcluded
                | Disposition::UnsupportedLanguage
        )
    });
    LedgerEntry {
        path: path.text,
        path_escaped,
        old_path: old_path.map(|p| p.text),
        status: file.status,
        role,
        language,
        added: counts.map(|c| c.added),
        deleted: counts.map(|c| c.deleted),
        disposition,
        reason,
    }
}

fn decide(
    file: &ChangedFile,
    role: Role,
    language: Option<&'static str>,
) -> (Disposition, Option<Reason>) {
    if matches!(file.old, Side::File(Blob::Missing)) {
        return (
            Disposition::ObjectUnavailable,
            Some(Reason::ObjectMissingBase),
        );
    }
    if matches!(file.new, Side::File(Blob::Missing)) {
        return (
            Disposition::ObjectUnavailable,
            Some(Reason::ObjectMissingHead),
        );
    }
    if matches!(file.old, Side::File(Blob::OverBudget))
        || matches!(file.new, Side::File(Blob::OverBudget))
    {
        return (Disposition::BudgetExhausted, Some(Reason::TotalBytesBudget));
    }
    if matches!(file.old, Side::Symlink) || matches!(file.new, Side::Symlink) {
        return (Disposition::Symlink, Some(Reason::SymlinkNotFollowed));
    }
    if matches!(file.old, Side::Submodule) || matches!(file.new, Side::Submodule) {
        return (Disposition::Submodule, Some(Reason::SubmoduleNotFollowed));
    }
    if matches!(file.old, Side::File(Blob::TooLarge(_)))
        || matches!(file.new, Side::File(Blob::TooLarge(_)))
    {
        return (Disposition::TooLarge, Some(Reason::FileOverLimit));
    }
    let binary = [&file.old, &file.new]
        .into_iter()
        .any(|side| matches!(side, Side::File(Blob::Bytes(bytes)) if is_binary(bytes)));
    if binary {
        return (Disposition::Binary, Some(Reason::BinaryContent));
    }
    match role {
        Role::Code | Role::Test if language.is_some() => (
            Disposition::UnsupportedLanguage,
            Some(Reason::NoLanguagePack),
        ),
        _ if language.is_some() => (Disposition::RoleExcluded, Some(Reason::RoleExcluded)),
        _ => (Disposition::InventoryOnly, Some(Reason::RoleNotAnalysed)),
    }
}

#[cfg(test)]
mod tests;
