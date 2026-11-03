//! Integration tests for test-weakening analysis wired through
//! `orchestrate` (TASK-50). Verifies real content lookup against a real
//! repository, the same discipline `orchestrate_syntax.rs` applies to
//! syntax analysis — in-memory fixtures in `test_weakening.rs`'s own unit
//! tests prove the detection logic, this proves the wiring.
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
            "prisk-orchestrate-test-weakening-test-{}-{unique}-{nanos}",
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
fn a_removed_rust_test_is_detected_through_the_real_pipeline() {
    let repo = TempRepo::new();
    repo.write(
        "src/lib.rs",
        "pub fn f() -> i32 { 42 }\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    \
         fn it_works() {\n        assert_eq!(f(), 42);\n    }\n}\n",
    );
    repo.commit("base");
    repo.write("src/lib.rs", "pub fn f() -> i32 { 42 }\n");
    repo.commit("remove the test");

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

    let tw_evidence: Vec<_> = result
        .snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:test-weakening")
        .collect();
    assert_eq!(
        tw_evidence.len(),
        1,
        "expected one test-weakening finding, got {tw_evidence:?}"
    );
    assert!(tw_evidence[0].metric.starts_with("test_removed:it_works"));
    assert!(
        result
            .snapshot
            .assessment
            .risk
            .summary
            .contains("weakened or removed test"),
        "risk summary should mention the escalation: {}",
        result.snapshot.assessment.risk.summary
    );
}

#[test]
fn a_newly_disabled_test_is_detected_through_the_real_pipeline() {
    let repo = TempRepo::new();
    repo.write(
        "src/lib.rs",
        "#[test]\nfn slow_test() {\n    assert!(true);\n}\n",
    );
    repo.commit("base");
    repo.write(
        "src/lib.rs",
        "#[test]\n#[ignore]\nfn slow_test() {\n    assert!(true);\n}\n",
    );
    repo.commit("disable the slow test");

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

    let tw_evidence: Vec<_> = result
        .snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:test-weakening")
        .collect();
    assert_eq!(tw_evidence.len(), 1);
    assert!(tw_evidence[0]
        .metric
        .starts_with("test_newly_disabled:slow_test"));
}

#[test]
fn adding_a_new_test_produces_no_weakening_evidence() {
    let repo = TempRepo::new();
    repo.write("src/lib.rs", "pub fn f() -> i32 { 1 }\n");
    repo.commit("base");
    repo.write(
        "src/lib.rs",
        "pub fn f() -> i32 { 1 }\n\n#[test]\nfn new_test() {\n    assert_eq!(f(), 1);\n}\n",
    );
    repo.commit("add a test");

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

    let tw_evidence: Vec<_> = result
        .snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:test-weakening")
        .collect();
    assert!(
        tw_evidence.is_empty(),
        "a brand-new test must not produce weakening evidence, got {tw_evidence:?}"
    );
}
