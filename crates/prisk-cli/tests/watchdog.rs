#![allow(clippy::unwrap_used, clippy::expect_used)]

//! The wall-clock limit is enforced by a supervising process, because the Git
//! library can spin forever in native code (libgit2 1.9.7, libgit2/libgit2#7342:
//! a loose object whose zlib stream is truncated is never reported as an error)
//! and no thread can interrupt that.

use std::time::{Duration, Instant};

use assert_cmd::Command;
use prisk_testkit::{Change, Fixture};

fn prisk() -> Command {
    Command::cargo_bin("prisk").unwrap()
}

fn fixture_with_truncated_head() -> Fixture {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("a.md", "one\n")], "a");
    let b = fx.commit(&[a], &[Change::file("a.md", "two\n")], "b");
    fx.branch("base", a);
    fx.branch("head", b);
    fx.truncate_loose_object(b);
    fx
}

fn facts(fx: &Fixture) -> Command {
    let mut cmd = prisk();
    cmd.args(["facts", "--base", "base", "--head", "head", "--repo"])
        .arg(fx.path());
    cmd
}

#[test]
fn a_truncated_loose_object_ends_in_exit_four_with_no_output() {
    let fx = fixture_with_truncated_head();
    let started = Instant::now();
    let output = facts(&fx)
        .args(["--kill-after-ms", "2000"])
        .timeout(Duration::from_secs(60))
        .output()
        .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("--kill-after-ms 2000 elapsed") && stderr.contains("terminated"),
        "the supervisor, not the backstop, must have ended it: {stderr}"
    );
    assert!(
        elapsed >= Duration::from_millis(2000),
        "it cannot have been refused early: {elapsed:?}"
    );
    assert!(elapsed < Duration::from_secs(30), "took {elapsed:?}");
}

#[test]
fn the_supervisor_forwards_a_finished_analysis_unchanged() {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("a.md", "one\n")], "a");
    let b = fx.commit(&[a], &[Change::file("a.md", "two\n")], "b");
    fx.branch("base", a);
    fx.branch("head", b);
    let supervised = facts(&fx).output().unwrap();
    assert_eq!(supervised.status.code(), Some(0));
    let direct = facts(&fx)
        .args(["--backstop-ms", "120000"])
        .output()
        .unwrap();
    assert_eq!(supervised.stdout, direct.stdout);
    assert!(!supervised.stdout.is_empty());
}

#[test]
fn a_failure_in_the_analysis_keeps_its_exit_code_and_message() {
    let fx = Fixture::new();
    let output = facts(&fx).output().unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn the_backstop_ends_an_analysis_whose_supervisor_is_gone() {
    let fx = fixture_with_truncated_head();
    let started = Instant::now();
    let output = facts(&fx)
        .args(["--backstop-ms", "1500"])
        .timeout(Duration::from_secs(60))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("backstop"));
    assert!(started.elapsed() < Duration::from_secs(30));
}
