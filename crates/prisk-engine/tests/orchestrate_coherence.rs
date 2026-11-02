//! Integration tests for change coherence wired through `orchestrate`
//! (TASK-54), against real repositories.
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
            "prisk-orchestrate-coherence-test-{}-{unique}-{nanos}",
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
fn a_feature_and_its_test_in_different_directories_reads_as_focused() {
    let repo = TempRepo::new();
    repo.write("src/payments.rs", "pub fn charge() -> bool { true }\n");
    repo.commit("base");
    repo.write(
        "src/payments.rs",
        "pub fn charge() -> bool { true }\npub fn refund() -> bool { true }\n",
    );
    repo.write(
        "tests/payments_test.rs",
        "#[test]\nfn it_refunds() { assert!(true); }\n",
    );
    repo.commit("add refund with a test");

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

    assert!(
        result
            .snapshot
            .assessment
            .coherence
            .summary
            .starts_with("Focused:"),
        "got: {}",
        result.snapshot.assessment.coherence.summary
    );
}

#[test]
fn unrelated_changes_across_the_tree_read_as_mixed() {
    let repo = TempRepo::new();
    repo.write("src/auth/login.rs", "pub fn login() {}\n");
    repo.write("src/billing/invoice.rs", "pub fn invoice() {}\n");
    repo.write("docs/README.md", "hello\n");
    repo.commit("base");
    repo.write("src/auth/login.rs", "pub fn login() { /* a */ }\n");
    repo.write("src/billing/invoice.rs", "pub fn invoice() { /* b */ }\n");
    repo.write("docs/README.md", "hello, world\n");
    repo.commit("touch three unrelated areas");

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

    assert!(
        result
            .snapshot
            .assessment
            .coherence
            .summary
            .starts_with("Mixed:"),
        "got: {}",
        result.snapshot.assessment.coherence.summary
    );
}
