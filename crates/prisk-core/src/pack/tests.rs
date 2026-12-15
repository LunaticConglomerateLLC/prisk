use super::{extract, lang_of, Extracted, Lang, MarkerClass, PackError};
use crate::limits::{Budget, Limits};

fn run(path: &str, src: &str, signals: bool) -> Result<Extracted, PackError> {
    let lang = lang_of(path).unwrap();
    extract(
        lang,
        src.as_bytes(),
        signals,
        &mut Budget::new(&Limits::default()),
    )
}

fn ok(path: &str, src: &str) -> Extracted {
    run(path, src, false).unwrap()
}

fn names(x: &Extracted) -> Vec<String> {
    x.defs
        .iter()
        .map(|d| format!("{} {}", d.kind, d.name))
        .collect()
}

fn def<'a>(x: &'a Extracted, name: &str) -> &'a super::Definition {
    x.defs.iter().find(|d| d.name == name).unwrap()
}

#[test]
fn languages_follow_the_extension() {
    for (path, lang) in [
        ("a.ts", Lang::TypeScript),
        ("a.mts", Lang::TypeScript),
        ("a.cts", Lang::TypeScript),
        ("a.tsx", Lang::Tsx),
        ("a.js", Lang::JavaScript),
        ("a.jsx", Lang::JavaScript),
        ("a.mjs", Lang::JavaScript),
        ("a.cjs", Lang::JavaScript),
        ("a.py", Lang::Python),
        ("a.pyi", Lang::Python),
        ("DIR/A.PY", Lang::Python),
    ] {
        assert_eq!(lang_of(path), Some(lang), "{path}");
    }
    assert_eq!(lang_of("a.rs"), None);
    assert_eq!(lang_of("noext"), None);
}

#[test]
fn javascript_definitions_with_qualified_names() {
    let x = ok(
        "a.js",
        "function a(){}\nclass B { m(){} static s(){} get g(){return 1} f = () => 1 }\nconst c = () => 1;\nlet d = function(){};\nfunction* gen(){}\n",
    );
    assert_eq!(
        names(&x),
        [
            "function a",
            "class B",
            "method B.m",
            "method B.s",
            "method B.g",
            "method B.f",
            "function c",
            "function d",
            "function gen",
        ]
    );
}

#[test]
fn definitions_report_one_based_inclusive_line_spans() {
    let x = ok("a.js", "// c\n\nfunction a(){\n  return 1;\n}\n");
    assert_eq!(def(&x, "a").span, (3, 5));
}

#[test]
fn duplicate_names_get_ordinal_suffixes() {
    let x = ok(
        "a.js",
        "function a(){}\nfunction a(){ return 1 }\nfunction a(){ return 2 }\n",
    );
    assert_eq!(names(&x), ["function a", "function a#2", "function a#3"]);
}

#[test]
fn javascript_exports() {
    let x = ok(
        "a.js",
        "export function f(){}\nexport default class {}\nexport const g = () => 1;\nconst a = 1, b = 2;\nexport { a, b as c };\nexport class K {}\nfunction hidden(){}\n",
    );
    let exports: Vec<&str> = x.exports.iter().map(String::as_str).collect();
    assert_eq!(exports, ["K", "a", "c", "default", "f", "g"]);
    assert!(names(&x).contains(&"function f".to_owned()));
    assert!(names(&x).contains(&"function hidden".to_owned()));
}

#[test]
fn javascript_star_reexports_are_recorded_as_wildcards_not_names() {
    let x = ok(
        "a.ts",
        "export * from './a';\nexport * from \"./b\";\nexport * as ns from './c';\nexport { d } from './d';\n",
    );
    let wildcards: Vec<&str> = x.wildcards.iter().map(String::as_str).collect();
    assert_eq!(wildcards, ["./a", "./b"]);
    let exports: Vec<&str> = x.exports.iter().map(String::as_str).collect();
    assert_eq!(exports, ["d", "ns"]);
}

#[test]
fn python_all_built_from_other_modules_is_a_wildcard() {
    let x = ok(
        "a.py",
        "from . import sub\n__all__ = ['a']\n__all__ += sub.__all__\n__all__ = sub.__all__ + ['b']\n",
    );
    let wildcards: Vec<&str> = x.wildcards.iter().map(String::as_str).collect();
    assert_eq!(wildcards, ["__all__"]);
    let exports: Vec<&str> = x.exports.iter().map(String::as_str).collect();
    assert_eq!(exports, ["a"]);
}

#[test]
fn files_without_wildcard_exports_record_none() {
    assert!(ok("a.js", "export const a = 1;\n").wildcards.is_empty());
    assert!(ok("a.py", "__all__ = ['a']\n").wildcards.is_empty());
}

#[test]
fn comments_and_whitespace_do_not_change_digests() {
    let a = ok("a.js", "function f(a, b) { return a + b; }\n");
    let b = ok(
        "a.js",
        "// leading\nfunction   f( a ,\n b ) {\n  /* why */ return a   +   b; // sum\n}\n",
    );
    assert_eq!(def(&a, "f").signature, def(&b, "f").signature);
    assert_eq!(def(&a, "f").body, def(&b, "f").body);
}

