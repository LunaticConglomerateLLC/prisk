use super::{assess, AssessError};
use crate::changeset::{Blob, ChangeSet, ChangedFile, DiffParams, LineStats, Side};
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
