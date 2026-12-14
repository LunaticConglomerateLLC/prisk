//! Bounded malformed-Git-object tests for the acquisition layer.
//!
//! A fixed, deterministic workload on every `cargo test`: directed cases that
//! pin what a malformed object must produce, and seeded mutations that must
//! neither panic nor give two answers. Open-ended search is the `gitobjects`
//! fuzz target (see `docs/architecture/fuzzing.md`). Passing is evidence about
//! the inputs tried, not a proof.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::format_push_string
)]

mod malformed;

use malformed::{exercise, exercise_variant, seeds, Variant};
use prisk_testkit::untrusted::Mutator;

/// Mutations per seed. A count, not a duration.
const MUTATIONS_PER_SEED: usize = 20;

#[test]
fn seeds_run_unmodified() {
    for seed in seeds() {
        exercise(&seed);
    }
}

#[test]
fn mutated_seeds_neither_crash_nor_diverge() {
    let mut mutator = Mutator::new(0x6173_6573);
    for seed in seeds() {
        let selector = seed[0];
        for _ in 0..MUTATIONS_PER_SEED {
            let mut input = mutator.mutate(&seed[1..]);
            input.insert(0, selector);
            exercise(&input);
        }
    }
}

#[test]
fn every_variant_survives_empty_and_tiny_payloads() {
    for variant in Variant::ALL {
        exercise_variant(variant, &[]);
        for byte in [0u8, 1, 0x7f, 0xff] {
            exercise_variant(variant, &[byte]);
            exercise_variant(variant, &[byte, byte, byte]);
        }
    }
}

#[test]
fn large_payloads_are_truncated_not_rejected() {
    for variant in Variant::ALL {
        exercise_variant(variant, &vec![0xa5; 256 * 1024]);
    }
}

/// An unparseable object must be an error, never a clean change set: absence of
/// analysis is not absence of risk.
mod directed {
    use git2::{ObjectType, Repository};
    use prisk_git::{acquire, AcquireOptions};

    fn repo() -> (tempfile::TempDir, Repository) {
        let dir = tempfile::tempdir().unwrap();
        let repo = Repository::init_bare(dir.path()).unwrap();
        (dir, repo)
    }

    fn write(repo: &Repository, kind: ObjectType, bytes: &[u8]) -> String {
        repo.odb().unwrap().write(kind, bytes).unwrap().to_string()
    }

    fn commit(repo: &Repository, tree: &str, parent: Option<&str>) -> String {
        let mut text = format!("tree {tree}\n");
        if let Some(parent) = parent {
            text.push_str(&format!("parent {parent}\n"));
        }
        text.push_str("author A <a@e.invalid> 1 +0000\ncommitter A <a@e.invalid> 1 +0000\n\nm\n");
        write(repo, ObjectType::Commit, text.as_bytes())
    }

    fn empty_tree(repo: &Repository) -> String {
        write(repo, ObjectType::Tree, b"")
    }

    #[test]
    fn a_commit_that_is_not_a_commit_is_an_error() {
        let (dir, repo) = repo();
        let base = commit(&repo, &empty_tree(&repo), None);
        let head = write(&repo, ObjectType::Commit, b"this is not a commit");
        assert!(acquire(dir.path(), &base, &head, &AcquireOptions::default()).is_err());
    }

    #[test]
    fn a_commit_whose_tree_is_absent_is_an_error() {
        let (dir, repo) = repo();
        let base = commit(&repo, &empty_tree(&repo), None);
        let head = commit(&repo, &"ab".repeat(20), Some(&base));
        assert!(acquire(dir.path(), &base, &head, &AcquireOptions::default()).is_err());
    }

    #[test]
    fn a_commit_whose_tree_is_a_blob_is_an_error() {
        let (dir, repo) = repo();
        let base = commit(&repo, &empty_tree(&repo), None);
        let blob = write(&repo, ObjectType::Blob, b"not a tree");
        let head = commit(&repo, &blob, Some(&base));
        assert!(acquire(dir.path(), &base, &head, &AcquireOptions::default()).is_err());
    }

    #[test]
    fn a_truncated_tree_entry_is_an_error() {
        let (dir, repo) = repo();
        let base = commit(&repo, &empty_tree(&repo), None);
        let tree = write(&repo, ObjectType::Tree, b"100644 a.txt\0\x01\x02\x03");
        let head = commit(&repo, &tree, Some(&base));
        assert!(acquire(dir.path(), &base, &head, &AcquireOptions::default()).is_err());
    }

    #[test]
    fn a_tree_entry_with_an_absurd_mode_never_panics() {
        let (dir, repo) = repo();
        let base = commit(&repo, &empty_tree(&repo), None);
        let blob = repo.blob(b"x\n").unwrap();
        let mut bytes = b"99999999999999999999 a.txt\0".to_vec();
        bytes.extend_from_slice(blob.as_bytes());
        let tree = write(&repo, ObjectType::Tree, &bytes);
        let head = commit(&repo, &tree, Some(&base));
        let _ = acquire(dir.path(), &base, &head, &AcquireOptions::default());
    }

    #[test]
    fn a_corrupt_loose_commit_is_an_error() {
        let (dir, repo) = repo();
        let base = commit(&repo, &empty_tree(&repo), None);
        let head = commit(&repo, &empty_tree(&repo), Some(&base));
        let path = dir.path().join("objects").join(&head[..2]).join(&head[2..]);
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions).unwrap();
        std::fs::write(&path, b"not zlib at all").unwrap();
        assert!(acquire(dir.path(), &base, &head, &AcquireOptions::default()).is_err());
    }

    /// libgit2 1.9.x never returns when a loose object's zlib stream ends early
    /// (libgit2/libgit2#7342; fixed on its main branch after 1.9.7, in no
    /// stable release yet). This documents the defect and is run by hand
    /// (`cargo test -p prisk-git --test malformed_objects -- --ignored`). It
    /// fails, and the exclusion in `malformed::corrupt_loose` should then be
    /// removed, once the pinned libgit2 returns an error instead.
    #[test]
    #[ignore = "documents a libgit2 hang; spins one CPU for the duration of the wait"]
    fn a_truncated_loose_object_hangs_the_pinned_libgit2() {
        let (dir, repo) = repo();
        let base = commit(&repo, &empty_tree(&repo), None);
        let head = commit(&repo, &empty_tree(&repo), Some(&base));
        let path = dir.path().join("objects").join(&head[..2]).join(&head[2..]);
        let full = std::fs::read(&path).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions).unwrap();
        std::fs::write(&path, &full[..full.len() / 2]).unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let root = dir.path().to_path_buf();
        std::thread::spawn(move || {
            let _ = sender.send(acquire(&root, &base, &head, &AcquireOptions::default()));
        });
        let outcome = receiver.recv_timeout(std::time::Duration::from_secs(5));
        assert!(
            outcome.is_err(),
            "the pinned libgit2 now returns ({outcome:?}); drop the exclusion in malformed::corrupt_loose"
        );
    }
}
