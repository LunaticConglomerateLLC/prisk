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

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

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

fn prisk_compare(previous: &Path, current: &Path, format: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_prisk"))
        .arg("compare")
        .arg("--previous")
        .arg(previous)
        .arg("--current")
        .arg(current)
        .arg("--format")
        .arg(format)
        .output()
        .expect("run prisk binary")
}

fn write_temp_file(name: &str, contents: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "prisk-cli-test-snapshot-{}-{unique}-{name}",
        std::process::id()
    ));
    fs::write(&path, contents).expect("write snapshot fixture file");
    path
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[cfg(unix)]
fn prisk_with_mock_gh(
    repo: &TempRepo,
    body: &str,
    fail: bool,
    candidate_bin: bool,
) -> (Output, String) {
    let mock_dir = std::env::temp_dir().join(format!(
        "prisk-gh-mock-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    fs::create_dir(&mock_dir).expect("create mock gh directory");
    let stub = mock_dir.join("gh");
    fs::write(&stub, "#!/bin/sh\nprintf '%s' \"$*\" > \"$PRISK_TEST_GH_ARGS\"\nprintf '%s' \"$PATH\" > \"$PRISK_TEST_GH_PATH\"\nprintf '%s' \"$PRISK_TEST_GH_BODY\"\nexit \"$PRISK_TEST_GH_EXIT\"\n").expect("write mock gh");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o700)).expect("make stub executable");
    let args_file = mock_dir.join("args");
    let path = if candidate_bin {
        format!(
            "{}:{}:{}",
            repo.path.display(),
            mock_dir.display(),
            std::env::var("PATH").expect("PATH")
        )
    } else {
        format!(
            "{}:{}",
            mock_dir.display(),
            std::env::var("PATH").expect("PATH")
        )
    };
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .arg("assess")
        .arg("--repo")
        .arg(&repo.path)
        .args([
            "--base",
            "HEAD~1",
            "--head",
            "HEAD",
            "--format",
            "json",
            "--github-repo",
            "org/example",
            "--github-base-branch",
            "main",
        ])
        .env("PATH", path)
        .env("PRISK_TEST_GH_ARGS", &args_file)
        .env("PRISK_TEST_GH_PATH", repo.path.join("gh_path"))
        .env("PRISK_TEST_GH_BODY", body)
        .env("PRISK_TEST_GH_EXIT", if fail { "1" } else { "0" })
        .env("PRISK_TEST_CANDIDATE_RAN", repo.path.join("marker"))
        .output()
        .expect("run prisk binary");
    let args = fs::read_to_string(&args_file).unwrap_or_default();
    fs::remove_dir_all(&mock_dir).expect("clean mock gh directory");
    (output, args)
}

