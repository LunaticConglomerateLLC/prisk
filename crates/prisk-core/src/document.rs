//! The `prisk-facts/1` document: types and their canonical JSON form.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use sha2::{Digest, Sha256};

use crate::canon::Json;
use crate::changeset::DiffParams;
use crate::limits::Limits;
use crate::model::{Disposition, Reason, Role, Status};

pub const SCHEMA: &str = "prisk-facts/1";

/// Every location in the document that can hold text taken from the analysed
/// repository, as selectors (`[]` for any array element, `.name` for a key).
/// The document lists them in its `untrusted` member and the schema marks the
/// same properties `x-prisk-untrusted`; consumers must treat these strings as
/// data and never as instructions. A test walks real output with hostile text
/// in every input and fails if such text appears anywhere else.
pub const UNTRUSTED_FIELDS: [&str; 8] = [
    "facts[].id",
    "facts[].path",
    "facts[].subject",
    "facts[].values.name",
    "facts[].values.version_after",
    "facts[].values.version_before",
    "ledger[].old_path",
    "ledger[].path",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    pub version: String,
    pub rules: Vec<(String, u32)>,
    pub packs: Vec<(String, String)>,
    pub limits: Limits,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub base: String,
    pub head: String,
    pub merge_base: String,
    pub diff: DiffParams,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    pub path: String,
    pub path_escaped: bool,
    pub old_path: Option<String>,
    pub status: Status,
    pub role: Role,
    pub language: Option<&'static str>,
    pub added: Option<u64>,
    pub deleted: Option<u64>,
    pub disposition: Disposition,
    pub reason: Option<Reason>,
}

/// An inclusive, 1-based line range.
pub type Span = (u64, u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub id: String,
    pub detector: String,
    pub detector_version: u32,
    pub kind: String,
    pub path: String,
    pub subject: String,
    pub base_span: Option<Span>,
    pub head_span: Option<Span>,
    pub values: BTreeMap<String, Json>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactsDocument {
    pub tool: Tool,
    pub input: Input,
    pub ledger: Vec<LedgerEntry>,
    pub facts: Vec<Fact>,
}

fn span_json(span: Option<Span>) -> Json {
    span.map_or(Json::Null, |(start, end)| {
        Json::Arr(vec![Json::uint(start), Json::uint(end)])
    })
}

impl LedgerEntry {
    fn to_json(&self) -> Json {
        Json::object([
            ("path", Json::str(&self.path)),
            ("old_path", Json::opt_str(self.old_path.as_deref())),
            (
                "path_encoding",
                Json::str(if self.path_escaped { "escaped" } else { "utf8" }),
            ),
            ("status", Json::str(self.status.as_str())),
            ("role", Json::str(self.role.as_str())),
            ("language", Json::opt_str(self.language)),
            ("added", Json::opt_uint(self.added)),
            ("deleted", Json::opt_uint(self.deleted)),
            ("disposition", Json::str(self.disposition.as_str())),
            ("reason", Json::opt_str(self.reason.map(Reason::as_str))),
        ])
    }
}

impl Fact {
    fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::str(&self.id)),
            ("detector", Json::str(&self.detector)),
            (
                "detector_version",
                Json::uint(u64::from(self.detector_version)),
            ),
            ("kind", Json::str(&self.kind)),
            ("path", Json::str(&self.path)),
            ("subject", Json::str(&self.subject)),
            ("base_span", span_json(self.base_span)),
            ("head_span", span_json(self.head_span)),
            ("values", Json::Obj(self.values.clone())),
        ])
    }
}

impl Tool {
    fn to_json(&self) -> Json {
        let rules = Json::object(
            self.rules
                .iter()
                .map(|(name, version)| (name.as_str(), Json::uint(u64::from(*version)))),
        );
        let packs = Json::object(
            self.packs
                .iter()
                .map(|(name, version)| (name.as_str(), Json::str(version))),
        );
        let limits = Json::object([
            ("max_file_bytes", Json::uint(self.limits.max_file_bytes)),
            ("max_total_bytes", Json::uint(self.limits.max_total_bytes)),
            ("max_node_visits", Json::uint(self.limits.max_node_visits)),
            ("max_facts", Json::uint(self.limits.max_facts as u64)),
            ("max_paths", Json::uint(self.limits.max_paths as u64)),
        ]);
        Json::object([
            ("name", Json::str("prisk")),
            ("version", Json::str(&self.version)),
            ("rules", rules),
            ("packs", packs),
            ("limits", limits),
        ])
    }
}

