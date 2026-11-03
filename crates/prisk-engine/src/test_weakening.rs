//! Test weakening detection (TASK-50).
//!
//! For every changed file in a supported language, finds test functions on
//! both sides of the comparison and reports, per test: whether it was
//! removed, whether it was newly disabled (an `#[ignore]`/`skip` marker
//! added that was not there before), and how its assertion count changed.
//!
//! # What this does and does not claim
//!
//! This detects **weakening**, not **inadequacy**. A test losing an
//! assertion, being disabled, or being removed is a measured fact; it is
//! never translated into a claim like "coverage is now insufficient" or "the
//! remaining tests are inadequate" — exactly as review readiness is never a
//! merge-readiness claim elsewhere in this engine. A test can be legitimately
//! removed (dead code, superseded by a better test) or legitimately
//! simplified; this module surfaces the fact for a reviewer's judgment, not
//! a verdict.
//!
//! # Per-language detection, and why it differs per language
//!
//! Each language marks a test differently at the grammar level — these are
//! not interchangeable patterns, confirmed against real parse trees before
//! coding, not assumed from one language's convention generalizing to
//! another:
//!
//! - **Rust**: a `#[test]` (or `#[tokio::test]`, `#[async_std::test]`, ...:
//!   any attribute whose path's last segment is `test`) attribute is a
//!   **sibling** of the function it marks, not a child of it. `#[ignore]`
//!   is detected the same way. Assertions are `assert!`, `assert_eq!`,
//!   `assert_ne!`, `debug_assert!`, `debug_assert_eq!`, `debug_assert_ne!`
//!   macro invocations.
//! - **Python**: a decorated function is wrapped in a `decorated_definition`
//!   node with the decorators and the function as *children* — structurally
//!   different from Rust's sibling attributes. A test is a function whose
//!   name starts with `test`, or a method whose name starts with `test`
//!   inside a class whose name starts with `Test`. Disabled is a decorator
//!   whose call target or bare name ends in `skip` or is `xfail`.
//!   Assertions are bare `assert` statements and `self.assertXxx(...)`
//!   (unittest-style) method calls.
//! - **JavaScript**: there is no language-level test marker at all — `it`,
//!   `test` and `describe` are plain function calls from a test framework,
//!   not grammar constructs, and the "test function" is almost always an
//!   anonymous arrow function passed as an argument, not a named
//!   declaration. A test is identified by its call's callee name (`it`,
//!   `test`) and named by its string-literal first argument, since there is
//!   usually no identifier to name it by. `it.skip`/`test.skip`/`xit`/
//!   `xtest` are disabled markers. Assertions are `expect(...)` and
//!   `assert`/`assert.equal(...)` calls.

use tree_sitter::{Node, Parser};

use crate::git::ContentLookup;
use crate::snapshot::{CoverageGap, CoverageGapReason};
use crate::syntax::Language;

/// One test's weakening signal, before and after.
#[derive(Debug, Clone)]
pub struct TestFinding {
    /// The test's name or, for JavaScript, its string-literal description.
    pub name: String,
    /// Present on the "before" side.
    pub existed_before: bool,
    /// Present on the "after" side. A test that `existed_before` but is not
    /// `existed_after` was removed.
    pub existed_after: bool,
    /// Disabled (an ignore/skip marker present) on the "after" side, when it
    /// was not disabled (or did not exist) before.
    pub newly_disabled: bool,
    pub assertions_before: Option<u32>,
    pub assertions_after: Option<u32>,
    /// `assertions_after - assertions_before`, against zero on whichever
    /// side is absent, same convention as `syntax::FunctionFinding`.
    pub assertion_delta: i64,
}

/// Per-file test-weakening findings.
#[derive(Debug, Clone)]
pub struct FileFindings {
    pub path: String,
    pub tests: Vec<TestFinding>,
}

/// The outcome of attempting test-weakening analysis on one changed file.
#[derive(Debug)]
pub enum FileOutcome {
    Analyzed(FileFindings),
    Gap(CoverageGap),
    /// Neither side has content to analyze, or the file is not a test file.
    NotApplicable,
}

