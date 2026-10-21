//! Multi-role change classification.
//!
//! Classifies a changed path into a [`Role`] by path alone — no file content
//! is read here. Content-based signals (for example, a "generated, do not
//! edit" header comment) belong to syntax analysis, not acquisition-adjacent
//! classification.
//!
//! Classification overrides are descriptive configuration under
//! `decision-16` — "declaring a directory to be generated code" is that
//! decision's own worked example — so they are legitimately supplied from the
//! candidate branch, not restricted to protected base-branch policy the way
//! resource bounds or rule enablement are.

/// The role a changed path plays in the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Application or library source code.
    Production,
    /// Test code or test fixtures.
    Tests,
    /// Documentation.
    Docs,
    /// Configuration not covered by a more specific role.
    Config,
    /// CI/CD, containerization, or infrastructure-as-code.
    Infra,
    /// Database schema or migrations.
    Database,
    /// Dependency manifests and lockfiles.
    Dependencies,
    /// Output of a code generator, recognized by directory or filename
    /// convention. This does **not** inspect file content; a generator that
    /// writes to an unrecognized path is not detected here.
    Generated,
    /// Nothing else matched.
    Unknown,
}

/// A user-supplied classification override.
///
/// Overrides are checked before every built-in rule, in the order given, and
/// the first match wins. See the module documentation for why these are
/// accepted from the candidate branch.
#[derive(Debug, Clone, Copy)]
pub struct Override<'a> {
    /// The pattern to match a path against. See [`matches_pattern`] for the
    /// supported syntax.
    pub pattern: &'a str,
    /// The role to assign when `pattern` matches.
    pub role: Role,
}

/// Whether `pattern` matches `path`.
///
/// This is deliberately not a full glob engine, to avoid a dependency and a
/// new source of matching bugs for a feature that exists to be an escape
/// hatch, not a configuration language:
///
/// - A pattern starting with `*.` matches by extension (`*.proto` matches
///   `api/v1/service.proto`).
/// - A pattern ending with `/` matches any path with that directory prefix
///   (`generated/` matches `generated/client.rs`).
/// - Anything else matches the path exactly.
#[must_use]
pub fn matches_pattern(pattern: &str, path: &str) -> bool {
    if let Some(extension) = pattern.strip_prefix("*.") {
        path.rsplit('.').next() == Some(extension)
    } else if let Some(prefix) = pattern.strip_suffix('/') {
        path == prefix || path.starts_with(&format!("{prefix}/"))
    } else {
        path == pattern
    }
}

