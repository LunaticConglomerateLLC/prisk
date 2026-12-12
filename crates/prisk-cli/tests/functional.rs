#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;

use assert_cmd::Command;
use prisk_testkit::{standard_fixture, Change, Fixture};
use sha2::{Digest, Sha256};

fn prisk() -> Command {
    Command::cargo_bin("prisk").unwrap()
}

fn facts(fx: &Fixture) -> Command {
    let mut cmd = prisk();
    cmd.args(["facts", "--base", "base", "--head", "head", "--repo"])
        .arg(fx.path());
    cmd
}

fn stdout_of(cmd: &mut Command) -> Vec<u8> {
    cmd.assert().success().get_output().stdout.clone()
}

fn validator() -> jsonschema::Validator {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../schema/prisk-facts-1.schema.json")).unwrap();
    jsonschema::validator_for(&schema).unwrap()
}

#[test]
fn facts_emit_canonical_json_that_validates_against_the_published_schema() {
    let fx = standard_fixture();
    let out = stdout_of(&mut facts(&fx));
    assert_eq!(out.last(), Some(&b'\n'));
    let value: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert!(
        validator().is_valid(&value),
        "{:?}",
        validator()
            .iter_errors(&value)
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
    );
    assert_eq!(value["schema"], "prisk-facts/1");
    assert_eq!(value["tool"]["name"], "prisk");
    assert_eq!(value["summary"]["files"], 9);
}

#[test]
fn every_changed_path_has_exactly_one_ledger_entry() {
    let fx = standard_fixture();
    let value: serde_json::Value = serde_json::from_slice(&stdout_of(&mut facts(&fx))).unwrap();
    let paths: Vec<&str> = value["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            "README.md",
            "assets/logo.png",
            "bad\\xff.md",
            "caf\u{e9}.md",
            "link",
            "src/lib.rs",
            "src/new.go",
            "src/old.go",
            "tests/it.rs"
        ]
    );
    let escaped: Vec<&serde_json::Value> = value["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["path_encoding"] == "escaped")
        .collect();
    assert_eq!(escaped.len(), 1);
}

#[test]
fn digest_is_the_sha256_of_the_document_without_its_digest_field() {
    let fx = standard_fixture();
    let out = String::from_utf8(stdout_of(&mut facts(&fx))).unwrap();
    let prefix = "{\"digest\":\"sha256:";
    assert!(out.starts_with(prefix), "{out}");
    let digest = &out[prefix.len()..prefix.len() + 64];
    let rest = &out[prefix.len() + 64 + 2..out.len() - 1];
    let mut hasher = Sha256::new();
    hasher.update(b"{");
    hasher.update(rest.as_bytes());
    let mut expected = String::new();
    for byte in hasher.finalize() {
        write!(expected, "{byte:02x}").unwrap();
    }
    assert_eq!(digest, expected);
}

#[test]
fn output_is_byte_identical_across_runs_and_working_directories() {
    let fx = standard_fixture();
    let first = stdout_of(&mut facts(&fx));
    let second = stdout_of(&mut facts(&fx));
    let mut from_inside = prisk();
    from_inside
        .current_dir(fx.path())
        .args(["facts", "--base", "base", "--head", "head"]);
    assert_eq!(first, second);
    assert_eq!(first, stdout_of(&mut from_inside));
}

#[test]
fn output_matches_the_golden_file_on_every_platform() {
    let fx = standard_fixture();
    let out = stdout_of(&mut facts(&fx));
    let golden =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/standard.json");
    if std::env::var_os("PRISK_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(golden.parent().unwrap()).unwrap();
        std::fs::write(&golden, &out).unwrap();
    }
    let expected =
        std::fs::read(&golden).expect("golden file; regenerate with PRISK_UPDATE_GOLDEN=1");
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected)
    );
}

#[test]
fn gaps_exit_zero_by_default_and_five_with_fail_on_gaps() {
    let fx = standard_fixture();
    let plain = facts(&fx).assert().success().get_output().stdout.clone();
    let strict = facts(&fx)
        .arg("--fail-on-gaps")
        .assert()
        .code(5)
        .get_output()
        .stdout
        .clone();
    assert_eq!(plain, strict);
    let value: serde_json::Value = serde_json::from_slice(&plain).unwrap();
    assert!(value["summary"]["gaps"].as_u64().unwrap() >= 3);
}

#[test]
fn fail_on_gaps_exits_zero_when_there_are_no_gaps() {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("a.md", "x\n")], "a");
    let b = fx.commit(&[a], &[Change::file("a.md", "y\n")], "b");
    fx.branch("base", a);
    fx.branch("head", b);
    facts(&fx).arg("--fail-on-gaps").assert().success();
}