#[cfg(unix)]
#[test]
fn protected_base_policy_is_used_when_github_attests_the_exact_base_sha() {
    let repo = TempRepo::new();
    repo.write(".prisk-policy.json", r#"{"critical_paths":["src/auth/"]}"#);
    repo.write("src/auth/login.py", "def login():\n    return 1\n");
    repo.commit("base policy");
    let sha = String::from_utf8(
        Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&repo.path)
            .output()
            .expect("git rev-parse")
            .stdout,
    )
    .expect("sha is utf8");
    repo.write("src/auth/login.py", "def login():\n    return 2\n");
    repo.commit("edit auth");

    let body = format!(
        r#"{{"protected":true,"commit":{{"sha":"{}"}}}}"#,
        sha.trim()
    );
    let (output, args) = prisk_with_mock_gh(&repo, &body, false, false);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(args.contains("repos/org/example/branches/main"), "{args}");
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("snapshot");
    assert!(
        value["evidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .any(|e| e["metric"] == "critical_path_changed"),
        "{value:#?}"
    );
}

#[cfg(unix)]
#[test]
fn github_branch_mismatch_unprotected_or_api_error_cannot_attest_policy() {
    let repo = TempRepo::new();
    repo.write(".prisk-policy.json", r#"{"critical_paths":["src/auth/"]}"#);
    repo.write("src/auth/login.py", "def login():\n    return 1\n");
    repo.commit("base");
    let sha = String::from_utf8(
        Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&repo.path)
            .output()
            .expect("git rev-parse")
            .stdout,
    )
    .expect("sha");
    repo.write("src/auth/login.py", "def login():\n    return 2\n");
    repo.commit("head");
    let unprotected = format!(
        r#"{{"protected":false,"commit":{{"sha":"{}"}}}}"#,
        sha.trim()
    );
    for (body, fail) in [
        (
            r#"{"protected":true,"commit":{"sha":"ffffffffffffffffffffffffffffffffffffffff"}}"#,
            false,
        ),
        (unprotected.as_str(), false),
        ("", true),
        ("not-json", false),
    ] {
        let (output, _) = prisk_with_mock_gh(&repo, body, fail, false);
        assert!(output.status.success(), "{}", stderr(&output));
        let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("snapshot");
        assert!(!value["evidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .any(|e| e["metric"] == "critical_path_changed"));
        assert!(
            value["coverage"]["gaps"]
                .as_array()
                .expect("gaps")
                .iter()
                .any(|gap| gap["path"] == ".prisk-policy.json"),
            "{value:#?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn candidate_supplied_gh_on_path_is_never_executed() {
    let repo = TempRepo::new();
    repo.write(".prisk-policy.json", r#"{"critical_paths":["src/auth/"]}"#);
    repo.write("src/auth/login.py", "def login():\n    return 1\n");
    repo.commit("base");
    let sha = String::from_utf8(
        Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&repo.path)
            .output()
            .expect("git rev-parse")
            .stdout,
    )
    .expect("sha");
    repo.write("src/auth/login.py", "def login():\n    return 2\n");
    let candidate = repo.path.join("gh");
    fs::write(
        &candidate,
        "#!/bin/sh\ntouch \"$PRISK_TEST_CANDIDATE_RAN\"\nexit 1\n",
    )
    .expect("write candidate binary fixture");
    fs::set_permissions(&candidate, fs::Permissions::from_mode(0o700))
        .expect("make fixture executable");
    repo.commit("candidate changes");
    let marker = repo.path.join("marker");
    // The test fixture is never deliberately executed. The marker detects a
    // regression without running any code supplied by the analyzed revision.
    let body = format!(
        r#"{{"protected":true,"commit":{{"sha":"{}"}}}}"#,
        sha.trim()
    );
    let (output, args) = prisk_with_mock_gh(&repo, &body, false, true);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(args.contains("repos/org/example/branches/main"), "{args}");
    assert!(!marker.exists(), "untrusted candidate executable ran");
    let child_path = fs::read_to_string(repo.path.join("gh_path")).expect("gh was called");
    assert!(
        !child_path
            .split(':')
            .any(|part| part == repo.path.to_string_lossy()),
        "candidate directory leaked into gh's PATH: {child_path}"
    );
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("snapshot");
    assert!(
        value["evidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .any(|e| e["metric"] == "critical_path_changed"),
        "{value:#?}"
    );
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
fn optional_sarif_report_defaults_to_sarif_and_missing_reports_are_gaps() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { println!(\"updated\"); }\n");
    repo.commit("head");
    let report = write_temp_file(
        "results.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"example"}},"results":[{"ruleId":"RULE-1","level":"warning","message":{"text":"example"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/api.rs"},"region":{"startLine":1}}}]}]}]}"#,
    );

    let result = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--head", "HEAD", "--report"])
        .arg(&report)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(result.status.success(), "{}", stderr(&result));
    let snapshot: serde_json::Value = serde_json::from_slice(&result.stdout).expect("snapshot");
    assert_eq!(snapshot["schema_version"], "0.4.0");
    assert_eq!(snapshot["reports"][0]["format"], "sarif");
    let report_id = snapshot["reports"][0]["id"].as_str().expect("report ID");
    assert!(
        snapshot["evidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .any(|entry| {
                entry["source"] == format!("external:{report_id}")
                    && entry["trust"] == "external"
                    && entry["location"]["path"] == "src/api.rs"
            }),
        "{snapshot:#?}"
    );

    let _ = fs::remove_file(report);
    let missing = prisk(
        &repo,
        &[
            "--base",
            "HEAD~1",
            "--report",
            "/nonexistent/prisk-report.sarif",
            "--format",
            "json",
        ],
    );
    assert!(missing.status.success(), "{}", stderr(&missing));
    let snapshot: serde_json::Value = serde_json::from_slice(&missing.stdout).expect("snapshot");
    assert!(snapshot["report_gaps"]
        .as_array()
        .expect("gaps")
        .iter()
        .any(|gap| gap["reason"] == "unreadable"));
    assert!(!snapshot["evidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .any(|entry| entry["trust"] == "external"));
}

#[test]
fn excess_report_arguments_produce_one_bounded_coverage_gap() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let report = write_temp_file(
        "bounded.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"example"}},"results":[{"ruleId":"R1","message":{"text":"example"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/api.rs"},"region":{"startLine":1}}}]}]}]}"#,
    );
    let mut command = Command::new(env!("CARGO_BIN_EXE_prisk"));
    command
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--format", "json"]);
    for _ in 0..64 {
        command.arg("--report").arg(&report);
    }
    let output = command.output().expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(snapshot["reports"].as_array().expect("reports").len(), 8);
    assert_eq!(
        snapshot["report_gaps"]
            .as_array()
            .expect("gaps")
            .iter()
            .filter(|gap| gap["reason"] == "bound_exceeded")
            .count(),
        1,
        "{snapshot:#?}"
    );
    fs::remove_file(report).expect("remove fixture");
}

