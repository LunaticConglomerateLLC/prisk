use super::{execute, parse, Role, DEFAULT_DEADLINE_MS, EXIT_INPUT, EXIT_OK, EXIT_USAGE};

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

fn facts_args(extra: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = ["prisk", "facts", "--base", "a", "--head", "b"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    args.extend(extra.iter().map(|s| (*s).to_owned()));
    args
}

#[test]
fn facts_is_supervised_with_the_default_limit_unless_one_is_given() {
    let default = parse(facts_args(&[])).unwrap();
    assert_eq!(
        default.role(),
        Role::Supervisor {
            deadline_ms: DEFAULT_DEADLINE_MS,
            explicit: false
        }
    );
    let given = parse(facts_args(&["--kill-after-ms", "5"])).unwrap();
    assert_eq!(
        given.role(),
        Role::Supervisor {
            deadline_ms: 5,
            explicit: true
        }
    );
}

#[test]
fn the_backstop_flag_makes_the_process_the_analysis_not_the_supervisor() {
    let child = parse(facts_args(&["--kill-after-ms", "5", "--backstop-ms", "9"])).unwrap();
    assert_eq!(child.role(), Role::Analysis { backstop_ms: 9 });
    assert!(parse(facts_args(&["--backstop-ms", "0"])).is_err());
}

#[test]
fn the_backstop_flag_is_not_advertised() {
    let help = parse(["prisk", "facts", "--help"]).unwrap_err();
    assert!(!String::from_utf8(help.stdout).unwrap().contains("backstop"));
}

#[test]
fn schema_needs_no_limit() {
    assert_eq!(
        parse(["prisk", "schema"]).unwrap().role(),
        Role::Unsupervised
    );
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
