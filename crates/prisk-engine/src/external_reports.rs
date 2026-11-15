//! Bounded, offline import of caller-supplied reports. Reports and every path
//! they name are untrusted data; no report is run as a command or used as policy.

use std::fs;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use quick_xml::{events::Event, Reader};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::git::{ChangeStatus, ChangedFile, ContentLookup, Repository};
use crate::snapshot::{
    Comparison, ComparisonMode, Evidence, Location, Reliability, ReportFormat, ReportGap,
    ReportGapReason, ReportProvenance, TrustLevel,
};

const MAX_REPORT_BYTES: u64 = 5 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 20 * 1024 * 1024;
const MAX_REPORTS: usize = 8;
const MAX_RECORDS: usize = 4096;
const MAX_DEPTH: usize = 20;
const MAX_STRING_BYTES: usize = 4096;
const MAX_ATTRIBUTES: usize = 64;

/// A report file explicitly supplied by the caller, independent of the
/// candidate repository's configuration. File contents are never executed.
#[derive(Debug, Clone)]
pub struct ReportInput {
    pub path: PathBuf,
    pub format: ReportFormat,
}

impl ReportInput {
    #[must_use]
    pub fn new(path: PathBuf, format: ReportFormat) -> Self {
        Self { path, format }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Import {
    pub evidence: Vec<Evidence>,
    pub reports: Vec<ReportProvenance>,
    pub gaps: Vec<ReportGap>,
}

impl Import {
    fn gap(&mut self, id: Option<&str>, reason: ReportGapReason, detail: &'static str) {
        self.gaps.push(ReportGap {
            report_id: id.map(str::to_string),
            reason,
            detail: detail.to_string(),
        });
    }
}

pub(crate) fn ingest(
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
    inputs: &[ReportInput],
) -> Import {
    let mut output = Import::default();
    if inputs.is_empty() {
        output.gap(
            None,
            ReportGapReason::NotProvided,
            "no external reports supplied; test, coverage and scan status unknown",
        );
    }
    if inputs.len() > MAX_REPORTS {
        output.gap(
            None,
            ReportGapReason::BoundExceeded,
            "report count exceeded (8)",
        );
    }
    let mut total_bytes = 0_u64;
    for input in inputs.iter().take(MAX_REPORTS) {
        let bytes = match read_report(repo, input) {
            Ok(bytes) => bytes,
            Err((reason, detail)) => {
                output.gap(None, reason, detail);
                continue;
            }
        };
        total_bytes += bytes.len() as u64;
        if total_bytes > MAX_TOTAL_BYTES {
            output.gap(
                None,
                ReportGapReason::BoundExceeded,
                "combined reports exceed 20 MiB",
            );
            continue;
        }
        let sha256 = sha256_hex(&bytes);
        let format = match input.format {
            ReportFormat::Sarif => "sarif",
            ReportFormat::Lcov => "lcov",
            ReportFormat::Junit => "junit",
        };
        let id = format!("{format}:sha256:{sha256}");
        let before = output.evidence.len();
        let gaps_before = output.gaps.len();
        match input.format {
            ReportFormat::Sarif => {
                import_sarif(&bytes, &id, repo, comparison, changes, &mut output);
            }
            ReportFormat::Lcov => import_lcov(&bytes, &id, repo, comparison, changes, &mut output),
            ReportFormat::Junit => {
                import_junit(&bytes, &id, repo, comparison, changes, &mut output);
            }
        }
        if output.evidence.len() == before && output.gaps.len() == gaps_before {
            output.gap(
                Some(&id),
                ReportGapReason::Unsupported,
                "report contained no usable changed-file evidence; status remains unknown",
            );
        }
        output.reports.push(ReportProvenance {
            id,
            format: input.format,
            sha256,
            accepted_records: u32::try_from(output.evidence.len() - before).unwrap_or(u32::MAX),
        });
    }
    output.reports.sort_by(|a, b| a.id.cmp(&b.id));
    output.evidence.sort_by(|a, b| {
        a.source
            .cmp(&b.source)
            .then_with(|| a.metric.cmp(&b.metric))
            .then_with(|| {
                a.location
                    .as_ref()
                    .map(|loc| (&loc.path, loc.line))
                    .cmp(&b.location.as_ref().map(|loc| (&loc.path, loc.line)))
            })
    });
    output.gaps.sort_by(|a, b| {
        a.report_id
            .cmp(&b.report_id)
            .then_with(|| a.detail.cmp(&b.detail))
    });
    output
}

fn read_report(
    repo: &Repository,
    input: &ReportInput,
) -> Result<Vec<u8>, (ReportGapReason, &'static str)> {
    // Relative inputs resolve against the analyzed repo, not the Action's
    // checkout. Absolute inputs permit reports in a separate trusted folder.
    if !input.path.is_absolute()
        && !input
            .path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err((
            ReportGapReason::InvalidPath,
            "report input escapes repository",
        ));
    }
    let path = if input.path.is_absolute() {
        input.path.clone()
    } else {
        repo.checkout_path().join(&input.path)
    };
    let metadata = fs::symlink_metadata(&path).map_err(|_| {
        (
            ReportGapReason::Unreadable,
            "report input could not be opened",
        )
    })?;
    if !metadata.file_type().is_file() || report_path_is_symlink_in_checkout(&path, repo) {
        return Err((
            ReportGapReason::InvalidPath,
            "report input is not a regular file or is a symlink",
        ));
    }
    let file = fs::File::open(&path).map_err(|_| {
        (
            ReportGapReason::Unreadable,
            "report input could not be opened",
        )
    })?;
    let mut bytes = Vec::new();
    file.take(MAX_REPORT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| {
            (
                ReportGapReason::Unreadable,
                "report input could not be read",
            )
        })?;
    if bytes.len() as u64 > MAX_REPORT_BYTES {
        return Err((ReportGapReason::SizeExceeded, "report exceeds 5 MiB limit"));
    }
    Ok(bytes)
}

fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}

