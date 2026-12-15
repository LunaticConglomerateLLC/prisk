//! Dependency and install-script deltas for the manifest formats `PRisk` parses.
//!
//! Only `package.json`, `pyproject.toml` and pip requirements files are parsed.
//! Every other manifest is reported at path level only.

use std::collections::BTreeMap;

use serde_json::Value;

pub const MANIFEST_RULES_VERSION: u32 = 4;

const NODE_SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];
const INSTALL_SCRIPTS: [&str; 4] = ["preinstall", "install", "postinstall", "prepare"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    PackageJson,
    Pyproject,
    Requirements,
}

#[must_use]
pub fn format_of(path: &str) -> Option<Format> {
    let lower = path.to_ascii_lowercase();
    let (dirs, name) = lower.rsplit_once('/').unwrap_or(("", lower.as_str()));
    match name {
        "package.json" => Some(Format::PackageJson),
        "pyproject.toml" => Some(Format::Pyproject),
        n => {
            let dirs: Vec<String> = dirs.split('/').map(str::to_owned).collect();
            crate::roles::is_requirements(&dirs, n).then_some(Format::Requirements)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepChange {
    pub kind: &'static str,
    pub section: String,
    pub name: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptChange {
    pub kind: &'static str,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Delta {
    pub deps: Vec<DepChange>,
    pub scripts: Vec<ScriptChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManifestError;

#[derive(Default)]
struct Parsed {
    deps: BTreeMap<(String, String), String>,
    scripts: BTreeMap<String, String>,
}

/// Compares the dependency declarations of two versions of one manifest.
/// An absent side (added or deleted file) declares nothing. A name dropped
/// from one section but still declared in another of the head is a move, not a
/// removal, so only the addition in the destination section is reported.
pub fn delta(
    format: Format,
    base: Option<&[u8]>,
    head: Option<&[u8]>,
) -> Result<Delta, ManifestError> {
    let before = parse_side(format, base)?;
    let after = parse_side(format, head)?;
    let mut out = Delta::default();
    let still_declared: std::collections::BTreeSet<&str> =
        after.deps.keys().map(|(_, name)| name.as_str()).collect();
    for key in before
        .deps
        .keys()
        .chain(after.deps.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        let (section, name) = key.clone();
        let (kind, b, a) = match (before.deps.get(key), after.deps.get(key)) {
            (Some(b), Some(a)) if b != a => (
                "dependency_version_changed",
                Some(b.clone()),
                Some(a.clone()),
            ),
            (Some(_), Some(_)) | (None, None) => continue,
            (Some(_), None) if still_declared.contains(key.1.as_str()) => continue,
            (Some(b), None) => ("dependency_removed", Some(b.clone()), None),
            (None, Some(a)) => ("dependency_added", None, Some(a.clone())),
        };
        out.deps.push(DepChange {
            kind,
            section,
            name,
            before: b,
            after: a,
        });
    }
    for name in before
        .scripts
        .keys()
        .chain(after.scripts.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        let kind = match (before.scripts.get(name), after.scripts.get(name)) {
            (Some(b), Some(a)) if b != a => "install_script_changed",
            (Some(_), Some(_)) | (None, None) => continue,
            (Some(_), None) => "install_script_removed",
            (None, Some(_)) => "install_script_added",
        };
        out.scripts.push(ScriptChange {
            kind,
            name: name.clone(),
        });
    }
    Ok(out)
}

fn parse_side(format: Format, bytes: Option<&[u8]>) -> Result<Parsed, ManifestError> {
    let Some(bytes) = bytes else {
        return Ok(Parsed::default());
    };
    let text = std::str::from_utf8(bytes).map_err(|_| ManifestError)?;
    match format {
        Format::PackageJson => parse_package_json(text),
        Format::Pyproject => parse_pyproject(text),
        Format::Requirements => Ok(parse_requirements(text)),
    }
}

fn parse_package_json(text: &str) -> Result<Parsed, ManifestError> {
    let value: Value = serde_json::from_str(text).map_err(|_| ManifestError)?;
    let root = value.as_object().ok_or(ManifestError)?;
    let mut parsed = Parsed::default();
    for section in NODE_SECTIONS {
        let Some(table) = root.get(section) else {
            continue;
        };
        let table = table.as_object().ok_or(ManifestError)?;
        for (name, version) in table {
            parsed
                .deps
                .insert((section.to_owned(), name.clone()), json_text(version));
        }
    }
    if let Some(scripts) = root.get("scripts") {
        let scripts = scripts.as_object().ok_or(ManifestError)?;
        for name in INSTALL_SCRIPTS {
            if let Some(body) = scripts.get(name) {
                parsed.scripts.insert(name.to_owned(), json_text(body));
            }
        }
    }
    Ok(parsed)
}

fn json_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn parse_pyproject(text: &str) -> Result<Parsed, ManifestError> {
    let root: toml::Table = text.parse().map_err(|_| ManifestError)?;
    let mut parsed = Parsed::default();
    if let Some(project) = root.get("project").and_then(toml::Value::as_table) {
        if let Some(list) = project.get("dependencies") {
            add_pep508(&mut parsed, "project.dependencies", list)?;
        }
        if let Some(extras) = project.get("optional-dependencies") {
            for (extra, list) in extras.as_table().ok_or(ManifestError)? {
                add_pep508(
                    &mut parsed,
                    &format!("project.optional-dependencies.{extra}"),
                    list,
                )?;
            }
        }
    }
    if let Some(groups) = root.get("dependency-groups") {
        for (group, list) in groups.as_table().ok_or(ManifestError)? {
            add_pep508(&mut parsed, &format!("dependency-groups.{group}"), list)?;
        }
    }
    if let Some(poetry) = root
        .get("tool")
        .and_then(toml::Value::as_table)
        .and_then(|tool| tool.get("poetry"))
        .and_then(toml::Value::as_table)
    {
        for key in ["dependencies", "dev-dependencies"] {
            if let Some(table) = poetry.get(key) {
                add_poetry(&mut parsed, &format!("tool.poetry.{key}"), table)?;
            }
        }
        if let Some(groups) = poetry.get("group").and_then(toml::Value::as_table) {
            for (group, body) in groups {
                if let Some(table) = body.get("dependencies") {
                    add_poetry(
                        &mut parsed,
                        &format!("tool.poetry.group.{group}.dependencies"),
                        table,
                    )?;
                }
            }
        }
    }
    Ok(parsed)
}

fn add_pep508(parsed: &mut Parsed, section: &str, list: &toml::Value) -> Result<(), ManifestError> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in list.as_array().ok_or(ManifestError)? {
        match entry {
            toml::Value::String(spec) => {
                let (name, rest) = split_requirement(spec);
                found.entry(name).or_default().push(rest);
            }
            toml::Value::Table(_) => {}
            _ => return Err(ManifestError),
        }
    }
    insert_joined(parsed, section, found);
    Ok(())
}

fn add_poetry(
    parsed: &mut Parsed,
    section: &str,
    table: &toml::Value,
) -> Result<(), ManifestError> {
    for (name, spec) in table.as_table().ok_or(ManifestError)? {
        if name == "python" {
            continue;
        }
        let text = match spec {
            toml::Value::String(s) => s.clone(),
            other => serde_json::to_string(other).map_err(|_| ManifestError)?,
        };
        parsed
            .deps
            .insert((section.to_owned(), normalise(name)), text);
    }
    Ok(())
}

fn parse_requirements(text: &str) -> Parsed {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut logical = String::new();
    for raw in text.lines() {
        if let Some(stripped) = raw.strip_suffix('\\') {
            logical.push_str(stripped);
            continue;
        }
        logical.push_str(raw);
        let line = std::mem::take(&mut logical);
        let line = strip_comment(&line).trim().to_owned();
        if line.is_empty() || line.starts_with('-') {
            continue;
        }
        let (name, rest) = split_requirement(&line);
        found.entry(name).or_default().push(rest);
    }
    let mut parsed = Parsed::default();
    insert_joined(&mut parsed, "requirements", found);
    parsed
}

fn strip_comment(line: &str) -> &str {
    if line.trim_start().starts_with('#') {
        return "";
    }
    let bytes = line.as_bytes();
    for (i, byte) in bytes.iter().enumerate() {
        if *byte == b'#' && i > 0 && bytes.get(i - 1).is_some_and(u8::is_ascii_whitespace) {
            return line.get(..i).unwrap_or(line);
        }
    }
    line
}

fn insert_joined(parsed: &mut Parsed, section: &str, found: BTreeMap<String, Vec<String>>) {
    for (name, mut specs) in found {
        specs.sort();
        parsed
            .deps
            .insert((section.to_owned(), name), specs.join(" || "));
    }
}

/// Splits a PEP 508 style requirement into a normalised name and the rest.
/// A requirement that is not name-first (a URL, say) keeps its raw text as the name.
fn split_requirement(spec: &str) -> (String, String) {
    let spec = spec.trim();
    let end = spec
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
        .unwrap_or(spec.len());
    let (name, rest) = spec.split_at(end);
    if name.is_empty() || rest.starts_with(['+', ':', '/']) {
        return (spec.to_owned(), String::new());
    }
    (normalise(name), rest.trim().to_owned())
}

fn normalise(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut separator = false;
    for c in name.chars() {
        if matches!(c, '-' | '_' | '.') {
            separator = true;
            continue;
        }
        if separator && !out.is_empty() {
            out.push('-');
        }
        separator = false;
        out.push(c.to_ascii_lowercase());
    }
    out
}

#[cfg(test)]
mod tests;
