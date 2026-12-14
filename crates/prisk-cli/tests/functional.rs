#![allow(clippy::unwrap_used, clippy::expect_used)]
// Tests may read the golden-update switch from the environment.
#![allow(clippy::disallowed_methods)]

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

fn manifest_run() -> (Vec<u8>, serde_json::Value) {
    let fx = prisk_testkit::manifest_fixture();
    let out = stdout_of(&mut facts(&fx));
    let value = serde_json::from_slice(&out).unwrap();
    (out, value)
}

fn fact_ids(value: &serde_json::Value) -> Vec<String> {
    value["facts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn manifest_fixture_output_validates_and_reports_the_expected_facts() {
    let (_, value) = manifest_run();
    assert!(
        validator().is_valid(&value),
        "{:?}",
        validator()
            .iter_errors(&value)
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
    );
    let ids = fact_ids(&value);
    for expected in [
        "execution_surface/1:.github/workflows/ci.yml:execution_surface_touched:ci_workflow",
        "execution_surface/1:CODEOWNERS:execution_surface_touched:ownership",
        "execution_surface/1:Dockerfile:execution_surface_touched:container",
        "execution_surface/1:package.json:install_script_added:postinstall",
        "execution_surface/1:scripts/run.sh:execution_surface_touched:shell_script",
        "manifest/2:Cargo.lock:lockfile_changed_manifest_unchanged:rust",
        "manifest/2:package.json:dependency_added:dependencies:chalk",
        "manifest/2:package.json:dependency_version_changed:dependencies:left-pad",
        "manifest/2:package.json:manifest_changed_lockfile_unchanged:node",
        "manifest/2:requirements.txt:dependency_added:requirements:numpy",
        "manifest/2:requirements.txt:dependency_version_changed:requirements:flask",
        "manifest/2:svc/pyproject.toml:manifest_touched:python",
    ] {
        assert!(
            ids.iter().any(|id| id == expected),
            "missing {expected}\n{ids:#?}"
        );
    }
    let broken = value["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == "svc/pyproject.toml")
        .unwrap();
    assert_eq!(broken["disposition"], "parse_error");
    assert_eq!(broken["reason"], "manifest_invalid");
    assert!(!String::from_utf8(manifest_run().0)
        .unwrap()
        .contains("node setup.js"));
}

#[test]
fn manifest_fixture_matches_its_golden_file() {
    let (out, _) = manifest_run();
    let golden =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/manifest.json");
    if std::env::var_os("PRISK_UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden, &out).unwrap();
    }
    let expected =
        std::fs::read(&golden).expect("golden file; regenerate with PRISK_UPDATE_GOLDEN=1");
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected)
    );
}

fn code_run() -> (Vec<u8>, serde_json::Value) {
    let fx = prisk_testkit::code_fixture();
    let out = stdout_of(&mut facts(&fx));
    let value = serde_json::from_slice(&out).unwrap();
    (out, value)
}

#[test]
fn code_fixture_output_validates_and_reports_definition_and_weakening_facts() {
    let (_, value) = code_run();
    assert!(
        validator().is_valid(&value),
        "{:?}",
        validator()
            .iter_errors(&value)
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
    );
    let ids = fact_ids(&value);
    for expected in [
        "definitions/2:src/api.ts:definition_added:class:Cache",
        "definitions/2:src/api.ts:definition_removed:function:gone",
        "definitions/2:src/api.ts:definition_signature_changed:function:load",
        "definitions/2:src/util.js:definition_body_changed:function:helper",
        "definitions/2:pkg/service.py:definition_signature_changed:method:Service.run",
        "test_weakening/3:tests/api.test.js:assertions_removed:assertions",
        "test_weakening/3:tests/api.test.js:expectation_loosened:weak_expectations",
        "test_weakening/3:tests/api.test.js:skip_marker_added:it.skip",
        "test_weakening/3:tests/test_service.py:assertions_removed:assertions",
        "test_weakening/3:tests/test_service.py:skip_marker_added:pytest.mark.skip",
        "test_weakening/3:cmd/old_test.go:test_file_deleted:file",
    ] {
        assert!(
            ids.iter().any(|id| id == expected),
            "missing {expected}\n{ids:#?}"
        );
    }
    let ledger = value["ledger"].as_array().unwrap();
    let find = |path: &str| ledger.iter().find(|e| e["path"] == path).unwrap();
    assert_eq!(find("src/api.ts")["disposition"], "analysed");
    assert_eq!(find("src/broken.js")["disposition"], "parse_error");
    assert_eq!(find("src/broken.js")["reason"], "syntax_error_head");
    assert_eq!(
        find("cmd/old_test.go")["disposition"],
        "unsupported_language"
    );
    assert_eq!(value["summary"]["gaps"], 2);
}