#[test]
fn sarif_paths_from_renamed_or_deleted_files_remain_traceable() {
    let repo = TempRepo::new();
    repo.write("src/old.rs", "pub fn old() {}\n");
    repo.write("src/removed.rs", "pub fn removed() {}\n");
    repo.commit("base");
    repo.git(&["mv", "src/old.rs", "src/new.rs"]);
    repo.git(&["rm", "src/removed.rs"]);
    repo.commit("rename and remove");
    let report = write_temp_file(
        "historical.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"example"}},"results":[{"ruleId":"CHECK-1","message":{"text":"example"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/old.rs"}}}]},{"ruleId":"CHECK-2","message":{"text":"example"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/removed.rs"}}}]}]}]}"#,
    );
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&report)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    let evidence = snapshot["evidence"].as_array().expect("evidence");
    assert!(
        evidence
            .iter()
            .any(|entry| entry["metric"] == "sarif:7:example:CHECK-1"
                && entry["location"]["path"] == "src/new.rs"),
        "{snapshot:#?}"
    );
    assert!(
        evidence
            .iter()
            .any(|entry| entry["metric"] == "sarif:7:example:CHECK-2"
                && entry["location"]["path"] == "src/removed.rs"),
        "{snapshot:#?}"
    );
    fs::remove_file(report).expect("remove fixture");
}

#[test]
fn malformed_external_line_numbers_become_gaps_not_known_locations() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let sarif = write_temp_file(
        "invalid-region.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"example"}},"results":[{"ruleId":"CHECK-1","message":{"text":"example"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/api.rs"},"region":{"startLine":0}}}]}]}]}"#,
    );
    let junit = write_temp_file("invalid-line.xml", "<testsuite><testcase name=\"case\" file=\"src/api.rs\" line=\"not-a-number\"/></testsuite>");
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&sarif)
        .arg("--junit")
        .arg(&junit)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    let junit_id = snapshot["reports"]
        .as_array()
        .expect("reports")
        .iter()
        .find(|report| report["format"] == "junit")
        .and_then(|report| report["id"].as_str())
        .expect("junit ID");
    assert!(
        snapshot["report_gaps"]
            .as_array()
            .expect("gaps")
            .iter()
            .any(|gap| gap["report_id"] == junit_id && gap["reason"] == "parse_failure"),
        "{snapshot:#?}"
    );
    assert!(
        snapshot["evidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .filter(|entry| entry["trust"] == "external")
            .all(|entry| entry["location"]["line"].is_null()),
        "{snapshot:#?}"
    );
    fs::remove_file(sarif).expect("remove fixture");
    fs::remove_file(junit).expect("remove fixture");
}

#[test]
fn oversized_report_is_explicitly_skipped_without_affecting_native_assessment() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let report = write_temp_file("oversized.sarif", "");
    fs::write(&report, vec![b'X'; 5 * 1024 * 1024 + 1]).expect("write oversized report");
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&report)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(snapshot["reports"].as_array().expect("reports").len(), 0);
    assert_eq!(snapshot["report_gaps"][0]["reason"], "size_exceeded");
    assert_eq!(snapshot["coverage"]["analyzed_files"], 1);
    fs::remove_file(report).expect("remove fixture");
}

#[cfg(unix)]
#[test]
fn symlinked_report_and_relative_traversal_are_rejected() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let outside = write_temp_file("external.sarif", r#"{"version":"2.1.0","runs":[]}"#);
    let link = repo.path.join("results.sarif");
    std::os::unix::fs::symlink(&outside, &link).expect("create report symlink");
    let output = prisk(
        &repo,
        &[
            "--base",
            "HEAD~1",
            "--report",
            "results.sarif",
            "--report",
            "../outside.sarif",
            "--format",
            "json",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(snapshot["reports"].as_array().expect("reports").len(), 0);
    assert_eq!(
        snapshot["report_gaps"]
            .as_array()
            .expect("gaps")
            .iter()
            .filter(|gap| gap["reason"] == "invalid_path")
            .count(),
        2
    );
    fs::remove_file(outside).expect("remove fixture");
}

#[test]
fn optional_lcov_and_junit_reports_are_imported_as_untrusted_evidence() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { println!(\"updated\"); }\n");
    repo.commit("head");
    let lcov = write_temp_file(
        "results.info",
        "TN:\nSF:src/api.rs\nDA:1,0\nDA:2,3\nend_of_record\n",
    );
    let junit = write_temp_file(
        "results.xml",
        r#"<?xml version="1.0"?><testsuites><testsuite tests="2"><testcase name="failed" file="src/api.rs" line="1"><failure message="regression"/></testcase><testcase name="passed" file="src/api.rs" line="2"/></testsuite></testsuites>"#,
    );
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--lcov"])
        .arg(&lcov)
        .arg("--junit")
        .arg(&junit)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(snapshot["reports"].as_array().expect("reports").len(), 2);
    assert!(
        snapshot["evidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .any(|entry| {
                entry["trust"] == "external"
                    && entry["metric"] == "lcov:uncovered_line"
                    && entry["location"]["path"] == "src/api.rs"
                    && entry["location"]["line"] == 1
            }),
        "{snapshot:#?}"
    );
    assert!(
        snapshot["evidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .any(|entry| {
                entry["trust"] == "external"
                    && entry["metric"]
                        .as_str()
                        .is_some_and(|metric| metric.starts_with("junit:failure:"))
                    && entry["location"]["path"] == "src/api.rs"
            }),
        "{snapshot:#?}"
    );
    assert!(
        !snapshot["report_gaps"]
            .as_array()
            .expect("gaps")
            .iter()
            .any(|gap| gap["reason"] == "unsupported"),
        "{snapshot:#?}"
    );
    fs::remove_file(lcov).expect("remove lcov fixture");
    fs::remove_file(junit).expect("remove junit fixture");
}

