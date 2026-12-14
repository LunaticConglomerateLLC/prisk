use super::{assess, AssessError};
use crate::changeset::{Blob, ChangeSet, ChangedFile, ContextFile, DiffParams, LineStats, Side};
use crate::limits::Limits;
use crate::model::{Reason, Status};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

const HEX: &str = "0123456789abcdef0123456789abcdef01234567";

fn set(files: Vec<ChangedFile>) -> ChangeSet {
    ChangeSet {
        base: HEX.into(),
        head: HEX.into(),
        merge_base: HEX.into(),
        diff: DiffParams {
            rename_similarity: 50,
            copies: true,
            rename_limit: 1000,
            rename_detection_complete: true,
        },
        files,
        context: Vec::new(),
    }
}

fn text(content: &str) -> Side {
    Side::File(Blob::Bytes(content.as_bytes().to_vec()))
}

fn modified(path: &str, old: &str, new: &str, added: u64, deleted: u64) -> ChangedFile {
    ChangedFile {
        path: path.as_bytes().to_vec(),
        old_path: None,
        status: Status::Modified,
        old: text(old),
        new: text(new),
        stats: Some(LineStats { added, deleted }),
    }
}

fn added(path: &str, new: &str, lines: u64) -> ChangedFile {
    ChangedFile {
        path: path.as_bytes().to_vec(),
        old_path: None,
        status: Status::Added,
        old: Side::Absent,
        new: text(new),
        stats: Some(LineStats {
            added: lines,
            deleted: 0,
        }),
    }
}

fn run(files: Vec<ChangedFile>) -> crate::document::FactsDocument {
    assess(set(files), &Limits::default(), "9.9.9").unwrap()
}

fn context_file(path: &str, content: Option<&str>) -> ContextFile {
    ContextFile {
        path: path.as_bytes().to_vec(),
        content: content.map(|c| Blob::Bytes(c.as_bytes().to_vec())),
    }
}

fn run_with_context(
    files: Vec<ChangedFile>,
    context: Vec<ContextFile>,
) -> crate::document::FactsDocument {
    let mut changes = set(files);
    changes.context = context;
    assess(changes, &Limits::default(), "9.9.9").unwrap()
}

fn entry<'a>(
    doc: &'a crate::document::FactsDocument,
    path: &str,
) -> &'a crate::document::LedgerEntry {
    doc.ledger.iter().find(|e| e.path == path).unwrap()
}

#[test]
fn every_file_gets_exactly_one_entry_sorted_by_path_bytes() {
    let doc = run(vec![
        added("z.md", "a\n", 1),
        added("B.md", "a\n", 1),
        added("a.md", "a\n", 1),
    ]);
    let paths: Vec<&str> = doc.ledger.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["B.md", "a.md", "z.md"]);
}

#[test]
fn duplicate_paths_are_rejected() {
    let result = assess(
        set(vec![added("a.md", "x", 1), added("a.md", "y", 1)]),
        &Limits::default(),
        "1.0.0",
    );
    assert_eq!(
        result.unwrap_err(),
        AssessError::DuplicatePath("a.md".into())
    );
}

#[test]
fn too_many_paths_are_rejected_not_truncated() {
    let limits = Limits {
        max_paths: 2,
        ..Limits::default()
    };
    let files = vec![
        added("a.md", "", 0),
        added("b.md", "", 0),
        added("c.md", "", 0),
    ];
    let result = assess(set(files), &limits, "1.0.0");
    assert_eq!(
        result.unwrap_err(),
        AssessError::TooManyPaths { count: 3, limit: 2 }
    );
}

#[test]
fn docs_are_inventory_only_and_not_gaps() {
    let doc = run(vec![modified("README.md", "a\n", "b\n", 1, 1)]);
    let e = entry(&doc, "README.md");
    assert_eq!(e.disposition.as_str(), "inventory_only");
    assert_eq!(e.reason.map(Reason::as_str), Some("role_not_analysed"));
    assert_eq!((e.added, e.deleted), (Some(1), Some(1)));
    assert_eq!(doc.summary_gaps(), 0);
}

#[test]
fn source_in_an_excluded_role_is_a_gap_not_a_clean_skip() {
    for path in [
        "vendor/lib/evil.py",
        "dist/bundle.js",
        "docs/example.ts",
        "node_modules/pkg/index.js",
        "setup.py",
        "src/api.generated.ts",
    ] {
        let doc = run(vec![added(path, "import os\n", 1)]);
        let e = entry(&doc, path);
        assert_eq!(e.disposition.as_str(), "role_excluded", "{path}");
        assert_eq!(
            e.reason.map(Reason::as_str),
            Some("role_excluded"),
            "{path}"
        );
        assert_eq!(e.added, Some(1), "{path}");
        assert_eq!(doc.summary_gaps(), 1, "{path}");
    }
}

