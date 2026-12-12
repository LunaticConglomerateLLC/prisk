#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Compatibility gate: the current build must honour the frozen v1 baselines
//! in `compat/v1/` (ADR 0009). Baselines are re-frozen only by the release
//! process, never by an ordinary change.

use std::path::PathBuf;

use assert_cmd::Command;
use serde_json::{json, Value};

fn baseline(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../compat/v1")
        .join(name);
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

/// Describes every way `new` breaks consumers of `old`: removed properties,
/// changed types or constants, narrowed enums.
fn breaks(old: &Value, new: &Value, at: &str, out: &mut Vec<String>) {
    let (Some(o), Some(n)) = (old.as_object(), new.as_object()) else {
        return;
    };
    for key in ["type", "const"] {
        if let Some(v) = o.get(key) {
            if n.get(key) != Some(v) {
                out.push(format!(
                    "{at}: `{key}` changed from {v} to {:?}",
                    n.get(key)
                ));
            }
        }
    }
    if let Some(values) = o.get("enum").and_then(Value::as_array) {
        let kept = n.get("enum").and_then(Value::as_array);
        for v in values {
            if !kept.is_some_and(|k| k.contains(v)) {
                out.push(format!("{at}: enum value {v} removed"));
            }
        }
    }
    if let Some(props) = o.get("properties").and_then(Value::as_object) {
        for (name, old_prop) in props {
            let path = format!("{at}/{name}");
            match n.get("properties").and_then(|p| p.get(name)) {
                Some(new_prop) => breaks(old_prop, new_prop, &path, out),
                None => out.push(format!("{path}: property removed")),
            }
        }
    }
    if let Some(defs) = o.get("$defs").and_then(Value::as_object) {
        for (name, old_def) in defs {
            let path = format!("{at}/$defs/{name}");
            match n.get("$defs").and_then(|d| d.get(name)) {
                Some(new_def) => breaks(old_def, new_def, &path, out),
                None => out.push(format!("{path}: definition removed")),
            }
        }
    }
    if let (Some(oi), Some(ni)) = (o.get("items"), n.get("items")) {
        breaks(oi, ni, &format!("{at}[]"), out);
    }
}

fn schema_breaks(old: &Value, new: &Value) -> Vec<String> {
    let mut out = Vec::new();
    breaks(old, new, "#", &mut out);
    out
}

#[test]
fn checker_accepts_additive_changes() {
    let old = json!({"type":"object","properties":{"a":{"type":"string","enum":["x"]}}});
    let new = json!({"type":"object","properties":{
        "a":{"type":"string","enum":["x","y"]},"b":{"type":"integer"}}});
    assert!(schema_breaks(&old, &new).is_empty());
}

#[test]
fn checker_reports_removed_properties_and_definitions() {
    let old = json!({"properties":{"a":{"type":"string"}},"$defs":{"d":{"type":"integer"}}});
    let new = json!({"properties":{},"$defs":{}});
    let found = schema_breaks(&old, &new);
    assert!(
        found.iter().any(|m| m.contains("property removed")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|m| m.contains("definition removed")),
        "{found:?}"
    );
}

#[test]
fn checker_reports_changed_types_constants_and_narrowed_enums() {
    let old = json!({"properties":{
        "a":{"type":"string"},"s":{"const":"prisk-facts/1"},"e":{"enum":["x","y"]}}});
    let new = json!({"properties":{
        "a":{"type":"integer"},"s":{"const":"prisk-facts/2"},"e":{"enum":["x"]}}});
    let found = schema_breaks(&old, &new);
    assert_eq!(found.len(), 3, "{found:?}");
}

#[test]
fn checker_descends_into_array_items() {
    let old =
        json!({"properties":{"l":{"type":"array","items":{"properties":{"k":{"type":"string"}}}}}});
    let new = json!({"properties":{"l":{"type":"array","items":{"properties":{}}}}});
    assert_eq!(schema_breaks(&old, &new).len(), 1);
}

#[test]
fn current_schema_is_a_compatible_evolution_of_the_frozen_baseline() {
    let old: Value = serde_json::from_str(&baseline("prisk-facts-1.schema.json")).unwrap();
    let new: Value = serde_json::from_str(&prisk_stdout(&["schema"])).unwrap();
    let found = schema_breaks(&old, &new);
    assert!(
        found.is_empty(),
        "schema breaks compatibility:\n{}",
        found.join("\n")
    );
}

#[test]
fn frozen_baseline_documents_still_validate_against_the_current_schema() {
    let schema: Value = serde_json::from_str(&prisk_stdout(&["schema"])).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for name in ["standard.json", "manifest.json", "code.json"] {
        let doc: Value = serde_json::from_str(&baseline(&format!("golden-{name}"))).unwrap();
        let errors: Vec<String> = validator.iter_errors(&doc).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{name} no longer validates: {errors:?}");
    }
}

#[test]
fn every_baseline_command_and_flag_is_still_accepted() {
    let help = format!(
        "{}\n{}\n{}",
        prisk_stdout(&["--help"]),
        prisk_stdout(&["facts", "--help"]),
        prisk_stdout(&["schema", "--help"])
    );
    let mut missing = Vec::new();
    for token in baseline("cli-surface.txt")
        .lines()
        .filter(|l| !l.trim().is_empty())
    {
        if !help.contains(token.trim()) {
            missing.push(token.to_string());
        }
    }
    assert!(
        missing.is_empty(),
        "removed from the CLI surface: {missing:?}"
    );
}
