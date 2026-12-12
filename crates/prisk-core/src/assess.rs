//! Turns a changeset into a facts document.

use std::collections::BTreeSet;

use crate::changeset::{encode_path, is_binary, Blob, ChangeSet, ChangedFile, Side};
use crate::document::{FactsDocument, Input, LedgerEntry, Tool};
use crate::limits::Limits;
use crate::model::{Disposition, Reason, Role};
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
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let mut seen = BTreeSet::new();
    for file in &files {
        if !seen.insert(file.path.clone()) {
            return Err(AssessError::DuplicatePath(encode_path(&file.path).text));
        }
    }
    let ledger = files.iter().map(ledger_entry).collect();
    Ok(FactsDocument {
        tool: Tool {
            version: tool_version.to_owned(),
            rules: vec![("roles".to_owned(), ROLE_RULES_VERSION)],
            packs: Vec::new(),
            limits: *limits,
        },
        input: Input {
            base: set.base,
            head: set.head,
            merge_base: set.merge_base,
            diff: set.diff,
        },
        ledger,
        facts: Vec::new(),
    })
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
            Disposition::Analysed | Disposition::InventoryOnly | Disposition::UnsupportedLanguage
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
        _ => (Disposition::InventoryOnly, Some(Reason::RoleNotAnalysed)),
    }
}

#[cfg(test)]
mod tests;