impl Input {
    fn to_json(&self) -> Json {
        let detection = if self.diff.rename_detection_complete {
            "complete"
        } else {
            "skipped"
        };
        let diff = Json::object([
            (
                "rename_similarity",
                Json::uint(u64::from(self.diff.rename_similarity)),
            ),
            ("copies", Json::Bool(self.diff.copies)),
            (
                "rename_limit",
                Json::uint(u64::from(self.diff.rename_limit)),
            ),
            ("rename_detection", Json::str(detection)),
        ]);
        Json::object([
            ("base", Json::str(&self.base)),
            ("head", Json::str(&self.head)),
            ("merge_base", Json::str(&self.merge_base)),
            ("diff", diff),
        ])
    }
}

impl FactsDocument {
    /// Paths whose content analysis did not complete, plus one when rename
    /// detection was skipped (added and deleted paths may be one renamed path).
    pub fn summary_gaps(&self) -> u64 {
        let paths = self
            .ledger
            .iter()
            .filter(|e| e.disposition.is_gap())
            .count() as u64;
        paths + u64::from(!self.input.diff.rename_detection_complete)
    }

    fn summary_json(&self) -> Json {
        let mut lines: BTreeMap<Role, u64> = Role::ALL.iter().map(|r| (*r, 0)).collect();
        let mut dispositions: BTreeMap<Disposition, u64> =
            Disposition::ALL.iter().map(|d| (*d, 0)).collect();
        let mut unknown = 0u64;
        for entry in &self.ledger {
            if let Some(count) = dispositions.get_mut(&entry.disposition) {
                *count += 1;
            }
            match (entry.added, entry.deleted) {
                (Some(added), Some(deleted)) => {
                    if let Some(total) = lines.get_mut(&entry.role) {
                        *total = total.saturating_add(added).saturating_add(deleted);
                    }
                }
                _ => unknown += 1,
            }
        }
        let known: u64 = lines.values().fold(0u64, |a, b| a.saturating_add(*b));
        let code = lines.get(&Role::Code).copied().unwrap_or(0);
        let permille = if known == 0 {
            Json::Null
        } else {
            let scaled = u128::from(code) * 1000 / u128::from(known);
            Json::uint(u64::try_from(scaled).unwrap_or(1000))
        };
        Json::object([
            ("files", Json::uint(self.ledger.len() as u64)),
            (
                "lines_by_role",
                Json::object(lines.iter().map(|(r, n)| (r.as_str(), Json::uint(*n)))),
            ),
            (
                "dispositions",
                Json::object(
                    dispositions
                        .iter()
                        .map(|(d, n)| (d.as_str(), Json::uint(*n))),
                ),
            ),
            ("production_code_permille", permille),
            ("lines_unknown_files", Json::uint(unknown)),
            ("gaps", Json::uint(self.summary_gaps())),
        ])
    }

    /// The document as a JSON value without the `digest` field.
    pub fn to_json_without_digest(&self) -> Json {
        Json::object([
            ("schema", Json::str(SCHEMA)),
            ("tool", self.tool.to_json()),
            ("input", self.input.to_json()),
            (
                "ledger",
                Json::Arr(self.ledger.iter().map(LedgerEntry::to_json).collect()),
            ),
            (
                "facts",
                Json::Arr(self.facts.iter().map(Fact::to_json).collect()),
            ),
            ("summary", self.summary_json()),
            (
                "untrusted",
                Json::Arr(UNTRUSTED_FIELDS.iter().map(|f| Json::str(*f)).collect()),
            ),
        ])
    }

    /// SHA-256 over the canonical bytes of the document without `digest`.
    pub fn digest(&self) -> String {
        let bytes = self.to_json_without_digest().to_canonical_bytes();
        let mut out = String::from("sha256:");
        for byte in Sha256::digest(&bytes) {
            let _ = write!(out, "{byte:02x}");
        }
        out
    }

    pub fn to_json(&self) -> Json {
        match self.to_json_without_digest() {
            Json::Obj(mut map) => {
                map.insert("digest".to_owned(), Json::Str(self.digest()));
                Json::Obj(map)
            }
            other => other,
        }
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        self.to_json().to_canonical_bytes()
    }
}
