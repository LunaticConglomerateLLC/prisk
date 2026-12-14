//! Safe in-process Git acquisition.

use std::fmt;
use std::path::Path;

use git2::{
    Delta, Diff, DiffFindOptions, DiffOptions, ErrorCode, ObjectType, Oid, Patch, Repository, Tree,
};
use prisk_core::changeset::{
    is_binary, Blob, ChangeSet, ChangedFile, ContextFile, DiffParams, LineStats, Side,
};
use prisk_core::detect::lockpair::{config_candidates, lock_candidates};
use prisk_core::limits::{Budget, Limits};
use prisk_core::model::Status;
use prisk_core::text::untrusted_bounded;

pub const RENAME_SIMILARITY: u8 = 50;
pub const DEFAULT_RENAME_LIMIT: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcquireOptions {
    pub limits: Limits,
    pub rename_limit: u32,
}

impl Default for AcquireOptions {
    fn default() -> Self {
        AcquireOptions {
            limits: Limits::default(),
            rename_limit: DEFAULT_RENAME_LIMIT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    NotARepository,
    InvalidRevision {
        input: String,
        reason: &'static str,
    },
    UnknownRevision(String),
    NotACommit(String),
    NoMergeBase,
    TooManyPaths {
        count: usize,
        limit: usize,
    },
    /// A message written by this crate; contains no repository text.
    Git(String),
    /// A message from the Git library; it may quote repository content.
    Library(String),
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::NotARepository => write!(f, "not a Git repository"),
            GitError::InvalidRevision { input, reason } => {
                write!(f, "invalid revision {}: {reason}", untrusted_bounded(input))
            }
            GitError::UnknownRevision(rev) => {
                write!(f, "unknown revision {}", untrusted_bounded(rev))
            }
            GitError::NotACommit(rev) => {
                write!(f, "{} does not name a commit", untrusted_bounded(rev))
            }
            GitError::NoMergeBase => write!(f, "base and head have no merge base"),
            GitError::TooManyPaths { count, limit } => {
                write!(f, "{count} changed paths exceed the limit of {limit}")
            }
            GitError::Git(message) => write!(f, "git: {message}"),
            GitError::Library(message) => write!(f, "git: {}", untrusted_bounded(message)),
        }
    }
}

impl std::error::Error for GitError {}

impl From<git2::Error> for GitError {
    fn from(error: git2::Error) -> Self {
        GitError::Library(error.message().to_owned())
    }
}

/// Rejects revision text that could be read as an option, a path, a reflog
/// selector (host-dependent state) or that contains control characters.
pub fn validate_revision(input: &str) -> Result<(), GitError> {
    let reason = if input.is_empty() {
        Some("empty")
    } else if input.chars().any(char::is_control) {
        Some("contains a control character")
    } else if input.starts_with('-') {
        Some("starts with '-'")
    } else if input.starts_with(':') {
        Some("starts with ':'")
    } else if input.contains("@{") {
        Some("reflog and upstream selectors depend on local state")
    } else {
        None
    };
    match reason {
        Some(reason) => Err(GitError::InvalidRevision {
            input: input.to_owned(),
            reason,
        }),
        None => Ok(()),
    }
}

fn resolve(repo: &Repository, input: &str) -> Result<Oid, GitError> {
    validate_revision(input)?;
    let object = repo
        .revparse_single(input)
        .map_err(|error| match error.code() {
            ErrorCode::NotFound | ErrorCode::Ambiguous | ErrorCode::InvalidSpec => {
                GitError::UnknownRevision(input.to_owned())
            }
            _ => GitError::from(error),
        })?;
    match object.peel_to_commit() {
        Ok(commit) => Ok(commit.id()),
        Err(_) => Err(GitError::NotACommit(input.to_owned())),
    }
}

