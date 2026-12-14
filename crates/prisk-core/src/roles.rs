//! Path-based classification: role and language.
//!
//! The rules are data, versioned by [`ROLE_RULES_VERSION`]. Changing any rule
//! changes the version, because it changes the facts.

use crate::model::Role;

pub const ROLE_RULES_VERSION: u32 = 4;

const LOCKFILES: &[&str] = &[
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "cargo.lock",
    "poetry.lock",
    "gemfile.lock",
    "composer.lock",
    "go.sum",
    "uv.lock",
    "pipfile.lock",
    "bun.lock",
    "bun.lockb",
];

const MANIFESTS: &[&str] = &[
    "package.json",
    "cargo.toml",
    "pyproject.toml",
    "go.mod",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "gemfile",
    "composer.json",
    "setup.py",
    "setup.cfg",
    "tox.ini",
    "settings.gradle",
    "gradle.properties",
    "pipfile",
];

const DOC_EXTS: &[&str] = &["md", "rst", "adoc", "txt", "mdx"];
const DATA_EXTS: &[&str] = &[
    "json",
    "yaml",
    "yml",
    "toml",
    "ini",
    "cfg",
    "xml",
    "properties",
    "csv",
    "svg",
];
const BINARY_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "ico", "webp", "woff", "woff2", "ttf", "eot", "pdf", "zip", "jar",
    "gz", "tar", "wasm", "class", "bin", "mp4",
];

const VENDORED_SEGMENTS: &[&str] = &[
    "vendor",
    "node_modules",
    "third_party",
    "third-party",
    "bower_components",
];
const GENERATED_SEGMENTS: &[&str] = &["dist", "generated", "__generated__"];
const TEST_SEGMENTS: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "spec",
    "specs",
    "testing",
    "__snapshots__",
    "testdata",
    "fixtures",
    "__fixtures__",
    "__mocks__",
    "benches",
];
const DOC_SEGMENTS: &[&str] = &["docs", "doc", "documentation", "docs_src"];
const DOC_NAMES: &[&str] = &[
    "authors",
    "contributors",
    "changelog",
    "changes",
    "history",
    "license",
    "licence",
    "copying",
    "notice",
    "readme",
];
const CI_DIRS: &[&str] = &[".github", ".circleci", ".buildkite"];
const CI_FILES: &[&str] = &["dockerfile", ".gitlab-ci.yml", "azure-pipelines.yml"];

const LANGUAGES: &[(&str, &str)] = &[
    ("ts", "typescript"),
    ("tsx", "typescript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("js", "javascript"),
    ("jsx", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("py", "python"),
    ("pyi", "python"),
    ("go", "go"),
    ("rs", "rust"),
    ("java", "java"),
    ("rb", "ruby"),
    ("php", "php"),
    ("c", "c"),
    ("h", "c"),
    ("cc", "cpp"),
    ("cpp", "cpp"),
    ("hpp", "cpp"),
    ("cs", "csharp"),
    ("kt", "kotlin"),
    ("kts", "kotlin"),
    ("scala", "scala"),
    ("swift", "swift"),
    ("sh", "shell"),
    ("bash", "shell"),
    ("vue", "vue"),
    ("svelte", "svelte"),
    ("erb", "erb"),
    ("groovy", "groovy"),
];

fn split_name(path: &str) -> (Vec<&str>, &str) {
    let mut segments: Vec<&str> = path.split('/').collect();
    let name = segments.pop().unwrap_or("");
    (segments, name)
}

fn extension(lower_name: &str) -> Option<&str> {
    let (stem, ext) = lower_name.rsplit_once('.')?;
    if stem.is_empty() {
        None
    } else {
        Some(ext)
    }
}

/// Gradle and Maven source sets for non-unit tests are named in camel case
/// after the kind of test, such as `integrationTest` or `dockerTest`.
fn is_test_source_set(dir: &str) -> bool {
    ["Test", "Tests"].iter().any(|suffix| {
        dir.strip_suffix(suffix)
            .is_some_and(|stem| stem.ends_with(|c: char| c.is_ascii_lowercase()))
    })
}

fn is_test_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("test_") && extension(&lower) == Some("py") {
        return true;
    }
    for suffix in ["_test.py", "_test.go", "_test.rb", "_test.rs", "_spec.rb"] {
        if lower.ends_with(suffix) {
            return true;
        }
    }
    for marker in [".test.", ".spec."] {
        if let Some((_, tail)) = lower.rsplit_once(marker) {
            if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_lowercase()) {
                return true;
            }
        }
    }
    for suffix in ["Test", "Tests", "IT"] {
        for ext in [".java", ".kt"] {
            if name.ends_with(&format!("{suffix}{ext}")) {
                return true;
            }
        }
    }
    name.ends_with("Test.php")
}

