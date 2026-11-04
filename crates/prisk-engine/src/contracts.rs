//! Static public-shape comparisons. Candidate source is parsed as data only.

use std::collections::{BTreeMap, BTreeSet};

use crate::git::ContentLookup;
use crate::snapshot::{
    CoverageGap, CoverageGapReason, Evidence, Location, Reliability, TrustLevel,
};
use crate::syntax::{parse_tree, Language};

type Exports = BTreeMap<String, (String, u32)>;

pub(crate) struct ContractAnalysis {
    pub evidence: Vec<Evidence>,
    pub gaps: Vec<CoverageGap>,
}

struct ParsedExports {
    declarations: Exports,
    unsupported: BTreeSet<&'static str>,
}

pub(crate) fn assess(
    path: &str,
    old_path: Option<&str>,
    before: &ContentLookup,
    after: &ContentLookup,
) -> Result<ContractAnalysis, CoverageGap> {
    let old_is_schema = old_path
        .unwrap_or(path)
        .to_ascii_lowercase()
        .ends_with(".schema.json");
    let new_is_schema = path.to_ascii_lowercase().ends_with(".schema.json");
    let language = Language::from_path(path);
    if !old_is_schema && !new_is_schema && language.is_none() {
        return Ok(ContractAnalysis {
            evidence: Vec::new(),
            gaps: Vec::new(),
        });
    }
    let old = content(path, before)?;
    let new = content(path, after)?;
    if old_is_schema || new_is_schema {
        return schema(
            path,
            old.filter(|_| old_is_schema),
            new.filter(|_| new_is_schema),
        )
        .map(|evidence| ContractAnalysis {
            evidence,
            gaps: Vec::new(),
        });
    }
    let language = language.ok_or_else(|| {
        gap(
            path,
            CoverageGapReason::Unsupported,
            "unsupported public API language",
        )
    })?;
    let old = old
        .map(|text| exports(path, language, text))
        .transpose()?
        .unwrap_or_else(|| ParsedExports {
            declarations: Exports::new(),
            unsupported: BTreeSet::new(),
        });
    let new = new
        .map(|text| exports(path, language, text))
        .transpose()?
        .unwrap_or_else(|| ParsedExports {
            declarations: Exports::new(),
            unsupported: BTreeSet::new(),
        });
    let mut findings = Vec::new();
    for (symbol, (old_shape, old_line)) in &old.declarations {
        match new.declarations.get(symbol) {
            None => findings.push(evidence(path, *old_line, "export_removed", symbol)),
            Some((shape, line)) if shape != old_shape => {
                findings.push(evidence(path, *line, "export_changed", symbol));
            }
            _ => {}
        }
    }
    for (symbol, (_, line)) in &new.declarations {
        if !old.declarations.contains_key(symbol) {
            findings.push(evidence(path, *line, "export_added", symbol));
        }
    }
    let gaps = old
        .unsupported
        .union(&new.unsupported)
        .map(|detail| gap(path, CoverageGapReason::Unsupported, detail))
        .collect();
    Ok(ContractAnalysis {
        evidence: findings,
        gaps,
    })
}

fn content<'a>(path: &str, lookup: &'a ContentLookup) -> Result<Option<&'a str>, CoverageGap> {
    match lookup {
        ContentLookup::Missing => Ok(None),
        ContentLookup::Content {
            bytes,
            binary: false,
        } => std::str::from_utf8(bytes).map(Some).map_err(|_| {
            gap(
                path,
                CoverageGapReason::ParseFailure,
                "contract source is not UTF-8",
            )
        }),
        ContentLookup::Content { binary: true, .. } => Err(gap(
            path,
            CoverageGapReason::Binary,
            "contract source is binary",
        )),
        ContentLookup::Symlink => Err(gap(
            path,
            CoverageGapReason::Symlink,
            "contract source is a symlink",
        )),
        ContentLookup::Oversized(_) => Err(gap(
            path,
            CoverageGapReason::SizeExceeded,
            "contract source exceeds content bound",
        )),
    }
}

fn gap(path: &str, reason: CoverageGapReason, detail: &str) -> CoverageGap {
    CoverageGap {
        path: path.to_string(),
        reason,
        detail: Some(detail.to_string()),
    }
}

fn evidence(path: &str, line: u32, metric: &str, symbol: &str) -> Evidence {
    Evidence {
        source: "native:contract".to_string(), trust: TrustLevel::Native,
        location: Some(Location { path: path.to_string(), line: Some(line) }),
        metric: metric.to_string(), before: None, after: Some(symbol.to_string()),
        reliability: Reliability::Heuristic,
        limitations: vec!["A changed exported shape suggests compatibility review; static syntax does not prove a consumer breaks or the changed code runs.".to_string()],
    }
}