#[test]
fn missing_external_inputs_remain_unknown_in_text_output() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let output = prisk(&repo, &["--base", "HEAD~1"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("External reports: not provided (status unknown)"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn sarif_schema_invalid_result_and_unsafe_paths_are_explicit_gaps() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let results = serde_json::json!({
        "version":"2.1.0",
        "runs":[{"tool":{"driver":{"name":"example"}},"results":[
            {"ruleId":"SAFE","message":{"text":"$(touch /do-not-create)"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/api.rs"}}}]},
            {"ruleId":"MISSING_MESSAGE","locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/api.rs"}}}]},
            {"ruleId":"TRAVERSAL","message":{"text":"danger"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"../src/api.rs"}}}]},
            {"ruleId":"ENCODED","message":{"text":"danger"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/%2e%2e/api.rs"}}}]},
            {"ruleId":"ABSOLUTE","message":{"text":"danger"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"/etc/passwd"}}}]},
            {"ruleId":"UNLOCATED","message":{"text":"no file"}}
        ]}]
    });
    let report = write_temp_file("mixed.sarif", &results.to_string());
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&report)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    let evidence: Vec<_> = snapshot["evidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .filter(|item| item["trust"] == "external")
        .collect();
    assert_eq!(evidence.len(), 2, "{snapshot:#?}");
    assert!(evidence.iter().any(|entry| entry["location"].is_null()));
    assert!(evidence
        .iter()
        .any(|entry| entry["location"]["path"] == "src/api.rs"));
    assert!(
        !snapshot.to_string().contains("do-not-create"),
        "report-controlled message must never be reflected"
    );
    let gaps = snapshot["report_gaps"].as_array().expect("gaps");
    assert!(
        gaps.iter().any(|gap| gap["reason"] == "parse_failure"),
        "{gaps:#?}"
    );
    assert!(
        gaps.iter().any(|gap| gap["reason"] == "invalid_path"),
        "{gaps:#?}"
    );
    fs::remove_file(report).expect("remove sarif fixture");
}

