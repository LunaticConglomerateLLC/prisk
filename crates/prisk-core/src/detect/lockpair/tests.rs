use super::{
    config_candidates, ecosystem_of, lock_candidates, pairing, Content, Ecosystem, FileKind,
    Governance, Pairing, Touched, Tree,
};

fn m(path: &str, deps_changed: Option<bool>) -> Touched<'_> {
    Touched { path, deps_changed }
}

fn exists<'a>(paths: &[&'a str]) -> Tree<'a> {
    Tree::new(paths.iter().map(|p| (*p, Content::Unreadable)))
}

fn with_config<'a>(paths: &[&'a str], configs: &[(&'a str, &'a str)]) -> Tree<'a> {
    Tree::new(
        paths.iter().map(|p| (*p, Content::Unreadable)).chain(
            configs
                .iter()
                .map(|(p, c)| (*p, Content::Bytes(c.as_bytes()))),
        ),
    )
}

fn manifest_findings(touched: &[Touched<'_>], tree: &Tree<'_>) -> Vec<(String, Governance)> {
    pairing(touched, tree)
        .into_iter()
        .filter_map(|p| match p {
            Pairing::ManifestWithoutLockfile {
                path, governance, ..
            } => Some((path, governance)),
            Pairing::LockfileWithoutManifest { .. } => None,
        })
        .collect()
}

#[test]
fn ecosystems_and_kinds() {
    let cases = [
        ("package.json", Ecosystem::Node, FileKind::Manifest),
        ("a/package-lock.json", Ecosystem::Node, FileKind::Lockfile),
        ("yarn.lock", Ecosystem::Node, FileKind::Lockfile),
        ("pnpm-lock.yaml", Ecosystem::Node, FileKind::Lockfile),
        ("bun.lockb", Ecosystem::Node, FileKind::Lockfile),
        ("pyproject.toml", Ecosystem::Python, FileKind::Manifest),
        ("Pipfile", Ecosystem::Python, FileKind::Manifest),
        ("uv.lock", Ecosystem::Python, FileKind::Lockfile),
        ("poetry.lock", Ecosystem::Python, FileKind::Lockfile),
        ("Cargo.toml", Ecosystem::Rust, FileKind::Manifest),
        ("Cargo.lock", Ecosystem::Rust, FileKind::Lockfile),
        ("Gemfile.lock", Ecosystem::Ruby, FileKind::Lockfile),
        ("composer.json", Ecosystem::Php, FileKind::Manifest),
        ("go.mod", Ecosystem::Go, FileKind::Manifest),
        ("go.sum", Ecosystem::Go, FileKind::Lockfile),
    ];
    for (path, eco, kind) in cases {
        assert_eq!(ecosystem_of(path), Some((eco, kind)), "{path}");
    }
    assert_eq!(ecosystem_of("requirements.txt"), None);
    assert_eq!(ecosystem_of("src/main.rs"), None);
    assert_eq!(Ecosystem::Node.name(), "node");
}

#[test]
fn lockfile_without_manifest_is_flagged() {
    let out = pairing(&[m("yarn.lock", None)], &Tree::default());
    assert_eq!(
        out,
        [Pairing::LockfileWithoutManifest {
            path: "yarn.lock".into(),
            ecosystem: Ecosystem::Node
        }]
    );
}

#[test]
fn manifest_in_same_directory_pairs() {
    let out = pairing(
        &[
            m("web/package-lock.json", None),
            m("web/package.json", Some(true)),
        ],
        &Tree::default(),
    );
    assert!(out.is_empty());
}

#[test]
fn workspace_member_manifest_pairs_with_root_lockfile() {
    let out = pairing(
        &[
            m("package-lock.json", None),
            m("packages/x/package.json", Some(true)),
        ],
        &Tree::default(),
    );
    assert!(out.is_empty());
}

#[test]
fn manifest_of_another_ecosystem_does_not_pair() {
    let out = pairing(
        &[m("Cargo.lock", None), m("package.json", Some(false))],
        &Tree::default(),
    );
    assert_eq!(
        out,
        [Pairing::LockfileWithoutManifest {
            path: "Cargo.lock".into(),
            ecosystem: Ecosystem::Rust
        }]
    );
}

#[test]
fn manifest_with_dependency_delta_and_an_untouched_sibling_lockfile_is_flagged() {
    let out = pairing(
        &[m("package.json", Some(true))],
        &exists(&["package-lock.json"]),
    );
    assert_eq!(
        out,
        [Pairing::ManifestWithoutLockfile {
            path: "package.json".into(),
            ecosystem: Ecosystem::Node,
            governance: Governance::SameDirectory
        }]
    );
}

// A project that commits no lockfile (a library, a template, a fixture) has
// nothing to pair with; the absence of a lockfile is a convention.
#[test]
fn manifest_with_dependency_delta_and_no_lockfile_anywhere_is_not_flagged() {
    assert!(pairing(&[m("package.json", Some(true))], &Tree::default()).is_empty());
    assert!(pairing(&[m("Cargo.toml", Some(true))], &Tree::default()).is_empty());
    assert!(pairing(
        &[m("a/b/pyproject.toml", Some(true))],
        &exists(&["other/uv.lock"])
    )
    .is_empty());
}

#[test]
fn manifest_without_dependency_delta_or_unparsed_is_not_flagged() {
    let tree = exists(&["package-lock.json", "Cargo.lock"]);
    assert!(pairing(&[m("package.json", Some(false))], &tree).is_empty());
    assert!(pairing(&[m("Cargo.toml", None)], &tree).is_empty());
}

#[test]
fn lockfile_in_ancestor_directory_satisfies_a_manifest() {
    let out = pairing(
        &[m("uv.lock", None), m("svc/pyproject.toml", Some(true))],
        &Tree::default(),
    );
    assert!(out.is_empty());
}

#[test]
fn lockfile_in_a_sibling_directory_does_not() {
    let out = pairing(
        &[m("a/yarn.lock", None), m("b/package.json", Some(true))],
        &exists(&["b/package-lock.json"]),
    );
    assert_eq!(out.len(), 2);
}

#[test]
fn output_is_ordered_by_path_and_independent_of_input_order() {
    let forward = pairing(
        &[m("b/yarn.lock", None), m("a/Cargo.lock", None)],
        &Tree::default(),
    );
    let backward = pairing(
        &[m("a/Cargo.lock", None), m("b/yarn.lock", None)],
        &Tree::default(),
    );
    assert_eq!(forward, backward);
    assert!(
        matches!(forward.first(), Some(Pairing::LockfileWithoutManifest { path, .. }) if path == "a/Cargo.lock")
    );
}

const VITE_LIKE_PNPM: &str = "packages:\n  - 'packages/*'\n  - 'playground/**'\n  - docs\n";

// Templates below a workspace package (create-vite style) are not themselves
// listed by the workspace, so the root lockfile does not govern them.
#[test]
fn template_below_a_workspace_package_is_not_governed_by_the_root_lockfile() {
    let tree = with_config(
        &["pnpm-lock.yaml"],
        &[("pnpm-workspace.yaml", VITE_LIKE_PNPM)],
    );
    let touched = [m(
        "packages/create-vite/template-vue/package.json",
        Some(true),
    )];
    assert!(manifest_findings(&touched, &tree).is_empty());
}

#[test]
fn listed_workspace_package_is_governed_by_the_root_lockfile() {
    let tree = with_config(
        &["pnpm-lock.yaml"],
        &[("pnpm-workspace.yaml", VITE_LIKE_PNPM)],
    );
    for path in [
        "packages/vite/package.json",
        "playground/css/nested/package.json",
        "docs/package.json",
    ] {
        assert_eq!(
            manifest_findings(&[m(path, Some(true))], &tree),
            [(path.to_owned(), Governance::WorkspaceMember)],
            "{path}"
        );
    }
}

#[test]
fn negated_workspace_patterns_exclude() {
    let tree = with_config(
        &["pnpm-lock.yaml"],
        &[(
            "pnpm-workspace.yaml",
            "packages:\n  - \"packages/*\"\n  - '!packages/fixtures'\n",
        )],
    );
    assert!(
        manifest_findings(&[m("packages/fixtures/package.json", Some(true))], &tree).is_empty()
    );
    assert_eq!(
        manifest_findings(&[m("packages/app/package.json", Some(true))], &tree).len(),
        1
    );
}

#[test]
fn package_json_workspaces_are_read_as_array_or_object() {
    for config in [
        r#"{"workspaces":["apps/*"]}"#,
        r#"{"workspaces":{"packages":["apps/*"]}}"#,
    ] {
        let tree = with_config(&["package-lock.json"], &[("package.json", config)]);
        assert_eq!(
            manifest_findings(&[m("apps/web/package.json", Some(true))], &tree),
            [(
                "apps/web/package.json".to_owned(),
                Governance::WorkspaceMember
            )],
            "{config}"
        );
        assert!(manifest_findings(&[m("tools/x/package.json", Some(true))], &tree).is_empty());
    }
}

#[test]
fn ancestor_lockfile_without_a_workspace_declaration_does_not_govern_a_nested_package() {
    let tree = with_config(
        &["package-lock.json"],
        &[("package.json", r#"{"name":"root"}"#)],
    );
    assert!(manifest_findings(&[m("fixtures/app/package.json", Some(true))], &tree).is_empty());
}

#[test]
fn unreadable_or_unsupported_workspace_declarations_are_reported_unverified() {
    let cases = [
        exists(&["pnpm-lock.yaml", "pnpm-workspace.yaml"]),
        with_config(
            &["pnpm-lock.yaml"],
            &[("pnpm-workspace.yaml", "packages: [a, b]\n")],
        ),
        with_config(&["package-lock.json"], &[("package.json", "{not json")]),
        with_config(
            &["pnpm-lock.yaml"],
            &[("pnpm-workspace.yaml", "packages:\n  - 'a/{b,c}'\n")],
        ),
    ];
    for tree in &cases {
        assert_eq!(
            manifest_findings(&[m("a/b/package.json", Some(true))], tree),
            [("a/b/package.json".to_owned(), Governance::Unverified)]
        );
    }
}

#[test]
fn same_directory_lockfile_governs_even_below_a_workspace_root() {
    let tree = with_config(
        &["pnpm-lock.yaml", "tpl/package-lock.json"],
        &[("pnpm-workspace.yaml", "packages:\n  - 'apps/*'\n")],
    );
    assert_eq!(
        manifest_findings(&[m("tpl/package.json", Some(true))], &tree),
        [("tpl/package.json".to_owned(), Governance::SameDirectory)]
    );
}

#[test]
fn ancestor_lockfiles_of_unevaluated_workspaces_are_unverified_or_ignored() {
    let python = exists(&["uv.lock"]);
    assert_eq!(
        manifest_findings(&[m("svc/pyproject.toml", Some(true))], &python),
        [("svc/pyproject.toml".to_owned(), Governance::Unverified)]
    );
    let rust = exists(&["Cargo.lock"]);
    assert_eq!(
        manifest_findings(&[m("crates/a/Cargo.toml", Some(true))], &rust),
        [("crates/a/Cargo.toml".to_owned(), Governance::Unverified)]
    );
    // Go modules, Ruby and PHP projects lock per directory.
    assert!(manifest_findings(&[m("sub/go.mod", Some(true))], &exists(&["go.sum"])).is_empty());
    assert!(
        manifest_findings(&[m("sub/Gemfile", Some(true))], &exists(&["Gemfile.lock"])).is_empty()
    );
}

#[test]
fn candidates_cover_the_directory_and_every_ancestor() {
    let locks = lock_candidates("a/b/package.json");
    for expected in [
        "a/b/package-lock.json",
        "a/yarn.lock",
        "pnpm-lock.yaml",
        "bun.lockb",
    ] {
        assert!(locks.iter().any(|l| l == expected), "{expected}");
    }
    assert!(!locks.iter().any(|l| l.ends_with("Cargo.lock")));
    assert!(lock_candidates("a/yarn.lock").is_empty());
    assert!(lock_candidates("README.md").is_empty());
    assert_eq!(
        config_candidates("pnpm-lock.yaml"),
        ["pnpm-workspace.yaml", "package.json"]
    );
    assert_eq!(
        config_candidates("x/y/yarn.lock"),
        ["x/y/pnpm-workspace.yaml", "x/y/package.json"]
    );
    assert!(config_candidates("Cargo.lock").is_empty());
}

#[test]
fn hostile_workspace_patterns_are_bounded_and_do_not_backtrack() {
    let stars = format!("packages:\n  - '{}b'\n", "*a".repeat(200));
    let deep = format!("{}/package.json", "a".repeat(5000));
    let tree = with_config(
        &["pnpm-lock.yaml"],
        &[("pnpm-workspace.yaml", stars.as_str())],
    );
    let touched = [m(&deep, Some(true))];
    assert!(manifest_findings(&touched, &tree).is_empty());
    let many = format!("packages:\n{}", "  - 'x'\n".repeat(2000));
    let tree = with_config(
        &["pnpm-lock.yaml"],
        &[("pnpm-workspace.yaml", many.as_str())],
    );
    assert_eq!(
        manifest_findings(&[m("a/package.json", Some(true))], &tree),
        [("a/package.json".to_owned(), Governance::Unverified)]
    );
    let double = "packages:\n  - '**/**/**/**/**/**/**/**/x'\n";
    let tree = with_config(&["pnpm-lock.yaml"], &[("pnpm-workspace.yaml", double)]);
    let path = format!("{}/package.json", "d/".repeat(60).trim_end_matches('/'));
    assert!(manifest_findings(&[m(&path, Some(true))], &tree).is_empty());
}

#[test]
fn star_and_question_mark_match_within_a_segment_only() {
    let tree = with_config(
        &["pnpm-lock.yaml"],
        &[(
            "pnpm-workspace.yaml",
            "packages:\n  - 'app-?'\n  - 'lib*x'\n",
        )],
    );
    for (path, governed) in [
        ("app-1/package.json", true),
        ("app-12/package.json", false),
        ("libx/package.json", true),
        ("libabcx/package.json", true),
        ("lib/a/x/package.json", false),
    ] {
        assert_eq!(
            !manifest_findings(&[m(path, Some(true))], &tree).is_empty(),
            governed,
            "{path}"
        );
    }
}
