//! TypeScript and JavaScript extraction.

use std::collections::BTreeSet;

use tree_sitter::Node;

use super::walk::{definition, note_marker, preorder, span, Ctx, DefSpec};
use super::{Collected, Definition, MarkerClass, PackError, Signals};

const FUNCTION_VALUES: [&str; 4] = [
    "arrow_function",
    "function_expression",
    "function",
    "generator_function",
];

struct Item<'t> {
    node: Node<'t>,
    prefix: String,
    exported: bool,
    in_class: bool,
}

fn function_value(node: Node<'_>) -> bool {
    FUNCTION_VALUES.contains(&node.kind())
}

fn is_member_def(node: Node<'_>) -> bool {
    match node.kind() {
        "method_definition" => true,
        "field_definition" | "public_field_definition" => node
            .child_by_field_name("value")
            .is_some_and(function_value),
        _ => false,
    }
}

fn name_of(node: Node<'_>, ctx: &Ctx<'_>) -> Option<String> {
    node.child_by_field_name("name")
        .or_else(|| node.child_by_field_name("property"))
        .map(|n| ctx.text(n))
}

pub fn collect<'t>(root: Node<'t>, ctx: &mut Ctx<'_>) -> Result<Collected, PackError> {
    let mut defs = Vec::new();
    let mut exports = BTreeSet::new();
    let mut wildcards = BTreeSet::new();
    let mut stack: Vec<Item<'t>> = children(root)
        .into_iter()
        .rev()
        .map(|node| Item {
            node,
            prefix: String::new(),
            exported: false,
            in_class: false,
        })
        .collect();
    while let Some(item) = stack.pop() {
        ctx.visit()?;
        let node = item.node;
        match node.kind() {
            "export_statement" => {
                export_statement(node, &item, ctx, (&mut exports, &mut wildcards), &mut stack);
            }
            "function_declaration" | "generator_function_declaration" => {
                let name = name_of(node, ctx).unwrap_or_else(|| "default".to_owned());
                if item.exported {
                    exports.insert(name.clone());
                }
                defs.push(function_def(&item.prefix, &name, node, node, ctx)?);
            }
            _ if function_value(node) => {
                defs.push(function_def(&item.prefix, "default", node, node, ctx)?);
            }
            "class_declaration" | "abstract_class_declaration" | "class" => {
                let name = name_of(node, ctx).unwrap_or_else(|| "default".to_owned());
                if item.exported {
                    exports.insert(name.clone());
                }
                defs.push(class_def(&item.prefix, &name, node, ctx)?);
                if let Some(body) = node.child_by_field_name("body") {
                    for member in children(body).into_iter().rev() {
                        stack.push(Item {
                            node: member,
                            prefix: format!("{}{name}.", item.prefix),
                            exported: false,
                            in_class: true,
                        });
                    }
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for declarator in children(node) {
                    if declarator.kind() != "variable_declarator" {
                        continue;
                    }
                    let Some(name_node) = declarator.child_by_field_name("name") else {
                        continue;
                    };
                    if name_node.kind() != "identifier" {
                        continue;
                    }
                    let name = ctx.text(name_node);
                    if item.exported {
                        exports.insert(name.clone());
                    }
                    if let Some(value) = declarator.child_by_field_name("value") {
                        if function_value(value) {
                            defs.push(function_def(&item.prefix, &name, value, node, ctx)?);
                        }
                    }
                }
            }
            "method_definition" if item.in_class => {
                if let Some(name) = name_of(node, ctx) {
                    defs.push(method_def(&item.prefix, &name, node, node, ctx)?);
                }
            }
            "field_definition" | "public_field_definition" if item.in_class => {
                if let (Some(name), Some(value)) = (
                    name_of(node, ctx),
                    node.child_by_field_name("value")
                        .filter(|v| function_value(*v)),
                ) {
                    defs.push(method_def(&item.prefix, &name, value, node, ctx)?);
                }
            }
            _ => {}
        }
    }
    Ok((defs, exports, wildcards))
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

fn export_statement<'t>(
    node: Node<'t>,
    item: &Item<'t>,
    ctx: &Ctx<'_>,
    (exports, wildcards): (&mut BTreeSet<String>, &mut BTreeSet<String>),
    stack: &mut Vec<Item<'t>>,
) {
    if children(node).iter().any(|c| c.kind() == "*") {
        if let Some(source) = node.child_by_field_name("source") {
            wildcards.insert(unquote(&ctx.text(source)));
        }
    }
    let is_default = children(node).iter().any(|c| c.kind() == "default");
    if is_default {
        exports.insert("default".to_owned());
    }
    for child in children(node) {
        if child.kind() == "namespace_export" {
            if let Some(name) = child.named_child(0) {
                exports.insert(unquote(&ctx.text(name)));
            }
        }
        if child.kind() == "export_clause" {
            for spec in children(child) {
                if spec.kind() != "export_specifier" {
                    continue;
                }
                let exported = spec
                    .child_by_field_name("alias")
                    .or_else(|| spec.child_by_field_name("name"));
                if let Some(name) = exported {
                    exports.insert(ctx.text(name));
                }
            }
        }
    }
    let value = node
        .child_by_field_name("value")
        .filter(|v| is_default && (function_value(*v) || v.kind() == "class"));
    if let Some(inner) = node.child_by_field_name("declaration").or(value) {
        stack.push(Item {
            node: inner,
            prefix: item.prefix.clone(),
            exported: !is_default,
            in_class: false,
        });
    }
}