/// Analyzes one path for test weakening, given its content on both sides —
/// callers construct `before`/`after` the same way they do for
/// [`crate::syntax::analyze_file`].
///
/// Deliberately **not** gated by [`crate::classification::Role::Tests`]:
/// idiomatic Rust keeps tests in a `#[cfg(test)] mod tests { ... }` block
/// inside the production file they test (this engine's own `git.rs`,
/// `syntax.rs` and `indicators.rs` all do exactly this) — a file-level role,
/// which classifies by path alone, would misclassify every one of them as
/// `Production` and silently skip real tests. A test is identified by its
/// own marker (`#[test]`, a `test`-prefixed name, an `it`/`test` call),
/// which is self-selecting regardless of what else lives in the same file.
#[must_use]
pub fn analyze_file(path: &str, before: &ContentLookup, after: &ContentLookup) -> FileOutcome {
    if matches!(before, ContentLookup::Missing) && matches!(after, ContentLookup::Missing) {
        return FileOutcome::NotApplicable;
    }

    if let Some(gap) = gap_for_side(path, before).or_else(|| gap_for_side(path, after)) {
        return FileOutcome::Gap(gap);
    }

    let Some(language) = Language::from_path(path) else {
        return FileOutcome::Gap(CoverageGap {
            path: path.to_string(),
            reason: CoverageGapReason::Unsupported,
            detail: Some("no test-weakening analyzer for this file extension".to_string()),
        });
    };

    let before_text = match extract_text(before) {
        Ok(text) => text,
        Err(gap) => return FileOutcome::Gap(gap_with_path(path, gap)),
    };
    let after_text = match extract_text(after) {
        Ok(text) => text,
        Err(gap) => return FileOutcome::Gap(gap_with_path(path, gap)),
    };

    let before_tests = match before_text {
        Some(text) => match parse_and_find_tests(language, text) {
            Ok(tests) => tests,
            Err(gap) => return FileOutcome::Gap(gap_with_path(path, gap)),
        },
        None => Vec::new(),
    };
    let after_tests = match after_text {
        Some(text) => match parse_and_find_tests(language, text) {
            Ok(tests) => tests,
            Err(gap) => return FileOutcome::Gap(gap_with_path(path, gap)),
        },
        None => Vec::new(),
    };

    FileOutcome::Analyzed(FileFindings {
        path: path.to_string(),
        tests: merge_by_name(&before_tests, &after_tests),
    })
}

// Reuses `syntax`'s content-handling helpers rather than duplicating them —
// identical bound semantics for size/symlink/binary/encoding apply here.
fn gap_for_side(path: &str, lookup: &ContentLookup) -> Option<CoverageGap> {
    match lookup {
        ContentLookup::Symlink => Some(CoverageGap {
            path: path.to_string(),
            reason: CoverageGapReason::Symlink,
            detail: None,
        }),
        ContentLookup::Oversized(size) => Some(CoverageGap {
            path: path.to_string(),
            reason: CoverageGapReason::SizeExceeded,
            detail: Some(format!(
                "{size} bytes exceeds the {}-byte bound",
                crate::git::MAX_CONTENT_BYTES
            )),
        }),
        ContentLookup::Content { binary: true, .. } => Some(CoverageGap {
            path: path.to_string(),
            reason: CoverageGapReason::Binary,
            detail: None,
        }),
        ContentLookup::Missing | ContentLookup::Content { binary: false, .. } => None,
    }
}

fn gap_with_path(path: &str, mut gap: CoverageGap) -> CoverageGap {
    gap.path = path.to_string();
    gap
}

fn extract_text(lookup: &ContentLookup) -> Result<Option<&str>, CoverageGap> {
    match lookup {
        ContentLookup::Content { bytes, .. } => {
            std::str::from_utf8(bytes)
                .map(Some)
                .map_err(|_| CoverageGap {
                    path: String::new(),
                    reason: CoverageGapReason::ParseFailure,
                    detail: Some("content is not valid UTF-8".to_string()),
                })
        }
        ContentLookup::Missing | ContentLookup::Symlink | ContentLookup::Oversized(_) => Ok(None),
    }
}

const PARSE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);
const MAX_WALK_DEPTH: usize = 500;

