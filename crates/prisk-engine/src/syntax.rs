//! Syntax-aware complexity and structural metrics (TASK-49).
//!
//! For each changed file in a supported language, this module parses the
//! "before" and "after" content, finds every function (qualified by its
//! enclosing `impl`/class where relevant), and reports each function's
//! cyclomatic and cognitive complexity on both sides with a signed delta.
//! Per-function granularity — not a whole-file total — is deliberate: a
//! single file can contain one function that got simpler and another that
//! got much more complex, and averaging that into one number would hide
//! exactly the finding a reviewer needs.
//!
//! # Language support tier
//!
//! Exactly three languages are supported: Rust, Python, JavaScript — the
//! same three grammars validated in M0 (`decision-19`,
//! `docs/reference/backend-evaluation.md`). Every other extension is an
//! explicit [`crate::snapshot::CoverageGapReason::Unsupported`] gap, never a
//! silent skip, per the threat model's "absence of analysis is never
//! absence of risk" invariant.
//!
//! # What "complexity" means here
//!
//! **Cyclomatic complexity** starts at 1 per function and adds 1 for every
//! decision point: `if`/`elif`/`else if` (including `if let`, which the
//! grammars represent with the same node kind as a plain `if`), `while`
//! (including `while let`), `for`, each `match`/`switch` arm, each `except`/
//! `catch` clause, the `?` operator, each ternary/conditional expression,
//! and each short-circuit `&&`/`and`/`||`/`or`. This is the standard
//! decision-point count, not McCabe's graph formula — the two agree for
//! structured code.
//!
//! **Cognitive complexity** is a deliberately simplified approximation of
//! Sonar's Cognitive Complexity: each decision point adds `1 +
//! current_nesting_depth`, where nesting increases by one for every
//! decision/loop construct entered; a logical operator adds a flat `+1`
//! with no nesting increase. This is **not** spec-faithful — in particular,
//! an `else if` chain is treated as additional nesting here, where the full
//! specification keeps it flat. Treat this as a heuristic ranking signal,
//! not a certified score, consistent with every other severity judgment in
//! this engine.
//!
//! # Bounds
//!
//! Every bound below matches `docs/security/threat-model.md`'s resource
//! table and produces the matching `CoverageGapReason`, never a silently
//! low number:
//!
//! - Content over [`crate::git::MAX_CONTENT_BYTES`] (5 MiB): `SizeExceeded`.
//! - Parse time over 2 seconds, enforced via tree-sitter's own progress
//!   callback: `Timeout`.
//! - Tree depth over 500 while walking for functions or complexity:
//!   `ParseFailure` ("recorded as unparsed", per the bounds table).
//! - Non-UTF-8 content: `ParseFailure`.
//! - A symlink on either side: `Symlink`.
//! - Binary content on either side: `Binary`.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use tree_sitter::{Node, ParseState, Parser};

use crate::git::{ContentLookup, MAX_CONTENT_BYTES};
use crate::snapshot::{CoverageGap, CoverageGapReason};

/// Per-file parse timeout, matching the threat model's documented bound.
const PARSE_TIMEOUT: Duration = Duration::from_secs(2);

/// Maximum tree depth walked when finding functions or computing
/// complexity, matching the threat model's documented bound. Enforced by an
/// explicit counter on a bounded recursive walk, per T-3.1 — the bound
/// exists independently of whether this traversal could otherwise overflow
/// the stack.
const MAX_WALK_DEPTH: usize = 500;

/// A supported syntax-analysis language, detected from the file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    Python,
    JavaScript,
}

