//! Integration tests for review readiness wired through `orchestrate`
//! (TASK-51), against real repositories rather than trusting
//! `indicators.rs`'s own in-memory fixtures alone.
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
            "prisk-orchestrate-review-readiness-test-{}-{unique}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp repo dir");
        run(&path, &["init", "-q", "-b", "main"]);
        run(
            &path,
            &["config", "user.email", "[REDACTED_EMAIL_ADDRESS_12]"],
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
fn a_sensitive_change_with_no_tests_touched_is_missing() {
    let repo = TempRepo::new();
    repo.write("src/payments.rs", "pub fn charge() -> bool { true }\n");
    repo.commit("base");
    repo.write(
        "src/payments.rs",
        "pub fn charge() -> bool { true }\npub fn refund() -> bool { true }\n",
    );
    repo.commit("add refund, no test");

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
            .review_readiness
            .summary
            .starts_with("Missing:"),
        "got: {}",
        result.snapshot.assessment.review_readiness.summary
    );
    assert!(
        !result
            .snapshot
            .assessment
            .review_readiness
            .evidence_indices
            .is_empty(),
        "expected evidence backing the readiness finding"
    );
}

#[test]
fn a_sensitive_change_with_an_inline_test_touched_is_unavailable() {
    let repo = TempRepo::new();
    repo.write(
        "src/payments.rs",
        "pub fn charge() -> bool { true }\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    \
         #[test]\n    fn it_charges() {\n        assert!(charge());\n    }\n}\n",
    );
    repo.commit("base");
    repo.write(
        "src/payments.rs",
        "pub fn charge() -> bool { true }\npub fn refund() -> bool { true }\n\n#[cfg(test)]\n\
         mod tests {\n    use super::*;\n    #[test]\n    fn it_charges() {\n        \
         assert!(charge());\n    }\n}\n",
    );
    repo.commit("add refund, existing test unchanged in the same file");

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
            .review_readiness
            .summary
            .starts_with("Unavailable:"),
        "got: {}",
        result.snapshot.assessment.review_readiness.summary
    );
}

#[test]
fn a_purely_cosmetic_change_is_not_applicable() {
    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    repo.commit("base");
    repo.write("README.md", "hello, world\n");
    repo.commit("docs tweak");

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
            .review_readiness
            .summary
            .contains("not applicable"),
        "got: {}",
        result.snapshot.assessment.review_readiness.summary
    );
}