fn parse_and_find_tests(
    language: Language,
    text: &str,
) -> Result<Vec<(String, bool, u32)>, CoverageGap> {
    let mut parser = Parser::new();
    #[allow(clippy::expect_used)]
    parser
        .set_language(&language.grammar())
        .expect("bundled grammar is always compatible with this tree-sitter version");

    let deadline = std::time::Instant::now() + PARSE_TIMEOUT;
    let mut progress = |_state: &tree_sitter::ParseState| -> std::ops::ControlFlow<()> {
        if std::time::Instant::now() >= deadline {
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    };
    let bytes = text.as_bytes();
    let mut read = |byte_offset: usize, _point: tree_sitter::Point| -> &[u8] {
        bytes.get(byte_offset..).unwrap_or(&[])
    };
    let options = tree_sitter::ParseOptions::new().progress_callback(&mut progress);
    let Some(tree) = parser.parse_with_options(&mut read, None, Some(options)) else {
        return Err(CoverageGap {
            path: String::new(),
            reason: CoverageGapReason::Timeout,
            detail: Some(format!("parse exceeded {}s", PARSE_TIMEOUT.as_secs())),
        });
    };

    let mut tests = Vec::new();
    let mut depth_exceeded = false;
    match language {
        Language::Rust => {
            find_rust_tests(tree.root_node(), bytes, 0, &mut tests, &mut depth_exceeded);
        }
        Language::Python => find_python_tests(
            tree.root_node(),
            bytes,
            None,
            0,
            &mut tests,
            &mut depth_exceeded,
        ),
        Language::JavaScript => {
            find_js_tests(tree.root_node(), bytes, 0, &mut tests, &mut depth_exceeded);
        }
    }
    if depth_exceeded {
        return Err(CoverageGap {
            path: String::new(),
            reason: CoverageGapReason::ParseFailure,
            detail: Some(format!(
                "tree exceeded the {MAX_WALK_DEPTH}-level depth bound"
            )),
        });
    }
    Ok(tests)
}

// --- Rust: sibling attributes mark the following function --------------

const RUST_ASSERTION_MACROS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
];

fn find_rust_tests(
    node: Node<'_>,
    src: &[u8],
    depth: usize,
    out: &mut Vec<(String, bool, u32)>,
    depth_exceeded: &mut bool,
) {
    if depth > MAX_WALK_DEPTH {
        *depth_exceeded = true;
        return;
    }

    // Attributes are walked in declaration order as children of the same
    // parent as the function they mark, so a single forward pass tracking
    // "attributes seen since the last function" correctly associates each
    // attribute block with the function immediately following it.
    let mut pending_is_test = false;
    let mut pending_is_ignored = false;

    for i in 0..node.child_count() {
        let Some(child) = node.child(i) else { continue };
        match child.kind() {
            "attribute_item" => {
                let attr_name = attribute_path_last_segment(child, src);
                if attr_name == Some("test") {
                    pending_is_test = true;
                } else if attr_name == Some("ignore") {
                    pending_is_ignored = true;
                }
            }
            "function_item" => {
                if pending_is_test {
                    let name = child
                        .child_by_field_name("name")
                        .and_then(|n| n.utf8_text(src).ok())
                        .unwrap_or("<anonymous>")
                        .to_string();
                    // Starts at depth 0: `child` here is the test function
                    // itself, not a nested function to skip. `count_*` only
                    // treats depth > 0 encounters of a function node as
                    // nested and skips those.
                    let assertions = count_rust_assertions(child, src, 0, depth_exceeded);
                    out.push((name, pending_is_ignored, assertions));
                }
                pending_is_test = false;
                pending_is_ignored = false;
                find_rust_tests(child, src, depth + 1, out, depth_exceeded);
            }
            _ => {
                pending_is_test = false;
                pending_is_ignored = false;
                find_rust_tests(child, src, depth + 1, out, depth_exceeded);
            }
        }
    }
}