#[test]
fn oversized_json_structure_is_a_gap_without_any_external_evidence() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let report = write_temp_file("million.sarif", &format!(
        "{{\"version\":\"2.1.0\",\"runs\":[{{\"tool\":{{\"driver\":{{\"name\":\"x\"}}}},\"results\":[{}null]}}]}}",
        "null,".repeat(999_999)
    ));
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&report)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert!(
        snapshot["report_gaps"]
            .as_array()
            .expect("gaps")
            .iter()
            .any(|gap| gap["reason"] == "bound_exceeded"),
        "{snapshot:#?}"
    );
    assert!(!snapshot["evidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .any(|entry| entry["trust"] == "external"));
    fs::remove_file(report).expect("remove oversized fixture");
}

#[test]
fn junit_dtd_and_deep_xml_are_rejected_without_external_evidence() {
    let repo = TempRepo::new();
    repo.write("README.md", "before\n");
    repo.commit("base");
    repo.write("README.md", "after\n");
    repo.commit("head");
    let malicious = r#"<!DOCTYPE testsuite [<!ENTITY leaked SYSTEM "file:///etc/passwd">]><testsuite><testcase name="&leaked;"/></testsuite>"#;
    let too_deep = format!("{}{}", "<testsuite>".repeat(21), "</testsuite>".repeat(21));
    for (name, body, reason) in [
        ("entity.xml", malicious, "parse_failure"),
        ("deep.xml", too_deep.as_str(), "bound_exceeded"),
    ] {
        let report = write_temp_file(name, body);
        let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
            .args(["assess", "--repo"])
            .arg(&repo.path)
            .args(["--base", "HEAD~1", "--junit"])
            .arg(&report)
            .args(["--format", "json"])
            .output()
            .expect("run prisk binary");
        assert!(output.status.success(), "{}", stderr(&output));
        let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
        assert!(
            snapshot["report_gaps"]
                .as_array()
                .expect("gaps")
                .iter()
                .any(|gap| gap["reason"] == reason),
            "{snapshot:#?}"
        );
        assert!(!snapshot["evidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .any(|entry| entry["trust"] == "external"));
        fs::remove_file(report).expect("remove XML fixture");
    }
}

#[test]
fn malformed_lcov_record_preserves_valid_lines_but_reports_gap() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let report = write_temp_file(
        "mixed.info",
        "SF:src/api.rs\nDA:garbage,0\nDA:1,0\nend_of_record\n",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--lcov"])
        .arg(&report)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(
        snapshot["reports"][0]["accepted_records"], 1,
        "{snapshot:#?}"
    );
    assert!(snapshot["report_gaps"]
        .as_array()
        .expect("gaps")
        .iter()
        .any(|gap| gap["reason"] == "parse_failure"));
    fs::remove_file(report).expect("remove lcov fixture");
}

#[test]
fn empty_supplied_reports_do_not_claim_successful_coverage() {
    let repo = TempRepo::new();
    repo.write("README.md", "before\n");
    repo.commit("base");
    repo.write("README.md", "after\n");
    repo.commit("head");
    let empty_sarif = write_temp_file(
        "empty.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"example"}},"results":[]}]}"#,
    );
    let empty_junit = write_temp_file("empty.xml", "<testsuites/>");
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&empty_sarif)
        .arg("--junit")
        .arg(&empty_junit)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(snapshot["reports"].as_array().expect("reports").len(), 2);
    assert!(snapshot["reports"]
        .as_array()
        .expect("reports")
        .iter()
        .all(|report| report["accepted_records"] == 0));
    assert_eq!(
        snapshot["report_gaps"].as_array().expect("gaps").len(),
        2,
        "{snapshot:#?}"
    );
    fs::remove_file(empty_sarif).expect("remove sarif");
    fs::remove_file(empty_junit).expect("remove junit");
}

#[test]
fn lcov_lines_outside_source_record_are_explicit_gaps() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let report = write_temp_file(
        "bad-context.info",
        "DA:1,0\nSF:src/api.rs\nDA:1,0\nend_of_record\n",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--lcov"])
        .arg(&report)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(snapshot["reports"][0]["accepted_records"], 1);
    assert!(
        snapshot["report_gaps"]
            .as_array()
            .expect("gaps")
            .iter()
            .any(|gap| gap["reason"] == "parse_failure"),
        "{snapshot:#?}"
    );
    fs::remove_file(report).expect("remove fixture");
}

#[test]
fn junit_testcase_under_unsupported_wrapper_is_not_accepted() {
    let repo = TempRepo::new();
    repo.write("src/api.rs", "pub fn api() {}\n");
    repo.commit("base");
    repo.write("src/api.rs", "pub fn api() { /* changed */ }\n");
    repo.commit("head");
    let report = write_temp_file(
        "nested.xml",
        "<testsuites><custom><testsuite><testcase name=\"forged\" file=\"src/api.rs\" line=\"1\"><failure/></testcase></testsuite></custom></testsuites>",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--junit"])
        .arg(&report)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(
        snapshot["reports"][0]["accepted_records"], 0,
        "{snapshot:#?}"
    );
    assert!(snapshot["report_gaps"]
        .as_array()
        .expect("gaps")
        .iter()
        .any(|gap| gap["reason"] == "unsupported"));
    fs::remove_file(report).expect("remove fixture");
}

#[test]
// Keep the full multi-source, duplicate, ordering and presentation checks in
// one end-to-end fixture so they assert the same assessment snapshot.
#[allow(clippy::too_many_lines)]
fn independent_sarif_sources_correlate_without_score_inflation() {
    let repo = TempRepo::new();
    repo.write("src/api.py", "def api():\n    return 1\n");
    repo.commit("base");
    repo.write("src/api.py", "def api():\n    return 2\n");
    repo.commit("head");
    let finding = r#"{"ruleId":"R1","level":"error","message":{"text":"inspect"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/api.py"},"region":{"startLine":2}}}]}"#;
    let a = write_temp_file(
        "first.sarif",
        &format!(
            r#"{{"version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"scanner"}}}},"results":[{finding},{finding}]}}]}}"#
        ),
    );
    let b = write_temp_file(
        "second.sarif",
        &format!(
            r#"{{"version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"scanner"}}}},"results":[{finding},{{"ruleId":"R2","message":{{"text":"different"}},"locations":[{{"physicalLocation":{{"artifactLocation":{{"uri":"src/api.py"}},"region":{{"startLine":2}}}}}}]}}]}}]}}"#
        ),
    );
    let baseline = prisk(&repo, &["--base", "HEAD~1", "--format", "json"]);
    let baseline: serde_json::Value = serde_json::from_slice(&baseline.stdout).expect("baseline");
    let first = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&a)
        .arg("--report")
        .arg(&b)
        .args(["--format", "json"])
        .output()
        .expect("assess reports");
    assert!(first.status.success(), "{}", stderr(&first));
    let snapshot: serde_json::Value = serde_json::from_slice(&first.stdout).expect("snapshot");
    assert_eq!(
        snapshot["assessment"], baseline["assessment"],
        "external reports cannot change native dimensions"
    );
    let groups = snapshot["correlation_groups"].as_array().expect("groups");
    assert_eq!(groups.len(), 2, "{snapshot:#?}");
    let same = groups
        .iter()
        .find(|group| group["identity"] == "sarif:7:scanner:R1")
        .expect("R1 group");
    let indices = same["evidence_indices"].as_array().expect("indices");
    assert_eq!(
        indices.len(),
        2,
        "same-source duplicate should contribute once"
    );
    let evidence = snapshot["evidence"].as_array().expect("evidence");
    let sources: std::collections::BTreeSet<_> = indices
        .iter()
        .map(|idx| {
            evidence[usize::try_from(idx.as_u64().unwrap()).unwrap()]["source"]
                .as_str()
                .unwrap()
        })
        .collect();
    assert_eq!(
        sources.len(),
        2,
        "each index refers to a distinct report source"
    );
    assert_eq!(
        evidence
            .iter()
            .filter(|e| e["metric"] == "sarif:7:scanner:R1")
            .count(),
        3,
        "keep raw duplicates"
    );
    let reversed = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&b)
        .arg("--report")
        .arg(&a)
        .args(["--format", "json"])
        .output()
        .expect("assess reordered reports");
    let reversed: serde_json::Value = serde_json::from_slice(&reversed.stdout).expect("snapshot");
    assert_eq!(groups, reversed["correlation_groups"].as_array().unwrap());
    let text = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&a)
        .arg("--report")
        .arg(&b)
        .output()
        .expect("assess text");
    assert!(
        stdout(&text).contains("external sources: sarif:"),
        "{}",
        stdout(&text)
    );
    assert_eq!(
        stdout(&text).matches("src/api.py —").count(),
        1,
        "{}",
        stdout(&text)
    );
    fs::remove_file(a).expect("remove fixture");
    fs::remove_file(b).expect("remove fixture");
}

