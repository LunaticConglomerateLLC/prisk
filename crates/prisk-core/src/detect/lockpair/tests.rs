use super::{ecosystem_of, pairing, Ecosystem, FileKind, Pairing, Touched};

fn m(path: &str, deps_changed: Option<bool>) -> Touched<'_> {
    Touched { path, deps_changed }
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
    let out = pairing(&[m("yarn.lock", None)]);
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
    let out = pairing(&[
        m("web/package-lock.json", None),
        m("web/package.json", Some(true)),
    ]);
    assert!(out.is_empty());
}

#[test]
fn workspace_member_manifest_pairs_with_root_lockfile() {
    let out = pairing(&[
        m("package-lock.json", None),
        m("packages/x/package.json", Some(true)),
    ]);
    assert!(out.is_empty());
}

#[test]
fn manifest_of_another_ecosystem_does_not_pair() {
    let out = pairing(&[m("Cargo.lock", None), m("package.json", Some(false))]);
    assert_eq!(
        out,
        [Pairing::LockfileWithoutManifest {
            path: "Cargo.lock".into(),
            ecosystem: Ecosystem::Rust
        }]
    );
}

#[test]
fn manifest_with_dependency_delta_and_no_lockfile_is_flagged() {
    let out = pairing(&[m("package.json", Some(true))]);
    assert_eq!(
        out,
        [Pairing::ManifestWithoutLockfile {
            path: "package.json".into(),
            ecosystem: Ecosystem::Node
        }]
    );
}

#[test]
fn manifest_without_dependency_delta_or_unparsed_is_not_flagged() {
    assert!(pairing(&[m("package.json", Some(false))]).is_empty());
    assert!(pairing(&[m("Cargo.toml", None)]).is_empty());
}

#[test]
fn lockfile_in_ancestor_directory_satisfies_a_manifest() {
    let out = pairing(&[m("uv.lock", None), m("svc/pyproject.toml", Some(true))]);
    assert!(out.is_empty());
}

#[test]
fn lockfile_in_a_sibling_directory_does_not() {
    let out = pairing(&[m("a/yarn.lock", None), m("b/package.json", Some(true))]);
    assert_eq!(out.len(), 2);
}

#[test]
fn output_is_ordered_by_path_and_independent_of_input_order() {
    let forward = pairing(&[m("b/yarn.lock", None), m("a/Cargo.lock", None)]);
    let backward = pairing(&[m("a/Cargo.lock", None), m("b/yarn.lock", None)]);
    assert_eq!(forward, backward);
    assert!(
        matches!(forward.first(), Some(Pairing::LockfileWithoutManifest { path, .. }) if path == "a/Cargo.lock")
    );
}
