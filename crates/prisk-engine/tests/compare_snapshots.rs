//! Integration tests for comparing two full assessment snapshots across PR
//! revisions (TASK-52), produced by real `assess_repository` runs against a
//! real repository rather than hand-built fixtures.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use prisk_engine::compare::{compare, ComparisonOutcome};
use prisk_engine::git::RefComparisonMode;
use prisk_engine::orchestrate::{assess_repository, ComparisonRequest};
use prisk_engine::snapshot::Severity;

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
            "prisk-compare-snapshots-test-{}-{unique}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp repo dir");
        run(&path, &["init", "-q", "-b", "main"]);
        run(&path, &["config", "user.email", "tests@example.invalid"]);
        run(&path, &["config", "user.name", "prisk-tests"]);
        run(&path, &["config", "commit.gpgsign", "false"]);
        Self { path }
    }

    fn write(&self, relative: &str, content: &str) {
        let target = self.path.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("create file parent dir");
        }
        fs::write(target, content).expect("write fixture file");
    }

    fn commit(&self, message: &str) {
        run(&self.path, &["add", "-A"]);
        run(&self.path, &["commit", "-q", "-m", message]);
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
fn a_risk_escalation_between_two_real_pushes_is_detected_as_a_material_change() {
    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    repo.write("Cargo.toml", "[package]\nname = \"demo\"\n");
    repo.commit("base");

    // First push: a low-risk docs-only change.
    repo.write("README.md", "hello, world\n");
    repo.commit("first push: docs only");
    let previous = assess_repository(
        &repo.path,
        &ComparisonRequest::Refs {
            base: "HEAD~1".to_string(),
            head: "HEAD".to_string(),
            mode: RefComparisonMode::TwoDot,
        },
        &[],
        None,
    )
    .expect("first assessment succeeds");
    assert_eq!(previous.snapshot.assessment.risk_severity, Severity::None);

    // Second push, same PR: now also touches Cargo.toml, a dependency-role
    // file — this is what an updated CI run on the same PR would see.
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.2.0\"\n",
    );
    repo.commit("second push: bump a dependency manifest too");
    let current = assess_repository(
        &repo.path,
        &ComparisonRequest::Refs {
            base: "HEAD~2".to_string(),
            head: "HEAD".to_string(),
            mode: RefComparisonMode::TwoDot,
        },
        &[],
        None,
    )
    .expect("second assessment succeeds");
    assert_eq!(current.snapshot.assessment.risk_severity, Severity::High);

    let outcome = compare(&previous.snapshot, &current.snapshot);
    let ComparisonOutcome::Compared(diff) = outcome else {
        panic!("two real snapshots from the same engine build must be comparable");
    };
    let risk_change = diff
        .risk
        .expect("risk severity changed from none to high between the two pushes");
    assert_eq!(risk_change.previous, Severity::None);
    assert_eq!(risk_change.current, Severity::High);
}

#[test]
fn comparing_a_snapshot_against_itself_reports_no_material_change() {
    let repo = TempRepo::new();
    repo.write("src/lib.rs", "pub fn f() {}\n");
    repo.commit("base");
    repo.write("src/lib.rs", "pub fn f() { /* noop */ }\n");
    repo.commit("trivial edit");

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

    let outcome = compare(&result.snapshot, &result.snapshot);
    assert_eq!(
        outcome,
        ComparisonOutcome::Compared(prisk_engine::compare::SnapshotDiff {
            risk: None,
            review_load: None,
        })
    );
}
