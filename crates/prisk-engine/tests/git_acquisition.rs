//! Integration tests for `prisk_engine::git`.
//!
//! Fixtures are built with the system `git` CLI rather than `git2` itself, so
//! these tests exercise the engine against repositories an unmodified `git`
//! produced — the same approach the TASK-37 backend benchmark used, and for
//! the same reason: it is the authoritative, independent source of truth to
//! test against.
//!
//! A failed `unwrap`/`expect` here is a test failing loudly, which is correct
//! — the workspace's deny-by-default lint is for product code.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use prisk_engine::git::{ChangeStatus, GitError, RefComparisonMode, Repository};
use prisk_engine::snapshot::ComparisonMode;

// --- Fixture helpers --------------------------------------------------

struct TempRepo {
    path: PathBuf,
}

impl TempRepo {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "prisk-git-acquisition-test-{}-{unique}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp repo dir");
        run(&path, &["init", "-q", "-b", "main"]);
        run(&path, &["config", "user.email", "test@example.invalid"]);
        run(&path, &["config", "user.name", "prisk-tests"]);
        run(&path, &["config", "commit.gpgsign", "false"]);
        Self { path }
    }

    fn git(&self, args: &[&str]) {
        run(&self.path, args);
    }

    fn write(&self, relative: &str, content: &str) {
        let target = self.path.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("create file parent dir");
        }
        fs::write(target, content).expect("write fixture file");
    }

    fn write_bytes(&self, relative: &str, content: &[u8]) {
        let target = self.path.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("create file parent dir");
        }
        fs::write(target, content).expect("write fixture binary file");
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    fn open(&self) -> Repository {
        Repository::open(&self.path).expect("open fixture repository")
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("failed to run git {args:?}: {e}"));
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn find<'a>(
    changes: &'a [prisk_engine::git::ChangedFile],
    path: &str,
) -> &'a prisk_engine::git::ChangedFile {
    changes
        .iter()
        .find(|c| c.path == path)
        .unwrap_or_else(|| panic!("no changed file with path {path:?} in {changes:#?}"))
}

// --- Tests --------------------------------------------------------------

#[test]
fn resolves_a_known_revision_to_its_sha() {
    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    repo.commit("initial");

    let engine = repo.open();
    let resolved = engine.resolve("main").expect("resolve main");

    assert_eq!(resolved.revision, "main");
    assert_eq!(resolved.resolved_sha.len(), 40);
}

#[test]
fn unknown_revision_is_a_named_error_not_a_bare_backend_error() {
    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    repo.commit("initial");

    let engine = repo.open();
    let error = engine.resolve("does-not-exist").unwrap_err();

    assert!(matches!(error, GitError::RevisionNotFound(ref r) if r == "does-not-exist"));
}

#[test]
fn detects_a_rename_with_content_change() {
    let repo = TempRepo::new();
    repo.write("app.py", "print('v1')\n");
    repo.commit("base");
    repo.git(&["mv", "app.py", "application.py"]);
    repo.write("application.py", "print('v1')\nprint('v2')\n");
    repo.commit("rename and edit");

    let engine = repo.open();
    let acquisition = engine
        .acquire("HEAD~1", "HEAD", RefComparisonMode::TwoDot)
        .expect("acquire rename change");

    let renamed = find(&acquisition.changes, "application.py");
    assert_eq!(renamed.status, ChangeStatus::Renamed);
    assert_eq!(renamed.old_path.as_deref(), Some("app.py"));
    assert!(!renamed.binary);
}

#[test]
fn detects_binary_content() {
    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    repo.commit("base");
    // A NUL byte is what Git's own content sniffing uses to classify binary
    // content; this is not arbitrary noise.
    repo.write_bytes("logo.bin", &[0, 159, 146, 150, 0, 1, 2, 3]);
    repo.commit("add binary asset");

    let engine = repo.open();
    let acquisition = engine
        .acquire("HEAD~1", "HEAD", RefComparisonMode::TwoDot)
        .expect("acquire binary change");

    let binary_file = find(&acquisition.changes, "logo.bin");
    assert_eq!(binary_file.status, ChangeStatus::Added);
    assert!(binary_file.binary);
}

