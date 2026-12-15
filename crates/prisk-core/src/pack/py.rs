//! Python extraction.

use std::collections::BTreeSet;

use tree_sitter::Node;

use super::walk::{definition, note_marker, preorder, span, Ctx, DefSpec};
use super::{Collected, MarkerClass, PackError, Signals};

struct Item<'t> {
    node: Node<'t>,
    prefix: String,
    in_class: bool,
    decorators: Vec<Node<'t>>,
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

fn is_member_def(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "function_definition" | "class_definition" | "decorated_definition"
    )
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
            in_class: false,
            decorators: Vec::new(),
        })
        .collect();
    while let Some(item) = stack.pop() {
        ctx.visit()?;
        let node = item.node;
        match node.kind() {
            "decorated_definition" => {
                if let Some(inner) = node.child_by_field_name("definition") {
                    let decorators = children(node)
                        .into_iter()
                        .filter(|c| c.kind() == "decorator")
                        .collect();
                    stack.push(Item {
                        node: inner,
                        prefix: item.prefix,
                        in_class: item.in_class,
                        decorators,
                    });
                }
            }
            "function_definition" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let kind = if item.in_class { "method" } else { "function" };
                    defs.push(definition(
                        DefSpec {
                            kind,
                            name: format!("{}{}", item.prefix, ctx.text(name)),
                            signature_of: node,
                            extra_signature: item.decorators.clone(),
                            body: node.child_by_field_name("body").into_iter().collect(),
                            span_of: node,
                        },
                        &|_| false,
                        ctx,
                    )?);
                }
            }
            "class_definition" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let name = ctx.text(name);
                    let body = node.child_by_field_name("body");
                    defs.push(definition(
                        DefSpec {
                            kind: "class",
                            name: format!("{}{name}", item.prefix),
                            signature_of: node,
                            extra_signature: item.decorators.clone(),
                            body: body.into_iter().collect(),
                            span_of: node,
                        },
                        &is_member_def,
                        ctx,
                    )?);
                    if let Some(body) = body {
                        for member in children(body).into_iter().rev() {
                            stack.push(Item {
                                node: member,
                                prefix: format!("{}{name}.", item.prefix),
                                in_class: true,
                                decorators: Vec::new(),
                            });
                        }
                    }
                }
            }
            "expression_statement" if !item.in_class && item.prefix.is_empty() => {
                collect_all(node, ctx, (&mut exports, &mut wildcards));
            }
            _ => {}
        }
    }
    Ok((defs, exports, wildcards))
}

/// Names listed in `__all__ = [...]`, `__all__ += [...]` at module level. Any other
/// value for `__all__` is recorded as a wildcard: its names are not known.
fn collect_all(
    statement: Node<'_>,
    ctx: &Ctx<'_>,
    (exports, wildcards): (&mut BTreeSet<String>, &mut BTreeSet<String>),
) {
    let Some(assignment) = statement.named_child(0) else {
        return;
    };
    if !matches!(assignment.kind(), "assignment" | "augmented_assignment") {
        return;
    }
    let is_all = assignment
        .child_by_field_name("left")
        .is_some_and(|left| left.kind() == "identifier" && ctx.text(left) == "__all__");
    let Some(list) = assignment.child_by_field_name("right") else {
        return;
    };
    if !is_all {
        return;
    }
    if !matches!(list.kind(), "list" | "tuple") {
        wildcards.insert("__all__".to_owned());
        return;
    }
    for element in children(list) {
        if element.kind() != "string" {
            continue;
        }
        if let Some(content) = children(element)
            .into_iter()
            .find(|c| c.kind() == "string_content")
        {
            exports.insert(ctx.text(content));
        }
    }
}

struct Chain {
    parts: Vec<String>,
}

fn chain_of(callee: Node<'_>, ctx: &mut Ctx<'_>) -> Result<Chain, PackError> {
    let mut parts = Vec::new();
    let mut node = callee;
    loop {
        ctx.visit()?;
        match node.kind() {
            "identifier" => {
                parts.push(ctx.text(node));
                break;
            }
            "attribute" => {
                match (
                    node.child_by_field_name("attribute"),
                    node.child_by_field_name("object"),
                ) {
                    (Some(attribute), Some(object)) => {
                        parts.push(ctx.text(attribute));
                        node = object;
                    }
                    _ => break,
                }
            }
            "call" => match node.child_by_field_name("function") {
                Some(function) => node = function,
                None => break,
            },
            _ => break,
        }
    }
    parts.reverse();
    Ok(Chain { parts })
}

const MARKERS: [&str; 10] = [
    "pytest.mark.skip",
    "pytest.mark.skipif",
    "pytest.mark.xfail",
    "unittest.skip",
    "unittest.skipIf",
    "unittest.skipUnless",
    "unittest.expectedFailure",
    "pytest.skip",
    "pytest.xfail",
    "self.skipTest",
];

pub fn signals(root: Node<'_>, ctx: &mut Ctx<'_>) -> Result<Signals, PackError> {
    let mut found = Signals::default();
    let mut failure = None;
    // A decorator's own expression is handled by `decorator`. Asking a node for
    // its parent walks down from the root, which is quadratic on deep trees, so
    // the expression is remembered instead.
    let mut decorated = None;
    preorder(root, ctx, |node, ctx| {
        if failure.is_some() {
            return;
        }
        let result = match node.kind() {
            "assert_statement" => {
                found.assertions += 1;
                if node.named_child(0).is_some_and(|e| e.kind() == "true") {
                    found.weak += 1;
                }
                Ok(())
            }
            "call" if decorated != Some(node.id()) => call(node, ctx, &mut found),
            "decorator" => {
                decorated = node.named_child(0).map(|expression| expression.id());
                decorator(node, ctx, &mut found)
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            failure = Some(error);
        }
    })?;
    match failure {
        Some(error) => Err(error),
        None => Ok(found),
    }
}

fn call(node: Node<'_>, ctx: &mut Ctx<'_>, found: &mut Signals) -> Result<(), PackError> {
    let Some(function) = node.child_by_field_name("function") else {
        return Ok(());
    };
    let chain = chain_of(function, ctx)?;
    let joined = chain.parts.join(".");
    let last = chain.parts.last().map_or("", String::as_str);
    if last.starts_with("assert") || joined == "pytest.raises" || joined == "pytest.warns" {
        found.assertions += 1;
    }
    if last == "assertTrue" {
        let first_arg = node
            .child_by_field_name("arguments")
            .and_then(|args| args.named_child(0));
        if first_arg.is_some_and(|a| a.kind() == "true") {
            found.weak += 1;
        }
    }
    if MARKERS.contains(&joined.as_str()) {
        note_marker(&mut found.markers, &joined, MarkerClass::Skip, span(node));
    }
    Ok(())
}

fn decorator(node: Node<'_>, ctx: &mut Ctx<'_>, found: &mut Signals) -> Result<(), PackError> {
    let Some(expression) = node.named_child(0) else {
        return Ok(());
    };
    let chain = chain_of(expression, ctx)?;
    let joined = chain.parts.join(".");
    if MARKERS.contains(&joined.as_str()) {
        note_marker(&mut found.markers, &joined, MarkerClass::Skip, span(node));
    }
    Ok(())
}
