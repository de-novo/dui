//! Why an effect group cannot be drawn on the CPU raster: the paint of its boxes, text, inline
//! boxes and nested groups that the CPU drawer does not draw.

use super::{
    super::{box_shadow, corner_fill, text_background},
    Ramp,
    behind::Behind,
    isolation,
    masks::{mask_border, reflection},
    plan::{clipped, head, layered, own, px_value, step_area},
};
use crate::{
    RValue, effects,
    paint_order::{Painted, Step},
    shared::{
        border_sides::{border_sides, outline},
        control_lines,
        controls::is_field_tag,
        decorated_box::decorated_box,
        paint_tree::ellipsis_is_line,
        painter::{SharedPainter, hidden},
        radii::EllipticalRadii,
        style_values::{Rect, Values, edges, frame, keyword},
    },
};
use dui_layout::BoxNode;
use gpui::px;

/// The deepest nesting of groups inside one group.
const MAX_DEPTH: usize = 12;

const CONTROL: &str =
    "native form controls and embedded content are not drawn by the CPU group raster";

/// Whether the content of a box comes from outside the tree. A box without a size shows none of it.
fn is_embedded(tag: &str) -> bool {
    matches!(tag, "video" | "canvas" | "iframe" | "object" | "embed")
}

fn is_plain_field(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    let entry = painter.context.nodes.get(&node.id);
    entry.is_some_and(control_lines::is_plain_field)
}

/// Text paint the group does not draw: shadows, strokes, decorations, emphasis marks and
/// text clips.
fn text_refusal(values: &Values) -> Option<&'static str> {
    if matches!(values.get("textShadow"), Some(RValue::TextShadows(layers)) if !layers.is_empty()) {
        return Some("text shadows inside an effect group are not drawn on the CPU");
    }
    if px_value(values, "textStrokeWidth") > 0.0 {
        return Some("text strokes inside an effect group are not drawn on the CPU");
    }
    if keyword(values, "textDecorationLine").is_some_and(|line| line != "none") {
        return Some("text decorations inside an effect group are not drawn on the CPU");
    }
    if crate::emphasis::Marks::new(values).is_some() {
        return Some("emphasis marks inside an effect group are not drawn on the CPU");
    }
    if crate::glyph_paint::clips_text(values) {
        return Some("background-clip: text inside an effect group is not drawn on the CPU");
    }
    None
}

/// Why a box's own effects cannot be drawn by a CPU group.
fn node_refusal(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    let values = own(painter, node)?;
    if isolation::blend_mode(values).is_some_and(|mode| !crate::blend::known_layer(mode)) {
        return Some("an unknown blend mode inside an effect group is not drawn");
    }
    if Behind::at(painter, node, values).is_err() {
        return Some("a backdrop filter inside an effect group cannot be read");
    }
    let masks = effects::layers(values, "maskLayers");
    if let Some(reason) = masks
        .iter()
        .find_map(|layer| effects::unreadable(layer, painter.env))
    {
        return Some(reason);
    }
    if Ramp::of(values).is_err() {
        return Some("the ramp of a blur inside an effect group cannot be read");
    }
    if values.contains_key("filter") && effects::steps(values, painter.env).is_none() {
        return Some("a filter function inside an effect group cannot be read");
    }
    // A mask or backdrop of a box that wraps over lines would be cut per line.
    if node.inline_fragments.len() > 1
        && (!effects::layers(values, "maskLayers").is_empty()
            || mask_border(values).is_some()
            || reflection(values).is_some()
            || Behind::at(painter, node, values) != Ok(None))
    {
        return Some(
            "masks, reflections and backdrop filters of wrapped inline boxes are not drawn",
        );
    }
    None
}