#[test]
fn reports_line_level_addition_and_deletion_counts() {
    let repo = TempRepo::new();
    repo.write("counted.txt", "a\nb\nc\n");
    repo.commit("base");
    repo.write("counted.txt", "a\nreplaced\nc\nd\n");
    repo.commit("edit");

    let engine = repo.open();
    let acquisition = engine
        .acquire("HEAD~1", "HEAD", RefComparisonMode::TwoDot)
        .expect("acquire line-level change");

    let edited = find(&acquisition.changes, "counted.txt");
    // Line "b" removed and replaced with "replaced", plus "d" added: Git's
    // own diff algorithm reports this as 1 deletion ("b") and 2 additions
    // ("replaced", "d") rather than treating "b" -> "replaced" as a single
    // modified line, which is the correct line-level reading.
    assert_eq!(edited.additions, 2);
    assert_eq!(edited.deletions, 1);
}

#[test]
fn detects_a_deletion() {
    let repo = TempRepo::new();
    repo.write("doomed.txt", "going away\n");
    repo.write("README.md", "hello\n");
    repo.commit("base");
    repo.git(&["rm", "-q", "doomed.txt"]);
    repo.commit("remove file");

    let engine = repo.open();
    let acquisition = engine
        .acquire("HEAD~1", "HEAD", RefComparisonMode::TwoDot)
        .expect("acquire deletion");

    let deleted = find(&acquisition.changes, "doomed.txt");
    assert_eq!(deleted.status, ChangeStatus::Deleted);
}

#[test]
fn detects_a_shallow_clone() {
    let origin = TempRepo::new();
    origin.write("README.md", "v1\n");
    origin.commit("first");
    origin.write("README.md", "v2\n");
    origin.commit("second");

    let full_clone_engine = origin.open();
    assert!(
        !full_clone_engine.is_shallow(),
        "the directly-initialized repository must not report as shallow"
    );

    let shallow_dest = std::env::temp_dir().join(format!(
        "prisk-git-acquisition-test-shallow-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    // `--depth` is silently ignored by `git clone` against a bare local path
    // ("local clones" hardlink objects instead); a `file://` URL forces the
    // real transport path so the shallow clone actually happens.
    run(
        Path::new("."),
        &[
            "clone",
            "-q",
            "--depth",
            "1",
            &format!("file://{}", origin.path.display()),
            shallow_dest.to_str().unwrap(),
        ],
    );

    let shallow_engine = Repository::open(&shallow_dest).expect("open shallow clone");
    assert!(
        shallow_engine.is_shallow(),
        "a --depth 1 clone must report as shallow"
    );

    let _ = fs::remove_dir_all(&shallow_dest);
}

#[test]
fn detects_a_submodule_boundary_by_gitlink_regardless_of_checkout_state() {
    let inner = TempRepo::new();
    inner.write("lib.rs", "pub fn f() {}\n");
    inner.commit("inner initial");

    let outer = TempRepo::new();
    outer.write("README.md", "outer\n");
    outer.commit("outer base");
    // protocol.file.allow is required since Git 2.38.1 hardened local-path
    // submodules by default (CVE-2022-39253); this is a controlled, local
    // test fixture, not an untrusted submodule URL.
    outer.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        inner.path.to_str().unwrap(),
        "vendor/inner",
    ]);
    outer.commit("add submodule");

    let engine = outer.open();
    let acquisition = engine
        .acquire("HEAD~1", "HEAD", RefComparisonMode::TwoDot)
        .expect("acquire submodule addition");

    let submodule_entry = find(&acquisition.changes, "vendor/inner");
    assert_eq!(submodule_entry.status, ChangeStatus::Submodule);
}

#[test]
fn merge_base_mode_diffs_against_the_common_ancestor() {
    let repo = TempRepo::new();
    repo.write("shared.txt", "base\n");
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.write("feature-only.txt", "feature work\n");
    repo.commit("feature work");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("main-only.txt", "main advanced\n");
    repo.commit("main advances");
    repo.git(&["checkout", "-q", "feature"]);

    let engine = repo.open();

    let merge_base_result = engine
        .acquire("main", "feature", RefComparisonMode::MergeBase)
        .expect("acquire with merge-base mode");
    assert!(merge_base_result.comparison.merge_base.is_some());
    assert_eq!(merge_base_result.comparison.mode, ComparisonMode::MergeBase);
    // Against the merge base, only feature's own commit should appear —
    // main's independent advance must not show up as a "change" on feature.
    assert!(
        merge_base_result
            .changes
            .iter()
            .all(|c| c.path != "main-only.txt"),
        "merge-base diff must not include main's independent changes: {:#?}",
        merge_base_result.changes
    );
    assert!(merge_base_result
        .changes
        .iter()
        .any(|c| c.path == "feature-only.txt"));

    let two_dot_result = engine
        .acquire("main", "feature", RefComparisonMode::TwoDot)
        .expect("acquire with two-dot mode");
    assert!(two_dot_result.comparison.merge_base.is_none());
    assert_eq!(two_dot_result.comparison.mode, ComparisonMode::TwoDot);
    // A direct two-dot diff against main's current tip DOES see main's
    // independent advance disappear as a deletion from feature's point of
    // view, demonstrating the two modes genuinely produce different results.
    assert!(
        two_dot_result
            .changes
            .iter()
            .any(|c| c.path == "main-only.txt"),
        "two-dot diff must reflect main's current tip directly: {:#?}",
        two_dot_result.changes
    );
}

