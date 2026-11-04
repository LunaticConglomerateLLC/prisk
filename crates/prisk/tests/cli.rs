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