impl Language {
    /// Detects a supported language from a path's extension, or `None` if
    /// the extension is not in the supported tier.
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let ext = std::path::Path::new(path).extension()?.to_str()?;
        match ext {
            "rs" => Some(Self::Rust),
            "py" | "pyi" => Some(Self::Python),
            "js" | "mjs" | "cjs" => Some(Self::JavaScript),
            _ => None,
        }
    }

    // `pub(crate)`: test_weakening.rs reuses the same grammar lookup rather
    // than duplicating the match arms.
    pub(crate) fn grammar(self) -> tree_sitter::Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        }
    }

    /// The name recorded in evidence and reports, e.g. `"rust"`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Python => "python",
            Self::JavaScript => "javascript",
        }
    }

    fn is_decision_point(self, kind: &str) -> bool {
        match self {
            // `if_expression` and `while_expression` cover both the plain
            // and `let`-pattern forms: tree-sitter-rust uses the same node
            // kind for `if`/`if let` and `while`/`while let`, verified
            // against the real grammar rather than assumed.
            Self::Rust => matches!(
                kind,
                "if_expression"
                    | "while_expression"
                    | "for_expression"
                    | "match_arm"
                    | "try_expression"
            ),
            Self::Python => matches!(
                kind,
                "if_statement"
                    | "elif_clause"
                    | "for_statement"
                    | "while_statement"
                    | "except_clause"
                    | "conditional_expression"
            ),
            Self::JavaScript => matches!(
                kind,
                "if_statement"
                    | "for_statement"
                    | "while_statement"
                    | "switch_case"
                    | "switch_default"
                    | "catch_clause"
                    | "ternary_expression"
            ),
        }
    }

    // A short-circuit logical operator: `&&`/`||` in Rust and JavaScript are
    // a `binary_expression` with the operator as a literal child token;
    // Python has a single dedicated `boolean_operator` node kind covering
    // both `and` and `or`. Both forms were confirmed against real parse
    // trees, not assumed from grammar documentation.
    fn is_logical_operator(self, node: Node<'_>) -> bool {
        match self {
            Self::Rust | Self::JavaScript => {
                node.kind() == "binary_expression"
                    && (0..node.child_count()).any(|i| {
                        node.child(i)
                            .is_some_and(|c| c.kind() == "&&" || c.kind() == "||")
                    })
            }
            Self::Python => node.kind() == "boolean_operator",
        }
    }

    /// Whether `kind` is a function/method definition: a boundary where a
    /// new top-level complexity count starts, and where an *enclosing*
    /// function's own walk stops descending (a nested function is reported
    /// separately, never folded into its parent's count).
    fn is_function_boundary(self, kind: &str) -> bool {
        match self {
            Self::Rust => kind == "function_item",
            Self::Python => kind == "function_definition",
            Self::JavaScript => matches!(kind, "function_declaration" | "method_definition"),
        }
    }

    // The enclosing type/class name, if `node` is a container that should
    // qualify the functions nested inside it (`Type::method`,
    // `Class.method`). Confirmed against real parse trees: Rust's
    // `impl_item` exposes its Self type as a `type_identifier` child (no
    // named field for it), while Python's `class_definition` and
    // JavaScript's `class_declaration` both expose a `name` field directly.
    fn container_name<'a>(self, node: Node<'_>, src: &'a [u8]) -> Option<&'a str> {
        let kind = node.kind();
        match (self, kind) {
            (Self::Rust, "impl_item") => (0..node.child_count())
                .filter_map(|i| node.child(i))
                .find(|c| c.kind() == "type_identifier")
                .and_then(|n| n.utf8_text(src).ok()),
            (Self::Python, "class_definition") | (Self::JavaScript, "class_declaration") => node
                .child_by_field_name("name")
                .and_then(|n| n.utf8_text(src).ok()),
            _ => None,
        }
    }

    fn qualify(self, container: &str, name: &str) -> String {
        match self {
            Self::Rust => format!("{container}::{name}"),
            Self::Python | Self::JavaScript => format!("{container}.{name}"),
        }
    }
}

/// Cyclomatic and cognitive complexity for one function, on one side of a
/// comparison.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Complexity {
    pub cyclomatic: u32,
    pub cognitive: u32,
}

