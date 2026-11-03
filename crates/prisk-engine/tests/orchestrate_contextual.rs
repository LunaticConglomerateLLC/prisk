#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use prisk_engine::git::RefComparisonMode;
use prisk_engine::orchestrate::{assess_repository, ComparisonRequest};
use prisk_engine::snapshot::{AssessmentSnapshot, Reliability, Severity};

struct Repo(PathBuf);

impl Repo {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "prisk-contextual-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create temp repo");
        let repo = Self(path);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.name", "prisk-tests"]);
        repo.git(&["config", "user.email", "test@example.invalid"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        repo
    }

    fn git(&self, args: &[&str]) {
        let result = Command::new("git")
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("run git");
        assert!(
            result.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("file parent")).expect("create parent");
        fs::write(path, content).expect("write content");
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "update fixture"]);
    }

    fn assess(&self) -> AssessmentSnapshot {
        assess_repository(
            &self.0,
            &ComparisonRequest::Refs {
                base: "HEAD~1".to_string(),
                head: "HEAD".to_string(),
                mode: RefComparisonMode::TwoDot,
            },
            &[],
            None,
        )
        .expect("assess repository")
        .snapshot
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn destructive_sql_reports_persistent_data_consequences() {
    let repo = Repo::new();
    repo.write("db/migrations/001.sql", "CREATE TABLE accounts (id INT);\n");
    repo.commit();
    repo.write(
        "db/migrations/002.sql",
        "-- DROP TABLE ignored;\nDROP TABLE accounts;\n",
    );
    repo.commit();
    let snapshot = repo.assess();
    let findings: Vec<_> = snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:reversibility")
        .collect();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].reliability, Reliability::Heuristic);
    assert_eq!(
        findings[0].location.as_ref().map(|l| l.path.as_str()),
        Some("db/migrations/002.sql")
    );
    assert!(snapshot.assessment.risk.summary.contains("revert"));
    assert!(snapshot
        .assessment
        .risk
        .evidence_indices
        .iter()
        .any(|&i| snapshot.evidence[i].source == "native:reversibility"));
    assert_eq!(snapshot.assessment.risk_severity, Severity::High);
}

#[test]
fn removed_terraform_resource_is_a_reversibility_signal() {
    let repo = Repo::new();
    repo.write(
        "infra/main.tf",
        "resource \"aws_s3_bucket\" \"assets\" {\n}\n",
    );
    repo.commit();
    repo.write("infra/main.tf", "# resource removed\n");
    repo.commit();
    let snapshot = repo.assess();
    assert!(snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:reversibility" && e.metric == "resource_removed"));
}

#[test]
fn harmless_sql_change_does_not_claim_irreversibility() {
    let repo = Repo::new();
    repo.write("db/migrations/001.sql", "CREATE TABLE accounts (id INT);\n");
    repo.commit();
    repo.write(
        "db/migrations/002.sql",
        "-- DROP TABLE accounts;\nSELECT 'DROP TABLE accounts';\n",
    );
    repo.commit();
    assert!(!repo
        .assess()
        .evidence
        .iter()
        .any(|e| e.source == "native:reversibility"));
}

#[test]
fn unchanged_destructive_statement_and_block_comment_are_not_new_signals() {
    let repo = Repo::new();
    repo.write("db/001.sql", "DROP TABLE old_table;\n");
    repo.commit();
    repo.write(
        "db/001.sql",
        "DROP TABLE old_table;\n/*\nDROP TABLE commented;\n*/\n",
    );
    repo.commit();
    assert!(!repo
        .assess()
        .evidence
        .iter()
        .any(|e| e.source == "native:reversibility"));
}

#[test]
fn terraform_whitespace_change_is_not_resource_removal() {
    let repo = Repo::new();
    repo.write(
        "infra/main.tf",
        "resource \"aws_s3_bucket\" \"assets\" {\n}\n",
    );
    repo.commit();
    repo.write(
        "infra/main.tf",
        "  resource \"aws_s3_bucket\"  \"assets\" {\n}\n",
    );
    repo.commit();
    assert!(!repo
        .assess()
        .evidence
        .iter()
        .any(|e| e.source == "native:reversibility"));
}