fn report_path_is_symlink_in_checkout(path: &Path, repo: &Repository) -> bool {
    let root = repo.checkout_path();
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let mut current = root.to_path_buf();
    for part in relative.components() {
        current.push(part);
        if fs::symlink_metadata(&current).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return true;
        }
    }
    false
}

// Keep the record-state checks next to their branches: splitting this small
// state machine would make malformed SF/DA/end_of_record handling harder to audit.
#[allow(clippy::too_many_lines)]
fn import_lcov(
    bytes: &[u8],
    id: &str,
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
    output: &mut Import,
) {
    let Ok(body) = std::str::from_utf8(bytes) else {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "LCOV report is not UTF-8",
        );
        return;
    };
    let mut path: Option<String> = None;
    let mut in_record = false;
    let mut observed = false;
    let mut records = 0;
    let mut unsupported = false;
    for raw in body.lines() {
        records += 1;
        if records > MAX_RECORDS || raw.len() > MAX_STRING_BYTES {
            output.gap(
                Some(id),
                ReportGapReason::BoundExceeded,
                "LCOV line or record limit exceeded",
            );
            return;
        }
        let line = raw.trim_end_matches('\r');
        if let Some(name) = line.strip_prefix("SF:") {
            observed = true;
            if in_record {
                output.gap(
                    Some(id),
                    ReportGapReason::ParseFailure,
                    "LCOV record missing end_of_record",
                );
            }
            in_record = true;
            path = changed_path(name, repo, comparison, changes).map(|(path, _)| path);
            if path.is_none() {
                output.gap(
                    Some(id),
                    ReportGapReason::InvalidPath,
                    "LCOV source did not match a safe changed path",
                );
            }
        } else if let Some(measurement) = line.strip_prefix("DA:") {
            if !in_record {
                output.gap(
                    Some(id),
                    ReportGapReason::ParseFailure,
                    "LCOV DA entry without SF record",
                );
                continue;
            }
            let mut values = measurement.split(',');
            let position = values.next().and_then(|v| v.parse::<u32>().ok());
            let hits = values.next().and_then(|v| v.parse::<u64>().ok());
            if position.is_none_or(|n| n == 0) || hits.is_none() || values.count() > 1 {
                output.gap(
                    Some(id),
                    ReportGapReason::ParseFailure,
                    "invalid LCOV DA entry",
                );
                continue;
            }
            if let Some(path) = &path {
                let hits = hits.unwrap_or_default();
                output.evidence.push(external_evidence(
                    id,
                    if hits == 0 { "lcov:uncovered_line" } else { "lcov:covered_line" }.to_string(),
                    hits.to_string(),
                    Some(Location { path: path.clone(), line: position }),
                    vec!["untrusted coverage report; not verified against the assessed revision or proof of test quality".to_string()],
                ));
            }
        } else if line == "end_of_record" {
            if !in_record {
                output.gap(
                    Some(id),
                    ReportGapReason::ParseFailure,
                    "LCOV end_of_record without SF record",
                );
            }
            in_record = false;
            path = None;
        } else if line.starts_with("TN:") || line.starts_with("LF:") || line.starts_with("LH:") {
            // Metadata and redundant totals are not needed for line evidence.
        } else if ["FN:", "FNDA:", "FNF:", "FNH:", "BRDA:", "BRF:", "BRH:"]
            .iter()
            .any(|prefix| line.starts_with(prefix))
        {
            unsupported = true;
        } else if !line.is_empty() {
            output.gap(
                Some(id),
                ReportGapReason::Unsupported,
                "unknown LCOV record type",
            );
        }
    }
    if in_record {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "LCOV record missing end_of_record",
        );
    }
    if !observed {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "LCOV source records missing",
        );
    }
    if unsupported {
        output.gap(
            Some(id),
            ReportGapReason::Unsupported,
            "LCOV function or branch coverage is not imported",
        );
    }
}

