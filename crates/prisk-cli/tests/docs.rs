#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! The reference documentation must name every flag, enum value and fact kind
//! that the build can emit, so it cannot silently drift from the product.

use std::collections::BTreeSet;
use std::path::PathBuf;

use assert_cmd::Command;
use serde_json::Value;

fn read(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn prisk_stdout(args: &[&str]) -> String {
    let out = Command::cargo_bin("prisk")
        .unwrap()
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(out).unwrap()
}

fn undocumented<'a>(doc: &str, terms: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    terms
        .into_iter()
        .filter(|t| !doc.contains(&format!("`{t}`")))
        .map(str::to_string)
        .collect()
}

#[test]
fn cli_reference_names_every_flag_and_subcommand() {
    let doc = read("docs/reference/cli.md");
    let help = format!(
        "{}\n{}",
        prisk_stdout(&["--help"]),
        prisk_stdout(&["facts", "--help"])
    );
    let flags: BTreeSet<&str> = help
        .split_whitespace()
        .filter(|w| w.starts_with("--") && w.len() > 2)
        .map(|w| w.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-'))
        .filter(|w| *w != "--help" && *w != "--version")
        .collect();
    assert!(flags.len() >= 5, "flag extraction found {flags:?}");
    let missing: Vec<&str> = flags.into_iter().filter(|f| !doc.contains(f)).collect();
    assert!(missing.is_empty(), "undocumented flags: {missing:?}");
    assert!(doc.contains("prisk schema"));
}

#[test]
fn cli_reference_documents_every_exit_code() {
    let doc = read("docs/reference/cli.md");
    for code in 0..=5 {
        assert!(
            doc.contains(&format!("\n| {code} |")),
            "exit code {code} undocumented"
        );
    }
}

#[test]
fn ledger_and_role_values_in_the_schema_are_documented() {
    let schema: Value = serde_json::from_str(&prisk_stdout(&["schema"])).unwrap();
    let entry = &schema["$defs"]["ledger_entry"]["properties"];
    let ledger_doc = read("docs/reference/coverage-ledger.md");
    let facts_doc = read("docs/reference/facts.md");
    let all = format!("{ledger_doc}\n{facts_doc}");

    let values = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_string())
            .collect()
    };
    let mut missing = Vec::new();
    for (field, list) in [
        ("role", values(&entry["role"]["enum"])),
        ("disposition", values(&entry["disposition"]["enum"])),
        ("status", values(&entry["status"]["enum"])),
        ("reason", values(&entry["reason"]["oneOf"][0]["enum"])),
    ] {
        for v in undocumented(&all, list.iter().map(String::as_str)) {
            missing.push(format!("{field}: {v}"));
        }
    }
    assert!(
        missing.is_empty(),
        "undocumented schema values: {missing:?}"
    );
}

#[test]
fn every_fact_kind_in_the_golden_outputs_is_documented() {
    let facts_doc = read("docs/reference/facts.md");
    let mut kinds = BTreeSet::new();
    for name in ["standard", "manifest", "code"] {
        let doc: Value =
            serde_json::from_str(&read(&format!("crates/prisk-cli/tests/golden/{name}.json")))
                .unwrap();
        for fact in doc["facts"].as_array().unwrap() {
            kinds.insert(fact["kind"].as_str().unwrap().to_string());
        }
    }
    assert!(
        kinds.len() >= 8,
        "golden outputs cover too few kinds: {kinds:?}"
    );
    let missing = undocumented(&facts_doc, kinds.iter().map(String::as_str));
    assert!(missing.is_empty(), "undocumented fact kinds: {missing:?}");
}
