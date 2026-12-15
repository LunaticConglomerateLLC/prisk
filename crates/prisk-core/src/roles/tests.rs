use super::{classify, language_of};
use crate::model::Role;

#[test]
fn roles_table() {
    let cases: &[(&str, Role)] = &[
        ("src/main.rs", Role::Code),
        ("src/app.ts", Role::Code),
        ("src/app.tsx", Role::Code),
        ("lib/util.py", Role::Code),
        ("cmd/server/main.go", Role::Code),
        ("README.md", Role::Docs),
        ("docs/guide.txt", Role::Docs),
        ("docs/deep/anything.png", Role::Binary),
        ("docs/deep/anything.rst", Role::Docs),
        ("docs/js/widget.js", Role::Docs),
        ("notes.rst", Role::Docs),
        ("tests/test_app.py", Role::Test),
        ("src/app.test.ts", Role::Test),
        ("src/app.spec.js", Role::Test),
        ("src/__tests__/helper.ts", Role::Test),
        ("pkg/app_test.go", Role::Test),
        ("src/test/java/AppTest.java", Role::Test),
        ("tests/fixtures/data.json", Role::Test),
        ("src/__snapshots__/a.snap", Role::Test),
        ("package-lock.json", Role::Lockfile),
        ("web/yarn.lock", Role::Lockfile),
        ("Cargo.lock", Role::Lockfile),
        ("poetry.lock", Role::Lockfile),
        ("package.json", Role::Manifest),
        ("pyproject.toml", Role::Manifest),
        ("requirements.txt", Role::Manifest),
        ("requirements-dev.txt", Role::Manifest),
        ("requirements.in", Role::Manifest),
        ("requirements/dev.txt", Role::Manifest),
        ("requirements/dev.in", Role::Manifest),
        ("requirements-skip/tests-min.txt", Role::Manifest),
        ("sub/Requirements/Base.TXT", Role::Manifest),
        ("requirements/README.md", Role::Docs),
        ("requirements/notes.txt.bak", Role::Other),
        ("tests/requirements/base.txt", Role::Test),
        ("docs/requirements.txt", Role::Manifest),
        ("docs/requirements/docs.txt", Role::Manifest),
        ("notes/required.txt", Role::Docs),
        ("pkg/Cargo.toml", Role::Manifest),
        (".github/workflows/ci.yml", Role::Ci),
        (".circleci/config.yml", Role::Ci),
        (".gitlab-ci.yml", Role::Ci),
        ("Dockerfile", Role::Ci),
        ("config/settings.yaml", Role::Data),
        ("data/table.csv", Role::Data),
        ("logo.png", Role::Binary),
        ("fonts/a.woff2", Role::Binary),
        ("vendor/lib/x.js", Role::Vendored),
        ("node_modules/pkg/index.js", Role::Vendored),
        ("third_party/z/a.c", Role::Vendored),
        ("dist/bundle.js", Role::Generated),
        ("src/app.min.js", Role::Generated),
        ("api/service.pb.go", Role::Generated),
        ("api/service_pb2.py", Role::Generated),
        ("src/schema.generated.ts", Role::Generated),
        ("src/generated/types.ts", Role::Generated),
        (
            "src/Illuminate/Config/.github/workflows/close.yml",
            Role::Ci,
        ),
        ("packages/app/.circleci/config.yml", Role::Ci),
        ("modules/web/testdata/input.php", Role::Test),
        ("pkg/config/testdata/a.yml", Role::Test),
        ("src/__fixtures__/user.json", Role::Test),
        ("src/__mocks__/api.ts", Role::Test),
        ("pkg/fixtures/data.sql", Role::Test),
        ("flake.lock", Role::Lockfile),
        ("tools/prepare_corpus.py.lock", Role::Lockfile),
        ("Makefile", Role::Other),
        ("LICENSE", Role::Docs),
        ("assets/icon.svg", Role::Data),
        ("a/b/unknown.xyz", Role::Other),
    ];
    for (path, expected) in cases {
        assert_eq!(classify(path), *expected, "{path}");
    }
}

#[test]
fn precedence_vendored_beats_test_and_lockfile_beats_manifest() {
    assert_eq!(classify("vendor/tests/a_test.go"), Role::Vendored);
    assert_eq!(classify("tests/package-lock.json"), Role::Lockfile);
    assert_eq!(classify(".github/tests/a.py"), Role::Ci);
}

#[test]
fn classification_is_case_insensitive_on_names_and_extensions() {
    assert_eq!(classify("README.MD"), Role::Docs);
    assert_eq!(classify("SRC/App.TS"), Role::Code);
    assert_eq!(classify("CARGO.LOCK"), Role::Lockfile);
}

#[test]
fn languages() {
    assert_eq!(language_of("a.ts"), Some("typescript"));
    assert_eq!(language_of("a.tsx"), Some("typescript"));
    assert_eq!(language_of("a.mts"), Some("typescript"));
    assert_eq!(language_of("a.js"), Some("javascript"));
    assert_eq!(language_of("a.jsx"), Some("javascript"));
    assert_eq!(language_of("a.mjs"), Some("javascript"));
    assert_eq!(language_of("a.cjs"), Some("javascript"));
    assert_eq!(language_of("a.py"), Some("python"));
    assert_eq!(language_of("a.pyi"), Some("python"));
    assert_eq!(language_of("a.go"), Some("go"));
    assert_eq!(language_of("a.rs"), Some("rust"));
    assert_eq!(language_of("a.java"), Some("java"));
    assert_eq!(language_of("A.PY"), Some("python"));
    assert_eq!(language_of("a.unknown"), None);
    assert_eq!(language_of("Makefile"), None);
    assert_eq!(language_of("dir.py/file"), None);
}

#[test]
fn conventions_added_in_rules_version_3() {
    let cases: &[(&str, Role)] = &[
        ("AUTHORS", Role::Docs),
        ("LICENSE-MIT", Role::Docs),
        ("CHANGELOG", Role::Docs),
        ("sub/NOTICE", Role::Docs),
        ("docs_src/app/tutorial001.py", Role::Docs),
        ("documentation/pages/testing/overview.adoc", Role::Docs),
        ("documentation/pages/testing/helper.py", Role::Docs),
        ("tests/docs/example.md", Role::Test),
        ("crates/core/benches/parse.rs", Role::Test),
        ("src/dockerTest/resources/app.conf", Role::Test),
        ("src/integrationTests/java/App.java", Role::Test),
    ];
    for (path, expected) in cases {
        assert_eq!(classify(path), *expected, "{path}");
    }
}

#[test]
fn near_misses_keep_their_roles() {
    let cases: &[(&str, Role)] = &[
        ("src/history.ts", Role::Code),
        ("src/notice.py", Role::Code),
        ("src/changes.rs", Role::Code),
        ("src/latest/app.ts", Role::Code),
        ("src/contest/app.ts", Role::Code),
        ("src/benchmarks/app.ts", Role::Code),
        ("playground/index.js", Role::Code),
        ("licenses.py", Role::Code),
        ("tests/AUTHORS", Role::Test),
    ];
    for (path, expected) in cases {
        assert_eq!(classify(path), *expected, "{path}");
    }
}

#[test]
fn the_rule_version_changed_with_the_rules() {
    assert_eq!(super::ROLE_RULES_VERSION, 4);
}