/// A pip requirements file: `requirements*.txt` or `requirements*.in`, or a
/// `.txt` or `.in` file in a directory whose name starts with `requirements`
/// (the layout pip-tools projects use: `requirements/dev.txt`).
pub(crate) fn is_requirements(lower_dirs: &[String], lower_name: &str) -> bool {
    matches!(extension(lower_name), Some("txt" | "in"))
        && (lower_name.starts_with("requirements")
            || lower_dirs.iter().any(|d| d.starts_with("requirements")))
}

/// Classifies a path (always `/`-separated) into a role.
///
/// Precedence: vendored, generated, lockfile, ci, test, manifest, binary, docs,
/// code, data, other. The first rule that matches wins.
pub fn classify(path: &str) -> Role {
    let (dirs, name) = split_name(path);
    let lower_name = name.to_ascii_lowercase();
    let lower_dirs: Vec<String> = dirs.iter().map(|d| d.to_ascii_lowercase()).collect();
    let in_dir = |set: &[&str]| lower_dirs.iter().any(|d| set.contains(&d.as_str()));
    let ext = extension(&lower_name);

    if in_dir(VENDORED_SEGMENTS) {
        return Role::Vendored;
    }
    if in_dir(GENERATED_SEGMENTS)
        || lower_name.contains(".min.")
        || lower_name.contains(".generated.")
        || lower_name.ends_with(".pb.go")
        || lower_name.ends_with("_pb2.py")
    {
        return Role::Generated;
    }
    if LOCKFILES.contains(&lower_name.as_str()) || ext == Some("lock") {
        return Role::Lockfile;
    }
    if in_dir(CI_DIRS) || CI_FILES.contains(&lower_name.as_str()) {
        return Role::Ci;
    }
    // A documentation directory that encloses a test-named directory (such as
    // `documentation/.../testing/`) makes the file documentation; a test
    // directory that encloses `docs` (such as `tests/docs/`) keeps it a test.
    let first = |pred: &dyn Fn(&str) -> bool| {
        dirs.iter()
            .zip(&lower_dirs)
            .position(|(raw, lower)| pred(lower) || pred(raw))
    };
    let first_docs = first(&|d| DOC_SEGMENTS.contains(&d));
    let first_test = first(&|d| TEST_SEGMENTS.contains(&d) || is_test_source_set(d));
    let test_dir_wins = match (first_test, first_docs) {
        (Some(test), Some(docs)) => test < docs,
        (Some(_), None) => true,
        _ => false,
    };
    if test_dir_wins || is_test_name(name) || extension(&lower_name) == Some("snap") {
        return Role::Test;
    }
    if MANIFESTS.contains(&lower_name.as_str()) || is_requirements(&lower_dirs, &lower_name) {
        return Role::Manifest;
    }
    if ext.is_some_and(|e| BINARY_EXTS.contains(&e)) {
        return Role::Binary;
    }
    let is_notice_file = ext.is_none()
        && (DOC_NAMES.contains(&lower_name.as_str())
            || lower_name.starts_with("license-")
            || lower_name.starts_with("licence-"));
    if ext.is_some_and(|e| DOC_EXTS.contains(&e)) || in_dir(DOC_SEGMENTS) || is_notice_file {
        return Role::Docs;
    }
    if language_of(path).is_some() {
        return Role::Code;
    }
    if ext.is_some_and(|e| DATA_EXTS.contains(&e)) {
        return Role::Data;
    }
    Role::Other
}

/// The language implied by the file extension, when the extension is known.
pub fn language_of(path: &str) -> Option<&'static str> {
    let (_, name) = split_name(path);
    let lower = name.to_ascii_lowercase();
    let ext = extension(&lower)?;
    LANGUAGES
        .iter()
        .find(|(known, _)| *known == ext)
        .map(|(_, language)| *language)
}

#[cfg(test)]
mod tests;
