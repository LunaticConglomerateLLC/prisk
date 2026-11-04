//! Git change acquisition.
//!
//! This module is the only place `prisk-engine` touches a repository on
//! disk. It resolves revisions, computes comparisons, and turns a Git diff
//! into a normalized [`ChangedFile`] list — all without classifying,
//! scoring, or interpreting what changed. That is downstream work.
//!
//! No network transport is used or linked (see `Cargo.toml`): acquisition is
//! local-disk-only, consistent with PRisk being offline-first.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::snapshot::{Comparison, ComparisonMode, GitRef, NULL_SHA};

/// Which two-revision comparison strategy [`Repository::acquire`] uses.
///
/// Deliberately narrower than [`ComparisonMode`]: `Staged` is not a
/// comparison between two revisions (the index is not a commit), so it
/// cannot be constructed here. An illegal call is a type error instead of a
/// runtime one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefComparisonMode {
    /// Diff the merge base of the two revisions against the second one.
    MergeBase,
    /// Diff the two revisions directly, with no merge-base resolution.
    TwoDot,
}

impl From<RefComparisonMode> for ComparisonMode {
    fn from(mode: RefComparisonMode) -> Self {
        match mode {
            RefComparisonMode::MergeBase => Self::MergeBase,
            RefComparisonMode::TwoDot => Self::TwoDot,
        }
    }
}

/// A failure acquiring changes from a repository.
///
/// Every variant preserves enough context to explain *why* to a human, not
/// just that `git2` returned an error — "revision `foo` not found" is useful;
/// a bare libgit2 error code is not.
#[derive(Debug)]
pub enum GitError {
    /// `revision` could not be resolved to a commit in this repository.
    RevisionNotFound(String),
    /// `base` and `head` share no common ancestor, so a merge-base
    /// comparison is not possible between them.
    NoMergeBase { base: String, head: String },
    /// An underlying libgit2 operation failed for a reason not covered by a
    /// more specific variant above.
    Backend(git2::Error),
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RevisionNotFound(revision) => {
                write!(f, "revision `{revision}` not found in this repository")
            }
            Self::NoMergeBase { base, head } => write!(
                f,
                "no merge base between `{base}` and `{head}`; histories are unrelated"
            ),
            Self::Backend(error) => write!(f, "git operation failed: {error}"),
        }
    }
}

impl std::error::Error for GitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Backend(error) => Some(error),
            Self::RevisionNotFound(_) | Self::NoMergeBase { .. } => None,
        }
    }
}

impl From<git2::Error> for GitError {
    fn from(error: git2::Error) -> Self {
        Self::Backend(error)
    }
}

/// How a file changed between the two sides of a comparison.
///
/// Every `git2::Delta` variant has a corresponding entry here — there is
/// deliberately no wildcard fallback that would let an unrecognized delta
/// kind disappear silently. [`Unreadable`](Self::Unreadable) and
/// [`Conflicted`](Self::Conflicted) are rare but still represented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
    /// The file exists in both trees with no content or mode difference.
    Unmodified,
    /// The file exists only on the newer side.
    Added,
    /// The file existed only on the older side.
    Deleted,
    /// The file's content or mode changed between the two sides.
    Modified,
    /// The file was renamed; `old_path` on [`ChangedFile`] carries the prior
    /// path.
    Renamed,
    /// The file was copied from another path that still exists unchanged.
    Copied,
    /// The entry's type changed, e.g. a regular file became a symlink.
    TypeChanged,
    /// This entry is a submodule reference (a Git "gitlink" tree entry),
    /// detected by file mode rather than by reading `.gitmodules` — so it is
    /// caught even when the submodule is not initialized in the working
    /// copy.
    Submodule,
    /// libgit2 could not read this entry's content.
    Unreadable,
    /// This path is in a conflicted (unmerged) state.
    Conflicted,
    /// This path exists in the working tree but is ignored by Git.
    Ignored,
    /// This path exists in the working tree but is not tracked by Git.
    Untracked,
}