#[test]
fn skipped_rename_detection_is_a_gap() {
    let mut changes = set(vec![added("README.md", "a\n", 1)]);
    changes.diff.rename_detection_complete = false;
    let doc = assess(changes, &Limits::default(), "9.9.9").unwrap();
    assert_eq!(doc.summary_gaps(), 1);
    let complete = run(vec![added("README.md", "a\n", 1)]);
    assert_eq!(complete.summary_gaps(), 0);
}

#[test]
fn code_in_a_language_without_a_pack_is_an_unsupported_language_gap() {
    let doc = run(vec![added("cmd/main.go", "package main\n", 1)]);
    let e = entry(&doc, "cmd/main.go");
    assert_eq!(e.disposition.as_str(), "unsupported_language");
    assert_eq!(e.reason.map(Reason::as_str), Some("no_language_pack"));
    assert_eq!(e.language, Some("go"));
    assert_eq!(e.added, Some(1));
    assert_eq!(doc.summary_gaps(), 1);
}

#[test]
fn binary_content_has_unknown_line_counts() {
    let mut file = added("img/blob.dat", "", 0);
    file.new = Side::File(Blob::Bytes(vec![0, 1, 2]));
    file.stats = None;
    let doc = run(vec![file]);
    let e = entry(&doc, "img/blob.dat");
    assert_eq!(e.disposition.as_str(), "binary");
    assert_eq!(e.reason.map(Reason::as_str), Some("binary_content"));
    assert_eq!((e.added, e.deleted), (None, None));
}

#[test]
fn oversize_files_are_too_large_gaps() {
    let mut file = added("big.go", "", 0);
    file.new = Side::File(Blob::TooLarge(5_000_000));
    file.stats = None;
    let doc = run(vec![file]);
    let e = entry(&doc, "big.go");
    assert_eq!(e.disposition.as_str(), "too_large");
    assert_eq!(e.reason.map(Reason::as_str), Some("file_over_limit"));
    assert_eq!(e.added, None);
}

#[test]
fn missing_objects_are_reported_per_side() {
    let mut file = modified("a.go", "", "", 0, 0);
    file.old = Side::File(Blob::Missing);
    file.stats = None;
    let mut other = modified("b.go", "", "", 0, 0);
    other.new = Side::File(Blob::Missing);
    other.stats = None;
    let doc = run(vec![file, other]);
    assert_eq!(
        entry(&doc, "a.go").disposition.as_str(),
        "object_unavailable"
    );
    assert_eq!(
        entry(&doc, "a.go").reason.map(Reason::as_str),
        Some("object_missing_base")
    );
    assert_eq!(
        entry(&doc, "b.go").reason.map(Reason::as_str),
        Some("object_missing_head")
    );
}

#[test]
fn symlinks_and_submodules_are_recorded_and_never_followed() {
    let link = ChangedFile {
        path: b"link".to_vec(),
        old_path: None,
        status: Status::Added,
        old: Side::Absent,
        new: Side::Symlink,
        stats: None,
    };
    let module = ChangedFile {
        path: b"vendor_mod".to_vec(),
        old_path: None,
        status: Status::Modified,
        old: Side::Submodule,
        new: Side::Submodule,
        stats: None,
    };
    let doc = run(vec![link, module]);
    assert_eq!(entry(&doc, "link").disposition.as_str(), "symlink");
    assert_eq!(
        entry(&doc, "link").reason.map(Reason::as_str),
        Some("symlink_not_followed")
    );
    assert_eq!(entry(&doc, "vendor_mod").disposition.as_str(), "submodule");
}

#[test]
fn deleted_files_use_the_base_side_for_content_decisions() {
    let file = ChangedFile {
        path: b"gone.md".to_vec(),
        old_path: None,
        status: Status::Deleted,
        old: text("one\ntwo\n"),
        new: Side::Absent,
        stats: Some(LineStats {
            added: 0,
            deleted: 2,
        }),
    };
    let doc = run(vec![file]);
    let e = entry(&doc, "gone.md");
    assert_eq!(e.status, Status::Deleted);
    assert_eq!(e.deleted, Some(2));
}

#[test]
fn renamed_files_carry_the_old_path() {
    let file = ChangedFile {
        path: b"docs/new.md".to_vec(),
        old_path: Some(b"docs/old.md".to_vec()),
        status: Status::Renamed,
        old: text("a\n"),
        new: text("a\nb\n"),
        stats: Some(LineStats {
            added: 1,
            deleted: 0,
        }),
    };
    let doc = run(vec![file]);
    assert_eq!(
        entry(&doc, "docs/new.md").old_path.as_deref(),
        Some("docs/old.md")
    );
}

