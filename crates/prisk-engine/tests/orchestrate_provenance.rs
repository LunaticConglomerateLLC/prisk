//! Integration tests for declared-provenance analysis wired through
//! `orchestrate` (TASK-53), against real repositories.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use prisk_engine::git::RefComparisonMode;
use prisk_engine::orchestrate::{assess_repository, ComparisonRequest};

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
            "prisk-orchestrate-provenance-test-{}-{unique}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp repo dir");
        run(&path, &["init", "-q", "-b", "main"]);
        run(
            &path,
            &["config", "user.email", "[REDACTED_EMAIL_ADDRESS_11]"],
        );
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

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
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

#[test]
fn a_co_authored_by_trailer_is_surfaced_as_declared_provenance_evidence() {
    let repo = TempRepo::new();
    repo.write("a.txt", "1\n");
    repo.commit("base");
    repo.write("a.txt", "2\n");
    repo.git(&[
        "commit",
        "-q",
        "-am",
        "feat: add thing\n\nCo-authored-by: Claude <noreply@example>",
    ]);

    let result = assess_repository(
        &repo.path,
        &ComparisonRequest::Refs {
            base: "HEAD~1".to_string(),
            head: "HEAD".to_string(),
            mode: RefComparisonMode::TwoDot,
        },
        &[],
        None,
    )
    .expect("assessment succeeds");

    let provenance_evidence: Vec<_> = result
        .snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:provenance")
        .collect();
    assert!(
        provenance_evidence
            .iter()
            .any(|e| e.metric == "declared_provenance"
                && e.after.as_deref() == Some("declared ai-assisted")),
        "expected a declared ai-assisted finding, got {provenance_evidence:?}"
    );
}

#[test]
fn staged_mode_still_assesses_provenance_from_the_declared_actor_alone() {
    let repo = TempRepo::new();
    repo.write("a.txt", "1\n");
    repo.commit("base");
    repo.write("a.txt", "2\n");
    repo.git(&["add", "a.txt"]);

    let result = assess_repository(
        &repo.path,
        &ComparisonRequest::Staged,
        &[],
        Some("dependabot[bot]"),
    )
    .expect("assessment succeeds");

    let provenance_evidence: Vec<_> = result
        .snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:provenance")
        .collect();
    assert!(
        provenance_evidence
            .iter()
            .any(|e| e.metric == "declared_provenance"
                && e.after.as_deref() == Some("conventional bot only")),
        "expected a conventional-bot finding from the actor alone, got {provenance_evidence:?}"
    );
}

#[test]
fn a_plain_commit_with_no_actor_is_undetermined_not_silently_omitted() {
    let repo = TempRepo::new();
    repo.write("a.txt", "1\n");
    repo.commit("base");
    repo.write("a.txt", "2\n");
    repo.commit("edit");

    let result = assess_repository(
        &repo.path,
        &ComparisonRequest::Refs {
            base: "HEAD~1".to_string(),
            head: "HEAD".to_string(),
            mode: RefComparisonMode::TwoDot,
        },
        &[],
        None,
    )
    .expect("assessment succeeds");

    let provenance_evidence: Vec<_> = result
        .snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:provenance")
        .collect();
    assert!(
        provenance_evidence.iter().any(
            |e| e.metric == "declared_provenance" && e.after.as_deref() == Some("undetermined")
        ),
        "expected an undetermined finding to be present, not omitted, got {provenance_evidence:?}"
    );
}