/// One file's change between the two sides of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// The path on the newer side, or the only side for a deletion.
    pub path: String,
    /// The prior path, present for [`ChangeStatus::Renamed`] and
    /// [`ChangeStatus::Copied`].
    pub old_path: Option<String>,
    /// How this file changed.
    pub status: ChangeStatus,
    /// Whether Git's content sniffing classified this file's content as
    /// binary during diff generation.
    pub binary: bool,
    /// Lines added, from the generated patch. Always `0` for binary content,
    /// since line-level diffing does not apply to it — not a signal that
    /// nothing changed.
    pub additions: u32,
    /// Lines removed, from the generated patch. Always `0` for binary
    /// content, for the same reason as `additions`.
    pub deletions: u32,
}

/// The result of comparing two revisions: the comparison metadata (reused
/// directly from the snapshot schema, not duplicated) plus every changed
/// file.
#[derive(Debug, Clone, PartialEq)]
pub struct Acquisition {
    /// The comparison that produced `changes`, in the exact shape a snapshot
    /// records it.
    pub comparison: Comparison,
    /// Every changed file between the two sides, in Git's diff order.
    pub changes: Vec<ChangedFile>,
    /// Whether the repository acquisition ran against is a shallow clone.
    /// Shallow history can make merge-base resolution unreliable; callers
    /// should treat this as a reason to record a coverage gap rather than
    /// trust a merge-base comparison blindly.
    pub shallow: bool,
}

/// A handle to a Git repository on disk.
///
/// Wraps [`git2::Repository`] so every fallible operation returns
/// [`GitError`] with PRisk-specific context instead of a bare libgit2 error.
pub struct Repository(git2::Repository);

impl fmt::Debug for Repository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Repository")
            .field("path", &self.0.path())
            .finish()
    }
}

impl Repository {
    /// Counts changes to exact paths along at most 64 first-parent commits
    /// ending at the caller's base revision. No author identities are read.
    /// The booleans indicate whether a parent diff was available and whether
    /// older history was truncated by the 64-commit bound, respectively.
    pub(crate) fn prior_path_changes(
        &self,
        base_sha: &str,
        paths: &[String],
    ) -> Result<(BTreeMap<String, u32>, bool, bool), GitError> {
        let mut counts: BTreeMap<String, u32> =
            paths.iter().map(|path| (path.clone(), 0)).collect();
        let mut commit = self.0.find_commit(git2::Oid::from_str(base_sha)?)?;
        let mut observed = false;
        for _ in 0..64 {
            if commit.parent_count() == 0 {
                break;
            }
            let parent = commit.parent(0)?;
            let mut opts = git2::DiffOptions::new();
            opts.disable_pathspec_match(true);
            for path in paths {
                opts.pathspec(path);
            }
            let diff = self.0.diff_tree_to_tree(
                Some(&parent.tree()?),
                Some(&commit.tree()?),
                Some(&mut opts),
            )?;
            for delta in diff.deltas() {
                for path in [delta.old_file().path(), delta.new_file().path()]
                    .into_iter()
                    .flatten()
                {
                    if let Some(count) = counts.get_mut(&path.to_string_lossy().to_string()) {
                        *count = count.saturating_add(1);
                        break;
                    }
                }
            }
            observed = true;
            commit = parent;
        }
        Ok((counts, observed, commit.parent_count() > 0))
    }
    /// Opens the repository at `path`, discovering it the way `git` itself
    /// does — walking up from `path` to find the enclosing `.git` directory.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::Backend`] if `path` is not inside a Git
    /// repository, or the repository cannot be opened.
    pub fn open(path: &Path) -> Result<Self, GitError> {
        Ok(Self(git2::Repository::discover(path)?))
    }

    /// Path to the repository's worktree, or its Git directory if bare.
    /// Used by integrations to avoid running tools supplied by analyzed content.
    #[must_use]
    pub fn checkout_path(&self) -> &Path {
        self.0.workdir().unwrap_or_else(|| self.0.path())
    }

