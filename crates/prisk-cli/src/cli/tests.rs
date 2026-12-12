use super::{execute, parse, EXIT_INPUT, EXIT_OK, EXIT_USAGE};

#[test]
fn usage_errors_are_reported_on_stderr_with_exit_two() {
    let outcome = parse(["prisk", "facts"]).unwrap_err();
    assert_eq!(outcome.code, EXIT_USAGE);
    assert!(outcome.stdout.is_empty());
    assert!(outcome.stderr.contains("--base"));
}

#[test]
fn help_goes_to_stdout_with_exit_zero() {
    let outcome = parse(["prisk", "--help"]).unwrap_err();
    assert_eq!(outcome.code, EXIT_OK);
    assert!(String::from_utf8(outcome.stdout).unwrap().contains("facts"));
}

#[test]
fn kill_after_is_exposed_only_for_facts() {
    let facts = parse([
        "prisk",
        "facts",
        "--base",
        "a",
        "--head",
        "b",
        "--kill-after-ms",
        "5",
    ])
    .unwrap();
    assert_eq!(facts.kill_after_ms(), Some(5));
    let schema = parse(["prisk", "schema"]).unwrap();
    assert_eq!(schema.kill_after_ms(), None);
}

#[test]
fn a_missing_repository_is_an_input_error_without_stdout() {
    let parsed = parse([
        "prisk",
        "facts",
        "--base",
        "a",
        "--head",
        "b",
        "--repo",
        "/nonexistent/prisk-test",
    ])
    .unwrap();
    let outcome = execute(&parsed);
    assert_eq!(outcome.code, EXIT_INPUT);
    assert!(outcome.stdout.is_empty());
}