#[test]
fn invalid_utf8_paths_are_escaped_and_flagged() {
    let file = ChangedFile {
        path: b"dir/\xff.md".to_vec(),
        old_path: None,
        status: Status::Added,
        old: Side::Absent,
        new: text("x\n"),
        stats: Some(LineStats {
            added: 1,
            deleted: 0,
        }),
    };
    let doc = run(vec![file]);
    assert_eq!(doc.ledger.first().unwrap().path, "dir/\\xff.md");
    assert!(doc.ledger.first().unwrap().path_escaped);
}

#[test]
fn summary_splits_lines_by_role_and_computes_production_permille() {
    let doc = run(vec![
        added("src/a.go", "x\n", 30),
        added("tests/t.go", "x\n", 10),
        added("README.md", "x\n", 60),
    ]);
    let json = String::from_utf8(doc.to_canonical_bytes()).unwrap();
    assert!(json.contains(r#""production_code_permille":300"#), "{json}");
    assert!(json.contains(r#""code":30"#), "{json}");
    assert!(json.contains(r#""docs":60"#), "{json}");
    assert!(json.contains(r#""test":10"#), "{json}");
}

#[test]
fn production_permille_is_null_when_no_lines_are_known() {
    let doc = run(vec![]);
    let json = String::from_utf8(doc.to_canonical_bytes()).unwrap();
    assert!(
        json.contains(r#""production_code_permille":null"#),
        "{json}"
    );
}

#[test]
fn production_permille_floors() {
    let doc = run(vec![added("a.go", "x\n", 1), added("b.md", "x\n", 2)]);
    let json = String::from_utf8(doc.to_canonical_bytes()).unwrap();
    assert!(json.contains(r#""production_code_permille":333"#), "{json}");
}

#[test]
fn lines_unknown_files_counts_entries_without_counts() {
    let mut file = added("img.dat", "", 0);
    file.new = Side::File(Blob::Bytes(vec![0]));
    file.stats = None;
    let doc = run(vec![file, added("a.md", "x\n", 1)]);
    let json = String::from_utf8(doc.to_canonical_bytes()).unwrap();
    assert!(json.contains(r#""lines_unknown_files":1"#), "{json}");
}

#[test]
fn output_is_independent_of_input_order() {
    let files = vec![
        added("b.md", "x\n", 1),
        added("a.go", "x\n", 1),
        modified("c.md", "a\n", "b\n", 1, 1),
    ];
    let mut reversed = files.clone();
    reversed.reverse();
    assert_eq!(
        run(files).to_canonical_bytes(),
        run(reversed).to_canonical_bytes()
    );
}

#[test]
fn digest_is_sha256_of_the_canonical_bytes_without_the_digest_field() {
    let doc = run(vec![added("a.md", "x\n", 1)]);
    let without = doc.to_json_without_digest().to_canonical_bytes();
    let mut hex = String::new();
    for byte in Sha256::digest(&without) {
        write!(hex, "{byte:02x}").unwrap();
    }
    let expected = format!("sha256:{hex}");
    assert_eq!(doc.digest(), expected);
    let full = String::from_utf8(doc.to_canonical_bytes()).unwrap();
    assert!(full.contains(&format!(r#""digest":"{expected}""#)));
}

#[test]
fn document_has_the_required_top_level_keys() {
    let doc = run(vec![]);
    let json = String::from_utf8(doc.to_canonical_bytes()).unwrap();
    assert!(json.starts_with(r#"{"digest":"sha256:"#), "{json}");
    for key in ["facts", "input", "ledger", "schema", "summary", "tool"] {
        assert!(json.contains(&format!("\"{key}\":")), "{key}");
    }
    assert!(json.contains(r#""schema":"prisk-facts/1""#));
    assert!(json.contains(r#""version":"9.9.9""#));
}

#[test]
fn output_contains_no_host_or_time_dependent_text() {
    let doc = run(vec![added("a.md", "x\n", 1)]);
    let json = String::from_utf8(doc.to_canonical_bytes()).unwrap();
    assert!(!json.contains("/Users/") && !json.contains("\\\\"));
}

#[test]
fn content_withheld_by_the_byte_budget_is_a_budget_gap() {
    let mut file = added("late.md", "", 0);
    file.new = Side::File(Blob::OverBudget);
    file.stats = None;
    let doc = run(vec![file]);
    let e = entry(&doc, "late.md");
    assert_eq!(e.disposition.as_str(), "budget_exhausted");
    assert_eq!(e.reason.map(Reason::as_str), Some("total_bytes_budget"));
    assert_eq!(e.added, None);
    assert_eq!(doc.summary_gaps(), 1);
}

fn facts_of<'a>(
    doc: &'a crate::document::FactsDocument,
    path: &str,
) -> Vec<(&'a str, &'a str, &'a str)> {
    doc.facts
        .iter()
        .filter(|f| f.path == path)
        .map(|f| (f.detector.as_str(), f.kind.as_str(), f.subject.as_str()))
        .collect()
}

fn deleted(path: &str, old: &str, lines: u64) -> ChangedFile {
    ChangedFile {
        path: path.as_bytes().to_vec(),
        old_path: None,
        status: Status::Deleted,
        old: text(old),
        new: Side::Absent,
        stats: Some(LineStats {
            added: 0,
            deleted: lines,
        }),
    }
}

#[test]
fn execution_surface_facts_are_emitted_from_the_path_alone() {
    let doc = run(vec![
        modified(".github/workflows/ci.yml", "a\n", "b\n", 1, 1),
        deleted("Dockerfile", "FROM x\n", 1),
    ]);
    assert_eq!(
        facts_of(&doc, ".github/workflows/ci.yml"),
        [(
            "execution_surface",
            "execution_surface_touched",
            "ci_workflow"
        )]
    );
    assert_eq!(
        facts_of(&doc, "Dockerfile"),
        [(
            "execution_surface",
            "execution_surface_touched",
            "container"
        )]
    );
}

#[test]
fn path_level_facts_survive_a_binary_disposition() {
    let mut file = modified("package-lock.json", "a", "b", 0, 0);
    file.new = Side::File(Blob::Bytes(vec![0, 1, 2]));
    let doc = run(vec![file]);
    assert_eq!(
        entry(&doc, "package-lock.json").disposition.as_str(),
        "binary"
    );
    assert!(facts_of(&doc, "package-lock.json").contains(&(
        "manifest",
        "lockfile_touched",
        "node"
    )));
}

#[test]
fn package_json_dependency_change_is_analysed_with_dependency_facts() {
    let doc = run_with_context(
        vec![modified(
            "package.json",
            r#"{"dependencies":{"a":"1"}}"#,
            r#"{"dependencies":{"a":"2","b":"1"}}"#,
            1,
            1,
        )],
        vec![context_file("package-lock.json", None)],
    );
    let e = entry(&doc, "package.json");
    assert_eq!(e.disposition.as_str(), "analysed");
    assert!(e.reason.is_none());
    assert_eq!(
        facts_of(&doc, "package.json"),
        [
            ("manifest", "dependency_added", "dependencies:b"),
            ("manifest", "dependency_version_changed", "dependencies:a"),
            ("manifest", "manifest_changed_lockfile_unchanged", "node"),
            ("manifest", "manifest_touched", "node"),
        ]
    );
    let fact = doc
        .facts
        .iter()
        .find(|f| f.kind == "dependency_version_changed")
        .unwrap();
    assert_eq!(
        fact.id,
        "manifest/4:package.json:dependency_version_changed:dependencies:a"
    );
    assert_eq!(
        fact.values.get("version_before").and_then(|v| v.as_str()),
        Some("1")
    );
    assert_eq!(
        fact.values.get("version_after").and_then(|v| v.as_str()),
        Some("2")
    );
    assert_eq!(
        fact.values.get("section").and_then(|v| v.as_str()),
        Some("dependencies")
    );
    assert_eq!(fact.values.get("name").and_then(|v| v.as_str()), Some("a"));
}

#[test]
fn added_dependency_has_null_before_version() {
    let doc = run(vec![added(
        "package.json",
        r#"{"dependencies":{"b":"1"}}"#,
        1,
    )]);
    let fact = doc
        .facts
        .iter()
        .find(|f| f.kind == "dependency_added")
        .unwrap();
    assert_eq!(
        fact.values.get("version_before"),
        Some(&crate::canon::Json::Null)
    );
}

#[test]
fn matching_lockfile_in_the_same_changeset_suppresses_the_pairing_facts() {
    let doc = run(vec![
        modified(
            "package.json",
            r#"{"dependencies":{}}"#,
            r#"{"dependencies":{"a":"1"}}"#,
            1,
            0,
        ),
        modified("package-lock.json", "{}\n", "{\"a\":1}\n", 1, 1),
    ]);
    assert!(doc.facts.iter().all(|f| !f.kind.contains("_unchanged")));
}

#[test]
fn lockfile_alone_is_flagged() {
    let doc = run(vec![modified("yarn.lock", "a\n", "b\n", 1, 1)]);
    assert_eq!(
        facts_of(&doc, "yarn.lock"),
        [
            ("manifest", "lockfile_changed_manifest_unchanged", "node"),
            ("manifest", "lockfile_touched", "node"),
        ]
    );
}

#[test]
fn install_scripts_become_execution_surface_facts() {
    let doc = run(vec![modified(
        "package.json",
        r#"{"scripts":{}}"#,
        r#"{"scripts":{"postinstall":"node x.js"}}"#,
        1,
        0,
    )]);
    assert!(facts_of(&doc, "package.json").contains(&(
        "execution_surface",
        "install_script_added",
        "postinstall"
    )));
    let rendered = String::from_utf8(doc.to_canonical_bytes()).unwrap();
    assert!(!rendered.contains("node x.js"));
}

#[test]
fn invalid_manifest_is_a_parse_error_gap_without_dependency_facts() {
    let doc = run(vec![modified("package.json", "{}", "{ not json", 1, 1)]);
    let e = entry(&doc, "package.json");
    assert_eq!(e.disposition.as_str(), "parse_error");
    assert_eq!(e.reason, Some(Reason::ManifestInvalid));
    assert_eq!(
        facts_of(&doc, "package.json"),
        [("manifest", "manifest_touched", "node")]
    );
    assert_eq!(e.added, None);
}

#[test]
fn unparsed_manifests_stay_inventory_only_with_path_facts() {
    let doc = run(vec![modified("Cargo.toml", "a\n", "b\n", 1, 1)]);
    assert_eq!(
        entry(&doc, "Cargo.toml").disposition.as_str(),
        "inventory_only"
    );
    assert_eq!(
        facts_of(&doc, "Cargo.toml"),
        [("manifest", "manifest_touched", "rust")]
    );
}

#[test]
fn requirements_without_an_ecosystem_use_subject_other() {
    let doc = run(vec![added("requirements.txt", "flask\n", 1)]);
    assert_eq!(
        entry(&doc, "requirements.txt").disposition.as_str(),
        "analysed"
    );
    assert_eq!(
        facts_of(&doc, "requirements.txt"),
        [
            ("manifest", "dependency_added", "requirements:flask"),
            ("manifest", "manifest_touched", "other"),
        ]
    );
}

#[test]
fn pip_tools_requirements_in_a_directory_are_manifests_not_docs() {
    let doc = run(vec![modified(
        "requirements/dev.txt",
        "flask==2.0\n",
        "flask==2.1\n",
        1,
        1,
    )]);
    let e = entry(&doc, "requirements/dev.txt");
    assert_eq!(e.role.as_str(), "manifest");
    assert_eq!(e.disposition.as_str(), "analysed");
    assert_eq!(
        facts_of(&doc, "requirements/dev.txt"),
        [
            (
                "manifest",
                "dependency_version_changed",
                "requirements:flask"
            ),
            ("manifest", "manifest_touched", "other"),
        ]
    );
}

#[test]
fn fact_budget_withholds_a_whole_file_and_records_a_gap() {
    let limits = Limits {
        max_facts: 2,
        ..Limits::default()
    };
    let doc = assess(
        set(vec![
            modified("a/Dockerfile", "a\n", "b\n", 1, 1),
            modified("b/Dockerfile", "a\n", "b\n", 1, 1),
            modified("c/Dockerfile", "a\n", "b\n", 1, 1),
        ]),
        &limits,
        "1.0.0",
    )
    .unwrap();
    assert_eq!(doc.facts.len(), 2);
    let e = entry(&doc, "c/Dockerfile");
    assert_eq!(e.disposition.as_str(), "budget_exhausted");
    assert_eq!(e.reason, Some(Reason::FactBudget));
    assert_eq!(e.added, None);
    assert!(facts_of(&doc, "c/Dockerfile").is_empty());
}

#[test]
fn tool_rules_list_the_detector_versions() {
    let doc = run(vec![added("a.md", "x\n", 1)]);
    assert_eq!(
        doc.tool.rules,
        [
            ("definitions".to_owned(), 2),
            ("execution_surface".to_owned(), 1),
            ("manifest".to_owned(), 4),
            ("roles".to_owned(), 4),
            ("test_weakening".to_owned(), 3),
        ]
    );
}

#[test]
fn facts_are_sorted_and_independent_of_input_order() {
    let files = || {
        vec![
            modified(
                "package.json",
                r#"{"dependencies":{}}"#,
                r#"{"dependencies":{"a":"1"}}"#,
                1,
                0,
            ),
            modified(".github/workflows/ci.yml", "a\n", "b\n", 1, 1),
            modified("yarn.lock", "a\n", "b\n", 1, 1),
        ]
    };
    let forward = run(files());
    let mut reversed = files();
    reversed.reverse();
    let backward = run(reversed);
    assert_eq!(forward.to_canonical_bytes(), backward.to_canonical_bytes());
    let paths: Vec<&str> = forward.facts.iter().map(|f| f.path.as_str()).collect();
    let mut sorted = paths.clone();
    sorted.sort_unstable();
    assert_eq!(paths, sorted);
}

fn kinds_of(doc: &crate::document::FactsDocument, path: &str) -> Vec<String> {
    doc.facts
        .iter()
        .filter(|f| f.path == path)
        .map(|f| format!("{} {}", f.kind, f.subject))
        .collect()
}

#[test]
fn supported_code_is_analysed_and_reports_definition_facts() {
    let doc = run(vec![modified(
        "src/a.ts",
        "export function f(a: number) { return a; }\n",
        "export function f(a: number, b: number) { return a + b; }\nexport class K {}\n",
        2,
        1,
    )]);
    let e = entry(&doc, "src/a.ts");
    assert_eq!(e.disposition.as_str(), "analysed");
    assert_eq!(e.reason, None);
    assert_eq!(e.language, Some("typescript"));
    assert_eq!(e.added, Some(2));
    assert_eq!(doc.summary_gaps(), 0);
    assert_eq!(
        kinds_of(&doc, "src/a.ts"),
        [
            "definition_added class:K",
            "definition_body_changed function:f",
            "definition_signature_changed function:f",
            "export_added K",
        ]
    );
}

#[test]
fn a_new_python_file_reports_every_definition_as_added() {
    let doc = run(vec![added("pkg/m.py", "def f():\n    pass\n", 2)]);
    assert_eq!(kinds_of(&doc, "pkg/m.py"), ["definition_added function:f"]);
    assert_eq!(entry(&doc, "pkg/m.py").disposition.as_str(), "analysed");
}

#[test]
fn test_files_also_yield_test_weakening_facts() {
    let doc = run(vec![modified(
        "tests/test_a.py",
        "import pytest\ndef test_a():\n    assert f() == 1\n    assert g() == 2\n",
        "import pytest\n@pytest.mark.skip\ndef test_a():\n    assert f() == 1\n",
        4,
        3,
    )]);
    let kinds = kinds_of(&doc, "tests/test_a.py");
    assert!(kinds.contains(&"assertions_removed assertions".to_owned()));
    assert!(kinds.contains(&"skip_marker_added pytest.mark.skip".to_owned()));
}

#[test]
fn production_code_never_yields_test_weakening_facts() {
    let doc = run(vec![modified(
        "src/a.py",
        "import pytest\ndef f():\n    assert 1\n",
        "import pytest\n@pytest.mark.skip\ndef f():\n    pass\n",
        1,
        1,
    )]);
    assert!(kinds_of(&doc, "src/a.py")
        .iter()
        .all(|k| !k.contains("marker") && !k.contains("assertions")));
}

#[test]
fn a_syntax_error_on_the_head_side_is_a_parse_error_gap() {
    let doc = run(vec![modified(
        "a.js",
        "function f() {}\n",
        "function f( {\n",
        1,
        1,
    )]);
    let e = entry(&doc, "a.js");
    assert_eq!(e.disposition.as_str(), "parse_error");
    assert_eq!(e.reason.map(Reason::as_str), Some("syntax_error_head"));
    assert_eq!((e.added, e.deleted), (None, None));
    assert!(kinds_of(&doc, "a.js").is_empty());
    assert_eq!(doc.summary_gaps(), 1);
}

#[test]
fn a_syntax_error_on_the_base_side_is_attributed_to_the_base() {
    let doc = run(vec![modified(
        "a.js",
        "function f( {\n",
        "function f() {}\n",
        1,
        1,
    )]);
    let e = entry(&doc, "a.js");
    assert_eq!(e.reason.map(Reason::as_str), Some("syntax_error_base"));
    assert!(kinds_of(&doc, "a.js").is_empty());
}

#[test]
fn the_node_budget_turns_content_into_a_budget_gap() {
    let limits = Limits {
        max_node_visits: 3,
        ..Limits::default()
    };
    let doc = assess(
        set(vec![added("a.py", "def f():\n    return 1\n", 2)]),
        &limits,
        "9.9.9",
    )
    .unwrap();
    let e = entry(&doc, "a.py");
    assert_eq!(e.disposition.as_str(), "budget_exhausted");
    assert_eq!(e.reason.map(Reason::as_str), Some("node_budget"));
    assert_eq!(e.added, None);
    assert!(kinds_of(&doc, "a.py").is_empty());
}

#[test]
fn a_deleted_test_file_is_reported_even_without_a_language_pack() {
    let doc = run(vec![deleted("pkg/foo_test.go", "package foo\n", 1)]);
    assert_eq!(
        entry(&doc, "pkg/foo_test.go").disposition.as_str(),
        "unsupported_language"
    );
    assert_eq!(
        kinds_of(&doc, "pkg/foo_test.go"),
        ["test_file_deleted file"]
    );
}

#[test]
fn deleting_supported_code_removes_its_definitions() {
    let doc = run(vec![deleted("src/a.js", "function f() {}\n", 1)]);
    assert_eq!(
        kinds_of(&doc, "src/a.js"),
        ["definition_removed function:f"]
    );
}

#[test]
fn the_document_names_the_rules_and_packs_that_produced_it() {
    let doc = run(vec![added("a.md", "x\n", 1)]);
    let rules: Vec<&str> = doc.tool.rules.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        rules,
        [
            "definitions",
            "execution_surface",
            "manifest",
            "roles",
            "test_weakening"
        ]
    );
    let packs: Vec<&str> = doc.tool.packs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(packs, ["javascript", "python", "typescript"]);
}

#[test]
fn pack_versions_match_the_locked_grammar_crates() {
    let lock = include_str!("../../../../Cargo.lock");
    let doc = run(vec![added("a.md", "x\n", 1)]);
    for (name, version) in &doc.tool.packs {
        let wanted = format!("tree-sitter-{name}\"\nversion = \"{version}\"");
        assert!(lock.contains(&wanted), "{name} {version} not in Cargo.lock");
    }
}

const CANARY: &str = "PRISK-CANARY";

fn selectors(value: &crate::canon::Json, at: &str, out: &mut Vec<(String, String)>) {
    use crate::canon::Json;
    match value {
        Json::Str(s) => out.push((at.to_owned(), s.clone())),
        Json::Arr(items) => items
            .iter()
            .for_each(|item| selectors(item, &format!("{at}[]"), out)),
        Json::Obj(map) => map.iter().for_each(|(key, item)| {
            let next = if at.is_empty() {
                key.clone()
            } else {
                format!("{at}.{key}")
            };
            selectors(item, &next, out);
        }),
        _ => {}
    }
}

fn hostile_document() -> crate::document::FactsDocument {
    let renamed = ChangedFile {
        path: format!("src/{CANARY}-new.ts").into_bytes(),
        old_path: Some(format!("src/{CANARY}-old.ts").into_bytes()),
        status: Status::Renamed,
        old: text(&format!("export function {CANARY}_exp() {{ return 1; }}\n")),
        new: text(&format!("export function {CANARY}_exp() {{ return 2; }}\n")),
        stats: Some(LineStats {
            added: 1,
            deleted: 1,
        }),
    };
    run(vec![
        renamed,
        modified(
            &format!("lib/{CANARY}.py"),
            &format!("def {CANARY}_f(a):\n    return 1\n"),
            &format!("def {CANARY}_f(a, b):\n    return 2\n\ndef {CANARY}_g():\n    pass\n"),
            4,
            2,
        ),
        modified(
            "package.json",
            &format!(r#"{{"dependencies":{{"{CANARY}-dep":"{CANARY}-1"}}}}"#),
            &format!(
                r#"{{"dependencies":{{"{CANARY}-dep":"{CANARY}-2","{CANARY}-new":"{CANARY}-3"}}}}"#
            ),
            1,
            1,
        ),
        modified(
            &format!("tests/{CANARY}/test_a.py"),
            "def test_a():\n    assert 1\n    assert 2\n",
            "def test_a():\n    pass\n",
            1,
            2,
        ),
        added(&format!(".github/workflows/{CANARY}.yml"), "on: push\n", 1),
        added(&format!("docs/{CANARY}.bin\u{0}"), "x\n", 1),
    ])
}

#[test]
fn repository_text_appears_only_in_fields_the_document_declares_untrusted() {
    let doc = hostile_document();
    let json = doc.to_json();
    let mut leaves = Vec::new();
    selectors(&json, "", &mut leaves);
    let tainted: Vec<&(String, String)> = leaves
        .iter()
        .filter(|(_, value)| value.contains(CANARY))
        .collect();
    assert!(!tainted.is_empty());
    for (selector, value) in &tainted {
        assert!(
            crate::document::UNTRUSTED_FIELDS.contains(&selector.as_str()),
            "repository text in an undeclared field {selector}: {value}"
        );
    }
}

#[test]
fn every_declared_untrusted_field_is_exercised_and_no_entry_is_dead() {
    let doc = hostile_document();
    let mut leaves = Vec::new();
    selectors(&doc.to_json(), "", &mut leaves);
    for declared in crate::document::UNTRUSTED_FIELDS {
        assert!(
            leaves
                .iter()
                .any(|(selector, value)| selector == declared && value.contains(CANARY)),
            "declared field {declared} never carried repository text"
        );
    }
}

#[test]
fn the_document_lists_its_untrusted_fields_in_canonical_order() {
    let doc = run(vec![]);
    let json = doc.to_json();
    let listed: Vec<&str> = json
        .get("untrusted")
        .and_then(crate::canon::Json::as_arr)
        .unwrap()
        .iter()
        .filter_map(crate::canon::Json::as_str)
        .collect();
    assert_eq!(listed, crate::document::UNTRUSTED_FIELDS);
    let mut sorted = listed.clone();
    sorted.sort_unstable();
    assert_eq!(listed, sorted);
}

fn dependency_change(path: &str) -> ChangedFile {
    modified(
        path,
        r#"{"dependencies":{"a":"1"}}"#,
        r#"{"dependencies":{"a":"2"}}"#,
        1,
        1,
    )
}

fn pairing_values(doc: &crate::document::FactsDocument) -> Vec<(String, Option<String>)> {
    doc.facts
        .iter()
        .filter(|f| f.kind == "manifest_changed_lockfile_unchanged")
        .map(|f| {
            (
                f.path.clone(),
                f.values
                    .get("governance")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned),
            )
        })
        .collect()
}

#[test]
fn a_manifest_change_without_any_lockfile_in_the_head_tree_raises_no_pairing_fact() {
    let doc = run(vec![dependency_change("package.json")]);
    assert!(pairing_values(&doc).is_empty());
    assert!(facts_of(&doc, "package.json").contains(&(
        "manifest",
        "dependency_version_changed",
        "dependencies:a"
    )));
}

#[test]
fn a_template_below_a_workspace_package_is_not_paired_with_the_root_lockfile() {
    let doc = run_with_context(
        vec![
            dependency_change("packages/vite/package.json"),
            dependency_change("packages/create-vite/template-vue/package.json"),
        ],
        vec![
            context_file("pnpm-lock.yaml", None),
            context_file("pnpm-workspace.yaml", Some("packages:\n  - 'packages/*'\n")),
        ],
    );
    assert_eq!(
        pairing_values(&doc),
        [(
            "packages/vite/package.json".to_owned(),
            Some("workspace_member".to_owned())
        )]
    );
}

#[test]
fn an_untouched_sibling_lockfile_is_reported_with_its_governance() {
    let doc = run_with_context(
        vec![dependency_change("app/package.json")],
        vec![context_file("app/yarn.lock", None)],
    );
    assert_eq!(
        pairing_values(&doc),
        [(
            "app/package.json".to_owned(),
            Some("same_directory".to_owned())
        )]
    );
}

#[test]
fn a_touched_lockfile_satisfies_the_pairing_regardless_of_context() {
    let doc = run_with_context(
        vec![
            dependency_change("package.json"),
            modified("package-lock.json", "a", "b", 1, 1),
        ],
        vec![context_file("package-lock.json", None)],
    );
    assert!(pairing_values(&doc).is_empty());
}

fn copied(path: &str, from: &str, old: &str, new: &str) -> ChangedFile {
    ChangedFile {
        path: path.as_bytes().to_vec(),
        old_path: Some(from.as_bytes().to_vec()),
        status: Status::Copied,
        old: text(old),
        new: text(new),
        stats: Some(LineStats {
            added: 1,
            deleted: 0,
        }),
    }
}

#[test]
fn a_copied_manifest_does_not_remove_what_only_the_copy_source_declared() {
    let doc = run(vec![copied(
        "b/package.json",
        "a/package.json",
        r#"{"dependencies":{"x":"1","y":"2"}}"#,
        r#"{"dependencies":{"x":"1"}}"#,
    )]);
    assert!(
        doc.facts.iter().all(|f| f.kind != "dependency_removed"),
        "{:?}",
        doc.facts.iter().map(|f| &f.kind).collect::<Vec<_>>()
    );
}

#[test]
fn a_copied_manifest_still_reports_additions_over_its_copy_source() {
    let doc = run(vec![copied(
        "b/package.json",
        "a/package.json",
        r#"{"dependencies":{"x":"1"}}"#,
        r#"{"dependencies":{"x":"1","z":"3"}}"#,
    )]);
    assert!(doc.facts.iter().any(|f| f.kind == "dependency_added"));
}

#[test]
fn a_copied_manifest_does_not_remove_an_install_script_only_the_source_had() {
    let doc = run(vec![copied(
        "b/package.json",
        "a/package.json",
        r#"{"scripts":{"postinstall":"x"}}"#,
        r#"{"scripts":{}}"#,
    )]);
    assert!(doc.facts.iter().all(|f| f.kind != "install_script_removed"));
}