    /// Whether this repository is a shallow clone (has a truncated commit
    /// history).
    #[must_use]
    pub fn is_shallow(&self) -> bool {
        self.0.is_shallow()
    }

    /// Resolves `revision` (a branch, tag, or commit-ish) to a [`GitRef`]
    /// carrying both the revision as given and its resolved commit SHA.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::RevisionNotFound`] if `revision` does not resolve
    /// to a commit in this repository.
    pub fn resolve(&self, revision: &str) -> Result<GitRef, GitError> {
        let object = self
            .0
            .revparse_single(revision)
            .map_err(|_| GitError::RevisionNotFound(revision.to_string()))?;
        let commit = object
            .peel_to_commit()
            .map_err(|_| GitError::RevisionNotFound(revision.to_string()))?;
        Ok(GitRef {
            revision: revision.to_string(),
            resolved_sha: commit.id().to_string(),
        })
    }

    /// Computes the merge base of `base` and `head`, resolving both first.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::RevisionNotFound`] if either side does not
    /// resolve, or [`GitError::NoMergeBase`] if the two histories are
    /// unrelated.
    pub fn merge_base(&self, base: &str, head: &str) -> Result<String, GitError> {
        let base_ref = self.resolve(base)?;
        let head_ref = self.resolve(head)?;
        let base_oid = git2::Oid::from_str(&base_ref.resolved_sha)?;
        let head_oid = git2::Oid::from_str(&head_ref.resolved_sha)?;
        let merge_base = self.0.merge_base(base_oid, head_oid).map_err(|error| {
            if error.code() == git2::ErrorCode::NotFound {
                GitError::NoMergeBase {
                    base: base.to_string(),
                    head: head.to_string(),
                }
            } else {
                GitError::Backend(error)
            }
        })?;
        Ok(merge_base.to_string())
    }

    /// Acquires the changes between `base` and `head` under the given
    /// comparison mode.
    ///
    /// [`ComparisonMode::MergeBase`] diffs the merge base of `base` and
    /// `head` against `head`; [`ComparisonMode::TwoDot`] diffs `base`
    /// directly against `head` with no merge-base resolution. The mode
    /// actually used is recorded on the returned [`Comparison`] — a caller
    /// can always tell which comparison produced a given result.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::RevisionNotFound`] if either side does not
    /// resolve, [`GitError::NoMergeBase`] if `MergeBase` mode is requested
    /// between unrelated histories, or [`GitError::Backend`] if the diff
    /// itself fails.
    pub fn acquire(
        &self,
        base: &str,
        head: &str,
        mode: RefComparisonMode,
    ) -> Result<Acquisition, GitError> {
        let base_ref = self.resolve(base)?;
        let head_ref = self.resolve(head)?;

        let (diff_base_sha, merge_base) = match mode {
            RefComparisonMode::MergeBase => {
                let merge_base = self.merge_base(base, head)?;
                (merge_base.clone(), Some(merge_base))
            }
            RefComparisonMode::TwoDot => (base_ref.resolved_sha.clone(), None),
        };

        let diff_base_oid = git2::Oid::from_str(&diff_base_sha)?;
        let head_oid = git2::Oid::from_str(&head_ref.resolved_sha)?;

        let base_tree = self.0.find_commit(diff_base_oid)?.tree()?;
        let head_tree = self.0.find_commit(head_oid)?.tree()?;

        let mut diff = self
            .0
            .diff_tree_to_tree(Some(&base_tree), Some(&head_tree), None)?;
        let mut find_options = git2::DiffFindOptions::new();
        find_options.renames(true);
        diff.find_similar(Some(&mut find_options))?;

        let changes = collect_changes(&diff);

        Ok(Acquisition {
            comparison: Comparison {
                base: base_ref,
                head: head_ref,
                merge_base,
                mode: mode.into(),
            },
            changes,
            shallow: self.is_shallow(),
        })
    }

