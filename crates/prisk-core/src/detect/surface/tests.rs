use super::{surfaces_of, EXECUTION_SURFACE_RULES_VERSION};

fn one(path: &str) -> Vec<&'static str> {
    surfaces_of(path)
}

#[test]
fn ci_workflows_and_pipelines() {
    assert_eq!(one(".github/workflows/ci.yml"), ["ci_workflow"]);
    assert_eq!(one(".github/actions/setup/action.yml"), ["ci_workflow"]);
    assert_eq!(one(".gitlab-ci.yml"), ["ci_workflow"]);
    assert_eq!(one(".circleci/config.yml"), ["ci_workflow"]);
    assert_eq!(one("Jenkinsfile"), ["ci_workflow"]);
    assert_eq!(one("azure-pipelines.yml"), ["ci_workflow"]);
    assert_eq!(one("sub/.buildkite/pipeline.yml"), ["ci_workflow"]);
    assert_eq!(one(".travis.yml"), ["ci_workflow"]);
}

#[test]
fn github_files_that_do_not_execute_are_not_surfaces() {
    assert!(one(".github/dependabot.yml").is_empty());
    assert!(one(".github/ISSUE_TEMPLATE/bug.yml").is_empty());
    assert!(one(".github/workflows-notes.md").is_empty());
}

#[test]
fn containers() {
    assert_eq!(one("Dockerfile"), ["container"]);
    assert_eq!(one("svc/Dockerfile.prod"), ["container"]);
    assert_eq!(one("build/app.dockerfile"), ["container"]);
    assert_eq!(one("docker-compose.yml"), ["container"]);
    assert_eq!(one("compose.yaml"), ["container"]);
    assert_eq!(one(".devcontainer/devcontainer.json"), ["container"]);
    assert_eq!(one("Containerfile"), ["container"]);
}

#[test]
fn build_scripts() {
    for path in [
        "Makefile",
        "sub/GNUmakefile",
        "rules.mk",
        "CMakeLists.txt",
        "build.rs",
        "justfile",
        "Rakefile",
        "noxfile.py",
        "setup.py",
        "build.gradle",
        "build.gradle.kts",
        "Taskfile.yml",
    ] {
        assert_eq!(one(path), ["build_script"], "{path}");
    }
}

#[test]
fn hook_directories_and_configs() {
    assert_eq!(one(".githooks/commit-msg"), ["hook"]);
    assert_eq!(one(".husky/pre-commit"), ["hook"]);
    assert_eq!(one(".pre-commit-config.yaml"), ["hook"]);
    assert_eq!(one("lefthook.yml"), ["hook"]);
}

#[test]
fn ownership_files() {
    assert_eq!(one("CODEOWNERS"), ["ownership"]);
    assert_eq!(one(".github/CODEOWNERS"), ["ownership"]);
    assert_eq!(one("docs/CODEOWNERS"), ["ownership"]);
}

#[test]
fn shell_scripts_by_extension() {
    assert_eq!(one("scripts/run.sh"), ["shell_script"]);
    assert_eq!(one("x.bash"), ["shell_script"]);
}

#[test]
fn a_path_can_match_several_surfaces_in_stable_order() {
    assert_eq!(one(".githooks/pre-push.sh"), ["hook", "shell_script"]);
}

#[test]
fn ordinary_files_are_not_surfaces_and_case_is_ignored() {
    assert!(one("src/main.rs").is_empty());
    assert!(one("README.md").is_empty());
    assert_eq!(one("DOCKERFILE"), ["container"]);
    assert_eq!(EXECUTION_SURFACE_RULES_VERSION, 1);
}

#[test]
fn extension_test_uses_the_last_segment_only() {
    use super::has_ext;
    assert!(has_ext("run.SH", "sh"));
    assert!(!has_ext("run.sh\\", "sh"));
    assert!(!has_ext("dir.sh/run", "sh"));
    assert!(!has_ext(".sh", "sh"));
}
