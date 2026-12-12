use super::{deleted_test_file, diff, TEST_WEAKENING_RULES_VERSION};
use crate::limits::{Budget, Limits};
use crate::pack::{extract, lang_of, Signals};

fn signals(path: &str, src: &str) -> Signals {
    extract(
        lang_of(path).unwrap(),
        src.as_bytes(),
        true,
        &mut Budget::new(&Limits::default()),
    )
    .unwrap()
    .signals
    .unwrap()
}

fn facts(path: &str, base: Option<&str>, head: Option<&str>) -> Vec<String> {
    let base = base.map(|s| signals(path, s));
    let head = head.map(|s| signals(path, s));
    let mut out: Vec<String> = crate::facts::finalize(diff(base.as_ref(), head.as_ref(), path))
        .into_iter()
        .map(|f| format!("{} {} {:?}", f.kind, f.subject, f.head_span))
        .collect();
    out.sort();
    out
}

#[test]
fn removed_assertions_are_counted() {
    let out = facts(
        "a.test.js",
        Some("expect(a).toBe(1);\nexpect(b).toBe(2);\n"),
        Some("expect(a).toBe(1);\n"),
    );
    assert_eq!(out, ["assertions_removed assertions None"]);
    let fact = crate::facts::finalize(diff(
        Some(&signals(
            "a.test.js",
            "expect(a).toBe(1);\nexpect(b).toBe(2);\n",
        )),
        Some(&signals("a.test.js", "expect(a).toBe(1);\n")),
        "a.test.js",
    ))
    .remove(0);
    assert_eq!(
        fact.values
            .get("before")
            .and_then(crate::canon::Json::as_int),
        Some(2)
    );
    assert_eq!(
        fact.values
            .get("after")
            .and_then(crate::canon::Json::as_int),
        Some(1)
    );
    assert_eq!(fact.detector, "test_weakening");
    assert_eq!(fact.detector_version, TEST_WEAKENING_RULES_VERSION);
}

#[test]
fn added_assertions_and_unchanged_files_are_silent() {
    assert!(facts(
        "a.test.js",
        Some("expect(a).toBe(1);\n"),
        Some("expect(a).toBe(1);\nexpect(b).toBe(1);\n")
    )
    .is_empty());
    assert!(facts(
        "a.test.js",
        Some("expect(a).toBe(1);\n"),
        Some("expect(a).toBe(1);\n")
    )
    .is_empty());
}

#[test]
fn marker_spans_are_only_given_when_the_marker_is_new_to_the_file() {
    let out = facts(
        "a.test.js",
        Some("it.skip('a', f);\nit('b', f);\n"),
        Some("it.skip('a', f);\nit.skip('c', f);\nit.only('b', f);\nxit('d', f);\n"),
    );
    assert_eq!(
        out,
        [
            "focus_marker_added it.only Some((3, 3))",
            "skip_marker_added it.skip None",
            "skip_marker_added xit Some((4, 4))",
        ]
    );
}

#[test]
fn markers_in_a_new_file_count_from_zero() {
    let out = facts(
        "test_a.py",
        None,
        Some("import pytest\n@pytest.mark.skip\ndef test_a(): pass\n"),
    );
    assert_eq!(out, ["skip_marker_added pytest.mark.skip Some((2, 2))"]);
}

#[test]
fn weak_expectations_are_loosening_only_against_an_existing_file() {
    let loosened = facts(
        "a.test.js",
        Some("expect(a).toBe(1);\n"),
        Some("expect(a).toBeTruthy();\n"),
    );
    assert_eq!(loosened, ["expectation_loosened weak_expectations None"]);
    assert!(facts("a.test.js", None, Some("expect(a).toBeTruthy();\n")).is_empty());
    assert!(facts(
        "test_a.py",
        Some("assert x == 1\n"),
        Some("assert x == 1\n")
    )
    .is_empty());
    assert_eq!(
        facts("test_a.py", Some("assert x == 1\n"), Some("assert True\n")),
        [
            "assertions_removed assertions None",
            "expectation_loosened weak_expectations None"
        ]
        .iter()
        .filter(|s| s.starts_with("expectation"))
        .map(ToString::to_string)
        .collect::<Vec<_>>()
    );
}

#[test]
fn a_deleted_file_is_reported_by_path_alone() {
    let fact = crate::facts::finalize(vec![deleted_test_file("tests/a.rs")]).remove(0);
    assert_eq!(fact.kind, "test_file_deleted");
    assert_eq!(fact.subject, "file");
    assert_eq!(fact.path, "tests/a.rs");
    assert!(facts("a.test.js", Some("expect(a).toBe(1);\n"), None).is_empty());
}