    /// Changes staged in the index relative to `HEAD`.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::Backend`] if `HEAD` cannot be resolved (for
    /// example, on a freshly initialized repository with no commits) or the
    /// diff fails.
    pub fn staged_changes(&self) -> Result<Vec<ChangedFile>, GitError> {
        let head_tree = self.0.head()?.peel_to_tree()?;
        let mut diff = self.0.diff_tree_to_index(Some(&head_tree), None, None)?;
        let mut find_options = git2::DiffFindOptions::new();
        find_options.renames(true);
        diff.find_similar(Some(&mut find_options))?;
        Ok(collect_changes(&diff))
    }

    /// [`staged_changes`](Self::staged_changes) wrapped with the comparison
    /// metadata, in the same [`Acquisition`] shape [`acquire`](Self::acquire)
    /// returns, so callers assembling a full snapshot do not need to special
    /// case staged mode.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::Backend`] under the same conditions as
    /// [`staged_changes`](Self::staged_changes) and [`resolve`](Self::resolve)
    /// for `HEAD`.
    pub fn acquire_staged(&self) -> Result<Acquisition, GitError> {
        let head_ref = self.resolve("HEAD")?;
        let changes = self.staged_changes()?;
        Ok(Acquisition {
            comparison: Comparison {
                base: head_ref,
                head: GitRef {
                    revision: "(staged)".to_string(),
                    resolved_sha: NULL_SHA.to_string(),
                },
                merge_base: None,
                mode: ComparisonMode::Staged,
            },
            changes,
            shallow: self.is_shallow(),
        })
    }

    /// Changes in the working tree relative to the index (unstaged
    /// modifications).
    ///
    /// # Errors
    ///
    /// Returns [`GitError::Backend`] if the diff fails.
    pub fn working_tree_changes(&self) -> Result<Vec<ChangedFile>, GitError> {
        let mut diff = self.0.diff_index_to_workdir(None, None)?;
        let mut find_options = git2::DiffFindOptions::new();
        find_options.renames(true);
        diff.find_similar(Some(&mut find_options))?;
        Ok(collect_changes(&diff))
    }

    /// Looks up `path`'s content in the tree of `commit_sha`.
    ///
    /// Used for the "before" and "after" sides of a ref-to-ref comparison.
    /// For `Staged` mode, the "after" side is not a commit — use
    /// [`blob_content_in_index`](Self::blob_content_in_index) instead.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::Backend`] if `commit_sha` does not resolve to a
    /// commit in this repository.
    pub fn blob_content_at_commit(
        &self,
        commit_sha: &str,
        path: &str,
    ) -> Result<ContentLookup, GitError> {
        let oid = git2::Oid::from_str(commit_sha)?;
        let tree = self.0.find_commit(oid)?.tree()?;
        // Absence is the normal case for an added file's "before" side or a
        // deleted file's "after" side — not an error.
        let Ok(entry) = tree.get_path(Path::new(path)) else {
            return Ok(ContentLookup::Missing);
        };
        self.read_entry(&entry)
    }

    /// Looks up `path`'s currently staged content in the index.
    ///
    /// Used for the "after" side of `Staged` mode, where the comparison
    /// target is the index, not a commit.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::Backend`] if the index cannot be read.
    pub fn blob_content_in_index(&self, path: &str) -> Result<ContentLookup, GitError> {
        let index = self.0.index()?;
        // Stage 0 is the normal, unconflicted entry; conflicted entries
        // occupy stages 1-3 and are out of scope here — a conflicted path is
        // not source text with one agreed-on version to parse.
        let Some(entry) = index.get_path(Path::new(path), 0) else {
            return Ok(ContentLookup::Missing);
        };
        if entry.mode == u32::try_from(i32::from(git2::FileMode::Link)).unwrap_or(u32::MAX) {
            return Ok(ContentLookup::Symlink);
        }
        let blob = self.0.find_blob(entry.id)?;
        Ok(Self::read_blob(&blob))
    }