#[test]
fn code_fixture_matches_its_golden_file() {
    let (out, _) = code_run();
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/code.json");
    if std::env::var_os("PRISK_UPDATE_GOLDEN").is_some() {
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
fn a_skipped_test_in_a_new_file_is_distinct_from_a_weakened_existing_file() {
    let mut fx = Fixture::new();
    let a = fx.commit(
        &[],
        &[Change::file(
            "tests/test_old.py",
            "def test_old():\n    assert 1 == 1\n",
        )],
        "a",
    );
    let b = fx.commit(
        &[a],
        &[
            Change::file(
                "tests/test_old.py",
                "import pytest\n@pytest.mark.xfail\ndef test_old():\n    assert 1 == 1\n",
            ),
            Change::file(
                "tests/test_new.py",
                "import pytest\n@pytest.mark.xfail\ndef test_new():\n    assert False\n",
            ),
        ],
        "b",
    );
    fx.branch("base", a);
    fx.branch("head", b);
    let value: serde_json::Value = serde_json::from_slice(&stdout_of(&mut facts(&fx))).unwrap();
    assert!(validator().is_valid(&value));
    let ids = fact_ids(&value);
    assert!(
        ids.contains(
            &"test_weakening/3:tests/test_old.py:skip_marker_added:pytest.mark.xfail".to_owned()
        ),
        "{ids:#?}"
    );
    assert!(
        ids.contains(
            &"test_weakening/3:tests/test_new.py:skip_marker_in_new_file:pytest.mark.xfail"
                .to_owned()
        ),
        "{ids:#?}"
    );
    assert!(
        !ids.iter()
            .any(|id| id.contains("test_new.py:skip_marker_added")),
        "{ids:#?}"
    );
}

#[test]
fn pathologically_nested_source_is_a_gap_not_a_crash() {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("seed.md", "x\n")], "a");
    let nested = format!("var x = {}1{};\n", "(".repeat(40_000), ")".repeat(40_000));
    let b = fx.commit(&[a], &[Change::file("src/deep.js", &nested)], "b");
    fx.branch("base", a);
    fx.branch("head", b);
    let value: serde_json::Value = serde_json::from_slice(&stdout_of(&mut facts(&fx))).unwrap();
    let entry = value["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == "src/deep.js")
        .unwrap();
    assert_ne!(entry["disposition"], "unsupported_language");
    assert!(validator().is_valid(&value));
}

#[test]
fn adversarial_changeset_is_fully_accounted_for_without_a_crash() {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("seed.md", "x\n")], "a");
    let huge = "\0".repeat(8 * 1024 * 1024);
    let long_line = format!("export const x = \"{}\";\n", "a".repeat(300_000));
    let changes = [
        Change::file("big/zeros.ts", &huge),
        Change::bytes(b"bad/utf8.py", b"def f():\n    return '\xff\xfe\xfd'\n"),
        Change::bytes(b"ctl/new\nline\x1b[31m.ts", b"export function f() {}\n"),
        Change::bytes(b"raw/\xff\xfe.ts", b"export function g() {}\n"),
        Change::file("long/line.ts", &long_line),
        Change::file("package.json", "{\"dependencies\": {\"a\": \n"),
        Change::file("package-lock.json", "\u{feff}[[[[\n"),
        Change::file("tests/empty.test.ts", ""),
        Change::file("src/truncated.js", "function ( {{{ class\n"),
        Change::file(".github/workflows/x.yml", "a: [\n"),
    ];
    let b = fx.commit(&[a], &changes, "b");
    fx.branch("base", a);
    fx.branch("head", b);

    let out = stdout_of(&mut facts(&fx));
    let value: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert!(validator().is_valid(&value), "output must validate");
    let ledger = value["ledger"].as_array().unwrap();
    assert_eq!(ledger.len(), changes.len(), "every path exactly once");
    let zeros = ledger.iter().find(|e| e["path"] == "big/zeros.ts").unwrap();
    assert_eq!(zeros["reason"], "file_over_limit");
    assert!(
        ledger
            .iter()
            .any(|e| e["path_encoding"] == "escaped" && e["path"] == "raw/\\xff\\xfe.ts"),
        "invalid UTF-8 in paths is escaped"
    );
    assert!(
        ledger
            .iter()
            .any(|e| e["path"] == "ctl/new\nline\u{1b}[31m.ts"),
        "control characters survive in the path and are escaped by the JSON encoder"
    );
    assert!(
        !out.windows(2).any(|w| w == [b'\n', b'l']),
        "no raw newline from a path"
    );
    assert_eq!(out, stdout_of(&mut facts(&fx)), "and deterministic");
}
