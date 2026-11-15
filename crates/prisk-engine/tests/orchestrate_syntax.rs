//! Integration tests for syntax analysis wired through `orchestrate`
//! (TASK-49). Verifies real content lookup against a real repository —
//! rename-aware "before" paths and the staged-index path in particular —
//! rather than trusting the in-memory `ContentLookup` fixtures in
//! `syntax.rs`'s own unit tests alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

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
            "prisk-orchestrate-syntax-test-{}-{unique}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp repo dir");
        run(&path, &["init", "-q", "-b", "main"]);
        run(
            &path,
            &["config", "user.email", "prisk-tests@example.invalid"],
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
fn syntax_analysis_follows_a_rename_to_the_correct_before_content() {
    // `f` is padded with unrelated functions so that editing `f` alone
    // still keeps the file's overall textual similarity high enough for
    // Git's rename detector: a small edit inside a large renamed file is
    // still a rename, where the same edit in a tiny file can drop below
    // the similarity threshold and be seen as a plain delete+add instead —
    // confirmed against a real `git diff -M` (`R068`) before relying on it.
    let padding = "fn pad1(x: i32) -> i32 { x + 1 }\n\
                   fn pad2(x: i32) -> i32 { x + 2 }\n\
                   fn pad3(x: i32) -> i32 { x + 3 }\n\
                   fn pad4(x: i32) -> i32 { x + 4 }\n\
                   fn pad5(x: i32) -> i32 { x + 5 }\n";
    let repo = TempRepo::new();
    repo.write(
        "old_name.rs",
        &format!("{padding}fn f(x: i32) -> i32 {{ if x > 0 {{ 1 }} else {{ 0 }} }}\n"),
    );
    repo.commit("base");
    repo.git(&["mv", "old_name.rs", "new_name.rs"]);
    repo.write(
        "new_name.rs",
        &format!(
            "{padding}fn f(x: i32) -> i32 {{ if x > 0 {{ if x > 10 {{ 2 }} else {{ 1 }} }} else {{ 0 }} }}\n"
        ),
    );
    repo.commit("rename and extend f");

    let result = assess_repository(
        &repo.path,
        &ComparisonRequest::Refs {
            base: "HEAD~1".to_string(),
            head: "HEAD".to_string(),
            mode: prisk_engine::git::RefComparisonMode::TwoDot,
        },
        &[],
        None,
    )
    .expect("assessment succeeds");

    let complexity_evidence: Vec<_> = result
        .snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:syntax")
        .collect();
    // The padding functions are unchanged (delta 0) and filtered out by
    // `assess_complexity`'s "only increases matter" rule, leaving exactly
    // `f`'s evidence. If the rename were not followed — looking up
    // `new_name.rs` at the *base* commit, where it does not exist — `f`
    // would wrongly show `before: None`, as if newly added, instead of the
    // real one-decision-point original read from `old_name.rs`.
    assert_eq!(
        complexity_evidence.len(),
        1,
        "expected evidence for `f` only, got {complexity_evidence:?}"
    );
    assert!(complexity_evidence[0].metric.ends_with(":f"));
    assert_eq!(complexity_evidence[0].before.as_deref(), Some("1"));
    assert_eq!(complexity_evidence[0].after.as_deref(), Some("3"));
}

#[test]
fn syntax_analysis_runs_in_staged_mode_against_the_index() {
    let repo = TempRepo::new();
    repo.write("f.rs", "fn f() -> i32 { 1 }\n");
    repo.commit("base");
    repo.write(
        "f.rs",
        "fn f(x: i32) -> i32 { if x > 0 { 1 } else { 0 } }\n",
    );
    repo.git(&["add", "f.rs"]);

    let result = assess_repository(&repo.path, &ComparisonRequest::Staged, &[], None)
        .expect("assessment succeeds");

    let complexity_evidence: Vec<_> = result
        .snapshot
        .evidence
        .iter()
        .filter(|e| e.source == "native:syntax")
        .collect();
    assert_eq!(complexity_evidence.len(), 1);
    assert_eq!(complexity_evidence[0].before.as_deref(), Some("0"));
    assert_eq!(complexity_evidence[0].after.as_deref(), Some("1"));
}

#[test]
fn an_unsupported_extension_is_recorded_as_a_coverage_gap() {
    let repo = TempRepo::new();
    repo.write("README.md", "base\n");
    repo.commit("base");
    repo.write("README.md", "edited\n");
    repo.commit("edit");

    let result = assess_repository(
        &repo.path,
        &ComparisonRequest::Refs {
            base: "HEAD~1".to_string(),
            head: "HEAD".to_string(),
            mode: prisk_engine::git::RefComparisonMode::TwoDot,
        },
        &[],
        None,
    )
    .expect("assessment succeeds");

    assert!(
        result
            .snapshot
            .coverage
            .gaps
            .iter()
            .any(|g| g.path == "README.md"
                && g.reason == prisk_engine::snapshot::CoverageGapReason::Unsupported),
        "expected an Unsupported gap for README.md, got {:?}",
        result.snapshot.coverage.gaps
    );
}

#[test]
fn analyzed_files_excludes_changed_paths_with_file_coverage_gaps() {
    let repo = TempRepo::new();
    repo.write("src/lib.rs", "pub fn value() -> i32 { 1 }\n");
    repo.write("README.md", "Before\n");
    repo.commit("base");
    repo.write("src/lib.rs", "pub fn value() -> i32 { 2 }\n");
    repo.write("README.md", "After\n");
    repo.write("assets/image.png", "not parsed as Rust\n");
    repo.commit("head");

    let result = assess_repository(
        &repo.path,
        &ComparisonRequest::Refs {
            base: "HEAD~1".to_string(),
            head: "HEAD".to_string(),
            mode: prisk_engine::git::RefComparisonMode::TwoDot,
        },
        &[],
        None,
    )
    .expect("assessment succeeds");

    let coverage = &result.snapshot.coverage;
    assert_eq!(coverage.analyzed_files, 1, "{coverage:?}");
    assert!(coverage.gaps.iter().any(|g| g.path == "README.md"));
    assert!(coverage.gaps.iter().any(|g| g.path == "assets/image.png"));
    assert!(coverage.gaps.iter().all(|g| g.path != "src/lib.rs"));
}

#[test]
fn assessment_wide_gaps_do_not_erase_fully_analyzed_file_count() {
    let repo = TempRepo::new();
    repo.write("src/lib.rs", "pub fn value() -> i32 { 1 }\n");
    repo.commit("base");
    repo.write("src/lib.rs", "pub fn value() -> i32 { 2 }\n");
    repo.commit("head");

    let result = assess_repository(
        &repo.path,
        &ComparisonRequest::Refs {
            base: "HEAD~1".to_string(),
            head: "HEAD".to_string(),
            mode: prisk_engine::git::RefComparisonMode::TwoDot,
        },
        &[],
        None,
    )
    .expect("assessment succeeds");

    let coverage = &result.snapshot.coverage;
    assert_eq!(coverage.analyzed_files, 1, "{coverage:?}");
    assert!(coverage.gaps.iter().any(|g| g.path == "(history)"));
    assert!(coverage.gaps.iter().any(|g| g.path == ".prisk-policy.json"));
}
