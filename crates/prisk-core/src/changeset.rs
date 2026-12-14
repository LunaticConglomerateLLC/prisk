//! The input to the analysis: a fully materialised, bounded changeset.

use std::fmt::Write as _;

use crate::model::Status;

pub const BINARY_SNIFF_BYTES: usize = 8000;

/// Git's own heuristic: a NUL byte in the first 8000 bytes means binary.
pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_SNIFF_BYTES).any(|&b| b == 0)
}

/// A repository path rendered as JSON-safe text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedPath {
    pub text: String,
    /// When true, `text` uses the escaped form: each byte that is not part of
    /// valid UTF-8 is written `\xHH` and each literal backslash `\\`.
    pub escaped: bool,
}

pub fn encode_path(bytes: &[u8]) -> EncodedPath {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return EncodedPath {
            text: text.to_owned(),
            escaped: false,
        };
    }
    let mut text = String::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                push_valid(&mut text, valid);
                break;
            }
            Err(error) => {
                let (valid, after) = rest.split_at(error.valid_up_to());
                if let Ok(valid) = std::str::from_utf8(valid) {
                    push_valid(&mut text, valid);
                }
                let bad = error.error_len().unwrap_or(after.len());
                for byte in after.iter().take(bad) {
                    let _ = write!(text, "\\x{byte:02x}");
                }
                rest = after.get(bad..).unwrap_or(&[]);
            }
        }
    }
    EncodedPath {
        text,
        escaped: true,
    }
}

fn push_valid(text: &mut String, valid: &str) {
    for c in valid.chars() {
        if c == '\\' {
            text.push_str("\\\\");
        } else {
            text.push(c);
        }
    }
}

/// The content of one blob, bounded by the acquisition limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blob {
    Bytes(Vec<u8>),
    /// Larger than the per-file limit; the size in bytes. Never read.
    TooLarge(u64),
    /// Withheld because the per-run byte budget was already spent; never read.
    OverBudget,
    /// The object is referenced but absent from the object database.
    Missing,
}

/// One side (base or head) of a changed path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Side {
    Absent,
    File(Blob),
    Symlink,
    Submodule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineStats {
    pub added: u64,
    pub deleted: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// The path on the head side, or on the base side for a deletion.
    pub path: Vec<u8>,
    /// The base-side path for a rename or copy.
    pub old_path: Option<Vec<u8>>,
    pub status: Status,
    pub old: Side,
    pub new: Side,
    /// Line counts from the Git diff, present only for text-to-text changes.
    pub stats: Option<LineStats>,
}

/// A file of the head tree that detectors consult without it having changed,
/// such as the lockfile that governs a changed manifest. Only files that exist
/// are listed. Never analysed as part of the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextFile {
    pub path: Vec<u8>,
    /// `None` when only the file's existence was needed, or it is not a regular file.
    pub content: Option<Blob>,
}

/// The parameters that determined how Git paired renames and copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffParams {
    pub rename_similarity: u8,
    pub copies: bool,
    pub rename_limit: u32,
    /// False when the number of changed paths exceeded `rename_limit`, so
    /// renames and copies were reported as additions and deletions.
    pub rename_detection_complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeSet {
    pub base: String,
    pub head: String,
    pub merge_base: String,
    pub diff: DiffParams,
    pub files: Vec<ChangedFile>,
    /// Head-tree files consulted by pairing, sorted by path.
    pub context: Vec<ContextFile>,
}

#[cfg(test)]
mod tests;
