//! Execution-surface rules: files whose content runs with privileges or gates
//! what runs. The rule list is data, versioned by
//! [`EXECUTION_SURFACE_RULES_VERSION`].

pub const EXECUTION_SURFACE_RULES_VERSION: u32 = 1;

const BUILD_FILES: &[&str] = &[
    "makefile",
    "gnumakefile",
    "cmakelists.txt",
    "build.rs",
    "justfile",
    "rakefile",
    "noxfile.py",
    "setup.py",
    "build.gradle",
    "build.gradle.kts",
    "taskfile.yml",
    "taskfile.yaml",
];
const CI_FILES: &[&str] = &[
    ".gitlab-ci.yml",
    "jenkinsfile",
    "azure-pipelines.yml",
    ".travis.yml",
];
const CI_DIRS: &[&str] = &[".circleci", ".buildkite"];
const HOOK_DIRS: &[&str] = &[".githooks", ".husky"];
const HOOK_FILES: &[&str] = &[".pre-commit-config.yaml", "lefthook.yml"];
const COMPOSE_FILES: &[&str] = &["compose.yml", "compose.yaml"];

/// Surfaces a path belongs to, in the fixed order of the rule list.
#[must_use]
pub fn surfaces_of(path: &str) -> Vec<&'static str> {
    let lower = path.to_ascii_lowercase();
    let segments: Vec<&str> = lower.split('/').collect();
    let (name, dirs) = match segments.split_last() {
        Some((name, dirs)) => (*name, dirs),
        None => return Vec::new(),
    };
    let mut out = Vec::new();

    if is_ci(&lower, name, dirs) {
        out.push("ci_workflow");
    }
    if is_container(name, dirs) {
        out.push("container");
    }
    if BUILD_FILES.contains(&name) || has_ext(name, "mk") {
        out.push("build_script");
    }
    if HOOK_FILES.contains(&name) || dirs.iter().any(|dir| HOOK_DIRS.contains(dir)) {
        out.push("hook");
    }
    if name == "codeowners" && ownership_dir(dirs) {
        out.push("ownership");
    }
    if has_ext(name, "sh") || has_ext(name, "bash") {
        out.push("shell_script");
    }
    out
}

fn is_ci(lower: &str, name: &str, dirs: &[&str]) -> bool {
    if CI_FILES.contains(&name) || dirs.iter().any(|dir| CI_DIRS.contains(dir)) {
        return true;
    }
    lower.starts_with(".github/workflows/") || lower.starts_with(".github/actions/")
}

fn is_container(name: &str, dirs: &[&str]) -> bool {
    name.starts_with("dockerfile")
        || name.ends_with(".dockerfile")
        || name == "containerfile"
        || name.starts_with("docker-compose")
        || COMPOSE_FILES.contains(&name)
        || dirs.contains(&".devcontainer")
}

/// Case-insensitive extension test on a file name.
pub(crate) fn has_ext(name: &str, ext: &str) -> bool {
    let name = name.rsplit('/').next().unwrap_or(name);
    name.rsplit_once('.')
        .is_some_and(|(stem, e)| !stem.is_empty() && e.eq_ignore_ascii_case(ext))
}

fn ownership_dir(dirs: &[&str]) -> bool {
    matches!(dirs, [] | [".github" | "docs"])
}

#[cfg(test)]
mod tests;