pub fn acquire(
    repo_path: &Path,
    base: &str,
    head: &str,
    options: &AcquireOptions,
) -> Result<ChangeSet, GitError> {
    let repo = Repository::open_ext(
        repo_path,
        git2::RepositoryOpenFlags::empty(),
        std::iter::empty::<&std::ffi::OsStr>(),
    )
    .map_err(|error| match error.code() {
        ErrorCode::NotFound => GitError::NotARepository,
        _ => GitError::from(error),
    })?;
    let base_id = resolve(&repo, base)?;
    let head_id = resolve(&repo, head)?;
    let merge_base = repo
        .merge_base(base_id, head_id)
        .map_err(|error| match error.code() {
            ErrorCode::NotFound => GitError::NoMergeBase,
            _ => GitError::from(error),
        })?;
    let old_tree = repo.find_commit(merge_base)?.tree()?;
    let new_tree = repo.find_commit(head_id)?.tree()?;
    let mut diff_options = DiffOptions::new();
    diff_options.include_typechange(true);
    let mut diff =
        repo.diff_tree_to_tree(Some(&old_tree), Some(&new_tree), Some(&mut diff_options))?;
    let raw_count = diff.deltas().len();
    let detection_complete = raw_count <= options.rename_limit as usize;
    if detection_complete {
        detect_renames(&mut diff, options.rename_limit)?;
    }
    let mut candidates = collect(&repo, &diff, &old_tree, &new_tree)?;
    if candidates.len() > options.limits.max_paths {
        return Err(GitError::TooManyPaths {
            count: candidates.len(),
            limit: options.limits.max_paths,
        });
    }
    candidates.sort_by(|a, b| a.path.cmp(&b.path));
    let mut budget = Budget::new(&options.limits);
    let mut files = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        files.push(materialise(&repo, candidate, &options.limits, &mut budget)?);
    }
    let context = lockfile_context(&repo, &new_tree, &files, &options.limits, &mut budget)?;
    Ok(ChangeSet {
        base: base_id.to_string(),
        head: head_id.to_string(),
        merge_base: merge_base.to_string(),
        diff: DiffParams {
            rename_similarity: RENAME_SIMILARITY,
            copies: true,
            rename_limit: options.rename_limit,
            rename_detection_complete: detection_complete,
        },
        files,
        context,
    })
}

fn detect_renames(diff: &mut Diff<'_>, rename_limit: u32) -> Result<(), GitError> {
    let mut find = DiffFindOptions::new();
    find.renames(true)
        .copies(true)
        .copies_from_unmodified(false)
        .rename_threshold(u16::from(RENAME_SIMILARITY))
        .copy_threshold(u16::from(RENAME_SIMILARITY))
        .rename_limit(rename_limit as usize);
    diff.find_similar(Some(&mut find))?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Absent,
    File,
    Symlink,
    Submodule,
}

struct Candidate {
    path: Vec<u8>,
    old_path: Option<Vec<u8>>,
    status: Status,
    old: (Kind, Oid),
    new: (Kind, Oid),
}

const MODE_TYPE_MASK: i32 = 0o170_000;
const MODE_SYMLINK: i32 = 0o120_000;
const MODE_GITLINK: i32 = 0o160_000;

/// Looks a path up by raw bytes, never through `Path`, so non-UTF-8 names work
/// on every platform. `DiffFile::mode` is deliberately not used: it panics on a
/// tree entry whose mode is not one of Git's canonical values.
fn entry_in_tree(repo: &Repository, root: &Tree<'_>, path: &[u8]) -> Option<(Oid, i32)> {
    let mut components = path.split(|&b| b == b'/').peekable();
    let mut tree = root.clone();
    while let Some(component) = components.next() {
        let (id, mode) = {
            let entry = tree.get_name_bytes(component)?;
            (entry.id(), entry.filemode())
        };
        if components.peek().is_none() {
            return Some((id, mode));
        }
        tree = repo.find_tree(id).ok()?;
    }
    None
}

fn mode_in_tree(repo: &Repository, root: &Tree<'_>, path: &[u8]) -> Option<i32> {
    entry_in_tree(repo, root, path).map(|(_, mode)| mode)
}

/// The lockfiles that exist in the head tree next to or above each changed
/// manifest, and, where one exists, the workspace declarations beside it. They
/// are what lets the pairing tell a manifest that a lockfile governs from one
/// that no lockfile covers. Lookups are by path, bounded by the number of changed
/// manifests and their depth, and read through the same byte budget as changes.
fn lockfile_context(
    repo: &Repository,
    head: &Tree<'_>,
    files: &[ChangedFile],
    limits: &Limits,
    budget: &mut Budget,
) -> Result<Vec<ContextFile>, GitError> {
    let mut wanted: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for file in files {
        if let Ok(path) = std::str::from_utf8(&file.path) {
            wanted.extend(lock_candidates(path));
        }
    }
    let mut found: std::collections::BTreeMap<String, ContextFile> =
        std::collections::BTreeMap::new();
    let locks: Vec<String> = wanted
        .into_iter()
        .filter(|path| entry_in_tree(repo, head, path.as_bytes()).is_some())
        .collect();
    let mut configs = std::collections::BTreeSet::new();
    for path in locks {
        configs.extend(config_candidates(&path));
        found.insert(
            path.clone(),
            ContextFile {
                path: path.into_bytes(),
                content: None,
            },
        );
    }
    for path in configs {
        let Some((id, mode)) = entry_in_tree(repo, head, path.as_bytes()) else {
            continue;
        };
        let regular = !matches!(mode & MODE_TYPE_MASK, MODE_SYMLINK | MODE_GITLINK);
        let content = if regular {
            Some(read_blob(repo, id, limits, budget)?)
        } else {
            None
        };
        found.insert(
            path.clone(),
            ContextFile {
                path: path.into_bytes(),
                content,
            },
        );
    }
    Ok(found.into_values().collect())
}

