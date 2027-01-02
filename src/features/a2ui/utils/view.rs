use std::collections::HashSet;

use serde_json::{json, Value as Json};

use super::local_action::LocalContext;
use super::parse::parse_frame;
use crate::features::a2ui::constants::{CONTAINER_TYPES, MAX_DEPTH};
use crate::features::a2ui::types::{Node, NodeKind, Surface};
mod types;
pub use types::*;
mod press;
pub use press::{apply_edits, field_name, ignore_press};
use press::{button_press, input_path, input_value, json_edit};
pub(super) use press::{choice_press, local_press};
mod words;
pub use words::keep_node_words;
mod format;
use format::{date_field_name, date_type, field_type, fit_examples, icon_name, icon_symbol, label_of, layout, remote, str_of};
mod payload;
use payload::payload;

fn is_container(node: &Node) -> bool {
    CONTAINER_TYPES.contains(&node.type_name())
}

fn too_deep(node: &Node) -> Node {
    Node {
        id: node.id.clone(),
        weight: None,
        kind: NodeKind::Unsupported {
            component: node.type_name().into(),
            reason: format!("nested deeper than {MAX_DEPTH}"),
        },
    }
}

fn node_view(node: &Node, ctx: &ViewContext) -> NodeView {
    let mut view = NodeView {
        id: node.id.clone(),
        node_type: node.type_name().into(),
        children: node.children().iter().map(|c| c.id.clone()).collect(),
        grow: node.weight.is_some(),
        ..NodeView::default()
    };
    payload(node, ctx, &mut view);
    view
}

pub fn flatten(ctx: &ViewContext) -> Vec<NodeView> {
    fn visit(node: &Node, depth: usize, ctx: &ViewContext, seen: &mut HashSet<String>, out: &mut Vec<NodeView>) {
        if !seen.insert(node.id.clone()) {
            return;
        }
        let deep;
        let drawn = if depth >= MAX_DEPTH && is_container(node) {
            deep = too_deep(node);
            &deep
        } else {
            node
        };
        out.push(node_view(drawn, ctx));
        for child in drawn.children() {
            visit(child, depth + 1, ctx, seen, out);
        }
    }
    let mut out = vec![];
    visit(&ctx.surface.root, 1, ctx, &mut HashSet::new(), &mut out);
    out
}

pub fn surface_of(card: &CardInput) -> Result<Surface, String> {
    let messages: Json = serde_json::from_str(&card.messages).map_err(|_| "messages are not JSON".to_string())?;
    parse_frame(&json!({ "type": "a2ui", "kind": card.kind, "surfaceId": card.surface_id, "messages": messages }))
}

pub fn surface_view(input: &ViewInput) -> SurfaceView {
    let surface = match surface_of(&input.card) {
        Ok(surface) => surface,
        Err(reason) => {
            return SurfaceView {
                reason,
                ..SurfaceView::default()
            }
        }
    };
    let ctx = ViewContext {
        surface: &surface,
        model: apply_edits(&surface.model, &input.edits),
        interactive: input.interactive,
        local: LocalContext {
            busy: input.busy,
            newest_result_surface_id: (!input.newest_result.is_empty()).then(|| input.newest_result.clone()),
        },
        language: input.language.clone(),
    };
    SurfaceView {
        ok: true,
        reason: String::new(),
        surface_id: surface.surface_id.clone(),
        kind: surface.kind.as_str().into(),
        root: surface.root.id.clone(),
        nodes: flatten(&ctx).into_iter().map(keep_node_words).collect(),
    }
}
