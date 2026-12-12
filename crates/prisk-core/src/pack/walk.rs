//! Shared, non-recursive tree helpers.

use sha2::{Digest as _, Sha256};
use tree_sitter::Node;

use super::{Definition, Digest, Marker, MarkerClass, PackError};
use crate::document::Span;
use crate::limits::Budget;

pub struct Ctx<'a> {
    pub src: &'a [u8],
    pub budget: &'a mut Budget,
}

impl Ctx<'_> {
    pub fn visit(&mut self) -> Result<(), PackError> {
        self.budget.visit(1).map_err(|_| PackError::Nodes)
    }

    pub fn text(&self, node: Node<'_>) -> String {
        node.utf8_text(self.src).unwrap_or("").to_owned()
    }
}

/// One-based inclusive line span.
pub fn span(node: Node<'_>) -> Span {
    let start = node.start_position();
    let end = node.end_position();
    let last = if end.column == 0 && end.row > start.row {
        end.row
    } else {
        end.row + 1
    };
    ((start.row + 1) as u64, last as u64)
}

/// Digest of the leaf tokens under `roots`, skipping comments, zero-width
/// tokens and every subtree for which `skip` answers true.
pub fn digest<'t>(
    roots: &[Node<'t>],
    skip: &dyn Fn(Node<'t>) -> bool,
    ctx: &mut Ctx<'_>,
) -> Result<Digest, PackError> {
    let mut hasher = Sha256::new();
    for root in roots {
        let mut cursor = root.walk();
        'tree: loop {
            let node = cursor.node();
            ctx.visit()?;
            let skipped = node.kind() == "comment" || skip(node);
            if !skipped {
                if node.child_count() == 0 {
                    if node.end_byte() > node.start_byte() {
                        if let Some(bytes) = ctx.src.get(node.start_byte()..node.end_byte()) {
                            hasher.update(bytes);
                            hasher.update([0x1f]);
                        }
                    }
                } else if cursor.goto_first_child() {
                    continue;
                }
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    break 'tree;
                }
            }
        }
        hasher.update([0x1e]);
    }
    Ok(hasher.finalize().into())
}

/// Visits every node below `root` in document order.
pub fn preorder<'t>(
    root: Node<'t>,
    ctx: &mut Ctx<'_>,
    mut each: impl FnMut(Node<'t>, &mut Ctx<'_>),
) -> Result<(), PackError> {
    let mut cursor = root.walk();
    'tree: loop {
        ctx.visit()?;
        each(cursor.node(), ctx);
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'tree;
            }
        }
    }
    Ok(())
}

pub struct DefSpec<'t> {
    pub kind: &'static str,
    pub name: String,
    /// The node whose tokens (minus the body) form the signature.
    pub signature_of: Node<'t>,
    /// Nodes outside `signature_of` that also belong to the signature.
    pub extra_signature: Vec<Node<'t>>,
    pub body: Vec<Node<'t>>,
    pub span_of: Node<'t>,
}

pub fn definition<'t>(
    spec: DefSpec<'t>,
    body_skip: &dyn Fn(Node<'t>) -> bool,
    ctx: &mut Ctx<'_>,
) -> Result<Definition, PackError> {
    let body_ids: Vec<usize> = spec.body.iter().map(Node::id).collect();
    let mut roots = spec.extra_signature;
    roots.push(spec.signature_of);
    let signature = digest(&roots, &|n| body_ids.contains(&n.id()), ctx)?;
    let body = digest(&spec.body, body_skip, ctx)?;
    Ok(Definition {
        kind: spec.kind,
        name: spec.name,
        signature,
        body,
        span: span(spec.span_of),
    })
}

/// Gives the second and later definitions of a repeated name an ordinal suffix.
pub fn number_duplicates(defs: &mut [Definition]) {
    let mut seen: std::collections::BTreeMap<(&'static str, String), u32> =
        std::collections::BTreeMap::new();
    for def in defs.iter_mut() {
        let count = seen.entry((def.kind, def.name.clone())).or_insert(0);
        *count += 1;
        if *count > 1 {
            def.name = format!("{}#{count}", def.name);
        }
    }
}

pub fn note_marker(
    markers: &mut std::collections::BTreeMap<String, Marker>,
    name: &str,
    class: MarkerClass,
    at: Span,
) {
    markers
        .entry(name.to_owned())
        .and_modify(|m| m.count += 1)
        .or_insert(Marker {
            class,
            count: 1,
            first: at,
        });
}