/// One function's complexity, before and after, with the signed delta.
///
/// `before`/`after` is `None` when the function did not exist on that side
/// (a newly added or fully removed function) — the delta is still always a
/// concrete number, computed against zero on the missing side, so a reader
/// never has to special-case "no prior value" to interpret the sign.
#[derive(Debug, Clone)]
pub struct FunctionFinding {
    /// Qualified name, e.g. `bar` at the top level or `Foo::bar` /
    /// `Foo.bar` inside an `impl`/class.
    pub name: String,
    pub before: Option<Complexity>,
    pub after: Option<Complexity>,
    pub cyclomatic_delta: i64,
    pub cognitive_delta: i64,
}

/// Per-file syntax findings: one entry per function found on either side.
#[derive(Debug, Clone)]
pub struct FileFindings {
    pub path: String,
    pub language: &'static str,
    pub functions: Vec<FunctionFinding>,
}

/// The outcome of attempting syntax analysis on one changed file.
#[derive(Debug)]
pub enum FileOutcome {
    /// Analysis completed; `functions` may be empty (e.g. a file with no
    /// functions at all) without that being a gap.
    Analyzed(FileFindings),
    /// Analysis could not be completed; recorded as an explicit coverage
    /// gap rather than silently producing no findings.
    Gap(CoverageGap),
    /// Neither side has blob content to analyze as source text (e.g. a
    /// submodule gitlink). Not a gap: there was never source text here to
    /// analyze, so nothing was skipped.
    NotApplicable,
}

/// Analyzes one path given its content on both sides of a comparison.
///
/// `before`/`after` come from [`crate::git::Repository::blob_content_at_commit`]
/// or [`crate::git::Repository::blob_content_in_index`] — this function is
/// itself content-source-agnostic, so the same logic serves ref-to-ref and
/// staged comparisons alike.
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
            detail: Some("no syntax analyzer for this file extension".to_string()),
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

    let before_functions = match before_text {
        Some(text) => match parse_and_find_functions(language, text) {
            Ok(functions) => functions,
            Err(gap) => return FileOutcome::Gap(gap_with_path(path, gap)),
        },
        None => Vec::new(),
    };
    let after_functions = match after_text {
        Some(text) => match parse_and_find_functions(language, text) {
            Ok(functions) => functions,
            Err(gap) => return FileOutcome::Gap(gap_with_path(path, gap)),
        },
        None => Vec::new(),
    };

    FileOutcome::Analyzed(FileFindings {
        path: path.to_string(),
        language: language.name(),
        functions: merge_by_name(&before_functions, &after_functions),
    })
}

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
                "{size} bytes exceeds the {MAX_CONTENT_BYTES}-byte bound"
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

// A gap without a path yet — the path is filled in by the caller, since
// this is produced deep inside parsing logic that does not carry it.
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
        // `Missing` is the normal case; `Symlink`/`Oversized` are already
        // filtered out by `gap_for_side` before this is ever called.
        ContentLookup::Missing | ContentLookup::Symlink | ContentLookup::Oversized(_) => Ok(None),
    }
}

fn parse_and_find_functions(
    language: Language,
    text: &str,
) -> Result<Vec<(String, Complexity)>, CoverageGap> {
    let tree = parse_tree(language, text)?;
    let bytes = text.as_bytes();

    let mut functions = Vec::new();
    let mut depth_exceeded = false;
    find_functions(
        language,
        tree.root_node(),
        bytes,
        None,
        0,
        &mut functions,
        &mut depth_exceeded,
    );
    if depth_exceeded {
        return Err(CoverageGap {
            path: String::new(),
            reason: CoverageGapReason::ParseFailure,
            detail: Some(format!(
                "tree exceeded the {MAX_WALK_DEPTH}-level depth bound"
            )),
        });
    }

    let mut out = Vec::with_capacity(functions.len());
    for (name, node) in functions {
        let mut cyclomatic = 1u32;
        let mut cognitive = 0u32;
        let mut inner_depth_exceeded = false;
        walk_body(
            language,
            node,
            0,
            0,
            &mut cyclomatic,
            &mut cognitive,
            &mut inner_depth_exceeded,
        );
        if inner_depth_exceeded {
            return Err(CoverageGap {
                path: String::new(),
                reason: CoverageGapReason::ParseFailure,
                detail: Some(format!(
                    "tree exceeded the {MAX_WALK_DEPTH}-level depth bound"
                )),
            });
        }
        out.push((
            name,
            Complexity {
                cyclomatic,
                cognitive,
            },
        ));
    }
    Ok(out)
}