fn exports(path: &str, language: Language, text: &str) -> Result<ParsedExports, CoverageGap> {
    let tree = parse_tree(language, text).map_err(|mut err| {
        err.path = path.to_string();
        err
    })?;
    if tree.root_node().has_error() {
        return Err(gap(
            path,
            CoverageGapReason::ParseFailure,
            "public API parse contains syntax errors",
        ));
    }
    let mut out = Exports::new();
    let mut unsupported = BTreeSet::new();
    let mut cursor = tree.root_node().walk();
    for node in tree.root_node().named_children(&mut cursor) {
        let declaration = export_node(node, language, text, &mut unsupported);
        let Some(declaration) = declaration else {
            continue;
        };
        let Some(name) = declaration
            .child_by_field_name("name")
            .and_then(|n| n.utf8_text(text.as_bytes()).ok())
        else {
            continue;
        };
        if language == Language::Python && name.starts_with('_') {
            continue;
        }
        let end = if declaration.kind() == "function_item"
            || declaration.kind() == "function_declaration"
            || declaration.kind() == "function_definition"
        {
            declaration
                .child_by_field_name("body")
                .map_or(declaration.end_byte(), |n| n.start_byte())
        } else {
            declaration.end_byte()
        };
        let Some(shape) = text.get(declaration.start_byte()..end) else {
            continue;
        };
        let shape = shape.split_whitespace().collect::<Vec<_>>().join(" ");
        let line = u32::try_from(declaration.start_position().row + 1).unwrap_or(u32::MAX);
        out.insert(name.to_string(), (shape, line));
    }
    Ok(ParsedExports {
        declarations: out,
        unsupported,
    })
}

fn export_node<'a>(
    node: tree_sitter::Node<'a>,
    language: Language,
    text: &str,
    unsupported: &mut BTreeSet<&'static str>,
) -> Option<tree_sitter::Node<'a>> {
    match language {
        Language::Rust => {
            let mut cursor = node.walk();
            let public = node.children(&mut cursor).any(|child| {
                child.kind() == "visibility_modifier"
                    && child.utf8_text(text.as_bytes()).ok() == Some("pub")
            });
            if !public {
                return None;
            }
            if matches!(
                node.kind(),
                "function_item"
                    | "struct_item"
                    | "enum_item"
                    | "trait_item"
                    | "type_item"
                    | "const_item"
            ) {
                Some(node)
            } else {
                unsupported.insert(if node.kind() == "use_declaration" {
                    "Rust public re-export is not modeled"
                } else {
                    "Rust public declaration is not modeled"
                });
                None
            }
        }
        Language::JavaScript if node.kind() == "export_statement" => {
            let mut cursor = node.walk();
            let first = node.named_children(&mut cursor).next();
            if first.is_some_and(|child| {
                matches!(child.kind(), "function_declaration" | "class_declaration")
            }) {
                first
            } else {
                unsupported.insert("JavaScript export form is not modeled");
                None
            }
        }
        Language::Python if node.kind() == "decorated_definition" => {
            unsupported.insert("Python decorated public definition is not modeled");
            None
        }
        Language::Python if node.kind() == "expression_statement" => {
            if node
                .named_child(0)
                .and_then(|expression| expression.child_by_field_name("left"))
                .and_then(|left| left.utf8_text(text.as_bytes()).ok())
                == Some("__all__")
            {
                unsupported.insert("Python __all__ export list is not modeled");
            }
            None
        }
        Language::Python if matches!(node.kind(), "function_definition" | "class_definition") => {
            Some(node)
        }
        _ => None,
    }
}

fn schema(
    path: &str,
    before: Option<&str>,
    after: Option<&str>,
) -> Result<Vec<Evidence>, CoverageGap> {
    let parse = |text: &str| {
        serde_json::from_str::<serde_json::Value>(text)
            .map_err(|_| gap(path, CoverageGapReason::ParseFailure, "invalid JSON schema"))
    };
    let old = before.map(parse).transpose()?;
    let new = after.map(parse).transpose()?;
    let Some(old) = old else {
        return Ok(new.map_or_else(Vec::new, |_| vec![evidence(path, 1, "schema_added", path)]));
    };
    let Some(new) = new else {
        return Ok(vec![evidence(path, 1, "schema_removed", path)]);
    };
    if old == new {
        return Ok(Vec::new());
    }
    let metric = if path.split('/').any(|component| component == "events") {
        "event_contract_changed"
    } else {
        "schema_changed"
    };
    Ok(vec![evidence(path, 1, metric, path)])
}