// An attribute's path last segment: `test` for `#[test]`, `test` for
// `#[tokio::test]` (a `scoped_identifier`), `ignore` for `#[ignore]`.
fn attribute_path_last_segment<'a>(attribute_item: Node<'_>, src: &'a [u8]) -> Option<&'a str> {
    let attribute = (0..attribute_item.child_count())
        .filter_map(|i| attribute_item.child(i))
        .find(|c| c.kind() == "attribute")?;
    let path_node = (0..attribute.child_count())
        .filter_map(|i| attribute.child(i))
        .find(|c| matches!(c.kind(), "identifier" | "scoped_identifier"))?;
    if path_node.kind() == "scoped_identifier" {
        path_node
            .child_by_field_name("name")
            .and_then(|n| n.utf8_text(src).ok())
    } else {
        path_node.utf8_text(src).ok()
    }
}

fn count_rust_assertions(
    node: Node<'_>,
    src: &[u8],
    depth: usize,
    depth_exceeded: &mut bool,
) -> u32 {
    if depth > MAX_WALK_DEPTH {
        *depth_exceeded = true;
        return 0;
    }
    // Do not descend into a nested function: its assertions belong to its
    // own test, if it is one, not to this one.
    if node.kind() == "function_item" && depth > 0 {
        return 0;
    }
    let mut count = 0;
    if node.kind() == "macro_invocation" {
        if let Some(name) = node.child(0).and_then(|n| n.utf8_text(src).ok()) {
            if RUST_ASSERTION_MACROS.contains(&name) {
                count += 1;
            }
        }
    }
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            count += count_rust_assertions(child, src, depth + 1, depth_exceeded);
        }
    }
    count
}

// --- Python: decorated_definition wraps decorators + the function --------

fn find_python_tests(
    node: Node<'_>,
    src: &[u8],
    enclosing_class_is_test: Option<bool>,
    depth: usize,
    out: &mut Vec<(String, bool, u32)>,
    depth_exceeded: &mut bool,
) {
    if depth > MAX_WALK_DEPTH {
        *depth_exceeded = true;
        return;
    }

    match node.kind() {
        "class_definition" => {
            let class_name = node
                .child_by_field_name("name")
                .and_then(|n| n.utf8_text(src).ok());
            let is_test_class = class_name.is_some_and(|n| n.starts_with("Test"));
            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    find_python_tests(
                        child,
                        src,
                        Some(is_test_class),
                        depth + 1,
                        out,
                        depth_exceeded,
                    );
                }
            }
        }
        "decorated_definition" => {
            let disabled = (0..node.child_count())
                .filter_map(|i| node.child(i))
                .filter(|c| c.kind() == "decorator")
                .any(|d| decorator_disables(d, src));
            if let Some(function) = (0..node.child_count())
                .filter_map(|i| node.child(i))
                .find(|c| c.kind() == "function_definition")
            {
                record_python_function(
                    function,
                    src,
                    enclosing_class_is_test,
                    disabled,
                    out,
                    depth_exceeded,
                );
            }
        }
        "function_definition" => {
            record_python_function(
                node,
                src,
                enclosing_class_is_test,
                false,
                out,
                depth_exceeded,
            );
            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    find_python_tests(child, src, None, depth + 1, out, depth_exceeded);
                }
            }
        }
        _ => {
            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    find_python_tests(
                        child,
                        src,
                        enclosing_class_is_test,
                        depth + 1,
                        out,
                        depth_exceeded,
                    );
                }
            }
        }
    }
}

fn record_python_function(
    function: Node<'_>,
    src: &[u8],
    enclosing_class_is_test: Option<bool>,
    disabled: bool,
    out: &mut Vec<(String, bool, u32)>,
    depth_exceeded: &mut bool,
) {
    let Some(name) = function
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(src).ok())
    else {
        return;
    };
    let is_test = name.starts_with("test") && (enclosing_class_is_test != Some(false));
    if !is_test {
        return;
    }
    // Starts at depth 0: `function` is the test function itself, not a
    // nested one to skip — same reasoning as the Rust entry call above.
    let assertions = count_python_assertions(function, src, 0, depth_exceeded);
    out.push((name.to_string(), disabled, assertions));
}