pub(crate) fn parse_tree(language: Language, text: &str) -> Result<tree_sitter::Tree, CoverageGap> {
    let mut parser = Parser::new();
    // Every `Language` variant maps to a grammar bundled at compile time
    // (decision-19); `set_language` can only fail for a version mismatch
    // between the grammar and this `tree-sitter` release, which a passing
    // build already rules out — not a runtime possibility for any input.
    #[allow(clippy::expect_used)]
    parser
        .set_language(&language.grammar())
        .expect("bundled grammar is always compatible with this tree-sitter version");

    let deadline = Instant::now() + PARSE_TIMEOUT;
    let mut progress = |_state: &ParseState| -> ControlFlow<()> {
        if Instant::now() >= deadline {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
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

    Ok(tree)
}

// Finds every function/method in the tree, qualifying nested ones by their
// enclosing `impl`/class. Bounded, explicitly recursive traversal: depth is
// checked on every call and the walk stops (not panics) past the bound, per
// T-3.1.
fn find_functions<'a>(
    language: Language,
    node: Node<'a>,
    src: &'a [u8],
    qualifier: Option<&str>,
    depth: usize,
    out: &mut Vec<(String, Node<'a>)>,
    depth_exceeded: &mut bool,
) {
    if depth > MAX_WALK_DEPTH {
        *depth_exceeded = true;
        return;
    }

    let kind = node.kind();
    if language.is_function_boundary(kind) {
        let name = node
            .child_by_field_name("name")
            .and_then(|n| n.utf8_text(src).ok())
            .unwrap_or("<anonymous>");
        let qualified_name = match qualifier {
            Some(container) => language.qualify(container, name),
            None => name.to_string(),
        };
        out.push((qualified_name, node));
    }

    let new_qualifier = language
        .container_name(node, src)
        .map(ToString::to_string)
        .or_else(|| qualifier.map(ToString::to_string));

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            find_functions(
                language,
                child,
                src,
                new_qualifier.as_deref(),
                depth + 1,
                out,
                depth_exceeded,
            );
        }
    }
}

// Computes one function's complexity by walking its body, stopping at
// nested function boundaries (those are counted separately, never folded
// into an enclosing function's total).
fn walk_body(
    language: Language,
    node: Node<'_>,
    depth: usize,
    nesting: usize,
    cyclomatic: &mut u32,
    cognitive: &mut u32,
    depth_exceeded: &mut bool,
) {
    if depth > MAX_WALK_DEPTH {
        *depth_exceeded = true;
        return;
    }

    let kind = node.kind();
    let child_nesting = if language.is_decision_point(kind) {
        *cyclomatic += 1;
        *cognitive += 1 + u32::try_from(nesting).unwrap_or(u32::MAX);
        nesting + 1
    } else if language.is_logical_operator(node) {
        *cyclomatic += 1;
        *cognitive += 1;
        nesting
    } else {
        nesting
    };

    for i in 0..node.child_count() {
        let Some(child) = node.child(i) else { continue };
        // A nested function is its own top-level complexity count, found
        // separately by `find_functions`; do not descend into it here.
        if language.is_function_boundary(child.kind()) {
            continue;
        }
        walk_body(
            language,
            child,
            depth + 1,
            child_nesting,
            cyclomatic,
            cognitive,
            depth_exceeded,
        );
    }
}