/// Why the decoration of a box cannot be drawn.
fn decoration_refusal(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    let node = &*decorated_box(node);
    if node.kind == "placeholder" {
        return Some("placeholders are not drawn by the CPU group raster");
    }
    let values = own(painter, node)?;
    let tag = painter.tag(node);
    if is_embedded(tag)
        && node.width > 0.0
        && node.height > 0.0
        && !super::canvas::is_drawn(painter, &node.id)
        || painter.native(node, values).is_some()
        || is_field_tag(tag) && !is_plain_field(painter, node)
    {
        return Some(CONTROL);
    }
    if hidden(values) {
        return None;
    }
    if painter
        .context
        .nodes
        .get(&node.id)
        .is_some_and(|entry| entry.get("particles").is_some())
    {
        return Some("particles inside an effect group are not drawn on the CPU");
    }
    if matches!(values.get("borderImage"), Some(RValue::NineSlice(_))) {
        return Some("border images inside an effect group are not drawn on the CPU");
    }
    if values.contains_key("boxShadow") && !box_shadow::paints(values) {
        return Some("a box shadow inside an effect group cannot be read");
    }
    if crate::glyph_paint::clips_text(values) {
        return Some("background-clip: text inside an effect group is not drawn on the CPU");
    }
    if !node.gaps.is_empty()
        && ["columnDividerStyle", "rowDividerStyle"]
            .iter()
            .any(|name| keyword(values, name).is_some_and(|style| style != "none"))
    {
        return Some("gap decorations inside an effect group are not drawn on the CPU");
    }
    let sides = border_sides(values, edges(node.border));
    let drawn: Vec<_> = sides.iter().filter(|side| side.width > px(0.0)).collect();
    if drawn.iter().any(|side| side.style != "solid")
        || drawn.windows(2).any(|pair| pair[0].color != pair[1].color)
    {
        return Some("patterned or multicoloured borders inside an effect group are not drawn");
    }
    None
}

/// Why a text fragment of `container` cannot be drawn.
fn fragment_refusal(
    painter: &SharedPainter<'_>,
    container: &BoxNode,
    fragment: &dui_layout::TextLineFragment,
) -> Option<&'static str> {
    if fragment.list_marker {
        return Some("list markers inside an effect group are not drawn on the CPU");
    }
    let context = painter.context;
    let owner = fragment.node_id.as_deref().unwrap_or(&container.id);
    if context.decorations.contains_key(owner) || context.inline_effects.contains_key(owner) {
        return Some("decorated or inline-filtered text inside an effect group is not drawn");
    }
    context.styles.get(owner).and_then(text_refusal)
}

/// Why an inline box, which its block container draws line by line, cannot be drawn.
fn inline_refusal(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    let values = own(painter, node)?;
    if hidden(values) {
        return None;
    }
    if text_background::applies(node, values) {
        return Some(
            "a joined or spread text background inside an effect group is not drawn on the CPU",
        );
    }
    if painter.drawing_around(node).is_some() {
        return Some("drawings inside an effect group are not drawn on the CPU");
    }
    if corner_fill::applies(values) {
        return Some("filled corners of an inline box in an effect group are not drawn on the CPU");
    }
    decoration_refusal(painter, node)
}