#[test]
fn identical_rule_ids_from_different_scanners_are_not_assumed_equivalent() {
    let repo = TempRepo::new();
    repo.write("docs/guide.md", "before\n");
    repo.commit("base");
    repo.write("docs/guide.md", "after\n");
    repo.commit("head");
    let first = write_temp_file(
        "scanner-one.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"scanner-one"}},"results":[{"ruleId":"R1","level":"warning","message":{"text":"first"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"docs/guide.md"},"region":{"startLine":1}}}]}]}]}"#,
    );
    let second = write_temp_file(
        "scanner-two.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"scanner-two"}},"results":[{"ruleId":"R1","level":"warning","message":{"text":"second"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"docs/guide.md"},"region":{"startLine":1}}}]}]}]}"#,
    );
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&first)
        .arg("--report")
        .arg(&second)
        .args(["--format", "json"])
        .output()
        .expect("run prisk binary");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    let groups = snapshot["correlation_groups"].as_array().expect("groups");
    assert_eq!(groups.len(), 2, "{snapshot:#?}");
    assert!(groups.iter().all(|group| group["evidence_indices"]
        .as_array()
        .expect("sources")
        .len()
        == 1));
    fs::remove_file(first).expect("remove first report");
    fs::remove_file(second).expect("remove second report");
}

