#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use prisk_engine::git::RefComparisonMode;
use prisk_engine::orchestrate::{assess_repository, ComparisonRequest};
use prisk_engine::snapshot::{AssessmentSnapshot, CoverageGapReason, Reliability, Severity};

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

#[test]
fn rust_public_signature_change_is_reported_but_private_body_is_not() {
    let repo = Repo::new();
    repo.write(
        "src/lib.rs",
        "pub fn balance(x: u32) -> u32 { x }\nfn internal() {}\n",
    );
    repo.commit();
    repo.write(
        "src/lib.rs",
        "pub fn balance(x: u64) -> u32 { x as u32 }\nfn internal() { println!(\"changed\"); }\n",
    );
    repo.commit();
    let snapshot = repo.assess();
    assert!(snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:contract"
            && e.metric == "export_changed"
            && e.after.as_deref().is_some_and(|s| s.contains("balance"))));
    assert!(!snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:contract"
            && e.after.as_deref().is_some_and(|s| s.contains("internal"))));
}

#[test]
fn javascript_export_removal_is_reported() {
    let repo = Repo::new();
    repo.write(
        "src/index.js",
        "export function send(value) { return value; }\n",
    );
    repo.commit();
    repo.write("src/index.js", "function send(value) { return value; }\n");
    repo.commit();
    assert!(repo
        .assess()
        .evidence
        .iter()
        .any(|e| e.source == "native:contract" && e.metric == "export_removed"));
}

#[test]
fn schema_property_removal_and_event_schema_change_are_signaled() {
    let repo = Repo::new();
    repo.write(
        "schemas/events/order.schema.json",
        "{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"string\"}}}\n",
    );
    repo.commit();
    repo.write(
        "schemas/events/order.schema.json",
        "{\"type\":\"object\",\"properties\":{}}\n",
    );
    repo.commit();
    let snapshot = repo.assess();
    assert!(
        snapshot
            .evidence
            .iter()
            .any(|e| e.source == "native:contract" && e.metric == "event_contract_changed"),
        "evidence: {:?}, gaps: {:?}",
        snapshot.evidence,
        snapshot.coverage.gaps
    );
}

#[test]
fn renamed_python_public_function_has_removal_evidence() {
    let repo = Repo::new();
    repo.write("api.py", "def publish(value):\n    return value\n");
    repo.commit();
    repo.write("api.py", "def deliver(value):\n    return value\n");
    repo.commit();
    assert!(repo
        .assess()
        .evidence
        .iter()
        .any(|e| e.source == "native:contract"
            && e.metric == "export_removed"
            && e.after.as_deref() == Some("publish")));
}

#[test]
fn invalid_event_schema_is_an_explicit_parse_gap() {
    let repo = Repo::new();
    repo.write("events/order.schema.json", "{\"type\":\"object\"}\n");
    repo.commit();
    repo.write("events/order.schema.json", "{\"type\":\n");
    repo.commit();
    let snapshot = repo.assess();
    assert!(snapshot
        .coverage
        .gaps
        .iter()
        .any(|gap| gap.path == "events/order.schema.json"
            && gap.reason == prisk_engine::snapshot::CoverageGapReason::ParseFailure));
    assert!(!snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:contract"));
}

#[test]
fn schema_whitespace_change_is_not_a_contract_change() {
    let repo = Repo::new();
    repo.write("schemas/customer.schema.json", "{\"type\":\"string\"}\n");
    repo.commit();
    repo.write(
        "schemas/customer.schema.json",
        "{ \"type\" : \"string\" }\n",
    );
    repo.commit();
    assert!(!repo
        .assess()
        .evidence
        .iter()
        .any(|e| e.source == "native:contract"));
}

#[test]
fn critical_paths_use_base_policy_even_if_candidate_removes_it() {
    let repo = Repo::new();
    repo.write(
        ".prisk-policy.json",
        "{\"critical_paths\":[\"docs/critical/\"]}\n",
    );
    repo.write("docs/critical/api.md", "before\n");
    repo.commit();
    repo.write(".prisk-policy.json", "{\"critical_paths\":[]}\n");
    repo.write("docs/critical/api.md", "after\n");
    repo.commit();
    let snapshot = repo.assess();
    assert!(snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:critical-path"
            && e.location
                .as_ref()
                .is_some_and(|l| l.path == "docs/critical/api.md")));
    assert_eq!(snapshot.assessment.risk_severity, Severity::High);
}

#[test]
fn history_hints_are_path_scoped_and_do_not_identify_authors() {
    let repo = Repo::new();
    repo.write("src/hot.rs", "// v0\n");
    repo.commit();
    for version in 1..=4 {
        repo.write("src/hot.rs", &format!("// v{version}\n"));
        repo.commit();
    }
    repo.write("src/hot.rs", "// newest\n");
    repo.commit();
    let snapshot = repo.assess();
    assert!(snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:history"
            && e.metric == "prior_path_changes"
            && e.location.as_ref().is_some_and(|l| l.path == "src/hot.rs")));
    assert!(!format!("{snapshot:?}").contains("test@example.invalid"));
}

