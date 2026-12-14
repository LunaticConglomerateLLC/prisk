//! Language packs: tree-sitter based extraction for TypeScript (including
//! TSX), JavaScript and Python.
//!
//! Extraction is bounded (node budget), never recursive, and never trusts a
//! tree that contains syntax errors: such files are reported, not guessed.

mod js;
mod py;
mod walk;

use std::collections::{BTreeMap, BTreeSet};

use tree_sitter::{Language, Parser};

use crate::document::Span;
use crate::limits::Budget;

/// Versions of the extraction rules, kept in step with `Cargo.lock` by a test.
pub const PACK_RULES_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    TypeScript,
    Tsx,
    JavaScript,
    Python,
}

impl Lang {
    /// The language name used in the ledger.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Lang::TypeScript | Lang::Tsx => "typescript",
            Lang::JavaScript => "javascript",
            Lang::Python => "python",
        }
    }

    fn grammar(self) -> Language {
        match self {
            Lang::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Lang::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Lang::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Lang::Python => tree_sitter_python::LANGUAGE.into(),
        }
    }
}

#[must_use]
pub fn lang_of(path: &str) -> Option<Lang> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    let ext = ext.to_ascii_lowercase();
    match ext.as_str() {
        "ts" | "mts" | "cts" => Some(Lang::TypeScript),
        "tsx" => Some(Lang::Tsx),
        "js" | "jsx" | "mjs" | "cjs" => Some(Lang::JavaScript),
        "py" | "pyi" => Some(Lang::Python),
        _ => None,
    }
}

/// Language packs and the grammar crate versions they are built on, sorted by name.
/// A test keeps these equal to the versions locked in `Cargo.lock`.
pub const PACKS: [(&str, &str); 3] = [
    ("javascript", "0.25.0"),
    ("python", "0.25.0"),
    ("typescript", "0.23.2"),
];

/// Definitions, explicit export names and wildcard export sources of one file.
type Collected = (Vec<Definition>, BTreeSet<String>, BTreeSet<String>);

pub type Digest = [u8; 32];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    /// `function`, `class` or `method`.
    pub kind: &'static str,
    /// Qualified by enclosing classes; repeated names get `#2`, `#3`, …
    pub name: String,
    /// Digest of everything about the definition except its body.
    pub signature: Digest,
    /// Digest of the body's tokens (comments and whitespace excluded).
    pub body: Digest,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerClass {
    Skip,
    Focus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    pub class: MarkerClass,
    pub count: u64,
    pub first: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Signals {
    pub assertions: u64,
    pub weak: u64,
    pub markers: BTreeMap<String, Marker>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extracted {
    pub defs: Vec<Definition>,
    /// Names the file explicitly exports.
    pub exports: BTreeSet<String>,
    /// Export sources that cannot be expanded without resolving other files:
    /// the module specifier of an `export * from`, or `__all__` when it is
    /// built from anything but a literal list. Names such a source supplies are
    /// not in `exports`.
    pub wildcards: BTreeSet<String>,
    pub signals: Option<Signals>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackError {
    /// The source does not parse cleanly.
    Syntax,
    /// The per-run node budget ran out.
    Nodes,
}

/// Parses `src` and extracts definitions, exports and (on request) test signals.
pub fn extract(
    lang: Lang,
    src: &[u8],
    want_signals: bool,
    budget: &mut Budget,
) -> Result<Extracted, PackError> {
    let mut parser = Parser::new();
    parser
        .set_language(&lang.grammar())
        .map_err(|_| PackError::Syntax)?;
    let tree = parser.parse(src, None).ok_or(PackError::Syntax)?;
    let root = tree.root_node();
    if root.has_error() {
        return Err(PackError::Syntax);
    }
    let mut ctx = walk::Ctx { src, budget };
    let (mut defs, exports, wildcards) = match lang {
        Lang::Python => py::collect(root, &mut ctx)?,
        _ => js::collect(root, &mut ctx)?,
    };
    walk::number_duplicates(&mut defs);
    let signals = if want_signals {
        Some(match lang {
            Lang::Python => py::signals(root, &mut ctx)?,
            _ => js::signals(root, &mut ctx)?,
        })
    } else {
        None
    };
    Ok(Extracted {
        defs,
        exports,
        wildcards,
        signals,
    })
}

#[cfg(test)]
mod tests;