#[test]
fn sarif_result_kind_controls_concern_independently_of_level() {
    let repo = TempRepo::new();
    repo.write("docs/guide.md", "Before\n");
    repo.commit("base");
    repo.write("docs/guide.md", "After\n");
    repo.commit("head");
    let passing = write_temp_file(
        "passing.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"scanner"}},"results":[{"ruleId":"PASS","kind":"pass","message":{"text":"resolved"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"docs/guide.md"},"region":{"startLine":1}}}]},{"ruleId":"INFO","kind":"informational","level":"error","message":{"text":"information"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"docs/guide.md"},"region":{"startLine":2}}}]}]}]}"#,
    );
    let failing = write_temp_file(
        "failing.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"scanner"}},"results":[{"ruleId":"FAIL","kind":"fail","level":"none","message":{"text":"still failed"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"docs/guide.md"},"region":{"startLine":3}}}]}]}]}"#,
    );
    let baseline = prisk(&repo, &["--base", "HEAD~1", "--format", "json"]);
    let baseline: serde_json::Value = serde_json::from_slice(&baseline.stdout).expect("baseline");
    let assess = |report: &Path, format: &str| {
        Command::new(env!("CARGO_BIN_EXE_prisk"))
            .args(["assess", "--repo"])
            .arg(&repo.path)
            .args(["--base", "HEAD~1", "--report"])
            .arg(report)
            .args(["--format", format])
            .output()
            .expect("run prisk binary")
    };

    let passing_json = assess(&passing, "json");
    assert!(passing_json.status.success(), "{}", stderr(&passing_json));
    let pass_snapshot: serde_json::Value =
        serde_json::from_slice(&passing_json.stdout).expect("passing snapshot");
    assert_eq!(pass_snapshot["assessment"], baseline["assessment"]);
    assert_eq!(pass_snapshot["reports"][0]["accepted_records"], 2);
    assert!(pass_snapshot["report_gaps"]
        .as_array()
        .expect("gaps")
        .is_empty());
    assert!(pass_snapshot["evidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .any(|e| e["metric"] == "sarif:7:scanner:PASS" && e["after"] == "pass:warning"));
    let passing_text = assess(&passing, "text");
    assert!(
        !stdout(&passing_text).contains("unverified external report finding"),
        "{}",
        stdout(&passing_text)
    );

    let failing_json = assess(&failing, "json");
    assert!(failing_json.status.success(), "{}", stderr(&failing_json));
    let fail_snapshot: serde_json::Value =
        serde_json::from_slice(&failing_json.stdout).expect("failing snapshot");
    assert_eq!(fail_snapshot["assessment"], baseline["assessment"]);
    assert!(fail_snapshot["evidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .any(|e| e["metric"] == "sarif:7:scanner:FAIL" && e["after"] == "fail:none"));
    let failing_text = assess(&failing, "text");
    assert!(
        stdout(&failing_text).contains("unverified external report finding"),
        "{}",
        stdout(&failing_text)
    );
    fs::remove_file(passing).expect("remove passing fixture");
    fs::remove_file(failing).expect("remove failing fixture");
}

#[test]
fn invalid_reports_leave_valid_source_evidence_and_explicit_gaps() {
    let repo = TempRepo::new();
    repo.write("docs/guide.md", "Before\n");
    repo.commit("base");
    repo.write("docs/guide.md", "After\n");
    repo.commit("head");
    let valid = write_temp_file(
        "valid.sarif",
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"scanner"}},"results":[{"ruleId":"R1","message":{"text":"inspect"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"docs/guide.md"},"region":{"startLine":1}}}]}]}]}"#,
    );
    let malformed = write_temp_file("malformed.sarif", "{");
    let missing = repo.path.join("absent.sarif");
    let baseline = prisk(&repo, &["--base", "HEAD~1", "--format", "json"]);
    let baseline: serde_json::Value = serde_json::from_slice(&baseline.stdout).expect("baseline");
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--report"])
        .arg(&malformed)
        .arg("--report")
        .arg(&valid)
        .arg("--report")
        .arg(&missing)
        .args(["--format", "json"])
        .output()
        .expect("assess reports");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(snapshot["assessment"], baseline["assessment"]);
    let reports = snapshot["reports"].as_array().expect("reports");
    assert_eq!(reports.len(), 2, "only readable reports have digests");
    assert!(reports.iter().any(|r| r["accepted_records"] == 1));
    assert!(snapshot["report_gaps"]
        .as_array()
        .expect("gaps")
        .iter()
        .any(|g| g["reason"] == "parse_failure"));
    assert!(snapshot["report_gaps"]
        .as_array()
        .expect("gaps")
        .iter()
        .any(|g| g["reason"] == "unreadable"));
    let groups = snapshot["correlation_groups"].as_array().expect("groups");
    assert_eq!(groups.len(), 1, "{snapshot:#?}");
    let index = usize::try_from(groups[0]["evidence_indices"][0].as_u64().unwrap()).unwrap();
    let report_id = reports
        .iter()
        .find(|r| r["accepted_records"] == 1)
        .and_then(|r| r["id"].as_str())
        .expect("valid report id");
    assert_eq!(
        snapshot["evidence"][index]["source"],
        format!("external:{report_id}")
    );
    fs::remove_file(valid).expect("remove valid report");
    fs::remove_file(malformed).expect("remove malformed report");
}