#[test]
fn candidate_only_policy_cannot_raise_or_hide_criticality() {
    let repo = Repo::new();
    repo.write("docs/normal.md", "before\n");
    repo.commit();
    repo.write(
        ".prisk-policy.json",
        "{\"critical_paths\":[\"docs/normal.md\"]}\n",
    );
    repo.write("docs/normal.md", "after\n");
    repo.commit();
    let snapshot = repo.assess();
    assert!(!snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:critical-path"));
    assert!(snapshot
        .coverage
        .gaps
        .iter()
        .any(|g| g.path == ".prisk-policy.json"));
    assert!(snapshot.coverage.gaps.iter().any(|g| g.path == "(history)"));
}

#[test]
fn malformed_base_policy_is_a_gap_not_an_empty_policy() {
    let repo = Repo::new();
    repo.write(".prisk-policy.json", "{bad json\n");
    repo.commit();
    repo.write("docs/normal.md", "new\n");
    repo.commit();
    let snapshot = repo.assess();
    assert!(snapshot
        .coverage
        .gaps
        .iter()
        .any(|g| g.path == ".prisk-policy.json"
            && g.detail.as_deref().is_some_and(|s| s.contains("invalid"))));
    assert!(snapshot
        .coverage
        .gaps
        .iter()
        .any(|g| g.path == ".prisk-policy.json" && g.reason == CoverageGapReason::ParseFailure));
}

#[test]
fn staged_comparison_does_not_consider_local_head_protected() {
    let repo = Repo::new();
    repo.write(
        ".prisk-policy.json",
        "{\"critical_paths\":[\"docs/critical/\"]}\n",
    );
    repo.write("docs/critical/api.md", "before\n");
    repo.commit();
    repo.write("docs/critical/api.md", "after\n");
    repo.git(&["add", "docs/critical/api.md"]);
    let snapshot = assess_repository(&repo.0, &ComparisonRequest::Staged, &[], None)
        .expect("staged assessment")
        .snapshot;
    assert!(!snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:critical-path"));
    assert!(snapshot
        .coverage
        .gaps
        .iter()
        .any(|g| g.path == ".prisk-policy.json"));
}

#[test]
fn shallow_clone_history_is_an_explicit_gap() {
    let source = Repo::new();
    source.write("src/hot.rs", "// v0\n");
    source.commit();
    source.write("src/hot.rs", "// v1\n");
    source.commit();
    let clone_path = source.0.with_extension("shallow");
    let result = Command::new("git")
        .args([
            "clone",
            "--quiet",
            "--depth",
            "1",
            &format!("file://{}", source.0.display()),
            &clone_path.to_string_lossy(),
        ])
        .output()
        .expect("clone locally");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let clone = Repo(clone_path);
    clone.git(&["config", "user.name", "prisk-tests"]);
    clone.git(&["config", "user.email", "test@example.invalid"]);
    clone.git(&["config", "commit.gpgsign", "false"]);
    clone.write("src/hot.rs", "// v2\n");
    clone.commit();
    let snapshot = clone.assess();
    assert!(snapshot.coverage.gaps.iter().any(
        |g| g.path == "(history)" && g.detail.as_deref().is_some_and(|s| s.contains("shallow"))
    ));
    assert!(!snapshot
        .evidence
        .iter()
        .any(|e| e.source == "native:history"));
}

#[test]
fn renamed_file_uses_its_previous_path_for_churn_context() {
    let repo = Repo::new();
    repo.write("src/old.rs", "// v0\n");
    repo.commit();
    for version in 1..=4 {
        repo.write("src/old.rs", &format!("// v{version}\n"));
        repo.commit();
    }
    repo.git(&["mv", "src/old.rs", "src/new.rs"]);
    repo.commit();
    let snapshot = repo.assess();
    assert!(snapshot
        .evidence
        .iter()
        .any(|e| e.metric == "prior_path_changes"
            && e.after.as_deref() == Some("4")
            && e.location.as_ref().is_some_and(|l| l.path == "src/new.rs")));
}

#[test]
fn bounded_history_reports_truncation_instead_of_implying_full_coverage() {
    let repo = Repo::new();
    repo.write("src/hot.rs", "// v0\n");
    repo.commit();
    for version in 1..=66 {
        repo.write("src/hot.rs", &format!("// v{version}\n"));
        repo.commit();
    }
    repo.write("src/hot.rs", "// candidate\n");
    repo.commit();
    let snapshot = repo.assess();
    assert!(snapshot
        .coverage
        .gaps
        .iter()
        .any(|g| g.path == "(history)" && g.detail.as_deref().is_some_and(|s| s.contains("64"))));
    assert!(snapshot
        .evidence
        .iter()
        .any(|e| e.metric == "prior_path_changes" && e.after.as_deref() == Some("64")));
}