fn kind_of(repo: &Repository, tree: &Tree<'_>, path: Option<&[u8]>, exists: bool) -> Kind {
    if !exists {
        return Kind::Absent;
    }
    match path
        .and_then(|p| mode_in_tree(repo, tree, p))
        .map(|mode| mode & MODE_TYPE_MASK)
    {
        Some(MODE_SYMLINK) => Kind::Symlink,
        Some(MODE_GITLINK) => Kind::Submodule,
        _ => Kind::File,
    }
}

fn collect(
    repo: &Repository,
    diff: &Diff<'_>,
    old_tree: &Tree<'_>,
    new_tree: &Tree<'_>,
) -> Result<Vec<Candidate>, GitError> {
    let mut out = Vec::new();
    for delta in diff.deltas() {
        let status = match delta.status() {
            Delta::Added => Status::Added,
            Delta::Deleted => Status::Deleted,
            Delta::Modified => Status::Modified,
            Delta::Renamed => Status::Renamed,
            Delta::Copied => Status::Copied,
            Delta::Typechange => Status::TypeChanged,
            other => {
                return Err(GitError::Git(format!(
                    "unsupported change status {other:?}; refusing to drop a path"
                )))
            }
        };
        let (old, new) = (delta.old_file(), delta.new_file());
        let (old_path, new_path) = (old.path_bytes(), new.path_bytes());
        let Some(path) = new_path.or(old_path) else {
            return Err(GitError::Git(
                "a change has no path; refusing to drop it".into(),
            ));
        };
        let renamed = matches!(status, Status::Renamed | Status::Copied);
        out.push(Candidate {
            path: path.to_vec(),
            old_path: if renamed {
                old_path.map(<[u8]>::to_vec)
            } else {
                None
            },
            status,
            old: (kind_of(repo, old_tree, old_path, old.exists()), old.id()),
            new: (kind_of(repo, new_tree, new_path, new.exists()), new.id()),
        });
    }
    Ok(out)
}

fn read_blob(
    repo: &Repository,
    id: Oid,
    limits: &Limits,
    budget: &mut Budget,
) -> Result<Blob, GitError> {
    let odb = repo.odb()?;
    let (size, kind) = match odb.read_header(id) {
        Ok(header) => header,
        Err(error) if error.code() == ErrorCode::NotFound => return Ok(Blob::Missing),
        Err(error) => return Err(error.into()),
    };
    if kind != ObjectType::Blob {
        return Ok(Blob::Missing);
    }
    let size = size as u64;
    if size > limits.max_file_bytes {
        return Ok(Blob::TooLarge(size));
    }
    if budget.take_bytes(size).is_err() {
        return Ok(Blob::OverBudget);
    }
    match repo.find_blob(id) {
        Ok(blob) => Ok(Blob::Bytes(blob.content().to_vec())),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(Blob::Missing),
        Err(error) => Err(error.into()),
    }
}

fn side(
    repo: &Repository,
    entry: (Kind, Oid),
    limits: &Limits,
    budget: &mut Budget,
) -> Result<Side, GitError> {
    Ok(match entry.0 {
        Kind::Absent => Side::Absent,
        Kind::Symlink => Side::Symlink,
        Kind::Submodule => Side::Submodule,
        Kind::File => Side::File(read_blob(repo, entry.1, limits, budget)?),
    })
}

fn text_of(side: &Side) -> Option<&[u8]> {
    match side {
        Side::Absent => Some(&[]),
        Side::File(Blob::Bytes(bytes)) if !is_binary(bytes) => Some(bytes),
        _ => None,
    }
}

fn line_stats(old: &Side, new: &Side) -> Result<Option<LineStats>, GitError> {
    let (Some(old), Some(new)) = (text_of(old), text_of(new)) else {
        return Ok(None);
    };
    let patch = Patch::from_buffers(old, None, new, None, None)?;
    let (_, added, deleted) = patch.line_stats()?;
    Ok(Some(LineStats {
        added: added as u64,
        deleted: deleted as u64,
    }))
}

fn materialise(
    repo: &Repository,
    candidate: Candidate,
    limits: &Limits,
    budget: &mut Budget,
) -> Result<ChangedFile, GitError> {
    let old = side(repo, candidate.old, limits, budget)?;
    let new = side(repo, candidate.new, limits, budget)?;
    let stats = line_stats(&old, &new)?;
    Ok(ChangedFile {
        path: candidate.path,
        old_path: candidate.old_path,
        status: candidate.status,
        old,
        new,
        stats,
    })
}