#[derive(Clone, Copy)]
enum TestOutcome {
    Passed,
    Failure,
    Error,
    Skipped,
}

struct TestCase {
    identity: String,
    location: Option<Location>,
    outcome: TestOutcome,
    usable: bool,
}

fn xml_attribute(
    start: &quick_xml::events::BytesStart<'_>,
    name: &str,
) -> Result<Option<String>, ()> {
    let mut value = None;
    for (index, attribute) in start.attributes().enumerate() {
        if index >= MAX_ATTRIBUTES {
            return Err(());
        }
        let attribute = attribute.map_err(|_| ())?;
        if attribute.key.as_ref() == name {
            let decoded = attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map_err(|_| ())?;
            if decoded.len() > MAX_STRING_BYTES {
                return Err(());
            }
            value = Some(decoded.into_owned());
        }
    }
    Ok(value)
}

fn junit_case(
    start: &quick_xml::events::BytesStart<'_>,
    id: &str,
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
    output: &mut Import,
) -> TestCase {
    let get = |name| xml_attribute(start, name);
    let (Ok(name), Ok(classname), Ok(file), Ok(line)) =
        (get("name"), get("classname"), get("file"), get("line"))
    else {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "invalid JUnit testcase attributes",
        );
        return TestCase {
            identity: String::new(),
            location: None,
            outcome: TestOutcome::Passed,
            usable: false,
        };
    };
    let Some(name) = name else {
        output.gap(
            Some(id),
            ReportGapReason::Unsupported,
            "JUnit testcase name missing",
        );
        return TestCase {
            identity: String::new(),
            location: None,
            outcome: TestOutcome::Passed,
            usable: false,
        };
    };
    // Test names are untrusted and may contain private information or markup.
    // Only a digest is emitted; no message or stdout is reflected to reports.
    let identity = sha256_hex(format!("{}\0{name}", classname.unwrap_or_default()).as_bytes());
    let position = line
        .as_deref()
        .and_then(|line| line.parse::<u32>().ok())
        .filter(|n| *n > 0);
    if line.is_some() && position.is_none() {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "invalid JUnit testcase line number; location is file-scoped only",
        );
    }
    let location = if let Some(file) = file {
        if let Some((path, _)) = changed_path(&file, repo, comparison, changes) {
            Some(Location {
                path,
                line: position,
            })
        } else {
            output.gap(
                Some(id),
                ReportGapReason::InvalidPath,
                "JUnit testcase file did not match a safe changed path",
            );
            return TestCase {
                identity,
                location: None,
                outcome: TestOutcome::Passed,
                usable: false,
            };
        }
    } else {
        None
    };
    TestCase {
        identity,
        location,
        outcome: TestOutcome::Passed,
        usable: true,
    }
}

