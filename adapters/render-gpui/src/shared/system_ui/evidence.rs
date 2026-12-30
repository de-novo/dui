//! Check only text that survived layout. Font probes and discarded widths do
//! not describe the card. A control can supply a label without a text node.

use super::{Substitution, shape, uses_keyword};
use crate::shared::{
    context::SharedPaintContext,
    control_text::{self, Shown},
    painter::hidden,
    text_font,
    text_paint::shown_text,
    text_runs::line_glyphs,
};
use dui_layout::{BoxNode, TextStyle};
use gpui::WindowTextSystem;

pub(in crate::shared) fn evidence(
    system: &WindowTextSystem,
    root: &BoxNode,
    context: Option<&SharedPaintContext>,
) -> Substitution {
    let visible = |id: &str| {
        context.is_none_or(|ctx| {
            !ctx.styles.get(id).is_some_and(hidden)
                && ctx.opacities.get(id).is_none_or(|alpha| *alpha > 0.0)
        })
    };
    let mut result = Substitution::None;
    let mut next = vec![root];
    while let Some(node) = next.pop() {
        next.extend(&node.children);
        for line in &node.text_lines {
            if !control_text::is_stand_in(line)
                && line.marker_symbol.is_none()
                && visible(line.node_id.as_deref().unwrap_or(&node.id))
            {
                result = result.max(check(system, &shown_text(line), &line.style));
            }
        }
        if let Some(ctx) = context
            && matches!(node.tag.as_deref(), Some("input" | "textarea" | "select"))
            && node.text_lines.iter().all(control_text::is_stand_in)
            && visible(&node.id)
        {
            result = result.max(control(system, ctx, node).unwrap_or_default());
        }
        if result == Substitution::PackagedAdvance {
            break;
        }
    }
    result
}

fn check(system: &WindowTextSystem, text: &str, style: &TextStyle) -> Substitution {
    if text.is_empty() || !uses_keyword(&style.font.family) {
        return Substitution::None;
    }
    shape(system, text, (style, 1.0), true, None).2
}

fn control(
    system: &WindowTextSystem,
    ctx: &SharedPaintContext,
    node: &BoxNode,
) -> Option<Substitution> {
    let entry = ctx.nodes.get(&node.id)?;
    let values = ctx.styles.get(&node.id)?;
    let look;
    let (text, values) = match control_text::painted(entry, values)? {
        Shown::Value(text) => (text, values),
        Shown::Placeholder(text) => {
            look = ctx.placeholder(&node.id, values, 1.0);
            if look.opacity <= 0.0 {
                return None;
            }
            (text, look.values.as_ref())
        }
    };
    let text = control_text::transformed(&text, values);
    Some(check(
        system,
        &line_glyphs(&text),
        &text_font::style_of(values),
    ))
}