#[test]
fn conflicting_junit_and_lcov_reports_remain_untrusted_and_unknown_without_inputs() {
    let repo = TempRepo::new();
    repo.write("docs/guide.md", "Before\n");
    repo.commit("base");
    repo.write("docs/guide.md", "After\n");
    repo.commit("head");
    let failed = write_temp_file(
        "failed.xml",
        r#"<testsuite><testcase classname="checks" name="test" file="docs/guide.md"><failure/></testcase></testsuite>"#,
    );
    let passed = write_temp_file(
        "passed.xml",
        r#"<testsuite><testcase classname="checks" name="test" file="docs/guide.md"/></testsuite>"#,
    );
    let covered = write_temp_file("covered.info", "SF:docs/guide.md\nDA:1,1\nend_of_record\n");
    let uncovered = write_temp_file(
        "uncovered.info",
        "SF:docs/guide.md\nDA:1,0\nend_of_record\n",
    );
    let baseline = prisk(&repo, &["--base", "HEAD~1", "--format", "json"]);
    let baseline: serde_json::Value = serde_json::from_slice(&baseline.stdout).expect("baseline");
    assert!(baseline["correlation_groups"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(baseline["report_gaps"][0]["reason"], "not_provided");
    let output = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--junit"])
        .arg(&failed)
        .arg("--junit")
        .arg(&passed)
        .arg("--lcov")
        .arg(&covered)
        .arg("--lcov")
        .arg(&uncovered)
        .args(["--format", "json"])
        .output()
        .expect("assess reports");
    assert!(output.status.success(), "{}", stderr(&output));
    let snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).expect("snapshot");
    assert_eq!(snapshot["assessment"], baseline["assessment"]);
    let groups = snapshot["correlation_groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2, "{snapshot:#?}");
    for group in groups {
        assert_eq!(group["path"], "docs/guide.md");
        assert_eq!(group["evidence_indices"].as_array().unwrap().len(), 2);
    }
    assert!(groups
        .iter()
        .any(|g| g["identity"].as_str().unwrap().starts_with("junit:")));
    assert!(groups.iter().any(|g| g["identity"] == "lcov:line"));
    let text = Command::new(env!("CARGO_BIN_EXE_prisk"))
        .args(["assess", "--repo"])
        .arg(&repo.path)
        .args(["--base", "HEAD~1", "--junit"])
        .arg(&failed)
        .arg("--junit")
        .arg(&passed)
        .arg("--lcov")
        .arg(&covered)
        .arg("--lcov")
        .arg(&uncovered)
        .output()
        .expect("assess text");
    assert!(
        stdout(&text).contains("docs/guide.md — unverified external report finding (none)"),
        "{}",
        stdout(&text)
    );
    for file in [failed, passed, covered, uncovered] {
        fs::remove_file(file).expect("remove fixture");
    }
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

#[test]
fn compare_reports_a_risk_change_between_two_real_snapshots() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.write("Cargo.toml", "[package]\nname = \"x\"\n");
    repo.commit("base");
    repo.write("README.md", "v2\n");
    repo.commit("docs only");

    let previous_output = prisk(
        &repo,
        &["--base", "HEAD~1", "--head", "HEAD", "--format", "json"],
    );
    assert!(
        previous_output.status.success(),
        "{}",
        stderr(&previous_output)
    );
    let previous_path = write_temp_file("previous.json", &stdout(&previous_output));

    repo.write(
        "Cargo.toml",
        "[package]\nname = \"x\"\nversion = \"0.2.0\"\n",
    );
    repo.commit("bump the dependency manifest");
    let current_output = prisk(
        &repo,
        &["--base", "HEAD~2", "--head", "HEAD", "--format", "json"],
    );
    assert!(
        current_output.status.success(),
        "{}",
        stderr(&current_output)
    );
    let current_path = write_temp_file("current.json", &stdout(&current_output));

    let output = prisk_compare(&previous_path, &current_path, "text");
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("Risk changed: none -> high"), "{text}");

    let _ = fs::remove_file(&previous_path);
    let _ = fs::remove_file(&current_path);
}

#[test]
fn compare_reports_no_material_change_when_nothing_changed() {
    let repo = TempRepo::new();
    repo.write("src/lib.rs", "pub fn f() {}\n");
    repo.commit("base");
    repo.write("src/lib.rs", "pub fn f() { /* noop */ }\n");
    repo.commit("trivial edit");

    let assess_output = prisk(
        &repo,
        &["--base", "HEAD~1", "--head", "HEAD", "--format", "json"],
    );
    assert!(assess_output.status.success(), "{}", stderr(&assess_output));
    let snapshot_json = stdout(&assess_output);
    let path_a = write_temp_file("a.json", &snapshot_json);
    let path_b = write_temp_file("b.json", &snapshot_json);

    let output = prisk_compare(&path_a, &path_b, "text");
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.contains("No material risk or review-load change"),
        "{text}"
    );

    let _ = fs::remove_file(&path_a);
    let _ = fs::remove_file(&path_b);
}

#[test]
fn compare_handles_an_incompatible_schema_version_explicitly() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.commit("base");
    repo.write("README.md", "v2\n");
    repo.commit("edit");

    let current_output = prisk(
        &repo,
        &["--base", "HEAD~1", "--head", "HEAD", "--format", "json"],
    );
    assert!(
        current_output.status.success(),
        "{}",
        stderr(&current_output)
    );
    let mut current: serde_json::Value =
        serde_json::from_str(&stdout(&current_output)).expect("valid JSON");
    let current_path = write_temp_file("incompatible_current.json", &current.to_string());

    current["schema_version"] = serde_json::Value::String("99.0.0".to_string());
    let previous_path = write_temp_file("incompatible_previous.json", &current.to_string());

    let output = prisk_compare(&previous_path, &current_path, "text");
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("Cannot compare"), "{text}");
    assert!(text.contains("99.0.0"), "{text}");

    let _ = fs::remove_file(&previous_path);
    let _ = fs::remove_file(&current_path);
}

#[test]
fn compare_in_json_format_is_valid_and_reflects_the_change() {
    let repo = TempRepo::new();
    repo.write("README.md", "v1\n");
    repo.write("Cargo.toml", "[package]\nname = \"x\"\n");
    repo.commit("base");
    repo.write("README.md", "v2\n");
    repo.commit("docs only");

    let previous_output = prisk(
        &repo,
        &["--base", "HEAD~1", "--head", "HEAD", "--format", "json"],
    );
    let previous_path = write_temp_file("json_previous.json", &stdout(&previous_output));

    repo.write(
        "Cargo.toml",
        "[package]\nname = \"x\"\nversion = \"0.2.0\"\n",
    );
    repo.commit("bump the dependency manifest");
    let current_output = prisk(
        &repo,
        &["--base", "HEAD~2", "--head", "HEAD", "--format", "json"],
    );
    let current_path = write_temp_file("json_current.json", &stdout(&current_output));

    let output = prisk_compare(&previous_path, &current_path, "json");
    assert!(output.status.success(), "{}", stderr(&output));
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(value["compared"]["risk"]["previous"], "none", "{value:#?}");
    assert_eq!(value["compared"]["risk"]["current"], "high", "{value:#?}");

    let _ = fs::remove_file(&previous_path);
    let _ = fs::remove_file(&current_path);
}