    fn read_entry(&self, entry: &git2::TreeEntry<'_>) -> Result<ContentLookup, GitError> {
        // Per the threat model (T-1.2), a symlink's target is never followed
        // or read as content — it is classified by metadata only.
        if entry.filemode() == i32::from(git2::FileMode::Link) {
            return Ok(ContentLookup::Symlink);
        }
        let object = entry.to_object(&self.0)?;
        let Some(blob) = object.as_blob() else {
            // Not a blob — a tree (should not occur for a file path) or a
            // commit (a submodule gitlink). Neither has source text to
            // parse.
            return Ok(ContentLookup::Missing);
        };
        Ok(Self::read_blob(blob))
    }

    // Checks the blob's reported size *before* reading any content into
    // memory, per the threat model's T-1.6 safeguard: an oversized blob is a
    // recorded coverage gap, never a fully-materialized byte vector.
    fn read_blob(blob: &git2::Blob<'_>) -> ContentLookup {
        let size = blob.size() as u64;
        if size > MAX_CONTENT_BYTES {
            return ContentLookup::Oversized(size);
        }
        ContentLookup::Content {
            bytes: blob.content().to_vec(),
            binary: blob.is_binary(),
        }
    }

    /// Lists every commit reachable from `head_sha` but not from
    /// `base_sha` — the same set `git log base..head` would show.
    ///
    /// Used for declared-provenance detection (TASK-53): commit authorship
    /// is a property of the commits themselves, not of the diff between two
    /// trees, so this walks history rather than reusing the tree comparison
    /// [`acquire`](Self::acquire) already performs.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::Backend`] if either SHA does not resolve, or the
    /// walk itself fails.
    pub fn commits_between(
        &self,
        base_sha: &str,
        head_sha: &str,
    ) -> Result<Vec<CommitInfo>, GitError> {
        let base_oid = git2::Oid::from_str(base_sha)?;
        let head_oid = git2::Oid::from_str(head_sha)?;

        let mut walk = self.0.revwalk()?;
        walk.push(head_oid)?;
        walk.hide(base_oid)?;

        let mut commits = Vec::new();
        for oid in walk {
            let oid = oid?;
            let commit = self.0.find_commit(oid)?;
            commits.push(CommitInfo {
                sha: oid.to_string(),
                author_name: commit.author().name().unwrap_or("").to_string(),
                author_email: commit.author().email().unwrap_or("").to_string(),
                committer_name: commit.committer().name().unwrap_or("").to_string(),
                committer_email: commit.committer().email().unwrap_or("").to_string(),
                message: commit.message().unwrap_or("").to_string(),
            });
        }
        Ok(commits)
    }
}

/// One commit's identity metadata, used for declared-provenance detection.
///
/// Deliberately does not borrow from the repository: callers collect a
/// `Vec<CommitInfo>` up front and analyze it afterward, rather than holding
/// a repository borrow open across analysis.
#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub sha: String,
    pub author_name: String,
    pub author_email: String,
    pub committer_name: String,
    pub committer_email: String,
    /// The full commit message, trailers included — trailer parsing is the
    /// caller's job, not this struct's.
    pub message: String,
}

/// Maximum content size read for syntax analysis: 5 MiB, matching the
/// threat model's documented resource bound. A blob larger than this is
/// never loaded into memory; it is reported as [`ContentLookup::Oversized`]
/// instead.
pub const MAX_CONTENT_BYTES: u64 = 5 * 1024 * 1024;

/// The outcome of looking up a path's content at some point in the
/// repository — a commit's tree, or the index.
#[derive(Debug)]
pub enum ContentLookup {
    /// The path does not exist here. The normal case for an added file's
    /// "before" side or a deleted file's "after" side — not an error.
    Missing,
    /// The path is a symlink; its target was never read, per the threat
    /// model's "never follow symlinks" safeguard.
    Symlink,
    /// The blob's reported size exceeds [`MAX_CONTENT_BYTES`]; it was not
    /// loaded into memory.
    Oversized(u64),
    /// The content, with Git's own binary-content heuristic applied.
    Content {
        /// The raw bytes, already size-bounded.
        bytes: Vec<u8>,
        /// Whether Git's content sniffing classified this as binary.
        binary: bool,
    },
}