fn emit_case(case: TestCase, id: &str, output: &mut Import) {
    if !case.usable {
        return;
    }
    let status = match case.outcome {
        TestOutcome::Passed => "passed",
        TestOutcome::Failure => "failure",
        TestOutcome::Error => "error",
        TestOutcome::Skipped => "skipped",
    };
    let mut limitations = vec![
        "untrusted test report; test-to-revision mapping and suite completeness are not verified"
            .to_string(),
    ];
    if case.location.is_none() {
        limitations.push(
            "testcase has no changed-file location; cannot assign a file-level priority"
                .to_string(),
        );
    }
    output.evidence.push(external_evidence(
        id,
        format!("junit:{status}:{}", case.identity),
        status.to_string(),
        case.location,
        limitations,
    ));
}

// Event ordering, the ancestry stack, and the entity/depth bounds form one
// security-sensitive state machine. Keep them together for review.
#[allow(clippy::too_many_lines)]
fn import_junit(
    bytes: &[u8],
    id: &str,
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
    output: &mut Import,
) {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);
    let mut buffer = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut invalid_stack: Vec<bool> = Vec::new();
    let mut active_case: Option<TestCase> = None;
    let mut count = 0;
    let mut root_seen = false;
    let before = output.evidence.len();
    loop {
        count += 1;
        if count > MAX_RECORDS {
            output.gap(
                Some(id),
                ReportGapReason::BoundExceeded,
                "JUnit XML event limit exceeded",
            );
            return;
        }
        let Ok(event) = reader.read_event_into(&mut buffer) else {
            output.gap(
                Some(id),
                ReportGapReason::ParseFailure,
                "malformed JUnit XML",
            );
            return;
        };
        match event {
            Event::DocType(_) | Event::GeneralRef(_) => {
                output.evidence.truncate(before);
                output.gap(
                    Some(id),
                    ReportGapReason::ParseFailure,
                    "JUnit DTD and entities are forbidden",
                );
                return;
            }
            Event::Start(ref start) | Event::Empty(ref start) => {
                let name = start.name().as_ref().to_string();
                if stack.len() >= MAX_DEPTH || name.len() > MAX_STRING_BYTES {
                    output.gap(
                        Some(id),
                        ReportGapReason::BoundExceeded,
                        "JUnit XML depth or name limit exceeded",
                    );
                    return;
                }
                let parent = stack.last().map(String::as_str);
                let valid = !invalid_stack.last().copied().unwrap_or(false)
                    && match parent {
                        None => !root_seen && matches!(name.as_str(), "testsuite" | "testsuites"),
                        Some("testsuites") => name == "testsuite",
                        Some("testsuite") => matches!(
                            name.as_str(),
                            "testsuite" | "testcase" | "properties" | "system-out" | "system-err"
                        ),
                        Some("testcase") => matches!(
                            name.as_str(),
                            "failure"
                                | "error"
                                | "skipped"
                                | "system-out"
                                | "system-err"
                                | "properties"
                        ),
                        Some("properties") => name == "property",
                        _ => false,
                    };
                if parent.is_none() {
                    if !valid {
                        output.gap(
                            Some(id),
                            ReportGapReason::Unsupported,
                            "JUnit testsuite root required",
                        );
                        return;
                    }
                    root_seen = true;
                } else if !valid {
                    output.gap(
                        Some(id),
                        ReportGapReason::Unsupported,
                        "unsupported JUnit XML element or nesting",
                    );
                } else if name == "testcase" && parent == Some("testsuite") {
                    active_case = Some(junit_case(start, id, repo, comparison, changes, output));
                } else if parent == Some("testcase") {
                    if let Some(case) = active_case.as_mut() {
                        match name.as_str() {
                            "failure" => case.outcome = TestOutcome::Failure,
                            "error" => case.outcome = TestOutcome::Error,
                            "skipped" => case.outcome = TestOutcome::Skipped,
                            _ => {}
                        }
                    }
                }
                if matches!(event, Event::Start(_)) {
                    stack.push(name);
                    invalid_stack.push(!valid);
                } else if name == "testcase" && valid {
                    if let Some(case) = active_case.take() {
                        emit_case(case, id, output);
                    }
                }
            }
            Event::End(end) => {
                let name = end.name().as_ref().to_string();
                let invalid = invalid_stack.pop().unwrap_or(true);
                if stack.pop().as_deref() != Some(name.as_str()) {
                    output.gap(
                        Some(id),
                        ReportGapReason::ParseFailure,
                        "mismatched JUnit XML element",
                    );
                    return;
                }
                if name == "testcase" && !invalid {
                    if let Some(case) = active_case.take() {
                        emit_case(case, id, output);
                    }
                }
            }
            Event::Text(ref text) if text.len() > MAX_STRING_BYTES => {
                output.gap(
                    Some(id),
                    ReportGapReason::BoundExceeded,
                    "JUnit XML text limit exceeded",
                );
                return;
            }
            Event::CData(ref text) if text.len() > MAX_STRING_BYTES => {
                output.gap(
                    Some(id),
                    ReportGapReason::BoundExceeded,
                    "JUnit XML text limit exceeded",
                );
                return;
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    if !root_seen || !stack.is_empty() {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "JUnit XML root missing or unclosed",
        );
    }
}

// Check the raw input *before* allocating JSON values or validating against
// the schema: serde_json's built-in recursion limit is more permissive than
// our 20-level report bound, and a million tiny elements can fit within 5 MiB.
fn json_within_bounds(bytes: &[u8]) -> bool {
    let (mut depth, mut records, mut string_bytes) = (0_usize, 0_usize, 0_usize);
    let (mut in_string, mut escape) = (false, false);
    for byte in bytes {
        if in_string {
            if escape {
                escape = false;
            } else if *byte == b'\\' {
                escape = true;
            } else if *byte == b'"' {
                in_string = false;
                continue;
            }
            string_bytes += 1;
            if string_bytes > MAX_STRING_BYTES {
                return false;
            }
            continue;
        }
        match *byte {
            b'"' => {
                in_string = true;
                string_bytes = 0;
            }
            b'{' | b'[' => {
                depth += 1;
                records += 1;
                if depth > MAX_DEPTH || records > MAX_RECORDS {
                    return false;
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            b',' => {
                records += 1;
                if records > MAX_RECORDS {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

fn sarif_schema() -> Option<&'static (jsonschema::Validator, jsonschema::Validator)> {
    static SCHEMAS: OnceLock<Option<(jsonschema::Validator, jsonschema::Validator)>> =
        OnceLock::new();
    SCHEMAS
        .get_or_init(|| {
            // Pinned, bundled SARIF 2.1.0 draft-07 schema. All references are
            // local; no network resolution is enabled at runtime.
            let schema: Value =
                serde_json::from_str(include_str!("../schemas/sarif-2.1.0.json")).ok()?;
            let result = serde_json::json!({
                "$schema": "http://json-schema.org/draft-07/schema#",
                "$ref": "#/definitions/result",
                "definitions": schema.get("definitions")?,
            });
            Some((
                jsonschema::draft7::new(&schema).ok()?,
                jsonschema::draft7::new(&result).ok()?,
            ))
        })
        .as_ref()
}

// Validate the full document and each salvageable result in the same pass so
// unsupported locations always surface a gap instead of disappearing.
#[allow(clippy::too_many_lines)]
fn import_sarif(
    bytes: &[u8],
    id: &str,
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
    output: &mut Import,
) {
    if !json_within_bounds(bytes) {
        output.gap(
            Some(id),
            ReportGapReason::BoundExceeded,
            "SARIF depth, records or string limit exceeded",
        );
        return;
    }
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "invalid SARIF JSON",
        );
        return;
    };
    let Some((document_schema, result_schema)) = sarif_schema() else {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "bundled SARIF schema unavailable",
        );
        return;
    };
    if !document_schema.is_valid(&value) {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "SARIF 2.1.0 schema validation failed; only individually valid results considered",
        );
    }
    if value.get("version").and_then(Value::as_str) != Some("2.1.0") {
        output.gap(
            Some(id),
            ReportGapReason::Unsupported,
            "only SARIF 2.1.0 is supported",
        );
        return;
    }
    let Some(runs) = value.get("runs").and_then(Value::as_array) else {
        output.gap(
            Some(id),
            ReportGapReason::ParseFailure,
            "SARIF runs array missing",
        );
        return;
    };
    for run in runs {
        let Some(tool) = run.pointer("/tool/driver/name").and_then(Value::as_str) else {
            output.gap(
                Some(id),
                ReportGapReason::ParseFailure,
                "SARIF run tool identity missing",
            );
            continue;
        };
        if tool.is_empty() || tool.len() > 128 || tool.chars().any(char::is_control) {
            output.gap(
                Some(id),
                ReportGapReason::BoundExceeded,
                "SARIF run tool identity is empty, too long or contains controls",
            );
            continue;
        }
        if run.get("externalPropertyFileReferences").is_some() {
            output.gap(
                Some(id),
                ReportGapReason::Unsupported,
                "external SARIF property files are not loaded",
            );
        }
        let Some(results) = run.get("results").and_then(Value::as_array) else {
            output.gap(
                Some(id),
                ReportGapReason::ParseFailure,
                "SARIF run results array missing",
            );
            continue;
        };
        for result in results {
            if !result_schema.is_valid(result) {
                output.gap(
                    Some(id),
                    ReportGapReason::ParseFailure,
                    "invalid SARIF result structure",
                );
                continue;
            }
            let Some(rule) = result.get("ruleId").and_then(Value::as_str) else {
                output.gap(
                    Some(id),
                    ReportGapReason::Unsupported,
                    "SARIF result without rule ID cannot be correlated",
                );
                continue;
            };
            if rule.len() > 128 || rule.chars().any(char::is_control) {
                output.gap(
                    Some(id),
                    ReportGapReason::BoundExceeded,
                    "SARIF rule ID is too long or contains controls",
                );
                continue;
            }
            // Length-prefix the driver name so a colon in a tool name or rule
            // cannot make two different (tool, rule) pairs share an identity.
            // Equal rule IDs from unrelated scanners are not equivalent.
            let metric = format!("sarif:{}:{tool}:{rule}", tool.len());
            // SARIF defaults kind to "fail" independently of the level's
            // default "warning". A passing result can still have a warning
            // level, so preserving both prevents it becoming a review concern.
            let kind = result.get("kind").and_then(Value::as_str).unwrap_or("fail");
            let level = result
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("warning");
            let outcome = format!("{kind}:{level}");
            let locations = result.get("locations").and_then(Value::as_array);
            if locations.is_none_or(Vec::is_empty) {
                output.evidence.push(external_evidence(
                    id,
                    metric.clone(),
                    outcome.clone(),
                    None,
                    vec!["SARIF result has no physical location; cannot assign a file-level priority".to_string()],
                ));
                continue;
            }
            for loc in locations.into_iter().flatten() {
                let Some(uri) = loc
                    .pointer("/physicalLocation/artifactLocation/uri")
                    .and_then(Value::as_str)
                else {
                    output.gap(
                        Some(id),
                        ReportGapReason::Unsupported,
                        "SARIF location without direct artifact URI",
                    );
                    continue;
                };
                if loc
                    .pointer("/physicalLocation/artifactLocation/uriBaseId")
                    .is_some()
                {
                    output.gap(
                        Some(id),
                        ReportGapReason::Unsupported,
                        "SARIF uriBaseId resolution is unsupported",
                    );
                    continue;
                }
                let line = loc
                    .pointer("/physicalLocation/region/startLine")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok());
                if let Some((path, historical)) = changed_path(uri, repo, comparison, changes) {
                    let mut limitations = vec![
                        "untrusted report; revision and scan completeness are not verified"
                            .to_string(),
                    ];
                    if historical {
                        limitations.push("report path refers to a removed file or an old rename path; line may refer to the previous revision".to_string());
                    }
                    output.evidence.push(external_evidence(
                        id,
                        metric.clone(),
                        outcome.clone(),
                        Some(Location { path, line }),
                        limitations,
                    ));
                } else {
                    output.gap(Some(id), ReportGapReason::InvalidPath, "SARIF path escaped repository, was a symlink or did not match a changed file");
                }
            }
        }
    }
}

pub(crate) fn external_evidence(
    id: &str,
    metric: String,
    after: String,
    location: Option<Location>,
    limitations: Vec<String>,
) -> Evidence {
    Evidence {
        source: format!("external:{id}"),
        trust: TrustLevel::External,
        location,
        metric,
        before: None,
        after: Some(after),
        reliability: Reliability::Heuristic,
        limitations,
    }
}

/// Decode a relative SARIF URI without accepting encoded separators or a
/// percent-escaped traversal. Only repository-relative changed paths survive.
fn decoded_path(uri: &str) -> Option<String> {
    if uri.len() > 1024 || uri.contains(['?', '#', '\\', ':']) {
        return None;
    }
    let mut bytes = Vec::with_capacity(uri.len());
    let mut source = uri.as_bytes().iter();
    while let Some(&b) = source.next() {
        if b == b'%' {
            let high = char::from(*source.next()?).to_digit(16)?;
            let low = char::from(*source.next()?).to_digit(16)?;
            let decoded = u8::try_from(high * 16 + low).ok()?;
            if matches!(decoded, b'/' | b'\\' | b':') {
                return None;
            }
            bytes.push(decoded);
        } else {
            bytes.push(b);
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    let components: Vec<_> = Path::new(&path).components().collect();
    (!path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', ':', '\0', '?', '#'])
        && !path.chars().any(char::is_control)
        && components.iter().all(|c| matches!(c, Component::Normal(_)))
        && !path.split('/').any(|part| matches!(part, "." | ".." | "")))
    .then_some(path)
}

pub(crate) fn changed_path(
    uri: &str,
    repo: &Repository,
    comparison: &Comparison,
    changes: &[ChangedFile],
) -> Option<(String, bool)> {
    let path = decoded_path(uri)?;
    let change = changes
        .iter()
        .find(|change| change.path == path || change.old_path.as_deref() == Some(path.as_str()))?;
    let historical = change.path != path || change.status == ChangeStatus::Deleted;
    // A symlink in the checked-out tree must not redirect a report path. Even
    // when the worktree is absent, verify the Git object under assessment.
    let mut component = repo.checkout_path().to_path_buf();
    for part in Path::new(&path).components() {
        component.push(part);
        if fs::symlink_metadata(&component).is_ok_and(|m| m.file_type().is_symlink()) {
            return None;
        }
    }
    let sha = if historical {
        comparison
            .merge_base
            .as_ref()
            .unwrap_or(&comparison.base.resolved_sha)
    } else if comparison.mode == ComparisonMode::Staged {
        &comparison.base.resolved_sha
    } else {
        &comparison.head.resolved_sha
    };
    let blob = if comparison.mode == ComparisonMode::Staged && !historical {
        repo.blob_content_in_index(&path).ok()?
    } else {
        repo.blob_content_at_commit(sha, &path).ok()?
    };
    if matches!(blob, ContentLookup::Symlink | ContentLookup::Missing) {
        return None;
    }
    Some((change.path.clone(), historical))
}