#[test]
fn signature_and_body_changes_are_told_apart() {
    let base = ok("a.js", "function f(a) { return a; }\n");
    let params = ok("a.js", "function f(a, b) { return a; }\n");
    let body = ok("a.js", "function f(a) { return a + 1; }\n");
    assert_ne!(def(&base, "f").signature, def(&params, "f").signature);
    assert_eq!(def(&base, "f").body, def(&params, "f").body);
    assert_eq!(def(&base, "f").signature, def(&body, "f").signature);
    assert_ne!(def(&base, "f").body, def(&body, "f").body);
}

#[test]
fn async_modifier_and_arrow_expression_bodies_are_tracked() {
    let sync = ok("a.js", "const f = (a) => a;\n");
    let asynchronous = ok("a.js", "const f = async (a) => a;\n");
    let body = ok("a.js", "const f = (a) => a + 1;\n");
    assert_ne!(def(&sync, "f").signature, def(&asynchronous, "f").signature);
    assert_ne!(def(&sync, "f").body, def(&body, "f").body);
    assert_eq!(def(&sync, "f").signature, def(&body, "f").signature);
}

#[test]
fn class_body_digest_ignores_member_functions() {
    let a = ok("a.js", "class C extends P { x = 1; m(){ return 1 } }\n");
    let b = ok("a.js", "class C extends P { x = 1; m(){ return 2 } }\n");
    let c = ok("a.js", "class C extends Q { x = 1; m(){ return 1 } }\n");
    let d = ok("a.js", "class C extends P { x = 2; m(){ return 1 } }\n");
    assert_eq!(def(&a, "C").body, def(&b, "C").body);
    assert_ne!(def(&a, "C").signature, def(&c, "C").signature);
    assert_ne!(def(&a, "C").body, def(&d, "C").body);
    assert_ne!(def(&a, "C.m").body, def(&b, "C.m").body);
}

#[test]
fn typescript_types_are_part_of_the_signature() {
    let a = ok(
        "a.ts",
        "export function f(a: number): string { return ''; }\n",
    );
    let b = ok(
        "a.ts",
        "export function f(a: number): number { return 1; }\n",
    );
    assert_ne!(def(&a, "f").signature, def(&b, "f").signature);
    let abstract_class = ok(
        "a.ts",
        "abstract class A { abstract m(): void; n(): void {} }\n",
    );
    assert!(names(&abstract_class).contains(&"class A".to_owned()));
    assert!(names(&abstract_class).contains(&"method A.n".to_owned()));
}

#[test]
fn tsx_parses_jsx() {
    let x = ok("a.tsx", "export const A = () => <div>{1}</div>;\n");
    assert_eq!(names(&x), ["function A"]);
    assert!(x.exports.contains("A"));
}

#[test]
fn syntax_errors_are_reported_not_guessed() {
    for (path, src) in [
        ("a.js", "function ("),
        ("a.ts", "const x: = ;"),
        ("a.py", "def f(:\n"),
        ("a.js", "let x = 1;\n}}}\n"),
    ] {
        assert!(
            matches!(run(path, src, false), Err(PackError::Syntax)),
            "{src}"
        );
    }
}

#[test]
fn node_budget_exhaustion_is_reported() {
    let limits = Limits {
        max_node_visits: 3,
        ..Limits::default()
    };
    let mut budget = Budget::new(&limits);
    let result = extract(
        Lang::JavaScript,
        b"function a(){ return 1 + 2 + 3 }\n",
        false,
        &mut budget,
    );
    assert!(matches!(result, Err(PackError::Nodes)));
}

#[test]
fn python_definitions_classes_and_methods() {
    let x = ok(
        "a.py",
        "def f(a): return a\nclass C(B):\n    x = 1\n    def m(self): pass\n    class Inner:\n        def deep(self): pass\nasync def g(): pass\n",
    );
    assert_eq!(
        names(&x),
        [
            "function f",
            "class C",
            "method C.m",
            "class C.Inner",
            "method C.Inner.deep",
            "function g"
        ]
    );
}

#[test]
fn python_decorators_are_part_of_the_signature() {
    let a = ok("a.py", "@cache\ndef f(): pass\n");
    let b = ok("a.py", "@cache(1)\ndef f(): pass\n");
    let c = ok("a.py", "def f(): pass\n");
    assert_ne!(def(&a, "f").signature, def(&b, "f").signature);
    assert_ne!(def(&a, "f").signature, def(&c, "f").signature);
    assert_eq!(def(&a, "f").body, def(&c, "f").body);
}

#[test]
fn python_comments_do_not_change_digests_but_docstrings_do() {
    let a = ok("a.py", "def f(a):\n    return a\n");
    let b = ok("a.py", "def f(a):\n    # note\n    return a  # trailing\n");
    let c = ok("a.py", "def f(a):\n    \"\"\"doc\"\"\"\n    return a\n");
    assert_eq!(def(&a, "f").body, def(&b, "f").body);
    assert_ne!(def(&a, "f").body, def(&c, "f").body);
}