fn stderr_text(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8_lossy(&assert.get_output().stderr).into_owned()
}

#[test]
fn input_errors_exit_three_with_a_message_and_no_output() {
    let fx = standard_fixture();
    let assert = prisk()
        .args(["facts", "--base", "nope", "--head", "head", "--repo"])
        .arg(fx.path())
        .assert()
        .code(3)
        .stdout("");
    assert!(stderr_text(&assert).contains("unknown revision"));
    let dir = tempfile::tempdir().unwrap();
    let assert = prisk()
        .args(["facts", "--base", "a", "--head", "b", "--repo"])
        .arg(dir.path())
        .assert()
        .code(3)
        .stdout("");
    assert!(stderr_text(&assert).contains("not a Git repository"));
    prisk()
        .args(["facts", "--base=-x", "--head", "head", "--repo"])
        .arg(fx.path())
        .assert()
        .code(3)
        .stdout("");
    prisk()
        .args(["facts", "--base=HEAD@{1}", "--head", "head", "--repo"])
        .arg(fx.path())
        .assert()
        .code(3);
}

#[test]
fn usage_errors_exit_two() {
    prisk().assert().code(2);
    prisk().arg("facts").assert().code(2);
    prisk().args(["facts", "--base", "a"]).assert().code(2);
    prisk()
        .args(["facts", "--base", "a", "--head", "b", "--format", "xml"])
        .assert()
        .code(2);
    prisk()
        .args([
            "facts",
            "--base",
            "a",
            "--head",
            "b",
            "--kill-after-ms",
            "0",
        ])
        .assert()
        .code(2);
    prisk().arg("nonsense").assert().code(2);
}

#[test]
fn version_and_help_exit_zero() {
    let out = prisk()
        .arg("--version")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        concat!("prisk ", env!("CARGO_PKG_VERSION"), "\n")
    );
    let help = prisk()
        .arg("--help")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(String::from_utf8(help).unwrap().contains("facts"));
    prisk().args(["facts", "--help"]).assert().success();
}

#[test]
fn schema_subcommand_prints_the_published_schema() {
    let out = stdout_of(prisk().arg("schema"));
    let printed: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../schema/prisk-facts-1.schema.json")).unwrap();
    assert_eq!(printed, file);
    assert_eq!(
        printed["$id"],
        "https://wearelunatic.com/prisk/schema/prisk-facts-1.schema.json"
    );
}

#[test]
fn text_format_is_derived_from_the_facts_and_escapes_untrusted_strings() {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("a.md", "x\n")], "a");
    let b = fx.commit(
        &[a],
        &[
            Change::bytes(b"evil\x1b[31m\nname\xe2\x80\xaeexe.go", b"package x\n"),
            Change::file("a.md", "y\n"),
        ],
        "b",
    );
    fx.branch("base", a);
    fx.branch("head", b);
    let out = stdout_of(facts(&fx).args(["--format", "text"]));
    let text = String::from_utf8(out).unwrap();
    assert!(!text.contains('\x1b'), "{text:?}");
    assert!(!text.contains('\u{202e}'), "{text:?}");
    assert!(
        text.contains("\\u{1b}") && text.contains("\\u{a}") && text.contains("\\u{202e}"),
        "{text}"
    );
    assert!(text.contains("prisk-facts/1"));
    assert!(text.contains("unsupported_language"));
    assert!(text.lines().all(|l| !l.contains('\r')));
}

#[test]
fn text_format_reports_the_production_share_with_integer_arithmetic() {
    let fx = standard_fixture();
    let text = String::from_utf8(stdout_of(facts(&fx).args(["--format", "text"]))).unwrap();
    assert!(text.contains("production code"), "{text}");
    assert!(text.contains("gaps: 6"), "{text}");
}

#[test]
fn kill_switch_aborts_with_exit_four_and_writes_nothing() {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("seed.md", "x\n")], "a");
    let many: Vec<Change> = (0..2000)
        .map(|i| Change::file(&format!("d{}/f{i}.md", i % 40), &format!("{i}\n")))
        .collect();
    let b = fx.commit(&[a], &many, "b");
    fx.branch("base", a);
    fx.branch("head", b);
    facts(&fx)
        .args(["--kill-after-ms", "1"])
        .assert()
        .code(4)
        .stdout("");
    let generous = stdout_of(facts(&fx).args(["--kill-after-ms", "600000"]));
    assert!(!generous.is_empty());
}