fn decorator_disables(decorator: Node<'_>, src: &[u8]) -> bool {
    // `@skip`, `@pytest.mark.skip`, `@pytest.mark.skip(reason=...)`,
    // `@pytest.mark.xfail`, `@unittest.skip(...)` — matched by the last
    // segment of whatever is being called or referenced, not the full path,
    // so any marker module/alias still matches.
    let target = (0..decorator.child_count())
        .filter_map(|i| decorator.child(i))
        .find(|c| matches!(c.kind(), "identifier" | "attribute" | "call"));
    let Some(target) = target else { return false };
    let callee = if target.kind() == "call" {
        target.child_by_field_name("function").unwrap_or(target)
    } else {
        target
    };
    let last_segment = if callee.kind() == "attribute" {
        callee.child_by_field_name("attribute")
    } else {
        Some(callee)
    };
    last_segment
        .and_then(|n| n.utf8_text(src).ok())
        .is_some_and(|name| name == "skip" || name == "xfail")
}

fn count_python_assertions(
    node: Node<'_>,
    src: &[u8],
    depth: usize,
    depth_exceeded: &mut bool,
) -> u32 {
    if depth > MAX_WALK_DEPTH {
        *depth_exceeded = true;
        return 0;
    }
    // Do not descend into a nested function/class: its assertions belong to
    // its own test, if it is one, not to this one.
    if matches!(node.kind(), "function_definition" | "class_definition") && depth > 0 {
        return 0;
    }
    let mut count = u32::from(node.kind() == "assert_statement");
    if node.kind() == "call" {
        if let Some(function) = node.child_by_field_name("function") {
            let name = if function.kind() == "attribute" {
                function.child_by_field_name("attribute")
            } else {
                Some(function)
            };
            if name
                .and_then(|n| n.utf8_text(src).ok())
                .is_some_and(|n| n.starts_with("assert"))
            {
                count += 1;
            }
        }
    }
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            count += count_python_assertions(child, src, depth + 1, depth_exceeded);
        }
    }
    count
}

// --- JavaScript: test functions are call expressions, not declarations --

fn find_js_tests(
    node: Node<'_>,
    src: &[u8],
    depth: usize,
    out: &mut Vec<(String, bool, u32)>,
    depth_exceeded: &mut bool,
) {
    if depth > MAX_WALK_DEPTH {
        *depth_exceeded = true;
        return;
    }

    if node.kind() == "call_expression" {
        if let Some((base, disabled)) = js_test_call_base(node, src) {
            if matches!(base, "it" | "test") {
                let args = node.child_by_field_name("arguments");
                let description = args
                    .and_then(|a| {
                        (0..a.child_count())
                            .filter_map(|i| a.child(i))
                            .find(|c| c.kind() == "string")
                    })
                    .and_then(|s| s.utf8_text(src).ok())
                    .map_or_else(
                        || "<unnamed test>".to_string(),
                        |s| s.trim_matches(['\'', '"']).to_string(),
                    );
                let body = args.and_then(|a| {
                    (0..a.child_count())
                        .filter_map(|i| a.child(i))
                        .find(|c| matches!(c.kind(), "arrow_function" | "function_expression"))
                });
                let assertions = body.map_or(0, |b| {
                    count_js_assertions(b, src, depth + 1, depth_exceeded)
                });
                out.push((description, disabled, assertions));
            }
        }
    }

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            find_js_tests(child, src, depth + 1, out, depth_exceeded);
        }
    }
}

// Returns the call's base name (`it`, `test`, `describe`, ...) and whether
// this specific call form disables the test (`it.skip`, `xit`, `test.skip`,
// `xtest`). `describe`/`xdescribe` are recognized so traversal still
// descends into their body via the normal recursive walk, but are not
// themselves reported as tests.
fn js_test_call_base<'a>(call: Node<'_>, src: &'a [u8]) -> Option<(&'a str, bool)> {
    let callee = call.child_by_field_name("function")?;
    match callee.kind() {
        "identifier" => {
            let name = callee.utf8_text(src).ok()?;
            match name {
                "xit" => Some(("it", true)),
                "xtest" => Some(("test", true)),
                "xdescribe" => Some(("describe", true)),
                "it" | "test" | "describe" => Some((name, false)),
                _ => None,
            }
        }
        "member_expression" => {
            let object = callee.child_by_field_name("object")?.utf8_text(src).ok()?;
            let property = callee
                .child_by_field_name("property")?
                .utf8_text(src)
                .ok()?;
            if !matches!(object, "it" | "test" | "describe") {
                return None;
            }
            let disabled = property == "skip";
            Some((object, disabled))
        }
        _ => None,
    }
}

