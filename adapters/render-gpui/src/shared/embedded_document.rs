//! The document inside a frame: a card of its own in the content box of the frame.

use super::{node_table::NodeTable, painter::SharedPainter, style_values::frame};
use crate::{ArchiveFiles, Card, RenderEnv, RenderReport, SharedPaintContext, card_env};
use dui_layout::BoxNode;
use gpui::{App, Bounds, Pixels, Window, WindowTextSystem, point, px, size};
use serde_json::Value;
use std::{collections::BTreeMap, rc::Rc};

/// The laid-out documents by the identifier of their frame.
pub(crate) type EmbeddedCards = BTreeMap<String, Rc<Card>>;

const SCROLL_REASON: &str =
    "the document inside is taller than its frame; its scroll bar is not drawn";

pub(crate) fn document(node: &Value) -> Option<&Value> {
    node.get("embeddedDocument")
}

/// Lays out the documents of the frames of `nodes`.
pub(crate) fn lay_out(
    nodes: &NodeTable,
    root: &BoxNode,
    env: &RenderEnv,
    files: Option<&ArchiveFiles>,
    text: &Rc<WindowTextSystem>,
) -> Result<EmbeddedCards, String> {
    let mut cards = EmbeddedCards::new();
    let mut open = vec![root];
    while let Some(node) = open.pop() {
        open.extend(&node.children);
        let Some(model) = nodes.get(&node.id).and_then(document) else {
            continue;
        };
        let (width, height) = content_size(node);
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        let own = RenderEnv {
            device_scale: env.device_scale,
            font_scale: env.font_scale,
            unresolved_labels: env.unresolved_labels,
            executed: env.executed,
            ..card_env(model, width, height, env.asset_dir.clone())
        };
        let card = Card::lay_out(model, &own, files, text.clone())?;
        cards.insert(node.id.clone(), Rc::new(card));
    }
    Ok(cards)
}

/// Adds what the documents of the frames do not show to `report`, in the order in which they
/// were laid out.
pub(crate) fn report(context: &SharedPaintContext, root: &BoxNode, report: &mut RenderReport) {
    let mut open = vec![root];
    while let Some(node) = open.pop() {
        open.extend(&node.children);
        let (Some(model), Some(card)) = (
            context.nodes.get(&node.id).and_then(document),
            context.embedded.get(&node.id),
        ) else {
            continue;
        };
        let own = card.report(model);
        report.unresolved.extend(own.unresolved.iter().cloned());
        report.unrenderable.extend(own.unrenderable.iter().cloned());
        // A bar that lies over the content shows only while it scrolls.
        let classic = model
            .pointer("/environment/scrollbar/type")
            .and_then(Value::as_str);
        if classic == Some("classic") && card.content_height() > content_size(node).1 + 0.5 {
            report.push(crate::RenderIssue {
                property: "embeddedDocument".to_owned(),
                text: node.id.clone(),
                reason: SCROLL_REASON.to_owned(),
                unrenderable: true,
            });
        }
    }
}

fn content_size(node: &BoxNode) -> (f32, f32) {
    let (border, padding) = (node.border, node.padding);
    let width = node.width - border.left - border.right - padding.left - padding.right;
    let height = node.height - border.top - border.bottom - padding.top - padding.bottom;
    (width as f32, height as f32)
}

impl SharedPainter<'_> {
    pub(super) fn paint_embedded_document(
        &self,
        node: &BoxNode,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(card) = self.context.embedded.get(&node.id) else {
            return;
        };
        let (left, top) = (
            node.border.left + node.padding.left,
            node.border.top + node.padding.top,
        );
        let (width, height) = content_size(node);
        let bounds: Bounds<Pixels> = Bounds {
            origin: frame(node).origin + point(px(left as f32), px(top as f32)),
            size: size(px(width), px(height)),
        };
        crate::pen::masked(window, bounds, |window| {
            card.paint_over(bounds.origin, self.scale, window, cx);
        });
    }
}