#[test]
fn merge_base_between_unrelated_histories_is_a_named_error() {
    let repo = TempRepo::new();
    repo.write("a.txt", "a\n");
    repo.commit("first root");
    repo.git(&["checkout", "-q", "--orphan", "unrelated"]);
    repo.git(&["rm", "-rf", "-q", "."]);
    repo.write("b.txt", "b\n");
    repo.commit("second root");

    let engine = repo.open();
    let error = engine.merge_base("main", "unrelated").unwrap_err();

    assert!(matches!(error, GitError::NoMergeBase { .. }));
}

#[test]
fn staged_changes_are_visible_before_commit() {
    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    repo.commit("base");
    repo.write("staged.txt", "about to be committed\n");
    repo.git(&["add", "staged.txt"]);

    let engine = repo.open();
    let changes = engine.staged_changes().expect("staged changes");

    let staged = find(&changes, "staged.txt");
    assert_eq!(staged.status, ChangeStatus::Added);
}

#[test]
fn acquire_staged_wraps_staged_changes_with_comparison_metadata() {
    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    repo.commit("base");
    repo.write("staged.txt", "about to be committed\n");
    repo.git(&["add", "staged.txt"]);

    let engine = repo.open();
    let acquisition = engine.acquire_staged().expect("acquire staged");

    assert_eq!(
        acquisition.comparison.mode,
        prisk_engine::snapshot::ComparisonMode::Staged
    );
    assert_eq!(acquisition.comparison.merge_base, None);
    // The index is not a commit; Git's own "no object" sentinel (forty
    // zeros) is used rather than a fabricated SHA.
    assert_eq!(
        acquisition.comparison.head.resolved_sha,
        prisk_engine::snapshot::NULL_SHA
    );
    assert_eq!(acquisition.comparison.base.revision, "HEAD");

    let staged = find(&acquisition.changes, "staged.txt");
    assert_eq!(staged.status, ChangeStatus::Added);
}

#[test]
fn working_tree_changes_are_visible_before_staging() {
    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    repo.commit("base");
    repo.write("README.md", "hello, edited\n");

    let engine = repo.open();
    let changes = engine.working_tree_changes().expect("working tree changes");

    let edited = find(&changes, "README.md");
    assert_eq!(edited.status, ChangeStatus::Modified);
}

// --- Content lookup (TASK-49) -------------------------------------------

use prisk_engine::git::ContentLookup;

#[test]
fn blob_content_at_commit_returns_content_for_an_existing_path() {
    let repo = TempRepo::new();
    repo.write("src/lib.rs", "fn main() {}\n");
    repo.commit("base");
    let engine = repo.open();
    let head = engine.resolve("HEAD").expect("resolve HEAD");

    let lookup = engine
        .blob_content_at_commit(&head.resolved_sha, "src/lib.rs")
        .expect("blob content lookup");

    match lookup {
        ContentLookup::Content { bytes, binary } => {
            assert_eq!(bytes, b"fn main() {}\n");
            assert!(!binary);
        }
        other => panic!("expected Content, got {other:?}"),
    }
}

#[test]
fn blob_content_at_commit_returns_missing_for_a_path_not_present_at_that_commit() {
    let repo = TempRepo::new();
    repo.write("README.md", "base\n");
    repo.commit("base");
    let base_sha = repo
        .open()
        .resolve("HEAD")
        .expect("resolve base")
        .resolved_sha;
    repo.write("new-file.rs", "fn added() {}\n");
    repo.commit("add a file");

    let engine = repo.open();
    let lookup = engine
        .blob_content_at_commit(&base_sha, "new-file.rs")
        .expect("blob content lookup");

    assert!(
        matches!(lookup, ContentLookup::Missing),
        "expected Missing, got {lookup:?}"
    );
}