// `get_delta(index)` for `index < deltas().count()` is a libgit2 invariant,
// not something attacker-controlled content can influence: both numbers come
// from the same `Diff`, with no untrusted input in between. Per the threat
// model's "absence of analysis is never absence of risk" invariant, a
// changed file must never disappear silently — so if this invariant is ever
// violated, failing loudly is the correct behaviour, not swallowing the
// entry.
#[allow(clippy::expect_used)]
fn collect_changes(diff: &git2::Diff<'_>) -> Vec<ChangedFile> {
    // `Diff::deltas()` alone never populates the binary flag: libgit2 only
    // performs its content-based binary sniff as a side effect of generating
    // a patch. Forcing that generation here also gives us the patch needed
    // for line-level add/delete counts, so both are read from the same
    // generation pass rather than asking callers to know any of this.
    (0..diff.deltas().count())
        .map(|index| {
            let patch = git2::Patch::from_diff(diff, index).ok().flatten();
            let delta = diff
                .get_delta(index)
                .expect("get_delta(index) must succeed for index < deltas().count()");
            // Binary content has no line-level diff; `line_stats` returning
            // `Ok((0, 0, 0))` for it is Git's own answer, not a fallback this
            // code invents — verified directly against git2 before relying
            // on it.
            // `line_stats` returns `usize`; a single file changing more than
            // `u32::MAX` lines is not a real scenario this tool needs to
            // represent exactly, so saturate rather than pull in a fallible
            // path for an input size that cannot occur in practice.
            let (additions, deletions) = patch.as_ref().and_then(|p| p.line_stats().ok()).map_or(
                (0, 0),
                |(_, additions, deletions)| {
                    (
                        u32::try_from(additions).unwrap_or(u32::MAX),
                        u32::try_from(deletions).unwrap_or(u32::MAX),
                    )
                },
            );
            (delta, additions, deletions)
        })
        .map(|(delta, additions, deletions)| changed_file_from_delta(&delta, additions, deletions))
        .collect()
}

fn changed_file_from_delta(
    delta: &git2::DiffDelta<'_>,
    additions: u32,
    deletions: u32,
) -> ChangedFile {
    let new_file = delta.new_file();
    let old_file = delta.old_file();

    // A gitlink entry (a submodule reference) is detected by file mode, not
    // by delta.status(): the same path can show up as Added/Modified/Deleted
    // from Git's point of view while *also* being a submodule boundary, and
    // callers need to know that distinctly from an ordinary file change.
    let is_submodule =
        new_file.mode() == git2::FileMode::Commit || old_file.mode() == git2::FileMode::Commit;

    let status = if is_submodule {
        ChangeStatus::Submodule
    } else {
        match delta.status() {
            git2::Delta::Unmodified => ChangeStatus::Unmodified,
            git2::Delta::Added => ChangeStatus::Added,
            git2::Delta::Deleted => ChangeStatus::Deleted,
            git2::Delta::Modified => ChangeStatus::Modified,
            git2::Delta::Renamed => ChangeStatus::Renamed,
            git2::Delta::Copied => ChangeStatus::Copied,
            git2::Delta::Typechange => ChangeStatus::TypeChanged,
            git2::Delta::Unreadable => ChangeStatus::Unreadable,
            git2::Delta::Conflicted => ChangeStatus::Conflicted,
            git2::Delta::Ignored => ChangeStatus::Ignored,
            git2::Delta::Untracked => ChangeStatus::Untracked,
        }
    };

    let path = new_file
        .path()
        .or_else(|| old_file.path())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let old_path = matches!(status, ChangeStatus::Renamed | ChangeStatus::Copied)
        .then(|| old_file.path())
        .flatten()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|old| old != &path);

    ChangedFile {
        path,
        old_path,
        status,
        binary: delta.flags().contains(git2::DiffFlags::BINARY),
        additions,
        deletions,
    }
}