// Merges before/after function lists by qualified name into the final
// findings, computing each delta against zero on whichever side is absent.
fn merge_by_name(
    before: &[(String, Complexity)],
    after: &[(String, Complexity)],
) -> Vec<FunctionFinding> {
    let mut names: Vec<String> = before.iter().map(|(n, _)| n.clone()).collect();
    for (name, _) in after {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }

    names
        .into_iter()
        .map(|name| {
            let before_complexity = before.iter().find(|(n, _)| *n == name).map(|(_, c)| *c);
            let after_complexity = after.iter().find(|(n, _)| *n == name).map(|(_, c)| *c);
            let before_cyc = i64::from(before_complexity.map_or(0, |c| c.cyclomatic));
            let after_cyc = i64::from(after_complexity.map_or(0, |c| c.cyclomatic));
            let before_cog = i64::from(before_complexity.map_or(0, |c| c.cognitive));
            let after_cog = i64::from(after_complexity.map_or(0, |c| c.cognitive));
            FunctionFinding {
                name,
                before: before_complexity,
                after: after_complexity,
                cyclomatic_delta: after_cyc - before_cyc,
                cognitive_delta: after_cog - before_cog,
            }
        })
        .collect()
}

#[cfg(test)]
// A failed `unwrap`/`expect` in a test is the test failing loudly, which is
// exactly the desired behaviour — the workspace's deny-by-default lint is
// for product code.
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn content(text: &str) -> ContentLookup {
        ContentLookup::Content {
            bytes: text.as_bytes().to_vec(),
            binary: false,
        }
    }

    fn only_function(outcome: FileOutcome) -> FunctionFinding {
        match outcome {
            FileOutcome::Analyzed(findings) => {
                assert_eq!(
                    findings.functions.len(),
                    1,
                    "expected exactly one function, got {:?}",
                    findings.functions
                );
                findings
                    .functions
                    .into_iter()
                    .next()
                    .expect("checked len == 1")
            }
            other => panic!("expected Analyzed with one function, got {other:?}"),
        }
    }

    // --- Rust decision-point constructs, each verified in isolation -----

    #[test]
    fn baseline_is_one_with_no_branches() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn simple() -> i32 { 42 }"),
        ));
        let after = f.after.expect("after side present");
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 1,
                cognitive: 0
            }
        );
    }

    #[test]
    fn single_if_adds_one_cyclomatic_and_one_cognitive() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn one_if(x: i32) -> i32 { if x > 0 { return x; } 0 }"),
        ));
        let after = f.after.expect("after side present");
        // baseline 1 + one decision point; cognitive = 1 + nesting(0).
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    #[test]
    fn single_while_adds_one_cyclomatic_and_one_cognitive() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn w() { let mut i = 0; while i < 10 { i += 1; } }"),
        ));
        let after = f.after.expect("after side present");
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    #[test]
    fn single_for_adds_one_cyclomatic_and_one_cognitive() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn l() { for i in 0..10 { println!(\"{i}\"); } }"),
        ));
        let after = f.after.expect("after side present");
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    #[test]
    fn two_match_arms_add_one_each() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn m(x: i32) -> i32 { match x { 0 => 1, _ => 2 } }"),
        ));
        let after = f.after.expect("after side present");
        // baseline 1 + two arms, each at nesting 0.
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 3,
                cognitive: 2
            }
        );
    }

    #[test]
    fn try_operator_adds_one_cyclomatic_and_one_cognitive() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn t(v: Vec<i32>) -> Option<i32> { let x = v.first()?; Some(*x) }"),
        ));
        let after = f.after.expect("after side present");
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    #[test]
    fn logical_and_adds_one_flat_with_no_nesting_increase() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn a(x: i32) -> bool { x > 0 && x < 10 }"),
        ));
        let after = f.after.expect("after side present");
        // No decision point here (no if/while/etc.), just one logical
        // operator: flat +1 to both, no nesting weight.
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    #[test]
    fn logical_or_adds_one_flat_with_no_nesting_increase() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn o(x: i32) -> bool { x > 0 || x < -10 }"),
        ));
        let after = f.after.expect("after side present");
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    #[test]
    fn genuinely_nested_if_increases_cognitive_weight_by_depth() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn n(x: i32, y: i32) -> i32 { if x > 0 { if y > 0 { return 1; } } 0 }"),
        ));
        let after = f.after.expect("after side present");
        // Outer if: nesting 0 -> cognitive += 1. Inner if, genuinely inside
        // the outer's block: nesting 1 -> cognitive += 2. Cyclomatic is
        // baseline 1 + two decision points = 3.
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 3,
                cognitive: 3
            }
        );
    }

    #[test]
    fn else_if_chain_is_a_documented_simplification_not_flat() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content(
                "fn chain(x: i32) -> i32 {
                    if x > 2 { 1 }
                    else if x > 1 { 2 }
                    else if x > 0 { 3 }
                    else { 0 }
                }",
            ),
        ));
        let after = f.after.expect("after side present");
        // Three `if_expression` nodes, each nested one level deeper inside
        // the previous one's `else_clause` per the real grammar (verified
        // against a live parse, not assumed) — cyclomatic = 1 + 3 = 4,
        // cognitive = 1 + 2 + 3 = 6. The full Cognitive Complexity
        // specification would keep an else-if chain flat (would score 3);
        // this module's documented simplification does not, by design.
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 4,
                cognitive: 6
            }
        );
    }

    // --- Nested functions are counted separately, never folded in -------

    #[test]
    fn nested_function_is_reported_separately_not_folded_into_outer() {
        let outcome = analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content(
                "fn outer(x: i32) -> i32 {
                    fn inner(y: i32) -> i32 { if y > 0 { 1 } else { 0 } }
                    if x > 0 { inner(x) } else { inner(-x) }
                }",
            ),
        );
        let FileOutcome::Analyzed(findings) = outcome else {
            panic!("expected Analyzed, got {outcome:?}");
        };
        assert_eq!(findings.functions.len(), 2);
        let outer = findings
            .functions
            .iter()
            .find(|f| f.name == "outer")
            .expect("outer present");
        let inner = findings
            .functions
            .iter()
            .find(|f| f.name == "inner")
            .expect("inner present");
        // Each has exactly one `if` of its own; if inner's were folded into
        // outer's count, outer would show 3, not 2.
        assert_eq!(
            outer.after.expect("present"),
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
        assert_eq!(
            inner.after.expect("present"),
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    // --- Qualification by enclosing impl/class --------------------------

    #[test]
    fn rust_impl_method_is_qualified_by_its_type() {
        let outcome = analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content(
                "struct Foo;
                impl Foo {
                    fn bar(&self, x: i32) -> i32 { if x > 0 { 1 } else { 0 } }
                }",
            ),
        );
        let FileOutcome::Analyzed(findings) = outcome else {
            panic!("expected Analyzed, got {outcome:?}");
        };
        assert_eq!(findings.functions.len(), 1);
        assert_eq!(findings.functions[0].name, "Foo::bar");
    }

    #[test]
    fn python_class_method_is_qualified_by_its_class() {
        let outcome = analyze_file(
            "f.py",
            &ContentLookup::Missing,
            &content("class Foo:\n    def bar(self, x):\n        if x > 0:\n            return 1\n        return 0\n"),
        );
        let FileOutcome::Analyzed(findings) = outcome else {
            panic!("expected Analyzed, got {outcome:?}");
        };
        assert_eq!(findings.functions.len(), 1);
        assert_eq!(findings.functions[0].name, "Foo.bar");
        assert_eq!(
            findings.functions[0].after.expect("present"),
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    #[test]
    fn python_elif_and_boolean_operator_and_except_are_decision_points() {
        let f = only_function(analyze_file(
            "f.py",
            &ContentLookup::Missing,
            &content(
                "def f(x):\n    if x > 2:\n        pass\n    elif x > 0 and x < 2:\n        pass\n    try:\n        pass\n    except ValueError:\n        pass\n",
            ),
        ));
        let after = f.after.expect("present");
        // `elif_clause` is a *child* of `if_statement` in this grammar, so
        // it inherits the nesting bump exactly like Rust's else-if chains:
        // if (nesting 0, cog += 1), elif (nesting 1, cog += 2), the
        // boolean_operator inside elif's condition (flat +1, independent of
        // nesting), except_clause — a sibling of try's block, not nested
        // under the if/elif at all (nesting 0, cog += 1).
        // Cyclomatic = 1 (baseline) + if + elif + boolean_op + except = 5.
        // Cognitive = 1 + 2 + 1 + 1 = 5.
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 5,
                cognitive: 5
            }
        );
    }

    #[test]
    fn javascript_class_method_is_qualified_by_its_class() {
        let outcome = analyze_file(
            "f.js",
            &ContentLookup::Missing,
            &content("class Foo {\n    bar(x) {\n        if (x > 0) { return 1; }\n        return 0;\n    }\n}\n"),
        );
        let FileOutcome::Analyzed(findings) = outcome else {
            panic!("expected Analyzed, got {outcome:?}");
        };
        assert_eq!(findings.functions.len(), 1);
        assert_eq!(findings.functions[0].name, "Foo.bar");
        assert_eq!(
            findings.functions[0].after.expect("present"),
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
    }

    #[test]
    fn javascript_switch_and_ternary_and_catch_are_decision_points() {
        let f = only_function(analyze_file(
            "f.js",
            &ContentLookup::Missing,
            &content(
                "function f(x) {\n    switch (x) {\n        case 1: break;\n        default: break;\n    }\n    try {} catch (e) {}\n    return x > 0 ? 1 : 0;\n}\n",
            ),
        ));
        let after = f.after.expect("present");
        // switch_case, switch_default, catch_clause, ternary_expression:
        // four decision points, all at nesting 0.
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 5,
                cognitive: 4
            }
        );
    }

    // --- Before/after deltas ---------------------------------------------

    #[test]
    fn added_function_has_no_before_and_a_delta_against_zero() {
        let f = only_function(analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &content("fn new_fn(x: i32) -> i32 { if x > 0 { 1 } else { 0 } }"),
        ));
        assert!(f.before.is_none());
        assert_eq!(f.cyclomatic_delta, 2);
        assert_eq!(f.cognitive_delta, 1);
    }

    #[test]
    fn removed_function_has_no_after_and_a_negative_delta() {
        let f = only_function(analyze_file(
            "f.rs",
            &content("fn gone(x: i32) { let mut i = 0; while i < x { i += 1; } }"),
            &ContentLookup::Missing,
        ));
        assert!(f.after.is_none());
        assert_eq!(f.cyclomatic_delta, -2);
        assert_eq!(f.cognitive_delta, -1);
    }

    #[test]
    fn modified_function_delta_reflects_added_complexity() {
        let f = only_function(analyze_file(
            "f.rs",
            &content("fn f(x: i32) -> i32 { if x > 0 { 1 } else { 0 } }"),
            &content(
                "fn f(x: i32) -> i32 { if x > 0 { let mut i = 0; while i < x { i += 1; } 1 } else { 0 } }",
            ),
        ));
        let before = f.before.expect("before present");
        let after = f.after.expect("after present");
        assert_eq!(
            before,
            Complexity {
                cyclomatic: 2,
                cognitive: 1
            }
        );
        // if (nesting0, +1/+1) + while nested inside the if's block
        // (nesting1, +1 cyc / +2 cog): cyclomatic = 1+1+1=3, cognitive=1+2=3.
        assert_eq!(
            after,
            Complexity {
                cyclomatic: 3,
                cognitive: 3
            }
        );
        assert_eq!(f.cyclomatic_delta, 1);
        assert_eq!(f.cognitive_delta, 2);
    }

    // --- Coverage gaps, one per bound ------------------------------------

    #[test]
    fn both_sides_missing_is_not_applicable_not_a_gap() {
        let outcome = analyze_file("f.rs", &ContentLookup::Missing, &ContentLookup::Missing);
        assert!(
            matches!(outcome, FileOutcome::NotApplicable),
            "got {outcome:?}"
        );
    }

    #[test]
    fn unsupported_extension_is_an_explicit_gap() {
        let outcome = analyze_file("notes.txt", &ContentLookup::Missing, &content("hello"));
        let FileOutcome::Gap(gap) = outcome else {
            panic!("expected Gap, got {outcome:?}");
        };
        assert_eq!(gap.reason, CoverageGapReason::Unsupported);
        assert_eq!(gap.path, "notes.txt");
    }

    #[test]
    fn binary_content_is_a_gap_even_with_a_supported_extension() {
        let outcome = analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &ContentLookup::Content {
                bytes: vec![0, 1, 2, 3],
                binary: true,
            },
        );
        let FileOutcome::Gap(gap) = outcome else {
            panic!("expected Gap, got {outcome:?}");
        };
        assert_eq!(gap.reason, CoverageGapReason::Binary);
    }

    #[test]
    fn oversized_content_is_a_gap() {
        let outcome = analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &ContentLookup::Oversized(6_000_000),
        );
        let FileOutcome::Gap(gap) = outcome else {
            panic!("expected Gap, got {outcome:?}");
        };
        assert_eq!(gap.reason, CoverageGapReason::SizeExceeded);
    }

    #[test]
    fn symlink_is_a_gap() {
        let outcome = analyze_file("f.rs", &ContentLookup::Missing, &ContentLookup::Symlink);
        let FileOutcome::Gap(gap) = outcome else {
            panic!("expected Gap, got {outcome:?}");
        };
        assert_eq!(gap.reason, CoverageGapReason::Symlink);
    }

    #[test]
    fn invalid_utf8_content_is_a_parse_failure_gap() {
        let outcome = analyze_file(
            "f.rs",
            &ContentLookup::Missing,
            &ContentLookup::Content {
                bytes: vec![0xFF, 0xFE, 0xFD],
                binary: false,
            },
        );
        let FileOutcome::Gap(gap) = outcome else {
            panic!("expected Gap, got {outcome:?}");
        };
        assert_eq!(gap.reason, CoverageGapReason::ParseFailure);
    }

    #[test]
    fn pathologically_deep_nesting_is_a_parse_failure_gap_not_a_stack_overflow() {
        let depth = 600;
        let mut src = String::from("fn f() {\n");
        src.push_str(&"if true {\n".repeat(depth));
        src.push_str(&"}\n".repeat(depth));
        src.push_str("}\n");

        let outcome = analyze_file("f.rs", &ContentLookup::Missing, &content(&src));
        let FileOutcome::Gap(gap) = outcome else {
            panic!("expected Gap, got a result that means it did not actually hit the bound: {outcome:?}");
        };
        assert_eq!(gap.reason, CoverageGapReason::ParseFailure);
    }

    #[test]
    fn language_is_detected_from_extension() {
        assert_eq!(Language::from_path("a.rs"), Some(Language::Rust));
        assert_eq!(Language::from_path("a.py"), Some(Language::Python));
        assert_eq!(Language::from_path("a.pyi"), Some(Language::Python));
        assert_eq!(Language::from_path("a.js"), Some(Language::JavaScript));
        assert_eq!(Language::from_path("a.mjs"), Some(Language::JavaScript));
        assert_eq!(Language::from_path("a.ts"), None);
        assert_eq!(Language::from_path("a.jsx"), None);
        assert_eq!(Language::from_path("Makefile"), None);
    }
}