fn count_js_assertions(node: Node<'_>, src: &[u8], depth: usize, depth_exceeded: &mut bool) -> u32 {
    if depth > MAX_WALK_DEPTH {
        *depth_exceeded = true;
        return 0;
    }
    // Do not descend into a nested test call: its assertions belong to that
    // test, not this one. `describe` bodies are not tests, so still count
    // through them.
    if node.kind() == "call_expression" {
        if let Some((base, _)) = js_test_call_base(node, src) {
            if matches!(base, "it" | "test") && depth > 0 {
                return 0;
            }
        }
    }
    let mut count = 0;
    if node.kind() == "call_expression" {
        let callee = node.child_by_field_name("function");
        let base_identifier = callee.and_then(|c| match c.kind() {
            "identifier" => c.utf8_text(src).ok(),
            "member_expression" => c
                .child_by_field_name("object")
                .and_then(|o| o.utf8_text(src).ok()),
            _ => None,
        });
        if matches!(base_identifier, Some("expect" | "assert")) {
            count += 1;
        }
    }
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            count += count_js_assertions(child, src, depth + 1, depth_exceeded);
        }
    }
    count
}

// --- Merge before/after by name ------------------------------------------

fn merge_by_name(
    before: &[(String, bool, u32)],
    after: &[(String, bool, u32)],
) -> Vec<TestFinding> {
    let mut names: Vec<String> = before.iter().map(|(n, ..)| n.clone()).collect();
    for (name, ..) in after {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }

    names
        .into_iter()
        .map(|name| {
            let before_entry = before.iter().find(|(n, ..)| *n == name);
            let after_entry = after.iter().find(|(n, ..)| *n == name);
            let before_disabled = before_entry.is_some_and(|(_, d, _)| *d);
            let after_disabled = after_entry.is_some_and(|(_, d, _)| *d);
            let before_assertions = before_entry.map(|(_, _, a)| *a);
            let after_assertions = after_entry.map(|(_, _, a)| *a);
            let before_count = i64::from(before_assertions.unwrap_or(0));
            let after_count = i64::from(after_assertions.unwrap_or(0));
            TestFinding {
                name,
                existed_before: before_entry.is_some(),
                existed_after: after_entry.is_some(),
                // Requires the test to have *existed* before, not merely
                // "was not disabled" — a brand-new test that starts out
                // disabled has no prior enabled state to regress from, so it
                // is not "newly" anything.
                newly_disabled: before_entry.is_some()
                    && after_entry.is_some()
                    && after_disabled
                    && !before_disabled,
                assertions_before: before_assertions,
                assertions_after: after_assertions,
                assertion_delta: after_count - before_count,
            }
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn content(text: &str) -> ContentLookup {
        ContentLookup::Content {
            bytes: text.as_bytes().to_vec(),
            binary: false,
        }
    }

    fn only_test(outcome: &FileOutcome) -> &TestFinding {
        match outcome {
            FileOutcome::Analyzed(findings) => {
                assert_eq!(
                    findings.tests.len(),
                    1,
                    "expected exactly one test, got {:?}",
                    findings.tests
                );
                &findings.tests[0]
            }
            other => panic!("expected Analyzed with one test, got {other:?}"),
        }
    }

    // --- Rust -------------------------------------------------------------

    #[test]
    fn rust_marked_test_is_found_with_its_assertions_counted() {
        let outcome = analyze_file(
            "src/lib.rs",
            &ContentLookup::Missing,
            &content("#[test]\nfn it_works() {\n    assert_eq!(1, 1);\n    assert!(true);\n}\n"),
        );
        let t = only_test(&outcome);
        assert_eq!(t.name, "it_works");
        assert_eq!(t.assertions_after, Some(2));
        assert!(!t.newly_disabled);
    }

    #[test]
    fn rust_function_without_a_test_attribute_is_not_found() {
        let outcome = analyze_file(
            "src/lib.rs",
            &ContentLookup::Missing,
            &content("fn helper() {\n    assert_eq!(1, 1);\n}\n"),
        );
        assert!(
            matches!(outcome, FileOutcome::Analyzed(ref f) if f.tests.is_empty()),
            "expected no tests found, got {outcome:?}"
        );
    }

    #[test]
    fn rust_scoped_test_attribute_is_recognized() {
        // `#[tokio::test]` — a scoped attribute path, not a bare identifier
        // like `#[test]`; the last path segment is what is checked.
        let outcome = analyze_file(
            "src/lib.rs",
            &ContentLookup::Missing,
            &content("#[tokio::test]\nasync fn it_works() {\n    assert_eq!(1, 1);\n}\n"),
        );
        let t = only_test(&outcome);
        assert_eq!(t.assertions_after, Some(1));
    }

    #[test]
    fn rust_ignore_attribute_is_a_disabled_marker() {
        let outcome = analyze_file(
            "src/lib.rs",
            &content("#[test]\nfn slow() {\n    assert!(true);\n}\n"),
            &content("#[test]\n#[ignore]\nfn slow() {\n    assert!(true);\n}\n"),
        );
        let t = only_test(&outcome);
        assert!(t.newly_disabled, "expected newly_disabled, got {t:?}");
    }

    #[test]
    fn rust_removed_test_is_reported() {
        let outcome = analyze_file(
            "src/lib.rs",
            &content("#[test]\nfn gone() {\n    assert!(true);\n}\n"),
            &ContentLookup::Missing,
        );
        let t = only_test(&outcome);
        assert!(t.existed_before);
        assert!(!t.existed_after);
    }

    #[test]
    fn rust_assertion_removal_is_a_negative_delta() {
        let outcome = analyze_file(
            "src/lib.rs",
            &content("#[test]\nfn f() {\n    assert!(true);\n    assert_eq!(1, 1);\n}\n"),
            &content("#[test]\nfn f() {\n    assert!(true);\n}\n"),
        );
        let t = only_test(&outcome);
        assert_eq!(t.assertions_before, Some(2));
        assert_eq!(t.assertions_after, Some(1));
        assert_eq!(t.assertion_delta, -1);
    }

    #[test]
    fn rust_inline_test_module_in_a_production_file_is_still_analyzed() {
        // Idiomatic Rust: `#[cfg(test)] mod tests { ... }` inside a file
        // that classification would call Production, not Tests. This must
        // still be found — the whole point of removing the role gate.
        let outcome = analyze_file(
            "src/engine.rs",
            &ContentLookup::Missing,
            &content(
                "pub fn real_logic() -> i32 { 42 }\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    \
                 #[test]\n    fn it_works() {\n        assert_eq!(real_logic(), 42);\n    }\n}\n",
            ),
        );
        let t = only_test(&outcome);
        assert_eq!(t.name, "it_works");
    }

    // --- Python -------------------------------------------------------------

    #[test]
    fn python_test_prefixed_function_is_found() {
        let outcome = analyze_file(
            "test_foo.py",
            &ContentLookup::Missing,
            &content("def test_basic():\n    assert 1 + 1 == 2\n"),
        );
        let t = only_test(&outcome);
        assert_eq!(t.name, "test_basic");
        assert_eq!(t.assertions_after, Some(1));
    }

    #[test]
    fn python_skip_decorator_is_a_disabled_marker() {
        let outcome = analyze_file(
            "test_foo.py",
            &ContentLookup::Missing,
            &content(
                "@pytest.mark.skip(reason=\"broken\")\ndef test_skipped():\n    assert False\n",
            ),
        );
        let FileOutcome::Analyzed(findings) = &outcome else {
            panic!("expected Analyzed, got {outcome:?}");
        };
        assert_eq!(findings.tests.len(), 1);
        // A brand-new test that is already disabled is not "newly" disabled
        // — there is no prior enabled state to regress from.
        assert!(!findings.tests[0].newly_disabled);
    }

    #[test]
    fn python_newly_skipped_test_is_reported() {
        let outcome = analyze_file(
            "test_foo.py",
            &content("def test_x():\n    assert True\n"),
            &content("@pytest.mark.skip(reason=\"flaky\")\ndef test_x():\n    assert True\n"),
        );
        let t = only_test(&outcome);
        assert!(t.newly_disabled);
    }

    #[test]
    fn python_unittest_method_in_a_test_class_is_found() {
        let outcome = analyze_file(
            "test_foo.py",
            &ContentLookup::Missing,
            &content(
                "class TestFoo:\n    def test_method(self):\n        self.assertEqual(1, 1)\n",
            ),
        );
        let t = only_test(&outcome);
        assert_eq!(t.name, "test_method");
        assert_eq!(t.assertions_after, Some(1));
    }

    #[test]
    fn python_test_prefixed_method_in_a_non_test_class_is_excluded() {
        // Matches pytest/unittest discovery convention: a class must be
        // Test-prefixed for its methods to be collected as tests.
        let outcome = analyze_file(
            "helpers.py",
            &ContentLookup::Missing,
            &content("class Helper:\n    def test_like_helper(self):\n        pass\n"),
        );
        assert!(
            matches!(outcome, FileOutcome::Analyzed(ref f) if f.tests.is_empty()),
            "expected no tests found, got {outcome:?}"
        );
    }

    // --- JavaScript -----------------------------------------------------

    #[test]
    fn javascript_test_call_is_found_with_its_assertions_counted() {
        let outcome = analyze_file(
            "f.test.js",
            &ContentLookup::Missing,
            &content("test('adds numbers', () => {\n    expect(1 + 1).toBe(2);\n});\n"),
        );
        let t = only_test(&outcome);
        assert_eq!(t.name, "adds numbers");
        assert_eq!(t.assertions_after, Some(1));
    }

    #[test]
    fn javascript_it_skip_is_a_disabled_marker() {
        let outcome = analyze_file(
            "f.test.js",
            &ContentLookup::Missing,
            &content("it.skip('skipped', () => {\n    expect(true).toBe(true);\n});\n"),
        );
        let FileOutcome::Analyzed(findings) = &outcome else {
            panic!("expected Analyzed, got {outcome:?}");
        };
        assert_eq!(findings.tests.len(), 1);
        assert_eq!(findings.tests[0].name, "skipped");
    }

    #[test]
    fn javascript_xit_is_recognized_as_a_disabled_it() {
        let outcome = analyze_file(
            "f.test.js",
            &content("it('flaky', () => { expect(true).toBe(true); });\n"),
            &content("xit('flaky', () => { expect(true).toBe(true); });\n"),
        );
        let t = only_test(&outcome);
        assert!(t.newly_disabled);
    }

    #[test]
    fn javascript_nested_it_inside_describe_is_found_describe_itself_is_not() {
        let outcome = analyze_file(
            "f.test.js",
            &ContentLookup::Missing,
            &content(
                "describe('suite', () => {\n    it('nested', () => {\n        expect(true).toBe(true);\n    });\n});\n",
            ),
        );
        let FileOutcome::Analyzed(findings) = &outcome else {
            panic!("expected Analyzed, got {outcome:?}");
        };
        assert_eq!(
            findings.tests.len(),
            1,
            "describe itself must not be reported as a test"
        );
        assert_eq!(findings.tests[0].name, "nested");
        assert_eq!(findings.tests[0].assertions_after, Some(1));
    }

    // --- Cross-cutting ----------------------------------------------------

    #[test]
    fn unsupported_extension_is_an_explicit_gap() {
        let outcome = analyze_file("notes.txt", &ContentLookup::Missing, &content("hello"));
        let FileOutcome::Gap(gap) = outcome else {
            panic!("expected Gap, got {outcome:?}");
        };
        assert_eq!(gap.reason, CoverageGapReason::Unsupported);
    }

    #[test]
    fn both_sides_missing_is_not_applicable() {
        let outcome = analyze_file("f.rs", &ContentLookup::Missing, &ContentLookup::Missing);
        assert!(
            matches!(outcome, FileOutcome::NotApplicable),
            "got {outcome:?}"
        );
    }
}