fn unquote(text: &str) -> String {
    text.trim_matches(|c| c == '"' || c == '\'' || c == '`')
        .to_owned()
}

fn body_of(node: Node<'_>) -> Vec<Node<'_>> {
    node.child_by_field_name("body").into_iter().collect()
}

fn function_def<'t>(
    prefix: &str,
    name: &str,
    sig: Node<'t>,
    span_of: Node<'t>,
    ctx: &mut Ctx<'_>,
) -> Result<Definition, PackError> {
    definition(
        DefSpec {
            kind: "function",
            name: format!("{prefix}{name}"),
            signature_of: sig,
            extra_signature: Vec::new(),
            body: body_of(sig),
            span_of,
        },
        &|_| false,
        ctx,
    )
}

fn method_def<'t>(
    prefix: &str,
    name: &str,
    sig: Node<'t>,
    span_of: Node<'t>,
    ctx: &mut Ctx<'_>,
) -> Result<Definition, PackError> {
    definition(
        DefSpec {
            kind: "method",
            name: format!("{prefix}{name}"),
            signature_of: sig,
            extra_signature: Vec::new(),
            body: body_of(sig),
            span_of,
        },
        &|_| false,
        ctx,
    )
}

fn class_def(
    prefix: &str,
    name: &str,
    node: Node<'_>,
    ctx: &mut Ctx<'_>,
) -> Result<Definition, PackError> {
    definition(
        DefSpec {
            kind: "class",
            name: format!("{prefix}{name}"),
            signature_of: node,
            extra_signature: Vec::new(),
            body: body_of(node),
            span_of: node,
        },
        &is_member_def,
        ctx,
    )
}

/// Call chain of a callee: `expect(x).not.toBe` is `["expect", "not", "toBe"]`
/// with `root_called` set, `expect.anything` is `["expect", "anything"]`.
struct Chain {
    parts: Vec<String>,
    root_called: bool,
}

fn chain_of(callee: Node<'_>, ctx: &mut Ctx<'_>) -> Result<Chain, PackError> {
    let mut parts = Vec::new();
    let mut node = callee;
    let mut previous = "call_expression";
    loop {
        ctx.visit()?;
        match node.kind() {
            "identifier" | "this" => {
                parts.push(ctx.text(node));
                break;
            }
            "member_expression" => {
                match (
                    node.child_by_field_name("property"),
                    node.child_by_field_name("object"),
                ) {
                    (Some(property), Some(object)) => {
                        parts.push(ctx.text(property));
                        previous = "member_expression";
                        node = object;
                    }
                    _ => break,
                }
            }
            "call_expression" => match node.child_by_field_name("function") {
                Some(function) => {
                    previous = "call_expression";
                    node = function;
                }
                None => break,
            },
            "parenthesized_expression" | "non_null_expression" | "await_expression" => {
                match node.named_child(0) {
                    Some(inner) => node = inner,
                    None => break,
                }
            }
            _ => break,
        }
    }
    parts.reverse();
    Ok(Chain {
        root_called: previous == "call_expression",
        parts,
    })
}

const WEAK_MATCHERS: [&str; 2] = ["toBeTruthy", "toBeDefined"];
const PLACEHOLDERS: [&str; 2] = ["anything", "any"];

pub fn signals(root: Node<'_>, ctx: &mut Ctx<'_>) -> Result<Signals, PackError> {
    let mut found = Signals::default();
    let mut failure = None;
    preorder(root, ctx, |node, ctx| {
        if failure.is_some() || node.kind() != "call_expression" {
            return;
        }
        let Some(function) = node.child_by_field_name("function") else {
            return;
        };
        match chain_of(function, ctx) {
            Ok(chain) => classify(&chain, node, &mut found),
            Err(error) => failure = Some(error),
        }
    })?;
    match failure {
        Some(error) => Err(error),
        None => Ok(found),
    }
}

fn classify(chain: &Chain, call: Node<'_>, found: &mut Signals) {
    let parts: Vec<&str> = chain.parts.iter().map(String::as_str).collect();
    let (first, second) = (parts.first().copied(), parts.get(1).copied());
    let is_assertion = match first {
        Some("expect") => {
            (chain.root_called && parts.len() >= 2)
                || (matches!(second, Some("poll" | "soft")) && parts.len() >= 3)
        }
        Some("assert") => true,
        _ => false,
    };
    if is_assertion {
        found.assertions += 1;
        if first == Some("expect") && parts.last().is_some_and(|m| WEAK_MATCHERS.contains(m)) {
            found.weak += 1;
        }
    }
    let placeholder = second.is_some_and(|s| PLACEHOLDERS.contains(&s));
    if first == Some("expect") && !chain.root_called && parts.len() == 2 && placeholder {
        found.weak += 1;
    }
    let marker = match (first, second) {
        (Some(f @ ("it" | "test" | "describe" | "context")), Some(s @ ("skip" | "todo"))) => {
            Some((format!("{f}.{s}"), MarkerClass::Skip))
        }
        (Some(f @ ("it" | "test" | "describe" | "context")), Some("only")) => {
            Some((format!("{f}.only"), MarkerClass::Focus))
        }
        (Some(f @ ("xit" | "xdescribe" | "xtest" | "xcontext")), None) if chain.root_called => {
            Some((f.to_owned(), MarkerClass::Skip))
        }
        (Some(f @ ("fit" | "fdescribe")), None) if chain.root_called => {
            Some((f.to_owned(), MarkerClass::Focus))
        }
        _ => None,
    };
    if let Some((name, class)) = marker {
        note_marker(&mut found.markers, &name, class, span(call));
    }
}