/// Why the inline boxes of `parent` that its text pass draws cannot be drawn.
fn inline_boxes_refusal(painter: &SharedPainter<'_>, parent: &BoxNode) -> Option<&'static str> {
    painter.inline_boxes(parent).find_map(|child| {
        inline_refusal(painter, child).or_else(|| inline_boxes_refusal(painter, child))
    })
}

/// Why the transform of a group inside a group cannot be drawn.
fn transform_refusal(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    let transform = node.transform.as_ref()?;
    if crate::transform::similar(node, transform, painter.scale).is_some() {
        return None;
    }
    if crate::transform::flat_plane(node, transform, painter.scale).is_none() {
        return Some("boxes that share a 3D space inside an effect group are not drawn on the CPU");
    }
    let values = own(painter, node)?;
    let reads_backdrop =
        isolation::blend_mode(values).is_some() || Behind::at(painter, node, values) != Ok(None);
    reads_backdrop.then_some(
        "a turned box inside an effect group does not mix with what is behind it on the CPU",
    )
}

/// Why a step cannot be drawn.
fn step_refusal(
    painter: &SharedPainter<'_>,
    step: &Step<'_>,
    depth: usize,
    area: Option<Rect>,
) -> Option<&'static str> {
    match step {
        Step::Decoration(of, _) => painter
            .decorates(of)
            .then(|| decoration_refusal(painter, of.node))
            .flatten(),
        Step::TableLines(of, _) => of
            .node
            .collapsed_borders
            .as_ref()
            .is_some_and(|lines| !lines.is_empty())
            .then_some("shared table borders inside an effect group are not drawn on the CPU"),
        Step::Foreground(of, _) => (!painter.is_uncovered(of.node))
            .then_some("foreground layers inside an effect group are not drawn on the CPU"),
        Step::Content(of, _, _) => {
            let node = of.node;
            if painter
                .context
                .nodes
                .get(&node.id)
                .is_some_and(crate::shared::drawing::has_drawing)
                && !super::canvas::is_drawn(painter, &node.id)
            {
                return Some("drawings inside an effect group are not drawn on the CPU");
            }
            if is_field_tag(painter.tag(node)) {
                let values = own(painter, node).and_then(text_refusal);
                return values.or_else(|| (!is_plain_field(painter, node)).then_some(CONTROL));
            }
            if !painter.has_content(node) {
                return None;
            }
            if !(node.inline_ellipses.iter()).all(|mark| ellipsis_is_line(node, mark)) {
                return Some(
                    "text overflow ellipses inside an effect group are not drawn on the CPU",
                );
            }
            if !node.formula_lines.is_empty() {
                return Some(
                    "the lines of a formula inside an effect group are not drawn on the CPU",
                );
            }
            if node.inline_fragments.is_empty()
                && let Some(reason) = inline_boxes_refusal(painter, node)
            {
                return Some(reason);
            }
            node.text_lines
                .iter()
                .filter(|fragment| {
                    painter
                        .raised_box(node, fragment.node_id.as_deref())
                        .is_none()
                })
                .find_map(|fragment| fragment_refusal(painter, node, fragment))
                .or_else(|| painter.context.cpu_selection_refusal(node))
        }
        Step::Raised(of, container, _) => inline_refusal(painter, of.node)
            .or_else(|| inline_boxes_refusal(painter, of.node))
            .or_else(|| {
                container
                    .text_lines
                    .iter()
                    .filter(|fragment| {
                        painter
                            .raised_box(container, fragment.node_id.as_deref())
                            .is_some_and(|id| id == of.node.id)
                    })
                    .find_map(|fragment| fragment_refusal(painter, container, fragment))
                    .or_else(|| painter.context.cpu_selection_refusal(container))
            }),
        Step::Outline(of, _) => {
            let values = own(painter, of.node)?;
            if keyword(values, "outlineStyle")
                .is_some_and(|style| style != "none" && style != "solid")
            {
                return Some("patterned outlines inside an effect group are not drawn on the CPU");
            }
            (of.node.inline_fragments.len() > 1
                && outline(values, frame(of.node), EllipticalRadii::default(), 1.0).is_some())
            .then_some("outlines of wrapped inline boxes inside an effect group are not drawn")
        }
        Step::Group(of, _, steps) => {
            let node = of.node;
            if depth >= MAX_DEPTH {
                return Some("effect groups are nested too deeply for the CPU raster");
            }
            if painter.context.clips.contains_key(&node.id) {
                return Some("clip paths inside an effect group are not drawn on the CPU");
            }
            if let Some(reason) = transform_refusal(painter, node) {
                return Some(reason);
            }
            if let Some(reason) = node_refusal(painter, node) {
                return Some(reason);
            }
            if layered(painter, node)
                && isolation::inside(painter, node).1
                && !isolation::backdrop_root(painter, node)
            {
                return Some(
                    "a backdrop filter inside a stacking context reads past it, which the CPU group does not draw",
                );
            }
            check(painter, steps, depth + 1, area)
        }
    }
}

/// Why the steps of a group cannot be drawn on the CPU. Invisible steps, and steps that
/// paint nothing inside `area`, are skipped, as the drawer skips them.
pub(super) fn check(
    painter: &SharedPainter<'_>,
    steps: &[Step<'_>],
    depth: usize,
    area: Option<Rect>,
) -> Option<&'static str> {
    steps.iter().find_map(|step| {
        let (of, chain) = head(step);
        if of.opacity <= 0.0
            || area.is_some_and(|area| {
                !clipped(painter, chain, step_area(painter, step)).intersects(&area)
            })
        {
            return None;
        }
        step_refusal(painter, step, depth, area)
    })
}

/// Why the group of `of` cannot be drawn by the CPU group raster, if it cannot.
pub(super) fn refusal(
    painter: &SharedPainter<'_>,
    of: &Painted<'_>,
    steps: &[Step<'_>],
) -> Option<&'static str> {
    node_refusal(painter, of.node).or_else(|| check(painter, steps, 0, None))
}