#[test]
fn blob_content_at_commit_reports_oversized_without_loading_content() {
    let repo = TempRepo::new();
    // One byte past the 5 MiB bound: large enough to prove the bound is
    // real, small enough to keep the test fast.
    let huge = vec![b'a'; 5 * 1024 * 1024 + 1];
    repo.write_bytes("big.bin", &huge);
    repo.commit("add an oversized file");
    let engine = repo.open();
    let head = engine.resolve("HEAD").expect("resolve HEAD");

    let lookup = engine
        .blob_content_at_commit(&head.resolved_sha, "big.bin")
        .expect("blob content lookup");

    match lookup {
        ContentLookup::Oversized(size) => assert_eq!(size, huge.len() as u64),
        other => panic!("expected Oversized, got a variant carrying real content: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn blob_content_at_commit_reports_symlink_without_following_it() {
    use std::os::unix::fs::symlink;

    let repo = TempRepo::new();
    repo.write("real.txt", "the real target, outside analysis scope\n");
    symlink("real.txt", repo.path.join("link.txt")).expect("create symlink fixture");
    repo.commit("add a symlink");
    let engine = repo.open();
    let head = engine.resolve("HEAD").expect("resolve HEAD");

    let lookup = engine
        .blob_content_at_commit(&head.resolved_sha, "link.txt")
        .expect("blob content lookup");

    assert!(
        matches!(lookup, ContentLookup::Symlink),
        "expected Symlink, got {lookup:?}"
    );
}

#[test]
fn blob_content_in_index_returns_the_staged_version_not_head_or_worktree() {
    let repo = TempRepo::new();
    repo.write("file.txt", "head version\n");
    repo.commit("base");
    repo.write("file.txt", "staged version\n");
    repo.git(&["add", "file.txt"]);
    // A further, unstaged edit: proves the lookup reads the index, not the
    // working tree, even though both differ from HEAD.
    repo.write("file.txt", "working tree version\n");

    let engine = repo.open();
    let lookup = engine
        .blob_content_in_index("file.txt")
        .expect("index content lookup");

    match lookup {
        ContentLookup::Content { bytes, .. } => {
            assert_eq!(bytes, b"staged version\n");
        }
        other => panic!("expected Content, got {other:?}"),
    }
}

#[test]
fn blob_content_in_index_returns_missing_for_an_untracked_path() {
    let repo = TempRepo::new();
    repo.write("README.md", "base\n");
    repo.commit("base");

    let engine = repo.open();
    let lookup = engine
        .blob_content_in_index("never-added.txt")
        .expect("index content lookup");

    assert!(
        matches!(lookup, ContentLookup::Missing),
        "expected Missing, got {lookup:?}"
    );
}

// --- Commit history (TASK-53) -------------------------------------------

#[test]
fn commits_between_lists_every_commit_in_the_range_newest_first() {
    let repo = TempRepo::new();
    repo.write("a.txt", "1\n");
    repo.commit("first");
    let base = repo
        .open()
        .resolve("HEAD")
        .expect("resolve base")
        .resolved_sha;
    repo.write("a.txt", "2\n");
    repo.commit("second");
    repo.write("a.txt", "3\n");
    repo.commit("third");
    let head = repo
        .open()
        .resolve("HEAD")
        .expect("resolve head")
        .resolved_sha;

    let engine = repo.open();
    let commits = engine
        .commits_between(&base, &head)
        .expect("commits between");

    assert_eq!(
        commits.len(),
        2,
        "base itself must be excluded, per git log base..head"
    );
    assert_eq!(
        commits[0].message.trim(),
        "third",
        "newest first, matching git log order"
    );
    assert_eq!(commits[1].message.trim(), "second");
    assert_eq!(commits[0].author_name, "prisk-tests");
}

#[test]
fn commits_between_reads_trailers_as_part_of_the_full_message() {
    let repo = TempRepo::new();
    repo.write("a.txt", "1\n");
    repo.commit("base");
    let base = repo
        .open()
        .resolve("HEAD")
        .expect("resolve base")
        .resolved_sha;
    repo.write("a.txt", "2\n");
    repo.git(&[
        "commit",
        "-q",
        "-am",
        "feat: add thing\n\nCo-authored-by: Example Bot <example-bot@example.com>",
    ]);
    let head = repo
        .open()
        .resolve("HEAD")
        .expect("resolve head")
        .resolved_sha;

    let engine = repo.open();
    let commits = engine
        .commits_between(&base, &head)
        .expect("commits between");

    assert_eq!(commits.len(), 1);
    assert!(
        commits[0]
            .message
            .contains("Co-authored-by: Example Bot <example-bot@example.com>"),
        "expected trailer in message, got {:?}",
        commits[0].message
    );
}