/// Classifies `path` into a [`Role`], consulting `overrides` first.
///
/// `path` is expected relative to the repository root, using `/` as the
/// separator — the same form Git itself reports in a diff, regardless of
/// host OS.
#[must_use]
pub fn classify(path: &str, overrides: &[Override<'_>]) -> Role {
    for over in overrides {
        if matches_pattern(over.pattern, path) {
            return over.role;
        }
    }

    // Precedence below is deliberate and tested: a single path can satisfy
    // more than one rule (a lockfile under tests/, a Dockerfile under
    // docs/examples/), and the order decides which wins. Tests ranks above
    // every content-type rule because "this is part of the test suite" is
    // the more actionable classification for review purposes, regardless of
    // what the file otherwise looks like.
    if is_test_path(path) {
        return Role::Tests;
    }
    if is_generated_path(path) {
        return Role::Generated;
    }
    if is_dependency_path(path) {
        return Role::Dependencies;
    }
    if is_database_path(path) {
        return Role::Database;
    }
    if is_infra_path(path) {
        return Role::Infra;
    }
    if is_config_path(path) {
        return Role::Config;
    }
    if is_docs_path(path) {
        return Role::Docs;
    }
    if is_production_path(path) {
        return Role::Production;
    }
    Role::Unknown
}

fn components(path: &str) -> impl Iterator<Item = &str> {
    path.split('/')
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn extension(path: &str) -> Option<&str> {
    let name = file_name(path);
    // A leading dot (".gitignore") is a dotfile, not an extension.
    let name = name.strip_prefix('.').unwrap_or(name);
    name.rsplit_once('.').map(|(_, ext)| ext)
}

fn has_any_extension(path: &str, extensions: &[&str]) -> bool {
    extension(path).is_some_and(|ext| extensions.contains(&ext))
}

fn has_path_component(path: &str, names: &[&str]) -> bool {
    components(path).any(|c| names.contains(&c))
}

// Git reports paths relative to the repository root using `/`, independent
// of OS; per the threat model (T-1.3), such paths are compared as raw bytes
// and never case-folded for a classification decision. clippy's suggested
// fix — matching extensions case-insensitively via `Path::extension` — would
// violate that, so the lint is overridden here rather than applied.
#[allow(clippy::case_sensitive_file_extension_comparisons)]
fn is_test_path(path: &str) -> bool {
    if has_path_component(path, &["test", "tests", "__tests__", "spec", "specs"]) {
        return true;
    }
    let name = file_name(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.starts_with("test_")
        || stem.ends_with("_test")
        || stem.ends_with(".test")
        || stem.starts_with("Test")
        || stem.ends_with("Test")
        || stem.ends_with("_spec")
        || stem.ends_with(".spec")
}

fn is_generated_path(path: &str) -> bool {
    if has_path_component(
        path,
        &["generated", "gen", "dist", "build", "__generated__"],
    ) {
        return true;
    }
    let name = file_name(path);
    name.ends_with(".pb.go")
        || name.ends_with("_pb2.py")
        || name.ends_with(".g.dart")
        || name.ends_with(".generated.ts")
}

fn is_dependency_path(path: &str) -> bool {
    const KNOWN_FILES: &[&str] = &[
        "Cargo.toml",
        "Cargo.lock",
        "package.json",
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "go.mod",
        "go.sum",
        "requirements.txt",
        "Pipfile",
        "Pipfile.lock",
        "poetry.lock",
        "pyproject.toml",
        "Gemfile",
        "Gemfile.lock",
        "composer.json",
        "composer.lock",
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "gradle.lockfile",
    ];
    if KNOWN_FILES.contains(&file_name(path)) {
        return true;
    }
    has_path_component(path, &["vendor", "node_modules"])
}

fn is_database_path(path: &str) -> bool {
    if has_path_component(path, &["migrations", "migration", "migrate"]) {
        return true;
    }
    has_any_extension(path, &["sql"]) || matches!(file_name(path), "schema.rb" | "schema.prisma")
}

fn is_infra_path(path: &str) -> bool {
    if has_path_component(
        path,
        &[
            ".github",
            ".gitlab",
            "terraform",
            "k8s",
            "kubernetes",
            "helm",
            "ansible",
        ],
    ) {
        return true;
    }
    let name = file_name(path);
    name.starts_with("Dockerfile")
        || name.starts_with("docker-compose")
        || name == "Makefile"
        || has_any_extension(path, &["tf", "tfvars"])
}

fn is_config_path(path: &str) -> bool {
    let name = file_name(path);
    if name.starts_with('.') && !name.starts_with("..") {
        // A dotfile not already claimed by a more specific rule (infra,
        // dependencies) is treated as configuration — `.gitignore`,
        // `.editorconfig`, `.env.example`, and similar.
        return true;
    }
    if has_path_component(path, &["config", "conf", "settings"]) {
        return true;
    }
    has_any_extension(path, &["yml", "yaml", "toml", "ini", "cfg", "env"])
}

/// Well-known top-level documentation filenames, matched exactly or with a
/// `.` (extension, e.g. `LICENSE.md`) or `-` (variant, e.g. `LICENSE-MIT`)
/// separator — never as a bare prefix, which would also match an unrelated
/// file such as `LICENSE_IMAGE.psd`.
const WELL_KNOWN_DOC_NAMES: &[&str] = &[
    "README",
    "CHANGELOG",
    "LICENSE",
    "CONTRIBUTING",
    "CODE_OF_CONDUCT",
];

fn is_docs_path(path: &str) -> bool {
    if has_path_component(path, &["docs", "doc"]) {
        return true;
    }
    let name = file_name(path);
    if WELL_KNOWN_DOC_NAMES.iter().any(|known| {
        name == *known
            || name.starts_with(&format!("{known}."))
            || name.starts_with(&format!("{known}-"))
    }) {
        return true;
    }
    has_any_extension(path, &["md", "mdx", "rst", "adoc"])
}

fn is_production_path(path: &str) -> bool {
    const SOURCE_EXTENSIONS: &[&str] = &[
        "rs", "py", "js", "jsx", "mjs", "cjs", "ts", "tsx", "go", "java", "kt", "kts", "rb", "php",
        "c", "h", "cc", "cpp", "hpp", "cs", "swift", "scala", "clj", "ex", "exs", "erl", "hs",
        "ml", "fs", "lua", "sh", "bash", "zsh",
    ];
    has_any_extension(path, SOURCE_EXTENSIONS)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn production_code_across_languages() {
        for path in [
            "src/lib.rs",
            "app/models/user.py",
            "src/components/Button.tsx",
            "cmd/server/main.go",
            "src/main/java/com/example/App.java",
        ] {
            assert_eq!(classify(path, &[]), Role::Production, "path: {path}");
        }
    }

    #[test]
    fn test_code_by_directory_and_naming_convention() {
        for path in [
            "tests/integration_test.rs",
            "src/__tests__/button.test.tsx",
            "spec/user_spec.rb",
            "app/test_helpers.py",
            "pkg/foo/foo_test.go",
        ] {
            assert_eq!(classify(path, &[]), Role::Tests, "path: {path}");
        }
    }

    #[test]
    fn docs_by_directory_extension_and_well_known_filename() {
        for path in ["docs/index.md", "README.md", "CHANGELOG.md", "guide.rst"] {
            assert_eq!(classify(path, &[]), Role::Docs, "path: {path}");
        }
    }

    #[test]
    fn config_by_dotfile_directory_and_extension() {
        for path in [
            ".editorconfig",
            "config/app.yaml",
            "settings/db.toml",
            "service.ini",
        ] {
            assert_eq!(classify(path, &[]), Role::Config, "path: {path}");
        }
    }

    #[test]
    fn infra_by_ci_container_and_iac_paths() {
        for path in [
            ".github/workflows/ci.yml",
            "Dockerfile",
            "docker-compose.yaml",
            "terraform/main.tf",
            "Makefile",
        ] {
            assert_eq!(classify(path, &[]), Role::Infra, "path: {path}");
        }
    }

    #[test]
    fn database_by_migrations_directory_and_sql_extension() {
        for path in [
            "migrations/0001_init.sql",
            "db/migrate/20260101_create_users.rb",
            "prisma/schema.prisma",
        ] {
            assert_eq!(classify(path, &[]), Role::Database, "path: {path}");
        }
    }

    #[test]
    fn dependencies_by_well_known_manifest_and_lockfile_names() {
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            "package.json",
            "go.sum",
            "vendor/github.com/pkg/errors/errors.go",
        ] {
            assert_eq!(classify(path, &[]), Role::Dependencies, "path: {path}");
        }
    }

    #[test]
    fn generated_by_directory_and_filename_convention() {
        for path in [
            "generated/client.rs",
            "dist/bundle.js",
            "api/v1/service.pb.go",
            "proto/message_pb2.py",
        ] {
            assert_eq!(classify(path, &[]), Role::Generated, "path: {path}");
        }
    }

    #[test]
    fn unrecognized_paths_are_unknown_not_misclassified() {
        for path in ["LICENSE_IMAGE.psd", "assets/logo.ai", "data/raw_dump"] {
            assert_eq!(classify(path, &[]), Role::Unknown, "path: {path}");
        }
    }

    #[test]
    fn well_known_filename_prefix_does_not_match_an_unrelated_name() {
        // Regression: a bare `starts_with` check previously classified this
        // as Docs because it begins with "LICENSE", even though it is an
        // unrelated image file.
        assert_eq!(classify("LICENSE_IMAGE.psd", &[]), Role::Unknown);
        // But the legitimate variants must still match.
        for path in ["LICENSE", "LICENSE.md", "LICENSE-MIT", "README.rst"] {
            assert_eq!(classify(path, &[]), Role::Docs, "path: {path}");
        }
    }

    #[test]
    fn rails_style_migrate_directory_is_database() {
        assert_eq!(
            classify("db/migrate/20260101_create_users.rb", &[]),
            Role::Database
        );
    }

    #[test]
    fn tests_directory_outranks_dependency_manifest_naming() {
        // A lockfile fixture inside a tests directory is, for review
        // purposes, test data — not a real dependency change. This is the
        // precedence order's first documented conflict case.
        assert_eq!(
            classify("tests/fixtures/package-lock.json", &[]),
            Role::Tests
        );
    }

    #[test]
    fn tests_directory_outranks_infra_naming() {
        assert_eq!(classify("docs/examples/tests/Dockerfile", &[]), Role::Tests);
    }

    #[test]
    fn docs_directory_outranks_production_extension_when_not_a_test() {
        // A Python script that documents something, living under docs/,
        // should read as documentation-adjacent rather than production code.
        assert_eq!(classify("docs/examples/demo.py", &[]), Role::Docs);
    }

    #[test]
    fn override_wins_over_every_built_in_rule() {
        let overrides = [Override {
            pattern: "src/lib.rs",
            role: Role::Generated,
        }];
        assert_eq!(classify("src/lib.rs", &overrides), Role::Generated);
    }

    #[test]
    fn override_by_extension_pattern() {
        let overrides = [Override {
            pattern: "*.proto",
            role: Role::Generated,
        }];
        assert_eq!(
            classify("api/v1/service.proto", &overrides),
            Role::Generated
        );
        assert_eq!(classify("api/v1/service.rs", &overrides), Role::Production);
    }

    #[test]
    fn override_by_directory_prefix_pattern() {
        let overrides = [Override {
            pattern: "third_party/",
            role: Role::Dependencies,
        }];
        assert_eq!(
            classify("third_party/lib/widget.c", &overrides),
            Role::Dependencies
        );
        assert_eq!(
            classify("third_partyish/widget.c", &overrides),
            Role::Production
        );
    }

    #[test]
    fn first_matching_override_wins_when_several_are_given() {
        let overrides = [
            Override {
                pattern: "src/",
                role: Role::Config,
            },
            Override {
                pattern: "src/lib.rs",
                role: Role::Generated,
            },
        ];
        assert_eq!(classify("src/lib.rs", &overrides), Role::Config);
    }

    #[test]
    fn matches_pattern_directory_prefix_does_not_match_unrelated_prefix() {
        assert!(!matches_pattern("vendor/", "vendoring/notes.md"));
        assert!(matches_pattern("vendor/", "vendor/lib.c"));
        assert!(matches_pattern("vendor/", "vendor"));
    }
}