#[test]
fn python_nested_functions_belong_to_the_enclosing_body() {
    let x = ok(
        "a.py",
        "def f():\n    def inner(): pass\n    return inner\n",
    );
    assert_eq!(names(&x), ["function f"]);
}

#[test]
fn python_all_lists_exports() {
    let x = ok(
        "a.py",
        "__all__ = ['a', \"b\"]\n__all__ += ['c']\nother = ['z']\n",
    );
    let exports: Vec<&str> = x.exports.iter().map(String::as_str).collect();
    assert_eq!(exports, ["a", "b", "c"]);
}

#[test]
fn javascript_signals() {
    let src = "
expect(a).toBe(1);
expect.assertions(1);
assert.equal(a, 1);
expect(x).toBeTruthy();
expect(a).toEqual(expect.anything());
it.skip('s', () => {});
xit('x', () => {});
it.only('o', () => {});
fit('f', () => {});
describe.skip('d', () => {});
";
    let s = run("a.test.js", src, true).unwrap().signals.unwrap();
    assert_eq!(s.assertions, 4);
    assert_eq!(s.weak, 2);
    let marker = |name: &str| s.markers.get(name).map(|m| (m.class, m.count));
    assert_eq!(marker("it.skip"), Some((MarkerClass::Skip, 1)));
    assert_eq!(marker("xit"), Some((MarkerClass::Skip, 1)));
    assert_eq!(marker("describe.skip"), Some((MarkerClass::Skip, 1)));
    assert_eq!(marker("it.only"), Some((MarkerClass::Focus, 1)));
    assert_eq!(marker("fit"), Some((MarkerClass::Focus, 1)));
    assert_eq!(s.markers.len(), 5);
    assert!(s.markers.get("it.skip").unwrap().first.0 >= 6);
}

#[test]
fn python_signals() {
    let src = "
import pytest, unittest

@pytest.mark.skip
def a(): pass

@pytest.mark.skipif(True, reason='x')
def b(): pass

@unittest.expectedFailure
def c(): pass

class T(unittest.TestCase):
    def test_x(self):
        assert x
        assert True
        self.assertEqual(a, b)
        self.assertTrue(True)
        with pytest.raises(E):
            pass
        pytest.skip('s')
        self.skipTest('t')
";
    let s = run("test_a.py", src, true).unwrap().signals.unwrap();
    assert_eq!(s.assertions, 5);
    assert_eq!(s.weak, 2);
    for name in [
        "pytest.mark.skip",
        "pytest.mark.skipif",
        "unittest.expectedFailure",
        "pytest.skip",
        "self.skipTest",
    ] {
        let marker = s.markers.get(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(
            (marker.class, marker.count),
            (MarkerClass::Skip, 1),
            "{name}"
        );
    }
    assert_eq!(s.markers.len(), 5);
}

#[test]
fn signals_are_absent_unless_requested() {
    assert!(ok("a.test.js", "expect(a).toBe(1);\n").signals.is_none());
}

#[test]
fn pathological_nesting_does_not_crash() {
    let depth = 30_000;
    let js = format!("{}{}\n", "[".repeat(depth), "]".repeat(depth));
    let py = format!("x = {}{}\n", "(".repeat(depth), ")".repeat(depth));
    for (path, src) in [("a.js", js), ("a.py", py)] {
        let result = run(path, &src, true);
        assert!(matches!(
            result,
            Ok(_) | Err(PackError::Nodes | PackError::Syntax)
        ));
    }
}

#[test]
fn deeply_nested_calls_are_linear_work() {
    // Asking a tree-sitter node for its parent walks down from the root, so a
    // signal pass that did so for every call took minutes on this input.
    let depth = 16_000;
    let src = format!("{}{}\n", "f(".repeat(depth), ")".repeat(depth));
    for path in ["a.py", "a.js"] {
        let result = run(path, &src, true);
        assert!(matches!(
            result,
            Ok(_) | Err(PackError::Nodes | PackError::Syntax)
        ));
    }
}

#[test]
fn a_call_inside_a_decorator_is_counted_once() {
    let src = "@pytest.mark.skipif(True)\ndef a(): pass\n\ndef b():\n    pytest.skip('x')\n";
    let s = run("test_a.py", src, true).unwrap().signals.unwrap();
    let count = |name: &str| s.markers.get(name).map(|m| m.count);
    assert_eq!(count("pytest.mark.skipif"), Some(1));
    assert_eq!(count("pytest.skip"), Some(1));
}

#[test]
fn language_is_decided_by_the_final_dot_of_the_last_segment_on_every_platform() {
    assert_eq!(lang_of("src/x.py\\"), None);
    assert_eq!(lang_of("src.py/readme"), None);
    assert_eq!(lang_of(".py"), None);
    assert_eq!(lang_of("a/B.PY"), Some(Lang::Python));
}
