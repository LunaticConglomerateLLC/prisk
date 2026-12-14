use super::{diff, DEFINITIONS_RULES_VERSION};
use crate::limits::{Budget, Limits};
use crate::pack::{extract, lang_of, Extracted};

fn parse(path: &str, src: &str) -> Extracted {
    extract(
        lang_of(path).unwrap(),
        src.as_bytes(),
        false,
        &mut Budget::new(&Limits::default()),
    )
    .unwrap()
}

fn kinds(path: &str, base: Option<&str>, head: Option<&str>) -> Vec<String> {
    let base = base.map(|s| parse(path, s));
    let head = head.map(|s| parse(path, s));
    let mut out: Vec<String> = diff(base.as_ref(), head.as_ref(), path)
        .into_iter()
        .map(|d| {
            let fact = crate::facts::finalize(vec![d]).remove(0);
            format!(
                "{} {} {:?} {:?}",
                fact.kind, fact.subject, fact.base_span, fact.head_span
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn identical_sources_have_no_facts() {
    let src = "export function f(a) { return a; }\nclass C { m() {} }\n";
    assert!(kinds("a.js", Some(src), Some(src)).is_empty());
}

#[test]
fn added_and_removed_definitions_carry_one_sided_spans() {
    let facts = kinds(
        "a.js",
        Some("function gone() {}\n"),
        Some("function fresh() {}\n"),
    );
    assert_eq!(
        facts,
        [
            "definition_added function:fresh None Some((1, 1))",
            "definition_removed function:gone Some((1, 1)) None",
        ]
    );
}

#[test]
fn signature_and_body_changes_are_separate_facts() {
    let facts = kinds(
        "a.js",
        Some("function f(a) {\n return a;\n}\n"),
        Some("function f(a, b) {\n return a;\n}\n"),
    );
    assert_eq!(
        facts,
        ["definition_signature_changed function:f Some((1, 3)) Some((1, 3))"]
    );
    let facts = kinds(
        "a.js",
        Some("function f(a) { return a; }\n"),
        Some("function f(a, b) { return b; }\n"),
    );
    assert_eq!(facts.len(), 2);
    assert!(facts[0].starts_with("definition_body_changed"));
    assert!(facts[1].starts_with("definition_signature_changed"));
}

#[test]
fn comment_only_and_formatting_only_changes_are_not_facts() {
    let facts = kinds(
        "a.py",
        Some("def f(a):\n    return a\n"),
        Some("# why\ndef f(a):\n\n    return a  # same\n"),
    );
    assert!(facts.is_empty());
}

#[test]
fn a_new_or_deleted_file_adds_or_removes_every_definition() {
    assert_eq!(
        kinds(
            "a.py",
            None,
            Some("def f(): pass\nclass C:\n    def m(self): pass\n")
        ),
        [
            "definition_added class:C None Some((2, 3))",
            "definition_added function:f None Some((1, 1))",
            "definition_added method:C.m None Some((3, 3))",
        ]
    );
    assert_eq!(kinds("a.py", Some("def f(): pass\n"), None).len(), 1);
}

#[test]
fn kind_is_part_of_the_identity() {
    let facts = kinds("a.js", Some("function X() {}\n"), Some("class X {}\n"));
    assert_eq!(
        facts,
        [
            "definition_added class:X None Some((1, 1))",
            "definition_removed function:X Some((1, 1)) None",
        ]
    );
}

#[test]
fn export_changes_are_reported_by_name() {
    let facts = kinds(
        "a.js",
        Some("export const a = 1;\nexport const b = 2;\n"),
        Some("export const b = 2;\nexport const c = 3;\n"),
    );
    assert_eq!(
        facts,
        ["export_added c None None", "export_removed a None None",]
    );
}

// Reduced from vite commit 999a1ed8df (packages/vite/src/node/index.ts): an
// `export *` is replaced by the same names written out. The names were
// already public, so no export was added.
#[test]
fn replacing_a_star_reexport_by_explicit_names_adds_no_export() {
    let facts = kinds(
        "index.ts",
        Some("export * from './publicUtils';\nexport { build } from './build';\n"),
        Some(
            "export { build } from './build';\nexport { esbuildVersion } from 'esbuild';\nexport { loadEnv, mergeConfig } from './utils';\n",
        ),
    );
    assert_eq!(
        facts,
        [
            "export_declaration_added esbuildVersion None None",
            "export_declaration_added loadEnv None None",
            "export_declaration_added mergeConfig None None",
            "export_wildcard_removed ./publicUtils None None",
        ]
    );
    assert!(!facts.iter().any(|f| f.starts_with("export_added")));
}

// The export statements this commit touched, as they appear in the commit. The
// public surface did not change, and a per-file analysis cannot show that it did.
#[test]
fn the_vite_publicutils_merge_reports_no_export_added() {
    let kept = "export { createServerHotChannel } from './server/hmr'\nexport type { ModuleRunnerTransformOptions } from './ssr/ssrTransform'\n";
    let base = format!("{kept}\nexport * from './publicUtils'\n");
    let head = format!(
        "{kept}\nexport {{\n  VERSION as version,\n  DEFAULT_CLIENT_MAIN_FIELDS as defaultClientMainFields,\n  defaultAllowedOrigins,\n}} from './constants'\nexport {{ version as esbuildVersion }} from 'esbuild'\nexport {{\n  normalizePath,\n  mergeConfig,\n}} from './utils'\nexport {{\n  isFileServingAllowed,\n  isFileLoadingAllowed,\n}} from './server/middlewares/static'\nexport {{ loadEnv, resolveEnvPrefix }} from './env'\n"
    );
    let facts = kinds("packages/vite/src/node/index.ts", Some(&base), Some(&head));
    assert!(
        facts.iter().all(|f| !f.starts_with("export_added")),
        "{facts:#?}"
    );
    assert!(facts.contains(&"export_wildcard_removed ./publicUtils None None".to_owned()));
    for name in [
        "esbuildVersion",
        "loadEnv",
        "mergeConfig",
        "defaultClientMainFields",
    ] {
        assert!(
            facts.contains(&format!("export_declaration_added {name} None None")),
            "{name}: {facts:#?}"
        );
    }
}

#[test]
fn names_declared_beside_an_unchanged_star_reexport_are_unresolved() {
    let src = "export * from './x';\n";
    let facts = kinds(
        "a.ts",
        Some(src),
        Some("export * from './x';\nexport const k = 1;\n"),
    );
    assert_eq!(facts, ["export_declaration_added k None None"]);
}

#[test]
fn names_dropped_while_a_star_reexport_remains_are_unresolved() {
    let facts = kinds(
        "a.ts",
        Some("export const k = 1;\n"),
        Some("export * from './x';\n"),
    );
    assert_eq!(
        facts,
        [
            "export_declaration_removed k None None",
            "export_wildcard_added ./x None None",
        ]
    );
}

#[test]
fn a_new_star_reexport_is_reported_without_guessing_names() {
    let facts = kinds(
        "a.js",
        Some("export const a = 1;\n"),
        Some("export const a = 1;\nexport * from './more';\n"),
    );
    assert_eq!(facts, ["export_wildcard_added ./more None None"]);
}

#[test]
fn a_star_reexport_in_a_new_or_deleted_file_does_not_hide_names() {
    let src = "export * from './x';\nexport const k = 1;\n";
    assert_eq!(
        kinds("a.ts", None, Some(src)),
        [
            "export_added k None None",
            "export_wildcard_added ./x None None"
        ]
    );
    assert_eq!(
        kinds("a.ts", Some(src), None),
        [
            "export_removed k None None",
            "export_wildcard_removed ./x None None"
        ]
    );
}

#[test]
fn a_dynamic_python_all_makes_name_changes_unresolved() {
    let facts = kinds(
        "a.py",
        Some("__all__ = sub.__all__\n"),
        Some("__all__ = ['a']\n"),
    );
    assert_eq!(
        facts,
        [
            "export_declaration_added a None None",
            "export_wildcard_removed __all__ None None",
        ]
    );
}

#[test]
fn explicit_export_changes_without_wildcards_keep_their_meaning() {
    let facts = kinds(
        "a.ts",
        Some("export { a } from './a';\n"),
        Some("export { a, b } from './a';\n"),
    );
    assert_eq!(facts, ["export_added b None None"]);
}

#[test]
fn definition_facts_record_the_definition_kind() {
    let head = parse("a.py", "class C:\n    def m(self): pass\n");
    let drafts = diff(None, Some(&head), "a.py");
    let facts = crate::facts::finalize(drafts);
    let method = facts.iter().find(|f| f.subject == "method:C.m").unwrap();
    assert_eq!(method.detector, "definitions");
    assert_eq!(method.detector_version, DEFINITIONS_RULES_VERSION);
    assert_eq!(
        method
            .values
            .get("definition_kind")
            .and_then(|v| v.as_str()),
        Some("method")
    );
    assert_eq!(
        method.values.get("name").and_then(|v| v.as_str()),
        Some("C.m")
    );
}
