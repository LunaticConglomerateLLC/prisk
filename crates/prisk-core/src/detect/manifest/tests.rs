use super::{delta, format_of, Delta, Format, ManifestError};

fn run(format: Format, base: Option<&str>, head: Option<&str>) -> Result<Delta, ManifestError> {
    delta(format, base.map(str::as_bytes), head.map(str::as_bytes))
}

fn deps(d: &Delta) -> Vec<String> {
    d.deps
        .iter()
        .map(|c| {
            format!(
                "{} {}:{} {:?}->{:?}",
                c.kind, c.section, c.name, c.before, c.after
            )
        })
        .collect()
}

#[test]
fn format_is_chosen_by_file_name() {
    assert_eq!(format_of("package.json"), Some(Format::PackageJson));
    assert_eq!(format_of("web/Package.JSON"), Some(Format::PackageJson));
    assert_eq!(format_of("pyproject.toml"), Some(Format::Pyproject));
    assert_eq!(format_of("requirements.txt"), Some(Format::Requirements));
    assert_eq!(
        format_of("a/requirements-dev.txt"),
        Some(Format::Requirements)
    );
    assert_eq!(
        format_of("requirements/base.txt"),
        Some(Format::Requirements)
    );
    assert_eq!(
        format_of("requirements/base.in"),
        Some(Format::Requirements)
    );
    assert_eq!(format_of("requirements.in"), Some(Format::Requirements));
    assert_eq!(format_of("requirements/README.md"), None);
    assert_eq!(format_of("docs/notes.txt"), None);
    assert_eq!(format_of("Cargo.toml"), None);
    assert_eq!(format_of("README.md"), None);
}

#[test]
fn package_json_added_removed_and_changed_dependencies() {
    let base = r#"{"dependencies":{"a":"1.0.0","b":"^2.0.0"},"devDependencies":{"d":"1"}}"#;
    let head = r#"{"dependencies":{"a":"1.1.0","c":"3"},"devDependencies":{"d":"1"}}"#;
    let d = run(Format::PackageJson, Some(base), Some(head)).unwrap();
    assert_eq!(
        deps(&d),
        [
            r#"dependency_version_changed dependencies:a Some("1.0.0")->Some("1.1.0")"#,
            r#"dependency_removed dependencies:b Some("^2.0.0")->None"#,
            r#"dependency_added dependencies:c None->Some("3")"#,
        ]
    );
}

