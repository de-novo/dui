//! Places boxes on the zoomed and scrolled card.

use super::text_runs::scale_fixed_advance;
use dui_layout::BoxNode;
use gpui::{Pixels, Point};

/// The box of element `id` among the descendants of `node`.
pub(super) fn find_box<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    node.children.iter().find_map(|child| {
        (child.id == id)
            .then_some(child)
            .or_else(|| find_box(child, id))
    })
}

/// Project a completed tree into map space. Box positions are absolute but
/// fragments and marker symbols are relative to their containing box.
pub(crate) fn project(node: &mut BoxNode, origin: Point<Pixels>, scale: f64) {
    node.x = f32::from(origin.x) as f64 + node.x * scale;
    node.y = f32::from(origin.y) as f64 + node.y * scale;
    node.width *= scale;
    node.height *= scale;
    for edges in [&mut node.border, &mut node.padding] {
        edges.left *= scale;
        edges.right *= scale;
        edges.top *= scale;
        edges.bottom *= scale;
    }
    for gap in &mut node.gaps {
        gap.x = f32::from(origin.x) as f64 + gap.x * scale;
        gap.y = f32::from(origin.y) as f64 + gap.y * scale;
        gap.width *= scale;
        gap.height *= scale;
        for cell in &mut gap.cells {
            cell.start *= scale;
            cell.end *= scale;
        }
    }
    for fragment in &mut node.inline_fragments {
        fragment.x *= scale;
        fragment.y *= scale;
        fragment.width *= scale;
        fragment.height *= scale;
        fragment.line_above *= scale;
        fragment.line_below *= scale;
        fragment.hang *= scale;
    }
    for fragment in node
        .block_fragments
        .iter_mut()
        .chain(&mut node.formula_lines)
    {
        fragment.x *= scale;
        fragment.y *= scale;
        fragment.width *= scale;
        fragment.height *= scale;
    }
    for line in node.collapsed_borders.iter_mut().flatten() {
        line.x *= scale;
        line.y *= scale;
        line.width *= scale;
        line.height *= scale;
    }
    if let Some(indicators) = &mut node.scroll_indicators {
        let bars = [&mut indicators.vertical, &mut indicators.horizontal];
        let rects = bars
            .into_iter()
            .flatten()
            .flat_map(|bar| std::iter::once(&mut bar.track).chain(bar.thumb.as_mut()))
            .chain(indicators.corner.as_mut());
        for rect in rects {
            scale_indicator(rect, scale);
        }
    }
    for line in &mut node.scroll_edge_lines {
        scale_indicator(line, scale);
    }
    if let Some(arrow) = &mut node.popover_arrow {
        arrow.center *= scale;
        arrow.base *= scale;
        arrow.height *= scale;
    }
    if let Some(area) = &mut node.decoration_area {
        area.x *= scale;
        area.y *= scale;
        area.width *= scale;
        area.height *= scale;
    }
    for anchor in &mut node.inline_ellipses {
        anchor.x *= scale;
        anchor.y *= scale;
        anchor.height *= scale;
        anchor.baseline *= scale;
        anchor.available *= scale;
        anchor.style.font.size *= scale;
        anchor.style.font.letter_spacing *= scale;
        anchor.style.font.word_spacing *= scale;
        scale_fixed_advance(&mut anchor.style.font, scale);
    }
    for line in &mut node.text_lines {
        line.x *= scale;
        line.y *= scale;
        line.width *= scale;
        line.height *= scale;
        line.baseline *= scale;
        for glyph in &mut line.glyphs {
            glyph.x *= scale;
            glyph.y *= scale;
        }
        line.style.font.size *= scale;
        line.style.font.letter_spacing *= scale;
        line.style.font.word_spacing *= scale;
        scale_fixed_advance(&mut line.style.font, scale);
        if let Some(marker) = &mut line.marker_symbol {
            marker.x *= scale;
            marker.y *= scale;
            marker.width *= scale;
            marker.height *= scale;
        }
    }
    for child in &mut node.children {
        project(child, origin, scale);
    }
}

fn scale_indicator(rect: &mut dui_layout::IndicatorRect, scale: f64) {
    rect.x *= scale;
    rect.y *= scale;
    rect.width *= scale;
    rect.height *= scale;
}
