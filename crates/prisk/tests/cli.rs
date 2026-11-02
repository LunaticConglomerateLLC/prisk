//! End-to-end CLI tests against the compiled binary.
//!
//! Fixtures are built with the system `git` CLI, the same approach used
//! throughout the engine's own tests, so the CLI is tested against
//! repositories an unmodified `git` produced rather than against assumptions
//! about what `git2` would report.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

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
            "prisk-cli-test-{}-{unique}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp repo dir");
        run(&path, &["init", "-q", "-b", "main"]);
        run(&path, &["config", "user.email", "test@example.invalid"]);
        run(&path, &["config", "user.name", "prisk-cli-tests"]);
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

fn prisk(repo: &TempRepo, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_prisk"))
        .arg("assess")
        .arg("--repo")
        .arg(&repo.path)
        .args(args)
        .output()
        .expect("run prisk binary")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn assess_explicit_refs_in_text_format() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");
    repo.write("Cargo.toml", "[package]\nname = \"x\"\n");
    repo.commit("add dependency manifest");

    let output = prisk(&repo, &["--base", "HEAD~1", "--head", "HEAD"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("HEAD~1 -> HEAD (merge-base)"), "{text}");
    assert!(text.contains("High risk"), "{text}");
    assert!(text.contains("Review load"), "{text}");
}

#[test]
fn assess_explicit_refs_in_json_format_is_valid_and_schema_shaped() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");
    repo.write("README.md", "v2\n");
    repo.commit("edit");

    let output = prisk(
        &repo,
        &["--base", "HEAD~1", "--head", "HEAD", "--format", "json"],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(
        value["schema_version"],
        prisk_engine::snapshot::SCHEMA_VERSION
    );
    assert_eq!(value["comparison"]["mode"], "merge_base");
    assert_eq!(value["comparison"]["base"]["revision"], "HEAD~1");
    assert!(value["assessment"]["risk"]["summary"].is_string());
    // A single changed file is trivially focused — coherence is real now,
    // not a placeholder.
    assert!(value["assessment"]["coherence"]["summary"]
        .as_str()
        .unwrap()
        .starts_with("Focused:"));
}

#[test]
fn assess_staged_mode() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");
    repo.write("staged.txt", "about to be committed\n");
    repo.git(&["add", "staged.txt"]);

    let output = prisk(&repo, &["--staged"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("(staged)"), "{text}");
}

#[test]
fn text_output_caps_priorities_at_three_and_reports_the_remainder() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");
    for i in 0..5 {
        repo.write(
            &format!("migrations/{i:04}_init.sql"),
            "CREATE TABLE t();\n",
        );
    }
    repo.commit("add five migrations");

    let output = prisk(&repo, &["--base", "HEAD~1", "--head", "HEAD"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    let priority_lines = text
        .lines()
        .filter(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit()))
        .count();
    assert_eq!(priority_lines, 3, "{text}");
    assert!(text.contains("and 2 more"), "{text}");
}

#[test]
fn json_output_is_not_bounded_by_max_priorities() {
    // The AC's "at most three priorities" bound is a text-presentation
    // choice, not a data-loss rule: JSON must carry every finding.
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");
    for i in 0..5 {
        repo.write(
            &format!("migrations/{i:04}_init.sql"),
            "CREATE TABLE t();\n",
        );
    }
    repo.commit("add five migrations");

    let output = prisk(
        &repo,
        &["--base", "HEAD~1", "--head", "HEAD", "--format", "json"],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    let evidence = value["evidence"].as_array().expect("evidence array");
    let risk_role_entries = evidence
        .iter()
        .filter(|e| e["metric"] == "risk_role")
        .count();
    assert_eq!(risk_role_entries, 5, "{evidence:#?}");
}

#[test]
fn unresolvable_revision_is_a_clean_error_not_a_panic() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");

    let output = prisk(&repo, &["--base", "does-not-exist"]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("not found"), "{}", stderr(&output));
}

#[test]
fn non_repository_path_is_a_clean_error_not_a_panic() {
    let non_repo = std::env::temp_dir().join(format!(
        "prisk-cli-test-non-repo-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&non_repo).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .arg("assess")
        .arg("--repo")
        .arg(&non_repo)
        .arg("--base")
        .arg("HEAD")
        .output()
        .expect("run prisk binary");

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));

    let _ = fs::remove_dir_all(&non_repo);
}

#[test]
fn mutually_exclusive_flags_are_rejected_before_any_analysis_runs() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");

    let output = prisk(&repo, &["--base", "HEAD", "--staged"]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(2), "clap's own usage-error code");
}

#[test]
fn missing_comparison_argument_is_rejected() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");

    let output = prisk(&repo, &[]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(2));
}