#[test]
fn a_dependency_moved_between_sections_is_not_reported_as_removed() {
    let base = r#"{"dependencies":{"a":"1"}}"#;
    let head = r#"{"devDependencies":{"a":"1"}}"#;
    let d = run(Format::PackageJson, Some(base), Some(head)).unwrap();
    assert_eq!(
        deps(&d),
        [r#"dependency_added devDependencies:a None->Some("1")"#]
    );
}

#[test]
fn pyproject_moving_a_dependency_to_the_main_list_reports_only_the_addition() {
    let base = "[project]\ndependencies = []\n[project.optional-dependencies]\ndev = [\"pygments>=2.7.2\"]\n";
    let head = "[project]\ndependencies = [\"pygments>=2.7.2\"]\n[project.optional-dependencies]\ndev = []\n";
    let d = run(Format::Pyproject, Some(base), Some(head)).unwrap();
    assert_eq!(
        deps(&d),
        [r#"dependency_added project.dependencies:pygments None->Some(">=2.7.2")"#]
    );
}

#[test]
fn a_dependency_removed_from_one_section_but_kept_in_another_is_not_a_removal() {
    let base = r#"{"dependencies":{"a":"1"},"devDependencies":{"a":"1"}}"#;
    let head = r#"{"dependencies":{"a":"1"}}"#;
    let d = run(Format::PackageJson, Some(base), Some(head)).unwrap();
    assert!(d.deps.is_empty(), "{:?}", deps(&d));
}

#[test]
fn a_dependency_dropped_from_every_section_is_still_a_removal() {
    let base = r#"{"dependencies":{"a":"1"},"devDependencies":{"a":"1"}}"#;
    let head = r#"{"dependencies":{"b":"1"}}"#;
    let d = run(Format::PackageJson, Some(base), Some(head)).unwrap();
    assert_eq!(
        deps(&d),
        [
            r#"dependency_removed dependencies:a Some("1")->None"#,
            r#"dependency_added dependencies:b None->Some("1")"#,
            r#"dependency_removed devDependencies:a Some("1")->None"#,
        ]
    );
}

#[test]
fn package_json_absent_side_means_no_dependencies() {
    let head = r#"{"dependencies":{"a":"1"},"peerDependencies":{"p":"2"},"optionalDependencies":{"o":"3"}}"#;
    let d = run(Format::PackageJson, None, Some(head)).unwrap();
    assert_eq!(d.deps.len(), 3);
    assert!(d.deps.iter().all(|c| c.kind == "dependency_added"));
    let d = run(Format::PackageJson, Some(head), None).unwrap();
    assert!(d.deps.iter().all(|c| c.kind == "dependency_removed"));
}

#[test]
fn package_json_install_scripts_are_reported_without_bodies() {
    let base = r#"{"scripts":{"test":"jest","postinstall":"node a.js","prepare":"x"}}"#;
    let head =
        r#"{"scripts":{"test":"vitest","postinstall":"node b.js","preinstall":"curl x | sh"}}"#;
    let d = run(Format::PackageJson, Some(base), Some(head)).unwrap();
    let scripts: Vec<String> = d
        .scripts
        .iter()
        .map(|s| format!("{} {}", s.kind, s.name))
        .collect();
    assert_eq!(
        scripts,
        [
            "install_script_changed postinstall",
            "install_script_added preinstall",
            "install_script_removed prepare",
        ]
    );
    assert!(d.deps.is_empty());
}

#[test]
fn package_json_non_string_versions_are_kept_as_compact_json() {
    let head = r#"{"dependencies":{"a":{"x":1}}}"#;
    let d = run(Format::PackageJson, None, Some(head)).unwrap();
    assert_eq!(d.deps.first().unwrap().after.as_deref(), Some(r#"{"x":1}"#));
}

#[test]
fn package_json_invalid_shapes_are_errors() {
    for bad in [
        "not json",
        "[]",
        r#"{"dependencies":[]}"#,
        r#"{"scripts":5}"#,
        "",
    ] {
        assert_eq!(
            run(Format::PackageJson, None, Some(bad)),
            Err(ManifestError),
            "{bad}"
        );
        assert_eq!(
            run(Format::PackageJson, Some(bad), None),
            Err(ManifestError),
            "{bad}"
        );
    }
    assert_eq!(
        delta(Format::PackageJson, None, Some(&[0xff, 0xfe])),
        Err(ManifestError)
    );
}

#[test]
fn deeply_nested_json_is_an_error_not_a_crash() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert_eq!(
        run(Format::PackageJson, None, Some(&deep)),
        Err(ManifestError)
    );
    let deep_obj = format!("{}1{}", "{\"a\":".repeat(100_000), "}".repeat(100_000));
    assert_eq!(
        run(Format::PackageJson, None, Some(&deep_obj)),
        Err(ManifestError)
    );
}

#[test]
fn pyproject_pep621_dependencies_with_normalised_names() {
    let base = r#"
[project]
dependencies = ["Requests>=2.0", "My_Pkg[extra]==1.0 ; python_version<'3.9'"]
[project.optional-dependencies]
dev = ["pytest==7"]
"#;
    let head = r#"
[project]
dependencies = ["requests>=2.1", "flask"]
[project.optional-dependencies]
dev = ["pytest==7"]
docs = ["sphinx"]
[dependency-groups]
lint = ["ruff>=0.1", {include-group = "dev"}]
"#;
    let d = run(Format::Pyproject, Some(base), Some(head)).unwrap();
    assert_eq!(
        deps(&d),
        [
            r#"dependency_added dependency-groups.lint:ruff None->Some(">=0.1")"#,
            r#"dependency_added project.dependencies:flask None->Some("")"#,
            r#"dependency_removed project.dependencies:my-pkg Some("[extra]==1.0 ; python_version<'3.9'")->None"#,
            r#"dependency_version_changed project.dependencies:requests Some(">=2.0")->Some(">=2.1")"#,
            r#"dependency_added project.optional-dependencies.docs:sphinx None->Some("")"#,
        ]
    );
}

#[test]
fn pyproject_poetry_tables_skip_the_interpreter_constraint() {
    let base = r#"
[tool.poetry.dependencies]
python = "^3.9"
requests = "^2.0"
[tool.poetry.group.dev.dependencies]
pytest = {version = "^7", optional = true}
"#;
    let head = r#"
[tool.poetry.dependencies]
python = "^3.10"
requests = "^2.1"
[tool.poetry.group.dev.dependencies]
pytest = {version = "^8", optional = true}
"#;
    let d = run(Format::Pyproject, Some(base), Some(head)).unwrap();
    assert_eq!(
        deps(&d),
        [
            r#"dependency_version_changed tool.poetry.dependencies:requests Some("^2.0")->Some("^2.1")"#,
            r#"dependency_version_changed tool.poetry.group.dev.dependencies:pytest Some("{\"optional\":true,\"version\":\"^7\"}")->Some("{\"optional\":true,\"version\":\"^8\"}")"#,
        ]
    );
}

#[test]
fn pyproject_without_dependency_tables_has_no_changes() {
    let d = run(
        Format::Pyproject,
        Some("[tool.x]\na=1\n"),
        Some("[tool.x]\na=2\n"),
    )
    .unwrap();
    assert!(d.deps.is_empty() && d.scripts.is_empty());
}

#[test]
fn pyproject_invalid_input_is_an_error() {
    for bad in [
        "= = =",
        "[project]\ndependencies = 5\n",
        "[project]\ndependencies = [5]\n",
    ] {
        assert_eq!(
            run(Format::Pyproject, None, Some(bad)),
            Err(ManifestError),
            "{bad}"
        );
    }
    let deep = format!("a = {}{}\n", "[".repeat(100_000), "]".repeat(100_000));
    assert_eq!(
        run(Format::Pyproject, None, Some(&deep)),
        Err(ManifestError)
    );
}

#[test]
fn requirements_lines_comments_options_and_continuations() {
    let base = "# pinned\nrequests==2.0\nflask>=1 # web\n-r other.txt\n--index-url https://example.invalid\n\n";
    let head = "requests==2.1\nnumpy \\\n  >=1.0\n-e .\ngit+https://example.invalid/x.git#egg=x\n";
    let d = run(Format::Requirements, Some(base), Some(head)).unwrap();
    assert_eq!(
        deps(&d),
        [
            r#"dependency_removed requirements:flask Some(">=1")->None"#,
            r#"dependency_added requirements:git+https://example.invalid/x.git#egg=x None->Some("")"#,
            r#"dependency_added requirements:numpy None->Some(">=1.0")"#,
            r#"dependency_version_changed requirements:requests Some("==2.0")->Some("==2.1")"#,
        ]
    );
}

#[test]
fn requirements_duplicate_names_are_joined_deterministically() {
    let a = run(
        Format::Requirements,
        None,
        Some("x>=1; python_version<'3'\nx>=2; python_version>='3'\n"),
    )
    .unwrap();
    let b = run(
        Format::Requirements,
        None,
        Some("x>=2; python_version>='3'\nx>=1; python_version<'3'\n"),
    )
    .unwrap();
    assert_eq!(deps(&a), deps(&b));
    assert_eq!(a.deps.len(), 1);
}

#[test]
fn requirements_that_are_not_utf8_are_errors() {
    assert_eq!(
        delta(Format::Requirements, None, Some(&[0xff])),
        Err(ManifestError)
    );
}

#[test]
fn identical_sides_produce_nothing() {
    let text = r#"{"dependencies":{"a":"1"},"scripts":{"postinstall":"x"}}"#;
    let d = run(Format::PackageJson, Some(text), Some(text)).unwrap();
    assert!(d.deps.is_empty() && d.scripts.is_empty());
}
