//! Effect groups drawn on the CPU.
//!
//! Opacity, a filter, a mask, a mask border and a reflection apply to an element and its
//! descendants as one group (CSS Color 4 §3.2, Filter Effects 1 §5, CSS Masking 1 §7). A
//! blend mode mixes a group with the backdrop of the stacking context around it, and a
//! backdrop filter reads what is painted behind the box (Compositing and Blending 1 §3,
//! Filter Effects 2 §3). When every step of the group is paint the CPU raster draws (box
//! shadows, backgrounds, solid borders and outlines, glyph coverage, images and SVG,
//! overflow clips, nested groups and transforms that only move and scale), the group is
//! drawn into one bounded raster at dui-layout geometry, and the effects apply to that
//! raster: overlapping children under group opacity show the group, not each other.
//! Anything else keeps the GPU path, which draws every piece, and the element is reported
//! unsupported with the reason.
//!
//! The group draws the steps [`crate::paint_order`] gives (CSS 2.2 Appendix E), each under
//! its own clips, the same steps the GPU path paints; it has no order of its own.
use super::{
    BoxNode, EllipticalRadii, Rect, SharedPainter, Values, border_sides, box_extras, box_shadow,
    clip_coverage, clip_path, color_value, decorated_box, edges, elliptical_radii, fitted_rect,
    frame, hidden, inset, is_control_tag, keyword, line_glyphs, number, outline, overflow_clip,
    paints_own_style, projected_layer, styled_runs, tracked_layout,
};
use crate::paint_order::{Chain, Painted, Step};
use crate::raster::{self, Pixel, Raster};
use crate::{RValue, effects};
use gpui::{App, Bounds, Pixels, Point, SharedString, Window, point, px, size};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

mod isolation;

/// The deepest nesting of groups inside one group.
const MAX_DEPTH: usize = 12;

const TOO_LARGE: &str = "the effect group is too large for the CPU raster";
const COARSE: &str = "the effect group is drawn below the device resolution to fit the CPU raster";
const UNDRAWN: &str = "the effect group could not be drawn on the CPU raster";
const INLINE_DECORATION: &str =
    "inline box decorations inside an effect group are not drawn on the CPU";

/// What the CPU groups found out about one tree while it is painted.
#[derive(Default)]
pub(super) struct Memo {
    /// Whether the blend modes and backdrop filters inside a box reach past it.
    reaches: RefCell<BTreeMap<String, (bool, bool)>>,
    /// The area the steps of a group paint into, before its own effects.
    extents: RefCell<BTreeMap<String, Rect>>,
    /// The area a box and its subtree paint into.
    boxes: RefCell<BTreeMap<String, Rect>>,
}

/// The box's own computed style. Text runs and placeholders have none: their maps list
/// what they inherit, and no box effect of the parent applies to them a second time.
fn own<'a>(painter: &SharedPainter<'a>, node: &BoxNode) -> Option<&'a Values> {
    paints_own_style(node)
        .then(|| painter.context.styles.get(&node.id))
        .flatten()
}

/// Whether the box paints anything besides its own decoration.
fn has_content(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    !node.children.is_empty()
        || !node.text_lines.is_empty()
        || !node.inline_ellipses.is_empty()
        || !node.inline_fragments.is_empty()
        || matches!(painter.tag(node), "svg" | "img")
}

/// Whether an inline box paints a background, border, shadow or outline of its own.
fn inline_decorated(node: &BoxNode, values: &Values) -> bool {
    let sides = border_sides(values, edges(node.border));
    color_value(values, "backgroundColor").is_some()
        || !effects::layers(values, "fillLayers").is_empty()
        || sides.iter().any(|side| side.width > px(0.0))
        || values.contains_key("boxShadow")
        || outline(values, frame(node), EllipticalRadii::default(), 1.0).is_some()
}

/// The effect a box is drawn as a CPU group of its own for, whatever is inside it, as the
/// model property it is reported under.
pub(super) fn own_effect(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    let values = own(painter, node)?;
    if mask_border(values).is_some() {
        return Some("maskBorder");
    }
    if reflection(values).is_some() {
        return Some("reflection");
    }
    if effects::background_only(values, has_content(painter, node)) {
        // A box that paints only its background is drawn by `effects::paint_background`.
        return None;
    }
    if !effects::layers(values, "maskLayers").is_empty() {
        return Some("maskLayers");
    }
    let steps = effects::steps(values, painter.env).unwrap_or_default();
    if !steps.is_empty() && crate::color_filter::exact(&steps).is_none() {
        return Some("filter");
    }
    // The block container fades the text of an undecorated inline box by itself. Opacity
    // composited per drawing step (Android `hasOverlappingRendering` false) is no group:
    // the GPU path fades every step on its own.
    if number(values, "opacity").is_some_and(|opacity| opacity < 1.0)
        && keyword(values, "opacityCompositing") != Some("per-draw")
        && (node.inline_fragments.is_empty() || inline_decorated(node, values))
    {
        return Some("opacity");
    }
    painter
        .context
        .clips
        .contains_key(&node.id)
        .then_some(clip_coverage::PROPERTY)
}

/// The areas of a box's clip shapes, in the coordinates it is painted in.
pub(super) fn clip_areas(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    clips: &[dui_core::source_model::ClipShapeClip],
) -> Vec<clip_path::Area> {
    let values = painter.values(node);
    clips
        .iter()
        .filter_map(|clip| clip_path::area(clip, node, &values, painter.env, painter.scale))
        .collect()
}

/// Whether the box mixes with, or filters, the backdrop of the group around it, so it is a
/// layer of its own inside that group.
pub(super) fn layer(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    own(painter, node).is_some_and(|values| {
        isolation::blend_mode(values).is_some() || isolation::backdrop_blur(values) != Ok(None)
    })
}

/// The effect a box is drawn as a CPU group for because of what is inside it: it is the
/// stacking context of blend modes inside it, or the backdrop root of backdrop filters.
/// The page root is drawn by [`SharedPainter::paint_page`] instead.
pub(super) fn pending_effect(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    own(painter, node)?;
    if painter.canvas.is_some_and(|(root, _)| root == node.id) {
        return None;
    }
    let (blend, backdrop) = isolation::inside(painter, node);
    if backdrop && isolation::backdrop_root(painter, node) {
        return Some("backdropBlur");
    }
    if blend && isolation::isolates(painter, node) {
        return Some("blendMode");
    }
    None
}

/// The effect a box is drawn as a CPU group for.
pub(super) fn effect(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    own_effect(painter, node)
        .or_else(|| pending_effect(painter, node))
        .or_else(|| projected_layer::applies(node).then_some(projected_layer::PROPERTY))
}

/// Whether a nested group needs a raster of its own; a group without effects, such as a
/// plain stacking context, is drawn straight into the group around it.
fn layered(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    own_effect(painter, node).is_some()
        || layer(painter, node)
        || isolation::inside(painter, node).0 && isolation::isolates(painter, node)
}

/// The box's mask border, a nine-slice value.
fn mask_border(values: &Values) -> Option<&Value> {
    match values.get("maskBorder") {
        Some(RValue::NineSlice(value)) => Some(value),
        _ => None,
    }
}

/// The box's reflection value.
fn reflection(values: &Values) -> Option<&Value> {
    match values.get("reflection") {
        Some(RValue::FillLayers(value)) if value.get("direction").is_some() => Some(value),
        _ => None,
    }
}

/// The reflection of a border box `frame`: whether it flips vertically, and the sum of a
/// point's coordinate and its mirror image along that axis. The reflection is the box
/// flipped across its side and moved `offset` further out; a percentage offset is of the
/// box's size along that axis. `scale` is screen pixels per model pixel.
fn mirror(value: &Value, frame: Rect, env: &crate::RenderEnv, scale: f32) -> Option<(bool, f32)> {
    let direction = value.get("direction")?.as_str()?;
    let vertical = matches!(direction, "above" | "below");
    let length = f32::from(if vertical {
        frame.size.height
    } else {
        frame.size.width
    });
    let offset = crate::fill_length_px(value.get("offset"), length / scale, env) * scale;
    let (top, bottom) = (f32::from(frame.top()), f32::from(frame.bottom()));
    let (left, right) = (f32::from(frame.left()), f32::from(frame.right()));
    Some(match direction {
        "below" => (true, 2.0 * bottom + offset),
        "above" => (true, 2.0 * top - offset),
        "right" => (false, 2.0 * right + offset),
        "left" => (false, 2.0 * left - offset),
        _ => return None,
    })
}

/// `rect` seen in the mirror.
fn mirrored(rect: Rect, (vertical, sum): (bool, f32)) -> Rect {
    if vertical {
        Bounds {
            origin: point(rect.origin.x, px(sum) - rect.bottom()),
            size: rect.size,
        }
    } else {
        Bounds {
            origin: point(px(sum) - rect.right(), rect.origin.y),
            size: rect.size,
        }
    }
}

/// `area` grown by the box's filter, then by its reflection.
fn reach(painter: &SharedPainter<'_>, node: &BoxNode, values: &Values, area: Rect) -> Rect {
    let area = effects::filter_reach(area, values, painter.env, painter.scale);
    match reflection(values)
        .and_then(|value| mirror(value, frame(node), painter.env, painter.scale))
    {
        Some(axis) => area.union(&mirrored(area, axis)),
        None => area,
    }
}

/// The border widths of a laid-out box, top, right, bottom, left, divided by `scale`.
fn border_widths(node: &BoxNode, scale: f32) -> [f32; 4] {
    [
        node.border.top,
        node.border.right,
        node.border.bottom,
        node.border.left,
    ]
    .map(|width| width as f32 / scale)
}

/// `rect` with every coordinate times `factor`.
fn times(rect: Rect, factor: f32) -> Rect {
    Bounds {
        origin: point(rect.origin.x * factor, rect.origin.y * factor),
        size: size(rect.size.width * factor, rect.size.height * factor),
    }
}

fn px_value(values: &Values, name: &str) -> f32 {
    match values.get(name) {
        Some(RValue::Length(crate::LengthValue::Px(value))) => *value,
        _ => 0.0,
    }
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

/// The painted box and the clips of a step: those of its decoration and image for content.
fn head<'s, 'a>(step: &'s Step<'a>) -> (&'s Painted<'a>, &'s Chain<'a>) {
    match step {
        Step::Decoration(of, clips)
        | Step::TableLines(of, clips)
        | Step::Content(of, clips, _)
        | Step::Raised(of, _, clips)
        | Step::Outline(of, clips)
        | Step::Foreground(of, clips)
        | Step::Group(of, clips, _) => (of, clips),
    }
}

/// Whether two chains are the same clips.
fn same(a: &Chain<'_>, b: &Chain<'_>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, Some(_)) | (Some(_), None) => false,
    }
}

/// `area` cut to the clips of `chain`.
fn clipped(painter: &SharedPainter<'_>, chain: &Chain<'_>, mut area: Rect) -> Rect {
    let mut next = chain;
    while let Some(link) = next {
        let node = link.of.node;
        let values = painter.values(node);
        if let Some((clip, _)) = overflow_clip(node, &values, area) {
            area = area.intersect(&clip);
        }
        next = &link.outer;
    }
    area
}

/// The area the glyphs of `fragment` in `container` may reach: about a font size past the
/// line box.
fn line_area(container: &BoxNode, fragment: &dui_layout::TextLineFragment) -> Rect {
    let line = Bounds {
        origin: point(
            px((container.x + fragment.x) as f32),
            px((container.y + fragment.y) as f32),
        ),
        size: size(px(fragment.width as f32), px(fragment.height as f32)),
    };
    line.dilate(px(fragment.style.font.size.max(0.0) as f32))
}

/// The area a box's shadows, background, borders and outline reach.
fn decoration_area(painter: &SharedPainter<'_>, node: &BoxNode) -> Rect {
    let node = &*decorated_box(node);
    let mut area = frame(node);
    let Some(values) = own(painter, node).map(|_| painter.values(node)) else {
        return area;
    };
    for shadow in box_shadow::layers(&values, painter.scale, 1.0) {
        if shadow.inset {
            continue;
        }
        let reach = shadow.blur_radius * 1.5 + shadow.spread_radius.max(px(0.0));
        area = area.union(&(frame(node) + shadow.offset).dilate(reach));
    }
    if let Some((outer, _, _)) = outline(
        &values,
        frame(node),
        EllipticalRadii::default(),
        painter.scale,
    ) {
        area = area.union(&outer);
    }
    area
}

/// The area one step paints into, before its clips.
fn step_area(painter: &SharedPainter<'_>, step: &Step<'_>) -> Rect {
    match step {
        Step::Decoration(of, _) | Step::Outline(of, _) | Step::Foreground(of, _) => {
            decoration_area(painter, of.node)
        }
        Step::TableLines(of, _) => frame(of.node),
        Step::Content(of, _, _) => of
            .node
            .text_lines
            .iter()
            .fold(frame(of.node), |area, fragment| {
                area.union(&line_area(of.node, fragment))
            }),
        Step::Raised(of, container, _) => container
            .text_lines
            .iter()
            .filter(|fragment| {
                painter
                    .raised_box(container, fragment.node_id.as_deref())
                    .is_some_and(|id| id == of.node.id)
            })
            .fold(decoration_area(painter, of.node), |area, fragment| {
                area.union(&line_area(container, fragment))
            }),
        Step::Group(of, _, steps) => {
            let values = own(painter, of.node).map(|_| painter.values(of.node));
            let area = extent(painter, of.node, steps);
            let area = match values {
                Some(values) => reach(painter, of.node, &values, area),
                None => area,
            };
            match of
                .node
                .transform
                .as_ref()
                .and_then(|transform| crate::transform::similar(of.node, transform, painter.scale))
            {
                // Every box of the subtree moves to `(x, y) + k · p`.
                Some((k, x, y)) => Bounds {
                    origin: point(
                        px((x + k * f64::from(f32::from(area.origin.x))) as f32),
                        px((y + k * f64::from(f32::from(area.origin.y))) as f32),
                    ),
                    size: size(area.size.width * k as f32, area.size.height * k as f32),
                },
                None => area,
            }
        }
    }
}

/// The area the steps of the group of `node` paint into, before its own effects: what
/// each visible step paints, cut to its clips.
fn extent(painter: &SharedPainter<'_>, node: &BoxNode, steps: &[Step<'_>]) -> Rect {
    if let Some(area) = painter.groups.extents.borrow().get(&node.id) {
        return *area;
    }
    let area = steps
        .iter()
        .filter(|step| head(step).0.opacity > 0.0)
        .map(|step| clipped(painter, head(step).1, step_area(painter, step)))
        .reduce(|a, b| a.union(&b))
        .unwrap_or_else(|| frame(node));
    painter
        .groups
        .extents
        .borrow_mut()
        .insert(node.id.clone(), area);
    area
}

/// The area a box and its subtree paint into, cut to its overflow clip, for the elements a
/// page group is drawn around.
fn box_extent(painter: &SharedPainter<'_>, node: &BoxNode) -> Rect {
    if let Some(area) = painter.groups.boxes.borrow().get(&node.id) {
        return *area;
    }
    let mut area = decoration_area(painter, node);
    let mut inside = node.text_lines.iter().fold(None::<Rect>, |area, fragment| {
        let line = line_area(node, fragment);
        Some(area.map_or(line, |area| area.union(&line)))
    });
    for child in &node.children {
        if painter.context.opacities.get(&child.id) == Some(&0.0) {
            continue;
        }
        let child = box_extent(painter, child);
        inside = Some(inside.map_or(child, |area| area.union(&child)));
    }
    if let Some(inside) = inside {
        let values = painter.values(node);
        let inside = match overflow_clip(node, &values, inside) {
            Some((clip, _)) if own(painter, node).is_some() => inside.intersect(&clip),
            Some(_) | None => inside,
        };
        area = area.union(&inside);
    }
    if let Some(values) = own(painter, node) {
        area = reach(painter, node, values, area);
    }
    painter
        .groups
        .boxes
        .borrow_mut()
        .insert(node.id.clone(), area);
    area
}

/// Why a box's own effects cannot be drawn by a CPU group.
fn node_refusal(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    let values = own(painter, node)?;
    if isolation::blend_mode(values).is_some_and(|mode| !crate::blend::known(mode)) {
        return Some("an unknown blend mode inside an effect group is not drawn");
    }
    if isolation::backdrop_blur(values).is_err() {
        return Some("a backdrop filter inside an effect group cannot be read");
    }
    if effects::layers(values, "maskLayers")
        .iter()
        .any(|layer| effects::unreadable(layer, painter.env).is_some())
    {
        return Some("a mask image cannot be read, so the mask is not drawn");
    }
    if values.contains_key("filter") && effects::steps(values, painter.env).is_none() {
        return Some("a filter function inside an effect group cannot be read");
    }
    // A mask or backdrop of a box that wraps over lines would be cut per line.
    if node.inline_fragments.len() > 1
        && (!effects::layers(values, "maskLayers").is_empty()
            || mask_border(values).is_some()
            || reflection(values).is_some()
            || isolation::backdrop_blur(values) != Ok(None))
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
    if is_control_tag(tag)
        || matches!(tag, "video" | "canvas" | "iframe" | "object" | "embed")
        || painter.native(node, values).is_some()
    {
        return Some("form controls and embedded content are not drawn by the CPU group raster");
    }
    if hidden(values) {
        return None;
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
    inline_decorated(node, values).then_some(INLINE_DECORATION)
}

/// Why the inline boxes of `parent` that its text pass draws cannot be drawn.
fn inline_boxes_refusal(painter: &SharedPainter<'_>, parent: &BoxNode) -> Option<&'static str> {
    parent.children.iter().find_map(|child| {
        if child.inline_fragments.is_empty() || painter.raised.borrow().contains(&child.id) {
            return None;
        }
        inline_refusal(painter, child).or_else(|| inline_boxes_refusal(painter, child))
    })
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
        Step::Foreground(..) => {
            Some("foreground layers inside an effect group are not drawn on the CPU")
        }
        Step::Content(of, _, _) => {
            let node = of.node;
            if is_control_tag(painter.tag(node)) {
                return Some(
                    "form controls and embedded content are not drawn by the CPU group raster",
                );
            }
            if !painter.has_content(node) {
                return None;
            }
            if !node.inline_ellipses.is_empty() {
                return Some(
                    "text overflow ellipses inside an effect group are not drawn on the CPU",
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
            if let Some(transform) = &node.transform
                && crate::transform::similar(node, transform, painter.scale).is_none()
            {
                return Some(
                    "transforms other than a move and an equal scale inside an effect group are not drawn on the CPU",
                );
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
fn check(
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
fn refusal(
    painter: &SharedPainter<'_>,
    of: &Painted<'_>,
    steps: &[Step<'_>],
) -> Option<&'static str> {
    node_refusal(painter, of.node).or_else(|| check(painter, steps, 0, None))
}

/// A device coordinate quantised to 1/64 pixel, so float noise does not change a key.
fn quantised(value: f64) -> i64 {
    (value * 64.0).round() as i64
}

/// `rect` quantised, relative to `offset`.
fn key_rect(rect: Rect, offset: Point<Pixels>) -> [i64; 4] {
    let rect = rect - offset;
    [
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    ]
    .map(|value| quantised(f64::from(f32::from(value))))
}

/// A hash of what a node's paint depends on besides its geometry: its style, its
/// opacity and its image. Made once per paint context.
fn style_key(painter: &SharedPainter<'_>, id: &str) -> u64 {
    let context = painter.context;
    if let Some(key) = context.style_keys.borrow().get(id) {
        return *key;
    }
    let mut hasher = std::hash::DefaultHasher::new();
    format!(
        "{:?}|{:?}",
        context.styles.get(id),
        context.opacities.get(id)
    )
    .hash(&mut hasher);
    if let Some(entry) = context.nodes.get(id)
        && matches!(
            entry.get("tag").and_then(Value::as_str),
            Some("svg" | "img")
        )
    {
        entry.to_string().hash(&mut hasher);
    }
    let key = hasher.finish();
    context.style_keys.borrow_mut().insert(id.to_owned(), key);
    key
}

/// Writes everything the drawn raster depends on, relative to `offset`. Boxes that paint
/// nothing inside `area` are left out.
fn describe(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    offset: Point<Pixels>,
    area: Option<Rect>,
    out: &mut String,
) {
    use std::fmt::Write as _;
    if area.is_some_and(|area| !box_extent(painter, node).intersects(&area)) {
        return;
    }
    let (dx, dy) = (
        f64::from(f32::from(offset.x)),
        f64::from(f32::from(offset.y)),
    );
    let _ = write!(
        out,
        "[{}|{}|{}|{}|{}|{}|{:?}|{:?}|{:x}|{:?}|{:?}",
        node.id,
        node.kind,
        quantised(node.x - dx),
        quantised(node.y - dy),
        quantised(node.width),
        quantised(node.height),
        node.border,
        node.padding,
        style_key(painter, &node.id),
        node.inline_fragments,
        node.transform,
    );
    for fragment in &node.text_lines {
        let owner = fragment.node_id.as_deref().unwrap_or(&node.id);
        let _ = write!(
            out,
            "|{}|{}|{}|{:?}|{:x}",
            quantised(fragment.x),
            quantised(fragment.y),
            quantised(fragment.baseline),
            (
                &fragment.text,
                &fragment.style,
                fragment.width,
                fragment.height
            ),
            style_key(painter, owner),
        );
    }
    for child in &node.children {
        describe(painter, child, offset, area, out);
    }
    out.push(']');
}

/// Composites `source` over `destination` where they overlap, times `alpha`.
fn over_into(destination: &mut Raster, source: &Raster, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let left = source.left.max(destination.left);
    let top = source.top.max(destination.top);
    let right = (source.left + source.width).min(destination.left + destination.width);
    let bottom = (source.top + source.height).min(destination.top + destination.height);
    for row in top..bottom {
        for column in left..right {
            let from = ((row - source.top) * source.width + column - source.left) as usize;
            let to =
                ((row - destination.top) * destination.width + column - destination.left) as usize;
            raster::over(
                &mut destination.pixels[to],
                source.pixels[from].map(|value| value * alpha),
            );
        }
    }
}

/// A raster over `area`, aligned with `like`'s device pixels and cut to its bounds.
fn sub_raster(like: &Raster, area: Rect) -> Option<Raster> {
    let area = area.intersect(&like.bounds());
    if area.size.width <= px(0.0) || area.size.height <= px(0.0) {
        return None;
    }
    Raster::new(area, like.scale)
}

/// Paints every pixel of the rounded `outer` area outside the rounded `inner` one with
/// its share of the ring, antialiased as Chrome draws a rounded ring.
fn fill_ring(
    raster: &mut Raster,
    (outer, radii): (Rect, EllipticalRadii),
    inner: Option<(Rect, EllipticalRadii)>,
    mut paint: impl FnMut(&mut Pixel, f32),
) {
    let side = 1.0 / f64::from(raster.scale);
    let share = |column: i32, row: i32| {
        let at = (f64::from(column) * side, f64::from(row) * side);
        let outside = clip_coverage::rounded_share((outer, radii), at, side);
        let hole = inner.map_or(0.0, |inner| clip_coverage::rounded_share(inner, at, side));
        (outside - hole).max(0.0) as f32
    };
    let rows = device_span(outer.top(), outer.bottom(), raster.scale);
    for device_row in rows.0.max(raster.top)..rows.1.min(raster.top + raster.height) {
        let (start, end) = super::clip_row(outer, radii, device_row, raster.scale);
        let (hole_start, hole_end) = inner.map_or((0, 0), |(inner, inner_radii)| {
            super::clip_row(inner, inner_radii, device_row, raster.scale)
        });
        let columns = device_span(outer.left(), outer.right(), raster.scale);
        let row = device_row - raster.top;
        for device_column in columns.0.max(raster.left)..columns.1.min(raster.left + raster.width) {
            // Pixels a step away from every edge are wholly in the ring or the hole.
            let near = |edge: i32| (device_column - edge).abs() <= 1;
            let settled = !(near(start) || near(end - 1) || near(hole_start) || near(hole_end - 1))
                && device_row > rows.0
                && device_row + 1 < rows.1;
            let share = if settled {
                let ring = device_column >= start && device_column < end;
                let hole = device_column >= hole_start && device_column < hole_end;
                f32::from(u8::from(ring && !hole))
            } else {
                share(device_column, device_row)
            };
            if share > 0.0 {
                let index = (row * raster.width + device_column - raster.left) as usize;
                paint(&mut raster.pixels[index], share);
            }
        }
    }
}

/// The device pixels `[first, end)` that the span from `start` to `end` touches.
fn device_span(start: Pixels, end: Pixels, scale: f32) -> (i32, i32) {
    (
        (f32::from(start) * scale).floor() as i32,
        (f32::from(end) * scale).ceil() as i32,
    )
}

/// Bilinear sample of straight BGRA bytes at `(x, y)` in image pixels, premultiplied.
fn sample_bgra(bytes: &[u8], width: u32, height: u32, x: f32, y: f32) -> Pixel {
    let (w, h) = (width as i32, height as i32);
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let texel = |column: i32, row: i32| -> Pixel {
        let (column, row) = (column.clamp(0, w - 1), row.clamp(0, h - 1));
        let index = ((row * w + column) * 4) as usize;
        match bytes.get(index..index + 4) {
            Some(&[blue, green, red, alpha]) => {
                raster::premultiply([red, green, blue, alpha].map(|byte| f32::from(byte) / 255.0))
            }
            _ => [0.0; 4],
        }
    };
    let (x0, y0) = (x0 as i32, y0 as i32);
    let mix = |a: Pixel, b: Pixel, t: f32| -> Pixel {
        [0, 1, 2, 3].map(|channel| a[channel] + (b[channel] - a[channel]) * t)
    };
    mix(
        mix(texel(x0, y0), texel(x0 + 1, y0), fx),
        mix(texel(x0, y0 + 1), texel(x0 + 1, y0 + 1), fx),
        fy,
    )
}

/// Glyph coverage of a text fragment at a raster scale: the coverage, the device offset of
/// its top-left corner from the line origin, and the line's ascent in pixels. `None` when
/// the line has colour glyphs or cannot be shaped.
pub(super) trait Glyphs {
    fn coverage(
        &mut self,
        fragment: &dui_layout::TextLineFragment,
        text: &str,
        scale: f32,
    ) -> Option<(image::GrayImage, i32, i32, f32)>;
}

/// Glyphs shaped by the window's text system, as `paint_fragment` shapes them.
struct WindowGlyphs<'w> {
    window: &'w mut Window,
    cx: &'w App,
    /// The model comes from web sources, which picks the font families as text does.
    web: bool,
}

impl Glyphs for WindowGlyphs<'_> {
    fn coverage(
        &mut self,
        fragment: &dui_layout::TextLineFragment,
        text: &str,
        scale: f32,
    ) -> Option<(image::GrayImage, i32, i32, f32)> {
        let runs = styled_runs(self.window.text_system(), text, &fragment.style, self.web);
        let font_size = fragment.style.font.size.max(0.0) as f32;
        let mut line = self.window.text_system().shape_line(
            SharedString::from(text.to_string()),
            px(font_size),
            &runs,
            None,
        );
        let spacing = fragment.style.font.letter_spacing;
        let word_spacing = fragment.style.font.word_spacing;
        if spacing != 0.0 || word_spacing != 0.0 {
            *line = std::sync::Arc::new(tracked_layout(&line, text, spacing, word_spacing));
        }
        if line
            .runs
            .iter()
            .any(|run| run.glyphs.iter().any(|glyph| glyph.is_emoji))
        {
            // Colour glyphs are not coverage; the GPU path draws them.
            return None;
        }
        let (mask, left, top) = crate::text_shadow::coverage(&line, scale, self.cx)?;
        Some((mask, left, top, f32::from(line.ascent)))
    }
}

/// A raster over `area` on `like`'s device pixels, not cut to `like`.
fn work(like: &Raster, area: Rect) -> Option<Raster> {
    if area.size.width <= px(0.0) || area.size.height <= px(0.0) {
        return None;
    }
    Raster::new(area, like.scale)
}

struct Drawer<'p, 'a> {
    painter: &'p SharedPainter<'a>,
    /// Added to layout geometry to reach the raster's coordinates.
    shift: Point<Pixels>,
    /// The id of the page root when the drawer draws the page over the canvas colour: the
    /// backdrop of the page root's group.
    page: Option<&'p str>,
    /// The layout area outside which steps are not drawn.
    cull: Option<Rect>,
}

impl Drawer<'_, '_> {
    fn at(&self, rect: Rect) -> Rect {
        rect + self.shift
    }

    /// The opacity of a step relative to the group whose cumulative opacity is `base`.
    fn alpha(&self, opacity: f32, base: f32) -> f32 {
        if base <= 0.0 {
            0.0
        } else {
            (opacity / base).clamp(0.0, 1.0)
        }
    }

    /// Evaluates structured paint (fill and mask layers, nine-slices) in model pixels:
    /// their lengths, natural image sizes and viewport units are model lengths. `raster`
    /// then counts device pixels per model pixel, and `rect` is in model pixels.
    fn in_model<R>(
        &self,
        raster: &mut Raster,
        rect: Rect,
        paint: impl FnOnce(&mut Raster, Rect) -> R,
    ) -> R {
        let scale = raster.scale;
        let k = self.painter.scale;
        raster.scale = scale * k;
        let result = paint(raster, times(rect, 1.0 / k));
        raster.scale = scale;
        result
    }

    /// Draws `steps`, each under its clips. Steps under the same clips share one pass.
    fn steps(
        &self,
        out: &mut Raster,
        steps: &[Step<'_>],
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let mut first = 0;
        while first < steps.len() {
            let chain = head(&steps[first]).1;
            let end = first
                + steps[first..]
                    .iter()
                    .take_while(|step| same(head(step).1, chain))
                    .count();
            self.within(out, chain, &None, &mut |out: &mut Raster| {
                for step in &steps[first..end] {
                    self.step(out, step, base, glyphs)?;
                }
                Some(())
            })?;
            first = end;
        }
        Some(())
    }

    /// Draws `draw` under the clips of `chain` that `applied` does not hold yet. Each clip
    /// starts from what is painted below it, so blend modes and backdrop filters inside
    /// still see their backdrop, and replaces the pixels inside its rounded area.
    fn within(
        &self,
        out: &mut Raster,
        chain: &Chain<'_>,
        applied: &Chain<'_>,
        draw: &mut dyn FnMut(&mut Raster) -> Option<()>,
    ) -> Option<()> {
        let Some(link) = chain else {
            return draw(out);
        };
        if same(chain, applied) {
            return draw(out);
        }
        self.within(out, &link.outer, applied, &mut |out: &mut Raster| {
            let node = link.of.node;
            let values = self.painter.values(node);
            let clip = overflow_clip(node, &values, out.bounds() - self.shift)
                .map(|(area, radii)| (self.at(area), radii));
            let Some((area, radii)) = clip else {
                return draw(out);
            };
            let Some(mut inside) = sub_raster(out, area) else {
                return Some(());
            };
            over_into(&mut inside, out, 1.0);
            draw(&mut inside)?;
            clip_into(out, &inside, area, radii);
            Some(())
        })
    }

    fn culled(&self, step: &Step<'_>) -> bool {
        self.cull.is_some_and(|area| {
            !clipped(self.painter, head(step).1, step_area(self.painter, step)).intersects(&area)
        })
    }

    fn step(
        &self,
        out: &mut Raster,
        step: &Step<'_>,
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let of = head(step).0;
        if of.opacity <= 0.0 || self.culled(step) {
            return Some(());
        }
        let alpha = self.alpha(of.opacity, base);
        match step {
            Step::Decoration(of, _) => {
                if self.painter.decorates(of) {
                    self.decoration(out, of.node, alpha)?;
                }
            }
            // Refused by `check`.
            Step::TableLines(..) | Step::Foreground(..) => {}
            Step::Content(of, own, inside) => {
                let node = of.node;
                if matches!(self.painter.tag(node), "svg" | "img")
                    && let Some(entry) = self.painter.context.nodes.get(&node.id)
                {
                    self.image(out, node, entry, alpha)?;
                }
                if self.painter.has_content(node) {
                    self.within(out, inside, own, &mut |out: &mut Raster| {
                        self.lines(out, node, None, base, glyphs)
                    })?;
                }
            }
            Step::Raised(of, container, _) => {
                self.lines(out, container, Some(&of.node.id), base, glyphs)?;
            }
            Step::Outline(of, _) => self.outline(out, of.node, alpha),
            Step::Group(of, _, steps) => self.nested(out, of, steps, base, glyphs)?,
        }
        Some(())
    }

    /// A group inside the group being drawn, whose cumulative opacity is `base`.
    fn nested(
        &self,
        out: &mut Raster,
        of: &Painted<'_>,
        steps: &[Step<'_>],
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        if let Some(transform) = &of.node.transform {
            return self.moved(out, of, transform, base, glyphs);
        }
        if !layered(self.painter, of.node) && self.page != Some(of.node.id.as_str()) {
            return self.steps(out, steps, base, glyphs);
        }
        self.group(out, of, steps, false, glyphs)
    }

    /// A group whose transform moves and scales it equally: the boxes are moved, and drawn
    /// with a painter at the scale they now have (CSS Transforms 1 §6).
    fn moved(
        &self,
        out: &mut Raster,
        of: &Painted<'_>,
        transform: &dui_layout::transform::BoxTransform,
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let (k, x, y) = crate::transform::similar(of.node, transform, self.painter.scale)?;
        let mut moved = of.node.clone();
        moved.transform = None;
        super::project(&mut moved, point(px(x as f32), px(y as f32)), k);
        let painter = SharedPainter::new(
            self.painter.context,
            self.painter.env,
            self.painter.coverage,
            self.painter.scale * k as f32,
        );
        let of = Painted {
            node: &moved,
            opacity: of.opacity,
        };
        let steps = crate::paint_order::order_inside(&painter, of);
        super::collect_raised(&steps, &mut painter.raised.borrow_mut());
        let drawer = Drawer {
            painter: &painter,
            shift: self.shift,
            page: None,
            cull: None,
        };
        drawer.nested(out, &of, &steps, base, glyphs)
    }

    /// Draws the steps of `of` as a group: its content, then its filter, reflection, mask
    /// and own opacity and blend mode, composited over `out`. The root's opacity is applied
    /// by the caller.
    fn group(
        &self,
        out: &mut Raster,
        of: &Painted<'_>,
        steps: &[Step<'_>],
        root: bool,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let node = of.node;
        let base = of.opacity;
        if base <= 0.0 && !root {
            return Some(());
        }
        let painter = self.painter;
        let env = painter.env;
        let empty = Values::new();
        let raw = own(painter, node).unwrap_or(&empty);
        let values = painter.values(node);
        let border_box = self.at(frame(node));
        // The paint that reaches `out` once the filter and reflection have spread it.
        let needed = self.at(reach(painter, node, raw, out.bounds() - self.shift));
        let area = self.at(extent(painter, node, steps)).intersect(&needed);
        let Some(mut layer) = work(out, area) else {
            return Some(());
        };
        if self.page == Some(node.id.as_str()) {
            // The page root's group starts from the canvas.
            over_into(&mut layer, out, 1.0);
        }
        if !root && let Ok(Some(deviation)) = isolation::backdrop_blur(&values) {
            backdrop(&mut layer, out, border_box, &values, deviation);
        }
        self.steps(&mut layer, steps, base, glyphs)?;
        let filter = effects::steps(raw, env)?;
        let mut filtered = if filter.is_empty() {
            layer
        } else {
            let wide = effects::filter_reach(layer.bounds(), raw, env, painter.scale);
            let mut filtered = work(out, wide.intersect(&needed))?;
            over_into(&mut filtered, &layer, 1.0);
            // Filter lengths are model pixels; the raster has `scale` per layout pixel.
            let scale = painter.scale * filtered.scale;
            let current = color_value(&values, "color").unwrap_or(0x000000ff);
            crate::effect_group::apply(&mut filtered, &filter, scale, current);
            filtered
        };
        let widths = border_widths(node, painter.scale);
        let before = filtered.bounds();
        // The reflection, with its own mask, is painted below the box; the box's mask and
        // opacity then apply to both together.
        if let Some(value) = reflection(raw) {
            let axis = mirror(value, border_box, env, painter.scale)?;
            let image = mirrored(before, axis);
            let mut both = work(out, before.union(&image))?;
            if let Some(mut reflected) = work(out, image) {
                // The mask lies over the unflipped border box; the masked box is then
                // mirrored, so the mask's far edge ends up next to the box.
                let masked = match value.get("mask") {
                    Some(mask) => {
                        let mut masked = Raster {
                            pixels: filtered.pixels.clone(),
                            ..filtered
                        };
                        let coverage = self.in_model(&mut masked, border_box, |raster, rect| {
                            super::border_image::cpu::coverage(raster, mask, rect, widths, env)
                        })?;
                        for (pixel, coverage) in masked.pixels.iter_mut().zip(coverage) {
                            *pixel = pixel.map(|value| value * coverage);
                        }
                        Some(masked)
                    }
                    None => None,
                };
                reflect_into(&mut reflected, masked.as_ref().unwrap_or(&filtered), axis);
                over_into(&mut both, &reflected, 1.0);
            }
            over_into(&mut both, &filtered, 1.0);
            filtered = both;
        }
        if !effects::layers(raw, "maskLayers").is_empty() {
            let coverage = self.in_model(&mut filtered, border_box, |raster, rect| {
                effects::mask(raster, rect, raw, env)
            })?;
            let (left, top, width) = (filtered.left, filtered.top, filtered.width);
            let scale = filtered.scale;
            for (index, (pixel, coverage)) in filtered.pixels.iter_mut().zip(coverage).enumerate() {
                // An unclipped mask does not reach the reflection: it masks the box.
                let (column, row) = (index as i32 % width, index as i32 / width);
                let (x, y) = (
                    (left + column) as f32 / scale + 0.5 / scale,
                    (top + row) as f32 / scale + 0.5 / scale,
                );
                let inside = before.contains(&point(px(x), px(y)));
                *pixel = pixel.map(|value| if inside { value * coverage } else { 0.0 });
            }
        }
        if let Some(value) = mask_border(raw) {
            let coverage = self.in_model(&mut filtered, border_box, |raster, rect| {
                super::border_image::cpu::coverage(raster, value, rect, widths, env)
            })?;
            for (pixel, coverage) in filtered.pixels.iter_mut().zip(coverage) {
                *pixel = pixel.map(|value| value * coverage);
            }
        }
        let own_opacity = if root {
            1.0
        } else {
            number(raw, "opacity").map_or(1.0, |value| value.clamp(0.0, 1.0) as f32)
        };
        let mode = isolation::blend_mode(raw).filter(|_| !root);
        blend_into(out, &filtered, own_opacity, mode);
        Some(())
    }

    /// The shadows, background and border of a box.
    fn decoration(&self, out: &mut Raster, node: &BoxNode, alpha: f32) -> Option<()> {
        let node = &*decorated_box(node);
        let values = self.painter.values(node);
        if hidden(&values) {
            return Some(());
        }
        let empty = Values::new();
        let raw = own(self.painter, node).unwrap_or(&empty);
        let rect = self.at(frame(node));
        let radii = elliptical_radii(&values, rect);
        let shadows = box_shadow::layers(&values, self.painter.scale, 1.0);
        for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
            self.outer_shadow(out, rect, radii, shadow, alpha);
        }
        if box_extras::hidden_empty_cell(node, &values, self.painter.context) {
            return Some(());
        }
        if let Some(mut background) = sub_raster(out, rect) {
            self.in_model(&mut background, rect, |raster, rect| {
                effects::background(raster, rect, raw, self.painter.env)
            })?;
            over_into(out, &background, alpha);
        }
        let (padding, padding_radii) = inset(rect, radii, edges(node.border));
        for shadow in shadows.iter().filter(|shadow| shadow.inset) {
            self.inset_shadow(out, (padding, padding_radii), shadow, alpha);
        }
        let sides = border_sides(&values, edges(node.border));
        if let Some(side) = sides.iter().find(|side| side.width > px(0.0)) {
            let ink = raster::color_pixel(side.color).map(|value| value * alpha);
            fill_ring(
                out,
                (rect, radii),
                Some((padding, padding_radii)),
                |pixel, share| raster::over(pixel, ink.map(|value| value * share)),
            );
        }
        Some(())
    }

    /// The lines of a block container that belong to the raised inline box `raised`, or
    /// to none.
    fn lines(
        &self,
        out: &mut Raster,
        container: &BoxNode,
        raised: Option<&str>,
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        for fragment in &container.text_lines {
            if self
                .painter
                .raised_box(container, fragment.node_id.as_deref())
                .as_deref()
                == raised
            {
                self.fragment(out, container, fragment, base, glyphs)?;
            }
        }
        Some(())
    }

    fn outline(&self, out: &mut Raster, node: &BoxNode, alpha: f32) {
        let values = self.painter.values(node);
        if hidden(&values) {
            return;
        }
        let rect = self.at(frame(node));
        if let Some((outer, outer_radii, stroke)) = outline(
            &values,
            rect,
            elliptical_radii(&values, rect),
            self.painter.scale,
        ) {
            let inner = inset(outer, outer_radii, gpui::Edges::all(stroke.width));
            let ink = raster::color_pixel(stroke.color).map(|value| value * alpha);
            fill_ring(out, (outer, outer_radii), Some(inner), |pixel, share| {
                raster::over(pixel, ink.map(|value| value * share))
            });
        }
    }

    fn outer_shadow(
        &self,
        out: &mut Raster,
        rect: Rect,
        radii: EllipticalRadii,
        shadow: &gpui::BoxShadow,
        alpha: f32,
    ) {
        let shape = (rect + shadow.offset).dilate(shadow.spread_radius);
        if shape.is_empty() {
            return;
        }
        let shape_radii = box_shadow::spread_radii(radii, shadow.spread_radius.into(), rect, shape);
        // CSS Backgrounds 3 §7.1: the blur is a Gaussian with half the blur radius as its
        // standard deviation.
        let deviation = f32::from(shadow.blur_radius) / 2.0;
        let reach = px(deviation * 3.0 + 1.0);
        // The blur needs the whole shape near `out`, not only the part inside it.
        let Some(mut layer) = work(
            out,
            shape.dilate(reach).intersect(&out.bounds().dilate(reach)),
        ) else {
            return;
        };
        let ink = raster::premultiply(shadow_color(shadow)).map(|value| value * alpha);
        layer.for_each_in(shape, shape_radii, |pixel, _, _| *pixel = ink);
        if deviation > 0.0 {
            let scale = layer.scale;
            crate::effect_group::apply(
                &mut layer,
                &[crate::color_filter::Step::Blur(deviation)],
                scale,
                0,
            );
        }
        // Drawn only outside the border box.
        layer.for_each_in(rect, radii, |pixel, _, _| *pixel = [0.0; 4]);
        over_into(out, &layer, 1.0);
    }

    fn inset_shadow(
        &self,
        out: &mut Raster,
        (padding, radii): (Rect, EllipticalRadii),
        shadow: &gpui::BoxShadow,
        alpha: f32,
    ) {
        let deviation = f32::from(shadow.blur_radius) / 2.0;
        let reach = px(deviation * 3.0 + 1.0);
        let Some(mut layer) = work(
            out,
            padding.dilate(reach).intersect(&out.bounds().dilate(reach)),
        ) else {
            return;
        };
        let ink = raster::premultiply(shadow_color(shadow)).map(|value| value * alpha);
        layer.pixels.fill(ink);
        let hole = (padding + shadow.offset).dilate(-shadow.spread_radius);
        if !hole.is_empty() {
            let hole_radii =
                box_shadow::spread_radii(radii, -f32::from(shadow.spread_radius), padding, hole);
            layer.for_each_in(hole, hole_radii, |pixel, _, _| *pixel = [0.0; 4]);
        }
        if deviation > 0.0 {
            let scale = layer.scale;
            crate::effect_group::apply(
                &mut layer,
                &[crate::color_filter::Step::Blur(deviation)],
                scale,
                0,
            );
        }
        // Drawn only inside the padding box.
        let mut inside = layer.empty_like();
        clip_into(&mut inside, &layer, padding, radii);
        over_into(out, &inside, 1.0);
    }

    fn image(&self, out: &mut Raster, node: &BoxNode, entry: &Value, alpha: f32) -> Option<()> {
        let values = self.painter.values(node);
        if hidden(&values) {
            return Some(());
        }
        let rect = self.at(frame(node));
        let (padding, radii) = inset(rect, elliptical_radii(&values, rect), edges(node.border));
        let (area, radii) = inset(padding, radii, edges(node.padding));
        if area.is_empty() {
            return Some(());
        }
        let context = self.painter.context;
        let env = self.painter.env;
        let (image, draw) = if entry.get("tag").and_then(Value::as_str) == Some("svg") {
            // Rasterized at the device size of the raster, as the GPU path does.
            let side = |length: Pixels| raster::svg_side(f32::from(length), out.scale);
            let image = context.svg(
                entry,
                env,
                (
                    side(area.size.width),
                    side(area.size.height),
                    out.scale * self.painter.scale,
                ),
                (f32::from(area.size.width), f32::from(area.size.height)),
                (
                    color_value(&values, "color"),
                    keyword(&values, "fontFamily").map(super::svg_font_family),
                ),
                1.0,
            )?;
            (image, area)
        } else {
            let adjust = super::image_content::adjust(&values);
            let image = context.adjusted_image(entry, env, 1.0, adjust)?;
            let pixels = image.size(0);
            let draw = fitted_rect(
                area,
                (pixels.width.0 as f32, pixels.height.0 as f32),
                &values,
                env,
                self.painter.scale,
            )?;
            (image, draw)
        };
        let source = image.size(0);
        let (Ok(width), Ok(height)) = (
            u32::try_from(source.width.0),
            u32::try_from(source.height.0),
        ) else {
            return None;
        };
        let bytes = image.as_bytes(0)?;
        let clip = area.intersect(&draw);
        let (draw_width, draw_height) = (f32::from(draw.size.width), f32::from(draw.size.height));
        if draw_width <= 0.0 || draw_height <= 0.0 {
            return Some(());
        }
        out.for_each_in(clip, radii, |pixel, x, y| {
            let u = (x - f32::from(draw.left())) / draw_width * width as f32;
            let v = (y - f32::from(draw.top())) / draw_height * height as f32;
            let texel = sample_bgra(bytes, width, height, u, v);
            raster::over(pixel, texel.map(|value| value * alpha));
        });
        Some(())
    }

    fn fragment(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let context = self.painter.context;
        let text = line_glyphs(&fragment.text);
        if text.is_empty() {
            return Some(());
        }
        let empty = Values::new();
        let owner_id = fragment.node_id.as_deref().unwrap_or(&node.id);
        let owner = context.styles.get(owner_id).unwrap_or(&empty);
        if hidden(owner) {
            return Some(());
        }
        let opacity = context
            .opacities
            .get(owner_id)
            .or_else(|| context.opacities.get(&node.id))
            .copied()
            .unwrap_or(base);
        let alpha = self.alpha(opacity, base);
        if alpha <= 0.0 {
            return Some(());
        }
        let fallback = context.styles.get(&node.id).unwrap_or(&empty);
        let color = color_value(owner, "textFillColor")
            .or_else(|| color_value(owner, "color"))
            .or_else(|| color_value(fallback, "color"))
            .unwrap_or(0x000000ff);
        let (mask, left, top, ascent) = glyphs.coverage(fragment, &text, out.scale)?;
        let origin = self.shift
            + point(
                px((node.x + fragment.x) as f32),
                px((node.y + fragment.baseline) as f32 - ascent),
            );
        let column = (f32::from(origin.x) * out.scale).round() as i32 + left - out.left;
        let row = (f32::from(origin.y) * out.scale).round() as i32 + top - out.top;
        let ink = raster::color_pixel(color).map(|value| value * alpha);
        for (x, y, coverage) in mask.enumerate_pixels() {
            let (x, y) = (column + x as i32, row + y as i32);
            if x < 0 || y < 0 || x >= out.width || y >= out.height {
                continue;
            }
            let coverage = f32::from(coverage.0[0]) / 255.0;
            let index = (y * out.width + x) as usize;
            raster::over(&mut out.pixels[index], ink.map(|value| value * coverage));
        }
        Some(())
    }
}

/// Fills `out` with `source` seen in the mirror `axis`.
fn reflect_into(out: &mut Raster, source: &Raster, (vertical, sum): (bool, f32)) {
    for row in 0..out.height {
        for column in 0..out.width {
            let (x, y) = out.centre(column, row);
            let (x, y) = if vertical { (x, sum - y) } else { (sum - x, y) };
            let from_column = (x * source.scale).floor() as i32 - source.left;
            let from_row = (y * source.scale).floor() as i32 - source.top;
            if from_column >= 0
                && from_row >= 0
                && from_column < source.width
                && from_row < source.height
            {
                out.pixels[(row * out.width + column) as usize] =
                    source.pixels[(from_row * source.width + from_column) as usize];
            }
        }
    }
}

/// Copies the pixels of `source` inside `area` rounded by `radii` into `out`.
fn clip_into(out: &mut Raster, source: &Raster, area: Rect, radii: EllipticalRadii) {
    let (left, top, width) = (source.left, source.top, source.width);
    out.for_each_in(area, radii, |pixel, x, y| {
        let column = (x * source.scale).floor() as i32 - left;
        let row = (y * source.scale).floor() as i32 - top;
        if column >= 0 && row >= 0 && column < width && row < source.height {
            *pixel = source.pixels[(row * width + column) as usize];
        }
    });
}

/// Composites `source` over `destination` times `alpha`, mixed by a blend mode
/// (Compositing and Blending 1 §5.3, §10).
fn blend_into(destination: &mut Raster, source: &Raster, alpha: f32, mode: Option<&str>) {
    let Some(mode) = mode else {
        over_into(destination, source, alpha);
        return;
    };
    if alpha <= 0.0 {
        return;
    }
    let left = source.left.max(destination.left);
    let top = source.top.max(destination.top);
    let right = (source.left + source.width).min(destination.left + destination.width);
    let bottom = (source.top + source.height).min(destination.top + destination.height);
    for row in top..bottom {
        for column in left..right {
            let from = ((row - source.top) * source.width + column - source.left) as usize;
            let to =
                ((row - destination.top) * destination.width + column - destination.left) as usize;
            crate::blend::composite(
                &mut destination.pixels[to],
                source.pixels[from].map(|value| value * alpha),
                mode,
            );
        }
    }
}

/// Fills `layer` with the backdrop in `out` behind `border_box`, blurred by `deviation`
/// pixels and clipped to the rounded border box (Filter Effects 2 §3). Only the backdrop
/// inside the border box is read; its edges are mirrored outward for the blur, so no
/// paint from beside the box bleeds in.
fn backdrop(layer: &mut Raster, out: &Raster, border_box: Rect, values: &Values, deviation: f32) {
    let Some(mut inside) = sub_raster(out, border_box) else {
        return;
    };
    over_into(&mut inside, out, 1.0);
    let pad = (3.0 * deviation * out.scale).ceil().max(0.0) as i32;
    let (width, height) = (inside.width, inside.height);
    let mirror = |index: i32, length: i32| -> i32 {
        let index = if index < 0 { -index - 1 } else { index };
        let index = if index >= length {
            2 * length - index - 1
        } else {
            index
        };
        index.clamp(0, length - 1)
    };
    let mut padded = Raster {
        left: inside.left - pad,
        top: inside.top - pad,
        width: width + 2 * pad,
        height: height + 2 * pad,
        scale: inside.scale,
        pixels: Vec::new(),
    };
    padded.pixels = (0..padded.height)
        .flat_map(|row| {
            let from_row = mirror(row - pad, height);
            let inside = &inside;
            (0..padded.width).map(move |column| {
                let from_column = mirror(column - pad, width);
                inside.pixels[(from_row * width + from_column) as usize]
            })
        })
        .collect();
    crate::effect_group::apply(
        &mut padded,
        &[crate::color_filter::Step::Blur(deviation)],
        out.scale,
        0x000000ff,
    );
    clip_into(
        layer,
        &padded,
        border_box,
        elliptical_radii(values, border_box),
    );
}

fn shadow_color(shadow: &gpui::BoxShadow) -> Pixel {
    let rgba = shadow.color.to_rgb();
    [rgba.r, rgba.g, rgba.b, rgba.a]
}

impl SharedPainter<'_> {
    /// `values` with every pixel length at the painted scale.
    pub(super) fn scaled_values<'v>(&self, values: &'v Values) -> std::borrow::Cow<'v, Values> {
        if self.scale == 1.0 {
            return std::borrow::Cow::Borrowed(values);
        }
        let mut scaled = values.clone();
        for value in scaled.values_mut() {
            if let RValue::Length(crate::LengthValue::Px(length)) = value {
                *length *= self.scale;
            }
        }
        std::borrow::Cow::Owned(scaled)
    }

    /// The cache key of a raster drawn at `scale` from `description`.
    fn group_key(&self, description: &str, scale: f32) -> String {
        let mut hasher = std::hash::DefaultHasher::new();
        description.hash(&mut hasher);
        format!(
            "group:{:016x}:{}@{scale}/{}x{}/{}/{}",
            hasher.finish(),
            description.len(),
            self.env.width,
            self.env.height,
            self.env.root_font_size,
            self.scale,
        )
    }

    /// Draws the group of `of`, whose steps are `steps`, as one CPU group when its opacity,
    /// filter or mask applies to content, or when it holds the backdrop of blend modes or
    /// backdrop filters. Returns `false` when the normal path should paint it.
    pub(super) fn paint_cpu_group(
        &self,
        of: &Painted<'_>,
        steps: &[Step<'_>],
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let node = of.node;
        let Some(property) = effect(self, node) else {
            return false;
        };
        if of.opacity <= 0.0 {
            // Nothing of it shows, in either engine.
            return true;
        }
        if let Some(reason) = refusal(self, of, steps) {
            // Without the group, a clip shape still clips by device pixels.
            if property != clip_coverage::PROPERTY {
                raster::report(property, reason);
            }
            return false;
        }
        let empty = Values::new();
        let values = own(self, node).unwrap_or(&empty);
        let area = reach(self, node, values, extent(self, node, steps));
        if !area.intersects(&crate::transform::local_mask(window)) {
            return true;
        }
        let device = window.scale_factor();
        let texels = device * projected_layer::raster_scale(node);
        let Some(scale) = raster::fitting_scale(area, texels) else {
            raster::report(property, TOO_LARGE);
            return false;
        };
        if scale < texels {
            if matches!(property, "opacity" | "blendMode" | "backdropBlur") {
                // A coarser group would blur crisp content; the GPU path keeps it sharp.
                raster::report(property, TOO_LARGE);
                return false;
            }
            raster::report(property, COARSE);
        }
        let (local, offset) = raster::local(area, scale);
        let mut description = String::new();
        describe(self, node, offset, None, &mut description);
        let key = self.group_key(&description, scale);
        let sampling = projected_layer::sampling(node);
        let painted = raster::paint_cached_sampled(key, (offset, sampling), window, |window| {
            let mut out = Raster::new(local, scale)?;
            let drawer = Drawer {
                painter: self,
                shift: -offset,
                page: None,
                cull: None,
            };
            drawer.group(
                &mut out,
                of,
                steps,
                true,
                &mut WindowGlyphs {
                    window,
                    cx,
                    web: self.context.web,
                },
            )?;
            for pixel in &mut out.pixels {
                *pixel = pixel.map(|value| value * of.opacity);
            }
            if let Some(clips) = self.context.clips.get(&node.id) {
                let areas = clip_areas(self, node, clips);
                clip_coverage::apply(&mut out, &areas, offset);
            }
            Some(out)
        });
        if painted.is_none() {
            raster::report(property, UNDRAWN);
            return false;
        }
        true
    }

    /// Blend modes and backdrop filters whose backdrop is the page: the root element's
    /// steps over the canvas colour. The page is painted as usual, then the page is drawn
    /// again on the CPU over the area those elements paint, where it differs.
    pub(super) fn paint_page(
        &self,
        node: &BoxNode,
        steps: &[Step<'_>],
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some((root, canvas)) = self.canvas else {
            return;
        };
        if node.id != root {
            return;
        }
        let pending = isolation::Pending::of(self, node);
        let Some(property) = pending.property() else {
            return;
        };
        if canvas & 0xff != 0xff {
            raster::report(property, "the canvas below the page is translucent");
            return;
        }
        // The area the result differs in, and the area it is drawn from: a backdrop blur
        // reads the backdrop around the box.
        let Some(area) = pending
            .blend
            .iter()
            .chain(&pending.backdrop)
            .map(|element| box_extent(self, element))
            .reduce(|a, b| a.union(&b))
        else {
            return;
        };
        let source = area.dilate(px(pending
            .backdrop
            .iter()
            .filter_map(|element| {
                let values = self.values(element);
                isolation::backdrop_blur(&values).ok().flatten()
            })
            .fold(0.0, f32::max)
            * 3.0));
        if let Some(reason) = check(self, steps, 0, Some(source)) {
            raster::report(property, reason);
            return;
        }
        if !area.intersects(&crate::transform::local_mask(window)) {
            return;
        }
        let device = window.scale_factor();
        if raster::fitting_scale(source, device) != Some(device) {
            raster::report(property, TOO_LARGE);
            return;
        }
        let (local, offset) = raster::local(area, device);
        let mut description = format!(
            "page:{canvas:08x}:{:?}:{:?}",
            key_rect(area, offset),
            key_rect(source, offset)
        );
        describe(self, node, offset, Some(source), &mut description);
        let key = self.group_key(&description, device);
        let painted = raster::paint_cached_with(key, offset, window, |window| {
            let shift = -offset;
            let mut page = Raster::new(source + shift, device)?;
            page.pixels.fill(raster::color_pixel(canvas));
            let drawer = Drawer {
                painter: self,
                shift,
                page: Some(root),
                cull: Some(source),
            };
            drawer.steps(
                &mut page,
                steps,
                1.0,
                &mut WindowGlyphs {
                    window,
                    cx,
                    web: self.context.web,
                },
            )?;
            let mut out = Raster::new(local, device)?;
            over_into(&mut out, &page, 1.0);
            Some(out)
        });
        if painted.is_none() {
            raster::report(property, UNDRAWN);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::json;

    /// One box of a test scene: id, parent, x, y, width, height, border width and styles.
    pub(in crate::shared) type Spec<'a> = (&'a str, Option<&'a str>, [f64; 5], Value);

    /// Text-free glyphs: every fragment is a solid block, so tests need no window.
    struct Blocks;

    impl Glyphs for Blocks {
        fn coverage(
            &mut self,
            fragment: &dui_layout::TextLineFragment,
            _: &str,
            scale: f32,
        ) -> Option<(image::GrayImage, i32, i32, f32)> {
            let width = (fragment.width as f32 * scale).round() as u32;
            let height = (fragment.height as f32 * scale).round() as u32;
            Some((
                image::GrayImage::from_pixel(width, height, image::Luma([255])),
                0,
                0,
                0.0,
            ))
        }
    }

    /// Test keys in a spec's styles: `#text` makes a text run, `#tag` sets the tag,
    /// `#lines` lists text lines `[owner, x, y, width, height]` relative to the box,
    /// `#inline` lists inline box fragments, and `#nobox` leaves the node out of layout.
    fn test_key<'v>(styles: &'v Value, key: &str) -> Option<&'v Value> {
        styles.get(key)
    }

    fn model_node(specs: &[Spec<'_>], id: &str) -> Value {
        let (_, _, _, styles) = specs.iter().find(|spec| spec.0 == id).expect("spec");
        if test_key(styles, "#text").is_some() {
            return json!({"kind":"text","id":id,"text":"x"});
        }
        let style: Vec<Value> = styles
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(property, _)| !property.starts_with('#'))
            .map(|(property, value)| json!({"property": property, "value": value}))
            .collect();
        let children: Vec<Value> = specs
            .iter()
            .filter(|spec| spec.1 == Some(id))
            .map(|spec| model_node(specs, spec.0))
            .collect();
        let tag = test_key(styles, "#tag")
            .and_then(Value::as_str)
            .unwrap_or("div");
        json!({"kind":"element","id":id,"tag":tag,"style":style,"children":children})
    }

    fn fragment(owner: Option<&str>, [x, y, width, height]: [f64; 4]) -> Value {
        let style = serde_json::to_value(dui_layout::TextStyle::default()).expect("style");
        json!({"line":0,"text":"x","nodeId":owner,"x":x,"y":y,"width":width,
            "height":height,"baseline":y,"style":style})
    }

    fn numbers(value: &Value) -> Vec<f64> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .collect()
    }

    fn layout_node(specs: &[Spec<'_>], id: &str) -> Value {
        let (_, _, [x, y, width, height, border], styles) =
            specs.iter().find(|spec| spec.0 == id).expect("spec");
        let children: Vec<Value> = specs
            .iter()
            .filter(|spec| spec.1 == Some(id) && test_key(&spec.3, "#nobox").is_none())
            .map(|spec| layout_node(specs, spec.0))
            .collect();
        let text = test_key(styles, "#text").is_some();
        let mut lines: Vec<Value> = test_key(styles, "#lines")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|line| {
                let owner = line.get(0).and_then(Value::as_str);
                let rest = numbers(&json!(line.as_array().map(|line| line[1..].to_vec())));
                fragment(owner, [rest[0], rest[1], rest[2], rest[3]])
            })
            .collect();
        if text {
            lines.push(fragment(None, [0.0, 0.0, *width, *height]));
        }
        let inline: Vec<Value> = test_key(styles, "#inline")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|part| {
                let part = numbers(part);
                json!({"line":0,"x":part[0],"y":part[1],"width":part[2],"height":part[3]})
            })
            .collect();
        json!({"id":id,"kind":if text {"text"} else {"element"},"x":x,"y":y,
            "width":width,"height":height,
            "border":{"left":border,"top":border,"right":border,"bottom":border},
            "textLines":lines,"inlineFragments":inline,"children":children})
    }

    /// Draws the scene's first box as a CPU group over `area` at `scale`, the way
    /// `paint_group` does, without a window.
    pub(in crate::shared) fn draw(specs: &[Spec<'_>], area: Rect, scale: f32) -> Raster {
        draw_on(specs, area, scale, None)
    }

    /// `draw`, or with `canvas` the page group: the first box is the page root, drawn
    /// over the canvas colour.
    fn draw_on(specs: &[Spec<'_>], area: Rect, scale: f32, canvas: Option<u32>) -> Raster {
        draw_scene(specs, area, scale, canvas, 1.0)
    }

    /// The scene's context and box tree.
    fn scene(specs: &[Spec<'_>]) -> (super::super::SharedPaintContext, BoxNode) {
        let root = specs[0].0;
        let model = json!({"components":[{"root": model_node(specs, root)}]});
        let env = crate::RenderEnv::default();
        let context = super::super::shared_paint_context(&model, &env).expect("context");
        let node: BoxNode = serde_json::from_value(layout_node(specs, root)).expect("tree");
        (context, node)
    }

    /// `draw_on` with the boxes projected by `zoom`, as a viewer card at that zoom draws.
    fn draw_scene(
        specs: &[Spec<'_>],
        area: Rect,
        scale: f32,
        canvas: Option<u32>,
        zoom: f32,
    ) -> Raster {
        let (context, mut node) = scene(specs);
        if zoom != 1.0 {
            super::super::project(&mut node, point(px(0.0), px(0.0)), f64::from(zoom));
        }
        let env = crate::RenderEnv::default();
        let coverage = super::super::GlyphCoverage::default();
        let mut painter = SharedPainter::new(&context, &env, &coverage, zoom);
        if canvas.is_some() {
            painter = painter.with_canvas(&node.id, 0xffffffff);
        }
        let mut out = Raster::new(area, scale).expect("raster");
        if let Some(canvas) = canvas {
            out.pixels.fill(raster::color_pixel(canvas));
        }
        let drawer = Drawer {
            painter: &painter,
            shift: point(px(0.0), px(0.0)),
            page: canvas.map(|_| node.id.as_str()),
            cull: canvas.map(|_| area),
        };
        let steps = crate::paint_order::order(&painter, &node);
        super::super::collect_raised(&steps, &mut painter.raised.borrow_mut());
        match (canvas, &steps[..]) {
            (None, [Step::Group(of, _, inner)]) => {
                assert_eq!(refusal(&painter, of, inner), None);
                drawer
                    .group(&mut out, of, inner, true, &mut Blocks)
                    .expect("drawn");
                for pixel in &mut out.pixels {
                    *pixel = pixel.map(|value| value * of.opacity);
                }
            }
            (None, steps) | (Some(_), steps) => {
                assert_eq!(check(&painter, steps, 0, None), None);
                drawer
                    .steps(&mut out, steps, 1.0, &mut Blocks)
                    .expect("drawn");
            }
        }
        out
    }

    /// Why the scene's first box cannot be drawn as a CPU group, if it cannot.
    fn refused(specs: &[Spec<'_>]) -> Option<&'static str> {
        let (context, node) = scene(specs);
        let env = crate::RenderEnv::default();
        let coverage = super::super::GlyphCoverage::default();
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        let steps = crate::paint_order::order(&painter, &node);
        super::super::collect_raised(&steps, &mut painter.raised.borrow_mut());
        match &steps[..] {
            [Step::Group(of, _, inner)] => refusal(&painter, of, inner),
            steps => check(&painter, steps, 0, None),
        }
    }

    /// A page of `cards` cards, each with opacity, a grid of children, a nested row and one
    /// multiply child: the work of one frame with several CPU groups.
    fn timing_page(cards: usize) -> Vec<(String, Option<String>, [f64; 5], Value)> {
        let mut specs = vec![(
            "page".to_owned(),
            None,
            [0.0, 0.0, 1000.0, 200.0 * cards as f64, 0.0],
            json!({}),
        )];
        for card in 0..cards {
            let id = format!("card{card}");
            let y = 200.0 * card as f64 + 10.0;
            specs.push((
                id.clone(),
                Some("page".to_owned()),
                [20.0, y, 600.0, 160.0, 1.0],
                json!({"opacity":{"kind":"number","value":0.9},
                    "backgroundColor":{"kind":"color","value":"#ffffff"},
                    "borderTopLeftRadius":{"kind":"length","value":8.0,"unit":"px"}}),
            ));
            for cell in 0..24 {
                let cell_id = format!("{id}-c{cell}");
                let (column, row) = ((cell % 8) as f64, (cell / 8) as f64);
                specs.push((
                    cell_id.clone(),
                    Some(id.clone()),
                    [30.0 + column * 72.0, y + 10.0 + row * 48.0, 64.0, 40.0, 0.0],
                    json!({"backgroundColor":{"kind":"color","value":"#3366cc"}}),
                ));
                specs.push((
                    format!("{cell_id}-in"),
                    Some(cell_id),
                    [34.0 + column * 72.0, y + 14.0 + row * 48.0, 30.0, 12.0, 0.0],
                    json!({"backgroundColor":{"kind":"color","value":"#ffcc00"}}),
                ));
            }
            specs.push((
                format!("{id}-blend"),
                Some(id.clone()),
                [400.0, y + 20.0, 120.0, 80.0, 0.0],
                json!({"backgroundColor":{"kind":"color","value":"#00ffff"},
                    "blendMode":{"kind":"keyword","value":"multiply"}}),
            ));
        }
        specs
    }

    fn timing_specs(owned: &[(String, Option<String>, [f64; 5], Value)]) -> Vec<Spec<'_>> {
        owned
            .iter()
            .map(|(id, parent, geometry, style)| {
                (id.as_str(), parent.as_deref(), *geometry, style.clone())
            })
            .collect()
    }

    fn timing_report(label: &str, runs: u32, total: std::time::Duration) {
        eprintln!(
            "{label}: {:.1} us per frame ({runs} runs)",
            total.as_secs_f64() * 1e6 / f64::from(runs)
        );
    }
    /// CPU cost per frame of a page with several groups. Run with
    /// `cargo +1.100.1 test --release --lib timing_of -- --ignored --nocapture`.
    #[test]
    #[ignore = "timing, run by hand"]
    fn timing_of_a_page_with_several_groups() {
        for cards in [4, 12] {
            let owned = timing_page(cards);
            let specs = timing_specs(&owned);
            let (context, node) = scene(&specs);
            let env = crate::RenderEnv::default();
            let coverage = super::super::GlyphCoverage::default();
            let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
            let runs = 200;
            // The paint order the GPU painter runs every frame anyway.
            let start = std::time::Instant::now();
            for _ in 0..runs {
                let steps = crate::paint_order::order(&painter, &node);
                std::hint::black_box(&steps);
            }
            timing_report(
                &format!("{cards} cards: paint order"),
                runs,
                start.elapsed(),
            );
            let steps = crate::paint_order::order(&painter, &node);
            super::super::collect_raised(&steps, &mut painter.raised.borrow_mut());
            let groups: Vec<_> = steps
                .iter()
                .filter_map(|step| {
                    if let Step::Group(of, _, inner) = step {
                        Some((of, inner))
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(groups.len(), cards);
            // The decision, check, extent and cache key of every group: the warm frame.
            let start = std::time::Instant::now();
            for _ in 0..runs {
                for (of, inner) in &groups {
                    let node = of.node;
                    assert!(effect(&painter, node).is_some());
                    assert_eq!(refusal(&painter, of, inner), None);
                    let empty = Values::new();
                    let values = own(&painter, node).unwrap_or(&empty);
                    let area = reach(&painter, node, values, extent(&painter, node, inner));
                    let (_, offset) = raster::local(area, 2.0);
                    let mut description = String::new();
                    describe(&painter, node, offset, None, &mut description);
                    std::hint::black_box(painter.group_key(&description, 2.0));
                }
            }
            timing_report(
                &format!("{cards} cards: warm groups"),
                runs,
                start.elapsed(),
            );
            // Drawing every group raster: the cold frame.
            let cold = 20;
            let start = std::time::Instant::now();
            for _ in 0..cold {
                for (of, inner) in &groups {
                    let empty = Values::new();
                    let values = own(&painter, of.node).unwrap_or(&empty);
                    let area = reach(&painter, of.node, values, extent(&painter, of.node, inner));
                    let (local, offset) = raster::local(area, 2.0);
                    let mut out = Raster::new(local, 2.0).expect("raster");
                    let drawer = Drawer {
                        painter: &painter,
                        shift: -offset,
                        page: None,
                        cull: None,
                    };
                    drawer
                        .group(&mut out, of, inner, true, &mut Blocks)
                        .expect("drawn");
                    std::hint::black_box(&out);
                }
            }
            timing_report(&format!("{cards} cards: cold draw"), cold, start.elapsed());
        }
    }

    fn area(width: f32, height: f32) -> Rect {
        Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(width), px(height)),
        }
    }

    fn at(raster: &Raster, x: i32, y: i32) -> Pixel {
        raster.pixels[(y * raster.width + x) as usize]
    }

    fn red() -> Value {
        json!({"backgroundColor":{"kind":"color","value":"#ff0000"}})
    }

    fn blue() -> Value {
        json!({"backgroundColor":{"kind":"color","value":"#0000ff"}})
    }

    #[test]
    fn group_opacity_composites_the_children_first() {
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 90.0, 30.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.5}}),
            ),
            ("a", Some("g"), [0.0, 0.0, 60.0, 30.0, 0.0], red()),
            ("b", Some("g"), [30.0, 0.0, 60.0, 30.0, 0.0], blue()),
        ];
        let out = draw(&specs, area(90.0, 30.0), 1.0);
        // The overlap is the blue child at half opacity; the red child does not show.
        assert_eq!(at(&out, 45, 15), [0.0, 0.0, 0.5, 0.5]);
        assert_eq!(at(&out, 10, 15), [0.5, 0.0, 0.0, 0.5]);
    }

    #[test]
    fn a_group_filter_blurs_the_whole_subtree() {
        let specs = [
            (
                "g",
                None,
                [20.0, 20.0, 20.0, 20.0, 0.0],
                json!({"filter":{"kind":"filters",
                "operations":[{"kind":"blur","radius":{"kind":"length","value":3,"unit":"px"}}]}}),
            ),
            ("a", Some("g"), [20.0, 20.0, 20.0, 20.0, 0.0], red()),
        ];
        let out = draw(&specs, area(60.0, 60.0), 1.0);
        // Paint spreads past the child and its centre stays solid.
        assert!(at(&out, 17, 30)[3] > 0.05);
        assert!(at(&out, 30, 30)[3] > 0.99);
        assert_eq!(at(&out, 2, 2)[3], 0.0);
    }

    #[test]
    fn a_group_mask_fades_the_whole_subtree() {
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 100.0, 10.0, 0.0],
                json!({"maskLayers":{"kind":"fillLayers",
                "layers":[{"paint":{"kind":"linearGradient","angle":90,
                    "stops":[{"color":"#000000"},{"color":"#00000000"}]}}]}}),
            ),
            ("a", Some("g"), [0.0, 0.0, 100.0, 10.0, 0.0], blue()),
        ];
        let out = draw(&specs, area(100.0, 10.0), 1.0);
        assert!(at(&out, 1, 5)[3] > 0.95);
        assert!((at(&out, 50, 5)[3] - 0.5).abs() < 0.03);
        assert!(at(&out, 98, 5)[3] < 0.05);
    }

    #[test]
    fn shadows_borders_and_clips_are_drawn_in_paint_order() {
        let specs = [
            (
                "g",
                None,
                [10.0, 10.0, 40.0, 40.0, 2.0],
                json!({
                "opacity":{"kind":"number","value":0.5},
                "borderStyle":{"kind":"keyword","value":"solid"},
                "borderColor":{"kind":"color","value":"#000000"},
                "boxShadow":{"kind":"keyword","value":"6px 0px 0px 0px #00ff00"},
                "overflow":{"kind":"keyword","value":"hidden"},
                "backgroundColor":{"kind":"color","value":"#ffffff"}}),
            ),
            ("a", Some("g"), [30.0, 20.0, 40.0, 10.0, 0.0], red()),
        ];
        let out = draw(&specs, area(70.0, 60.0), 1.0);
        // Border, background, the child inside the clip, the shadow right of the box.
        assert_eq!(at(&out, 10, 30), [0.0, 0.0, 0.0, 0.5]);
        assert_eq!(at(&out, 20, 30), [0.5, 0.5, 0.5, 0.5]);
        assert_eq!(at(&out, 35, 25), [0.5, 0.0, 0.0, 0.5]);
        // The child is clipped at the padding box, so the shadow shows past the box.
        assert_eq!(at(&out, 53, 25), [0.0, 0.5, 0.0, 0.5]);
        assert_eq!(at(&out, 58, 25)[3], 0.0);
    }

    #[test]
    fn reflections_mirror_the_group_below_the_box() {
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({
                "reflection":{"kind":"reflection","direction":"below",
                    "offset":{"value":2,"unit":"px"}},
                "backgroundColor":color("#0000ff")}),
            ),
            ("a", Some("g"), [0.0, 0.0, 10.0, 3.0, 0.0], red()),
        ];
        let out = draw(&specs, area(10.0, 30.0), 1.0);
        // The box: red over blue at the top.
        assert_eq!(at(&out, 5, 1), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(at(&out, 5, 8), [0.0, 0.0, 1.0, 1.0]);
        // The gap, then the flipped box: blue first, red at its far end.
        assert_eq!(at(&out, 5, 11)[3], 0.0);
        assert_eq!(at(&out, 5, 13), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(at(&out, 5, 20), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(at(&out, 5, 22)[3], 0.0);
    }

    #[test]
    fn a_reflection_mask_lies_over_the_unflipped_box() {
        // A mask transparent at the top and opaque at the bottom of the box: after the
        // flip, the reflection is opaque next to the box and fades away from it.
        let specs = [(
            "g",
            None,
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({
            "reflection":{"kind":"reflection","direction":"below",
                "offset":{"value":0,"unit":"px"},
                "mask":{"kind":"nineSlice",
                    "source":{"kind":"linearGradient","angle":180,"stops":[
                        {"color":"#00000000"},{"color":"#000000"}]},
                    "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
                    "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
                    "outset":{"top":0,"right":0,"bottom":0,"left":0},
                    "repeat":{"x":"stretch","y":"stretch"}}},
            "backgroundColor":color("#0000ff")}),
        )];
        let out = draw(&specs, area(10.0, 20.0), 1.0);
        let near = at(&out, 5, 10)[3];
        let far = at(&out, 5, 19)[3];
        assert!(near > 0.9, "near {near}");
        assert!(far < 0.1, "far {far}");
    }

    fn keyword(value: &str) -> Value {
        json!({"kind":"keyword","value":value})
    }

    #[test]
    fn blend_modes_mix_with_the_isolated_group_behind_them() {
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"isolation":keyword("isolate"),"backgroundColor":color("#0000ff")}),
            ),
            (
                "a",
                Some("g"),
                [0.0, 0.0, 5.0, 10.0, 0.0],
                json!({"blendMode":keyword("screen"),"backgroundColor":color("#ff0000")}),
            ),
            (
                "b",
                Some("g"),
                [5.0, 0.0, 5.0, 10.0, 0.0],
                json!({"blendMode":keyword("multiply"),"backgroundColor":color("#ff00ff")}),
            ),
        ];
        let out = draw(&specs, area(10.0, 10.0), 1.0);
        // screen(blue, red) is magenta; multiply(blue, magenta) is blue.
        assert_eq!(at(&out, 2, 5), [1.0, 0.0, 1.0, 1.0]);
        assert_eq!(at(&out, 7, 5), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_stacking_context_inside_isolates_the_blend_modes_in_it() {
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"isolation":keyword("isolate"),"backgroundColor":color("#0000ff")}),
            ),
            (
                "i",
                Some("g"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"isolation":keyword("isolate")}),
            ),
            (
                "a",
                Some("i"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"blendMode":keyword("screen"),"backgroundColor":color("#ff0000")}),
            ),
        ];
        let out = draw(&specs, area(10.0, 10.0), 1.0);
        // The red box mixes with the empty isolated group, so it stays red.
        assert_eq!(at(&out, 5, 5), [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_backdrop_blur_reads_only_the_backdrop_inside_the_box() {
        let specs = [
            ("g", None, [0.0, 0.0, 40.0, 10.0, 0.0], json!({})),
            ("s", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], red()),
            ("t", Some("g"), [20.0, 0.0, 2.0, 10.0, 0.0], blue()),
            (
                "f",
                Some("g"),
                [10.0, 0.0, 30.0, 10.0, 0.0],
                json!({"backdropBlur":{"kind":"length","value":2,"unit":"px"}}),
            ),
        ];
        let out = draw_on(&specs, area(40.0, 10.0), 1.0, Some(0xffffffff));
        // Beside the box the page is as painted.
        assert_eq!(at(&out, 5, 5), [1.0, 0.0, 0.0, 1.0]);
        // At the box edge, no red from beside the box bleeds in.
        let edge = at(&out, 10, 5);
        assert!(edge[1] > 0.99 && edge[2] > 0.99, "{edge:?}");
        // The blue stripe inside is spread out.
        let near = at(&out, 18, 5);
        assert!(near[0] < 0.99 && near[0] > 0.5, "{near:?}");
        let middle = at(&out, 20, 5);
        assert!(middle[0] > 0.2, "{middle:?}");
    }

    #[test]
    fn groups_start_where_the_backdrop_is_bounded() {
        let model = |root: Value| json!({"components":[{"root": root}]});
        let tree = json!({"id":"g","kind":"element","x":0.0,"y":0.0,"width":10.0,"height":10.0,
            "children":[{"id":"a","kind":"element","x":0.0,"y":0.0,"width":5.0,"height":5.0,
                "children":[]}]});
        let node: BoxNode = serde_json::from_value(tree).expect("tree");
        let env = crate::RenderEnv::default();
        let coverage = super::super::GlyphCoverage::default();
        let case = |outer: Value, inner: Value| {
            let root = json!({"kind":"element","id":"g","tag":"div","style":outer,
                "children":[{"kind":"element","id":"a","tag":"div","style":inner,
                    "children":[]}]});
            let context = super::super::shared_paint_context(&model(root), &env).expect("context");
            let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
            effect(&painter, &node)
        };
        let blend = json!([{"property":"blendMode","value":keyword("multiply")}]);
        let blur = json!([{"property":"backdropBlur",
            "value":{"kind":"length","value":2,"unit":"px"}}]);
        let isolate = json!([{"property":"isolation","value":keyword("isolate")}]);
        let opacity = json!([{"property":"opacity","value":{"kind":"number","value":0.5}}]);
        // A stacking context isolates a blend mode, but is no backdrop root.
        assert_eq!(case(isolate.clone(), blend.clone()), Some("blendMode"));
        assert_eq!(case(isolate, blur.clone()), None);
        assert_eq!(case(json!([]), blend), None);
        assert_eq!(case(opacity.clone(), blur), Some("opacity"));
        // Opacity composited per drawing step fades each step on the GPU path, no group
        // (Android `View.hasOverlappingRendering()` false).
        let per_draw = json!([{"property":"opacity","value":{"kind":"number","value":0.5}},
            {"property":"opacityCompositing","value":keyword("per-draw")}]);
        assert_eq!(case(per_draw, json!([])), None);
        assert_eq!(case(opacity, json!([])), Some("opacity"));
    }

    #[test]
    fn a_mask_border_masks_the_box_and_its_content() {
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 100.0, 10.0, 0.0],
                json!({
                "maskBorder":{"kind":"nineSlice",
                    "source":{"kind":"linearGradient","angle":90,"stops":[
                        {"color":"#000000"},{"color":"#00000000"}]},
                    "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
                    "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
                    "outset":{"top":0,"right":0,"bottom":0,"left":0},
                    "repeat":{"x":"stretch","y":"stretch"}}}),
            ),
            ("a", Some("g"), [0.0, 0.0, 100.0, 10.0, 0.0], blue()),
        ];
        let out = draw(&specs, area(100.0, 10.0), 1.0);
        assert!(at(&out, 1, 5)[3] > 0.95);
        assert!(at(&out, 98, 5)[3] < 0.05);
    }

    #[test]
    fn controls_and_unread_paint_keep_the_gpu_path() {
        let model = json!({"components":[{"root":{"kind":"element","id":"g","tag":"div",
            "style":[{"property":"opacity","value":{"kind":"number","value":0.5}}],
            "children":[{"kind":"element","id":"i","tag":"input","children":[]}]}}]});
        let env = crate::RenderEnv::default();
        let context = super::super::shared_paint_context(&model, &env).expect("context");
        let node: BoxNode = serde_json::from_value(json!({"id":"g","kind":"element",
        "x":0.0,"y":0.0,"width":10.0,"height":10.0,"children":[
            {"id":"i","kind":"element","x":0.0,"y":0.0,"width":5.0,"height":5.0,"children":[]}
        ]}))
        .expect("tree");
        let coverage = super::super::GlyphCoverage::default();
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        assert_eq!(effect(&painter, &node), Some("opacity"));
        let of = Painted {
            node: &node,
            opacity: 0.5,
        };
        let steps = crate::paint_order::order_inside(&painter, of);
        assert!(refusal(&painter, &of, &steps).is_some());
        let leaf: BoxNode = serde_json::from_value(json!({"id":"i","kind":"element",
            "x":0.0,"y":0.0,"width":5.0,"height":5.0,"children":[]}))
        .expect("leaf");
        assert_eq!(effect(&painter, &leaf), None);
    }

    fn kw(value: &str) -> Value {
        json!({"kind":"keyword","value":value})
    }

    fn cyan_multiply() -> Value {
        json!({"backgroundColor":color("#00ffff"),"blendMode":kw("multiply")})
    }

    fn near(pixel: Pixel, expected: Pixel) -> bool {
        pixel
            .iter()
            .zip(expected)
            .all(|(value, expected)| (value - expected).abs() < 0.02)
    }

    #[test]
    fn an_overflow_clip_keeps_the_backdrop_of_the_blend_modes_inside() {
        // groups-0, reports-1: the clipped children start from what is painted below.
        for radius in [0.0, 4.0] {
            let specs = [
                (
                    "g",
                    None,
                    [0.0, 0.0, 20.0, 20.0, 0.0],
                    json!({"isolation":kw("isolate")}),
                ),
                (
                    "c",
                    Some("g"),
                    [0.0, 0.0, 20.0, 20.0, 0.0],
                    json!({"overflow":kw("hidden"),"backgroundColor":color("#ffff00"),
                        "borderRadius":{"kind":"length","value":radius,"unit":"px"}}),
                ),
                ("b", Some("c"), [5.0, 5.0, 10.0, 10.0, 0.0], cyan_multiply()),
            ];
            let out = draw(&specs, area(20.0, 20.0), 1.0);
            assert!(
                near(at(&out, 10, 10), [0.0, 1.0, 0.0, 1.0]),
                "{:?}",
                at(&out, 10, 10)
            );
            assert!(near(at(&out, 2, 10), [1.0, 1.0, 0.0, 1.0]));
        }
    }

    #[test]
    fn an_overflow_clip_keeps_the_backdrop_of_the_backdrop_filters_inside() {
        let specs = [
            ("p", None, [0.0, 0.0, 40.0, 10.0, 0.0], json!({})),
            (
                "c",
                Some("p"),
                [0.0, 0.0, 40.0, 10.0, 0.0],
                json!({"overflow":kw("hidden")}),
            ),
            ("r", Some("c"), [0.0, 0.0, 20.0, 10.0, 0.0], red()),
            ("l", Some("c"), [20.0, 0.0, 20.0, 10.0, 0.0], blue()),
            (
                "b",
                Some("c"),
                [10.0, 0.0, 20.0, 10.0, 0.0],
                json!({"backdropBlur":{"kind":"length","value":3,"unit":"px"}}),
            ),
        ];
        let out = draw_on(&specs, area(40.0, 10.0), 1.0, Some(0xffffffff));
        let middle = at(&out, 20, 5);
        assert!(middle[0] > 0.2 && middle[2] > 0.2, "{middle:?}");
    }

    #[test]
    fn text_runs_take_no_box_effects_of_their_parent() {
        // groups-2, reports-0: a text run beside an element in a flex box lists its
        // parent's values, but the parent's opacity applies once.
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 20.0, 10.0, 0.0],
                json!({"display":kw("flex"),"opacity":{"kind":"number","value":0.5},
                    "maskLayers":{"kind":"fillLayers","layers":[{"paint":{"kind":"linearGradient",
                        "angle":90,"stops":[{"color":"#000000"},{"color":"#000000"}]}}]}}),
            ),
            (
                "t",
                Some("g"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"#text":true}),
            ),
            ("i", Some("g"), [10.0, 0.0, 10.0, 10.0, 0.0], blue()),
        ];
        let out = draw(&specs, area(20.0, 10.0), 1.0);
        assert!(
            near(at(&out, 5, 5), [0.0, 0.0, 0.0, 0.5]),
            "{:?}",
            at(&out, 5, 5)
        );
        assert!(near(at(&out, 15, 5), [0.0, 0.0, 0.5, 0.5]));
    }

    #[test]
    fn isolation_is_the_stacking_context_the_paint_order_uses() {
        // groups-4 and groups-9: a flex item with a z-index and layout or paint containment
        // isolate the blend modes inside; a container type does not.
        let case = |outer: Value, inner: Value| {
            let specs = [
                ("r", None, [0.0, 0.0, 20.0, 20.0, 0.0], outer),
                ("z", Some("r"), [0.0, 0.0, 20.0, 20.0, 0.0], inner),
                ("b", Some("z"), [5.0, 5.0, 10.0, 10.0, 0.0], cyan_multiply()),
            ];
            let (context, node) = scene(&specs);
            let env = crate::RenderEnv::default();
            let coverage = super::super::GlyphCoverage::default();
            let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
            effect(&painter, &node.children[0])
        };
        let flex = json!({"display":kw("flex")});
        let z = json!({"zIndex":{"kind":"number","value":1}});
        assert_eq!(case(flex, z.clone()), Some("blendMode"));
        assert_eq!(case(json!({}), z), None);
        for kinds in ["layout", "paint", "layout style paint", "size layout"] {
            let contained = json!({"containment":kw(kinds)});
            assert_eq!(case(json!({}), contained), Some("blendMode"), "{kinds}");
        }
        let auto = json!({"contentVisibility":kw("auto")});
        assert_eq!(case(json!({}), auto), Some("blendMode"));
        for kinds in ["size", "style"] {
            assert_eq!(
                case(json!({}), json!({"containment":kw(kinds)})),
                None,
                "{kinds}"
            );
        }
        assert_eq!(case(json!({}), json!({"containerType":kw("size")})), None);
    }

    #[test]
    fn extents_stop_at_overflow_clips() {
        // groups-5: a wide row inside a clipped, masked box does not enlarge its raster.
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 100.0, 10.0, 0.0],
                json!({"overflow":kw("hidden"),"opacity":{"kind":"number","value":0.9}}),
            ),
            ("a", Some("g"), [0.0, 0.0, 6000.0, 10.0, 0.0], blue()),
        ];
        let (context, node) = scene(&specs);
        let env = crate::RenderEnv::default();
        let coverage = super::super::GlyphCoverage::default();
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        let steps = crate::paint_order::order(&painter, &node);
        let [Step::Group(of, _, inner)] = &steps[..] else {
            panic!("one group");
        };
        assert_eq!(extent(&painter, of.node, inner), area(100.0, 10.0));
    }

    #[test]
    fn groups_draw_the_steps_of_the_paint_order() {
        // reports-5: the text is over a negative layer, and z-index orders one context
        // across plain wrappers.
        let text = [
            (
                "g",
                None,
                [0.0, 0.0, 20.0, 10.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.5},"position":kw("relative"),
                    "#lines":[[null,0,0,10,10]]}),
            ),
            (
                "r",
                Some("g"),
                [0.0, 0.0, 20.0, 10.0, 0.0],
                json!({"position":kw("absolute"),"zIndex":{"kind":"number","value":-1},
                    "backgroundColor":color("#ff0000")}),
            ),
        ];
        let out = draw(&text, area(20.0, 10.0), 1.0);
        assert!(
            near(at(&out, 5, 5), [0.0, 0.0, 0.0, 0.5]),
            "{:?}",
            at(&out, 5, 5)
        );
        assert!(near(at(&out, 15, 5), [0.5, 0.0, 0.0, 0.5]));
        let absolute = |z: f64, paint: Value| {
            let mut values = paint;
            values["position"] = kw("absolute");
            values["zIndex"] = json!({"kind":"number","value":z});
            values
        };
        let wrapped = [
            (
                "g",
                None,
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.5}}),
            ),
            ("w", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], json!({})),
            (
                "a",
                Some("w"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                absolute(10.0, red()),
            ),
            (
                "b",
                Some("g"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                absolute(5.0, blue()),
            ),
        ];
        let out = draw(&wrapped, area(10.0, 10.0), 1.0);
        assert!(
            near(at(&out, 5, 5), [0.5, 0.0, 0.0, 0.5]),
            "{:?}",
            at(&out, 5, 5)
        );
        let positioned = [
            (
                "g",
                None,
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.5}}),
            ),
            ("a", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], {
                let mut values = red();
                values["position"] = kw("absolute");
                values
            }),
            ("b", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], blue()),
        ];
        let out = draw(&positioned, area(10.0, 10.0), 1.0);
        assert!(
            near(at(&out, 5, 5), [0.5, 0.0, 0.0, 0.5]),
            "{:?}",
            at(&out, 5, 5)
        );
    }

    #[test]
    fn invisible_descendants_neither_refuse_nor_draw() {
        // reports-8: a closed menu with a control inside keeps the group drawable.
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.5}}),
            ),
            ("a", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], red()),
            (
                "h",
                Some("g"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.0}}),
            ),
            (
                "i",
                Some("h"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"#tag":"input"}),
            ),
        ];
        assert_eq!(refused(&specs), None);
        let out = draw(&specs, area(10.0, 10.0), 1.0);
        assert!(near(at(&out, 5, 5), [0.5, 0.0, 0.0, 0.5]));
    }

    #[test]
    fn an_empty_box_still_casts_its_shadow_and_outline() {
        // reports-9: a zero-sized glow inside a group.
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 60.0, 30.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.5}}),
            ),
            (
                "s",
                Some("g"),
                [15.0, 15.0, 0.0, 0.0, 0.0],
                json!({"boxShadow":kw("0 0 0 10px #ff0000")}),
            ),
            (
                "o",
                Some("g"),
                [45.0, 15.0, 0.0, 0.0, 0.0],
                json!({"outlineStyle":kw("solid"),"outlineColor":color("#0000ff"),
                    "outlineWidth":{"kind":"length","value":10,"unit":"px"}}),
            ),
        ];
        let out = draw(&specs, area(60.0, 30.0), 1.0);
        assert!(
            near(at(&out, 10, 10), [0.5, 0.0, 0.0, 0.5]),
            "{:?}",
            at(&out, 10, 10)
        );
        assert!(
            near(at(&out, 40, 10), [0.0, 0.0, 0.5, 0.5]),
            "{:?}",
            at(&out, 40, 10)
        );
    }

    #[test]
    fn the_mask_lies_over_the_box_and_its_reflection() {
        // groups-7: an opaque mask over the border box hides the reflection below it.
        let specs = [(
            "g",
            None,
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"backgroundColor":color("#ff0000"),
                "reflection":{"kind":"reflection","direction":"below","offset":{"value":0,"unit":"px"}},
                "maskLayers":{"kind":"fillLayers","layers":[{"paint":{"kind":"linearGradient",
                    "angle":180,"stops":[{"color":"#000000"},{"color":"#000000"}]}}]}}),
        )];
        let out = draw(&specs, area(10.0, 30.0), 1.0);
        assert!(near(at(&out, 5, 5), [1.0, 0.0, 0.0, 1.0]));
        assert_eq!(at(&out, 5, 15)[3], 0.0);
    }

    #[test]
    fn nested_filters_blur_what_lies_past_the_group_raster() {
        // groups-1: a blurred child larger than its clipped parent stays solid to the edge.
        let specs = [
            (
                "g",
                None,
                [40.0, 40.0, 100.0, 60.0, 0.0],
                json!({"overflow":kw("hidden"),"opacity":{"kind":"number","value":0.99}}),
            ),
            (
                "a",
                Some("g"),
                [0.0, 0.0, 180.0, 140.0, 0.0],
                json!({"backgroundColor":color("#0000ff"),"filter":{"kind":"filters",
                    "operations":[{"kind":"blur","radius":{"kind":"length","value":10,"unit":"px"}}]}}),
            ),
        ];
        let out = draw(&specs, area(180.0, 140.0), 1.0);
        assert!(at(&out, 40, 70)[3] > 0.97, "{:?}", at(&out, 40, 70));
        assert_eq!(at(&out, 20, 70)[3], 0.0);
    }

    #[test]
    fn masks_are_evaluated_in_model_pixels_at_every_zoom() {
        // groups-8, reports-7: a 100px stop on a 200px box covers half of it at any zoom.
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 200.0, 10.0, 0.0],
                json!({"maskLayers":{"kind":"fillLayers","layers":[{"paint":{"kind":"linearGradient",
                    "angle":90,"stops":[{"color":"#000000","start":{"value":100,"unit":"px"}},
                    {"color":"#00000000","start":{"value":100,"unit":"px"}}]}}]}}),
            ),
            ("a", Some("g"), [0.0, 0.0, 200.0, 10.0, 0.0], blue()),
        ];
        for zoom in [1.0, 0.5] {
            let out = draw_scene(&specs, area(200.0 * zoom, 10.0 * zoom), 1.0, None, zoom);
            let visible = (40.0 * zoom) as i32;
            let hidden = (140.0 * zoom) as i32;
            let row = (5.0 * zoom) as i32;
            assert!(at(&out, visible, row)[3] > 0.99, "{zoom}");
            assert_eq!(at(&out, hidden, row)[3], 0.0, "{zoom}");
        }
    }

    #[test]
    fn inline_boxes_are_drawn_with_their_text_inside_a_group() {
        // groups-3, reports-2: the multiply span's text blends with the block's yellow.
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 20.0, 10.0, 0.0],
                json!({"isolation":kw("isolate")}),
            ),
            (
                "p",
                Some("g"),
                [0.0, 0.0, 20.0, 10.0, 0.0],
                json!({"backgroundColor":color("#ffff00"),"#lines":[["st",0,0,10,10]]}),
            ),
            (
                "s",
                Some("p"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"#tag":"span","display":kw("inline"),"blendMode":kw("multiply"),
                    "color":color("#00ffff"),"#inline":[[0,0,10,10]]}),
            ),
            (
                "st",
                Some("s"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"#text":true,"#nobox":true}),
            ),
        ];
        let out = draw(&specs, area(20.0, 10.0), 1.0);
        assert!(
            near(at(&out, 5, 5), [0.0, 1.0, 0.0, 1.0]),
            "{:?}",
            at(&out, 5, 5)
        );
        assert!(near(at(&out, 15, 5), [1.0, 1.0, 0.0, 1.0]));
    }

    #[test]
    fn inline_box_paint_the_group_cannot_draw_is_reported() {
        // reports-3, reports-4: a decorated translucent badge, and the outline of a
        // wrapped inline box.
        let span = |values: Value, fragments: Value| {
            let mut values = values;
            values["#tag"] = json!("span");
            values["display"] = kw("inline");
            values["#inline"] = fragments;
            [
                (
                    "p",
                    None,
                    [0.0, 0.0, 20.0, 20.0, 0.0],
                    json!({"#lines":[["st",0,0,10,10]]}),
                ),
                ("s", Some("p"), [0.0, 0.0, 20.0, 20.0, 0.0], values),
                (
                    "st",
                    Some("s"),
                    [0.0, 0.0, 10.0, 10.0, 0.0],
                    json!({"#text":true,"#nobox":true}),
                ),
            ]
        };
        let one = json!([[0, 0, 10, 10]]);
        let badge = span(
            json!({"opacity":{"kind":"number","value":0.5},"backgroundColor":color("#ff0000")}),
            one.clone(),
        );
        assert_eq!(refused(&badge), Some(INLINE_DECORATION));
        // Without a decoration the block fades the text itself; no group is needed.
        let plain = span(json!({"opacity":{"kind":"number","value":0.5}}), one);
        let (context, node) = scene(&plain);
        let env = crate::RenderEnv::default();
        let coverage = super::super::GlyphCoverage::default();
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        assert_eq!(effect(&painter, &node.children[0]), None);
        let outlined = span(
            json!({"opacity":{"kind":"number","value":0.5},"outlineStyle":kw("solid"),
                "outlineWidth":{"kind":"length","value":2,"unit":"px"}}),
            json!([[0, 0, 10, 10], [0, 10, 10, 10]]),
        );
        assert!(refused(&outlined).is_some());
    }

    #[test]
    fn group_keys_do_not_change_when_the_page_pans() {
        // groups-6: keys are relative to the raster and quantised.
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 30.0, 30.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.5}}),
            ),
            ("a", Some("g"), [3.3, 4.7, 10.1, 10.0, 0.0], red()),
        ];
        let (context, node) = scene(&specs);
        let env = crate::RenderEnv::default();
        let coverage = super::super::GlyphCoverage::default();
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        let key = |dx: f32, dy: f32| {
            let mut moved = node.clone();
            super::super::project(&mut moved, point(px(dx), px(dy)), 0.37);
            let mut out = String::new();
            describe(&painter, &moved, point(px(dx), px(dy)), None, &mut out);
            out
        };
        assert_eq!(key(0.0, 0.0), key(123.456, -78.9));
    }

    /// A transform that scales by `k` and moves by `(x, y)`, or rotates by 90 degrees.
    fn transform(k: f64, x: f64, y: f64, rotate: bool) -> Value {
        let local = if rotate {
            [
                [0.0, -1.0, 0.0, x],
                [1.0, 0.0, 0.0, y],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ]
        } else {
            [
                [k, 0.0, 0.0, x],
                [0.0, k, 0.0, y],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ]
        };
        json!({"local":local,"page":[[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]],
            "pageDepth":[[1.0,0.0,0.0,0.0],[0.0,1.0,0.0,0.0],[0.0,0.0,1.0,0.0],[0.0,0.0,0.0,1.0]]})
    }

    #[test]
    fn moved_and_equally_scaled_boxes_are_drawn_inside_a_group() {
        // Step 4: a translation and an equal scale are drawn; a rotation is reported.
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 40.0, 40.0, 0.0],
                json!({"opacity":{"kind":"number","value":0.5}}),
            ),
            ("a", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], red()),
        ];
        let (context, mut node) = scene(&specs);
        let env = crate::RenderEnv::default();
        let coverage = super::super::GlyphCoverage::default();
        node.children[0].transform =
            Some(serde_json::from_value(transform(2.0, 10.0, 10.0, false)).expect("transform"));
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        let steps = crate::paint_order::order(&painter, &node);
        let [Step::Group(of, _, inner)] = &steps[..] else {
            panic!("one group");
        };
        assert_eq!(refusal(&painter, of, inner), None);
        let mut out = Raster::new(area(40.0, 40.0), 1.0).expect("raster");
        let drawer = Drawer {
            painter: &painter,
            shift: point(px(0.0), px(0.0)),
            page: None,
            cull: None,
        };
        drawer
            .group(&mut out, of, inner, true, &mut Blocks)
            .expect("drawn");
        // The red box now covers 10..30 in both axes.
        assert!(near(at(&out, 5, 5), [0.0; 4]));
        assert!(near(at(&out, 20, 20), [1.0, 0.0, 0.0, 1.0]));
        assert!(near(at(&out, 28, 12), [1.0, 0.0, 0.0, 1.0]));
        assert!(near(at(&out, 32, 20), [0.0; 4]));
        let moved = inner
            .iter()
            .find(|step| matches!(step, Step::Group(..)))
            .expect("the moved box");
        assert_eq!(
            step_area(&painter, moved),
            Bounds {
                origin: point(px(10.0), px(10.0)),
                size: size(px(20.0), px(20.0)),
            }
        );
        node.children[0].transform =
            Some(serde_json::from_value(transform(1.0, 0.0, 0.0, true)).expect("transform"));
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        let steps = crate::paint_order::order(&painter, &node);
        let [Step::Group(of, _, inner)] = &steps[..] else {
            panic!("one group");
        };
        assert!(refusal(&painter, of, inner).is_some());
    }

    /// A comparison scene: name, boxes, size, and the same boxes as CSS.
    type Scene = (&'static str, Vec<Spec<'static>>, f32, f32, &'static str);

    fn color(value: &str) -> Value {
        json!({"kind":"color","value":value})
    }

    pub(in crate::shared) fn scenes() -> Vec<Scene> {
        let opacity = |value: f64| json!({"kind":"number","value":value});
        let keyword = |value: &str| json!({"kind":"keyword","value":value});
        vec![
            (
                "opacity-overlap",
                vec![
                    (
                        "g",
                        None,
                        [10.0, 10.0, 140.0, 60.0, 0.0],
                        json!({"opacity":opacity(0.5)}),
                    ),
                    ("a", Some("g"), [10.0, 10.0, 90.0, 60.0, 0.0], red()),
                    ("b", Some("g"), [60.0, 10.0, 90.0, 60.0, 0.0], blue()),
                ],
                160.0,
                80.0,
                r#"<div style="position:absolute;left:10px;top:10px;width:140px;height:60px;opacity:.5"><div style="position:absolute;left:0;top:0;width:90px;height:60px;background:#f00"></div><div style="position:absolute;left:50px;top:0;width:90px;height:60px;background:#00f"></div></div>"#,
            ),
            (
                "opacity-card",
                vec![
                    (
                        "g",
                        None,
                        [20.0, 20.0, 160.0, 90.0, 1.0],
                        json!({
                        "opacity":opacity(0.6),
                        "backgroundColor":color("#ffffff"),
                        "borderStyle":keyword("solid"),
                        "borderColor":color("#999999"),
                        "borderRadius":{"kind":"length","value":12,"unit":"px"},
                        "boxShadow":keyword("0px 4px 12px 0px #0000004d"),
                        "overflow":keyword("hidden")}),
                    ),
                    (
                        "a",
                        Some("g"),
                        [40.0, 40.0, 70.0, 50.0, 0.0],
                        json!({
                        "backgroundColor":color("#22aa55"),
                        "borderRadius":{"kind":"length","value":8,"unit":"px"}}),
                    ),
                    (
                        "b",
                        Some("g"),
                        [80.0, 60.0, 120.0, 70.0, 0.0],
                        json!({
                        "backgroundColor":color("#3355ff"),
                        "borderRadius":{"kind":"length","value":8,"unit":"px"}}),
                    ),
                ],
                200.0,
                140.0,
                r#"<div style="position:absolute;left:20px;top:20px;width:158px;height:88px;opacity:.6;background:#fff;border:1px solid #999;border-radius:12px;box-shadow:0 4px 12px rgba(0,0,0,.3);overflow:hidden"><div style="position:absolute;left:19px;top:19px;width:70px;height:50px;background:#22aa55;border-radius:8px"></div><div style="position:absolute;left:59px;top:39px;width:120px;height:70px;background:#3355ff;border-radius:8px"></div></div>"#,
            ),
            (
                "filter-blur",
                vec![
                    (
                        "g",
                        None,
                        [30.0, 30.0, 140.0, 80.0, 0.0],
                        json!({"filter":{"kind":"filters",
                        "operations":[{"kind":"blur","radius":{"kind":"length","value":4,"unit":"px"}}]}}),
                    ),
                    ("a", Some("g"), [30.0, 30.0, 80.0, 80.0, 0.0], red()),
                    ("b", Some("g"), [90.0, 50.0, 80.0, 40.0, 0.0], blue()),
                ],
                200.0,
                140.0,
                r#"<div style="position:absolute;left:30px;top:30px;width:140px;height:80px;filter:blur(4px)"><div style="position:absolute;left:0;top:0;width:80px;height:80px;background:#f00"></div><div style="position:absolute;left:60px;top:20px;width:80px;height:40px;background:#00f"></div></div>"#,
            ),
            (
                "filter-drop-shadow",
                vec![
                    (
                        "g",
                        None,
                        [30.0, 30.0, 140.0, 80.0, 0.0],
                        json!({"filter":{"kind":"filters",
                        "operations":[{"kind":"dropShadow",
                            "x":{"value":6,"unit":"px"},
                            "y":{"value":6,"unit":"px"},
                            "blur":{"kind":"length","value":3,"unit":"px"},
                            "color":"#00000099"}]}}),
                    ),
                    (
                        "a",
                        Some("g"),
                        [30.0, 30.0, 60.0, 60.0, 0.0],
                        json!({
                        "backgroundColor":color("#ffaa00"),
                        "borderRadius":{"kind":"length","value":30,"unit":"px"}}),
                    ),
                    ("b", Some("g"), [80.0, 50.0, 90.0, 40.0, 0.0], blue()),
                ],
                200.0,
                140.0,
                r#"<div style="position:absolute;left:30px;top:30px;width:140px;height:80px;filter:drop-shadow(6px 6px 3px rgba(0,0,0,.6))"><div style="position:absolute;left:0;top:0;width:60px;height:60px;background:#fa0;border-radius:30px"></div><div style="position:absolute;left:50px;top:20px;width:90px;height:40px;background:#00f"></div></div>"#,
            ),
            (
                "mask-border",
                vec![
                    (
                        "g",
                        None,
                        [20.0, 20.0, 160.0, 80.0, 0.0],
                        json!({
                        "maskBorder":{"kind":"nineSlice",
                            "source":{"kind":"radialGradient","shape":"ellipse","extent":"farthestCorner","center":{"x":{"alignment":0.5},"y":{"alignment":0.5}},"stops":[
                                {"color":"#000000"},{"color":"#00000000"}]},
                            "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
                            "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
                            "outset":{"top":0,"right":0,"bottom":0,"left":0},
                            "repeat":{"x":"stretch","y":"stretch"}},
                        "backgroundColor":color("#3355ff")}),
                    ),
                    ("a", Some("g"), [40.0, 40.0, 60.0, 40.0, 0.0], red()),
                ],
                200.0,
                120.0,
                r#"<div style="position:absolute;left:20px;top:20px;width:160px;height:80px;background:#3355ff;-webkit-mask-box-image:radial-gradient(#000,transparent)"><div style="position:absolute;left:20px;top:20px;width:60px;height:40px;background:#f00"></div></div>"#,
            ),
            (
                "reflection",
                vec![
                    (
                        "g",
                        None,
                        [20.0, 10.0, 160.0, 50.0, 0.0],
                        json!({
                        "reflection":{"kind":"reflection","direction":"below",
                            "offset":{"value":4,"unit":"px"},
                            "mask":{"kind":"nineSlice",
                                "source":{"kind":"linearGradient","angle":180,"stops":[
                                    {"color":"#00000000"},{"color":"#000000aa"}]},
                                "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
                                "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
                                "outset":{"top":0,"right":0,"bottom":0,"left":0},
                                "repeat":{"x":"stretch","y":"stretch"}}},
                        "backgroundColor":color("#22aa55")}),
                    ),
                    ("a", Some("g"), [30.0, 15.0, 60.0, 25.0, 0.0], red()),
                ],
                200.0,
                120.0,
                r#"<div style="position:absolute;left:20px;top:10px;width:160px;height:50px;background:#22aa55;-webkit-box-reflect:below 4px linear-gradient(transparent,#000000aa)"><div style="position:absolute;left:10px;top:5px;width:60px;height:25px;background:#f00"></div></div>"#,
            ),
            (
                "mask-fade",
                vec![
                    (
                        "g",
                        None,
                        [10.0, 10.0, 180.0, 60.0, 0.0],
                        json!({"maskLayers":{"kind":"fillLayers",
                        "layers":[{"paint":{"kind":"linearGradient","angle":90,
                            "stops":[{"color":"#000000"},{"color":"#00000000"}]}}]}}),
                    ),
                    ("a", Some("g"), [10.0, 10.0, 180.0, 30.0, 0.0], red()),
                    ("b", Some("g"), [10.0, 40.0, 180.0, 30.0, 0.0], blue()),
                ],
                200.0,
                80.0,
                r#"<div style="position:absolute;left:10px;top:10px;width:180px;height:60px;mask-image:linear-gradient(90deg,#000,transparent)"><div style="height:30px;background:#f00"></div><div style="height:30px;background:#00f"></div></div>"#,
            ),
            (
                "blend-isolated",
                vec![
                    (
                        "g",
                        None,
                        [10.0, 10.0, 180.0, 60.0, 0.0],
                        json!({"isolation":{"kind":"keyword","value":"isolate"},
                            "backgroundColor":color("#3366ff")}),
                    ),
                    (
                        "a",
                        Some("g"),
                        [30.0, 20.0, 60.0, 40.0, 0.0],
                        json!({"blendMode":{"kind":"keyword","value":"multiply"},
                            "backgroundColor":color("#ffcc00")}),
                    ),
                    (
                        "b",
                        Some("g"),
                        [110.0, 20.0, 60.0, 40.0, 0.0],
                        json!({"blendMode":{"kind":"keyword","value":"screen"},
                            "backgroundColor":color("#ff3300")}),
                    ),
                ],
                200.0,
                80.0,
                r#"<div style="position:absolute;left:10px;top:10px;width:180px;height:60px;isolation:isolate;background:#3366ff"><div style="position:absolute;left:20px;top:10px;width:60px;height:40px;mix-blend-mode:multiply;background:#ffcc00"></div><div style="position:absolute;left:100px;top:10px;width:60px;height:40px;mix-blend-mode:screen;background:#ff3300"></div></div>"#,
            ),
            (
                "page-backdrop-blur",
                vec![
                    ("g", None, [0.0, 0.0, 200.0, 80.0, 0.0], json!({})),
                    ("s1", Some("g"), [20.0, 0.0, 12.0, 80.0, 0.0], red()),
                    ("s2", Some("g"), [70.0, 0.0, 12.0, 80.0, 0.0], blue()),
                    ("s3", Some("g"), [120.0, 0.0, 12.0, 80.0, 0.0], red()),
                    (
                        "f",
                        Some("g"),
                        [40.0, 15.0, 120.0, 50.0, 0.0],
                        json!({"backdropBlur":{"kind":"length","value":6,"unit":"px"},
                            "borderRadius":{"kind":"length","value":10,"unit":"px"},
                            "backgroundColor":color("#ffffff33")}),
                    ),
                ],
                200.0,
                80.0,
                r#"<div style="position:absolute;inset:0"><div style="position:absolute;left:20px;width:12px;height:80px;background:#f00"></div><div style="position:absolute;left:70px;width:12px;height:80px;background:#00f"></div><div style="position:absolute;left:120px;width:12px;height:80px;background:#f00"></div><div style="position:absolute;left:40px;top:15px;width:120px;height:50px;border-radius:10px;backdrop-filter:blur(6px);background:#ffffff33"></div></div>"#,
            ),
        ]
    }

    /// Writes the comparison scenes as PNG files and an HTML page that shows each next to
    /// the same CSS into `DUI_GROUP_PNG_DIR`.
    #[test]
    #[ignore = "writes comparison images on request"]
    fn write_comparison_images() {
        let Some(dir) = std::env::var_os("DUI_GROUP_PNG_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let mut rows = String::new();
        for (name, specs, width, height, html) in scenes() {
            // Page scenes draw the page root over a white canvas.
            let canvas = name.starts_with("page-").then_some(0xffffffff);
            let out = draw_on(&specs, area(width, height), 2.0, canvas);
            let mut bytes = Vec::new();
            for pixel in &out.pixels {
                let alpha = pixel[3];
                let straight = |value: f32| {
                    if alpha <= 0.0 {
                        0
                    } else {
                        ((value / alpha).clamp(0.0, 1.0) * 255.0).round() as u8
                    }
                };
                bytes.extend([
                    straight(pixel[0]),
                    straight(pixel[1]),
                    straight(pixel[2]),
                    (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
                ]);
            }
            let image = image::RgbaImage::from_raw(out.width as u32, out.height as u32, bytes)
                .expect("image");
            image.save(dir.join(format!("{name}.png"))).expect("saved");
            rows.push_str(&format!(
                "<tr><th>{name}</th><td><div class=\"stage\" style=\"width:{width}px;height:{height}px\">{html}</div></td>\
                 <td><img src=\"{name}.png\" width=\"{width}\" height=\"{height}\"></td></tr>\n"
            ));
        }
        let page = format!(
            "<!doctype html><meta charset=\"utf-8\"><title>dui CPU effect groups</title>\
             <style>body{{font:14px system-ui;margin:24px}}td,th{{padding:8px;text-align:left;vertical-align:top}}\
             .stage{{position:relative;background:#fff;outline:1px solid #ddd}}img{{display:block;outline:1px solid #ddd;background:#fff}}</style>\
             <h1>CPU effect groups</h1><p>Left: this browser draws the CSS. Right: the dui CPU group raster at 2x.</p>\
             <table><tr><th>case</th><th>browser</th><th>dui</th></tr>{rows}</table>"
        );
        std::fs::write(dir.join("index.html"), page).expect("page");
    }

    fn raster(width: f32, height: f32) -> Raster {
        Raster::new(area(width, height), 1.0).expect("raster")
    }

    #[test]
    fn overlapping_children_under_group_opacity_show_the_group() {
        // Two opaque squares overlap; the group is then drawn at half opacity.
        let mut group = raster(3.0, 1.0);
        let mut red = raster(2.0, 1.0);
        red.pixels.fill([1.0, 0.0, 0.0, 1.0]);
        let mut blue = raster(2.0, 1.0);
        blue.left = 1;
        blue.pixels.fill([0.0, 0.0, 1.0, 1.0]);
        over_into(&mut group, &red, 1.0);
        over_into(&mut group, &blue, 1.0);
        let mut page = raster(3.0, 1.0);
        page.pixels.fill([1.0, 1.0, 1.0, 1.0]);
        over_into(&mut page, &group, 0.5);
        // The overlap is half blue over white, with no red showing through.
        assert_eq!(page.pixels[1], [0.5, 0.5, 1.0, 1.0]);
        assert_eq!(page.pixels[0], [1.0, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn rings_leave_their_hole() {
        let mut out = raster(4.0, 4.0);
        let outer = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(4.0), px(4.0)),
        };
        let inner = Bounds {
            origin: point(px(1.0), px(1.0)),
            size: size(px(2.0), px(2.0)),
        };
        fill_ring(
            &mut out,
            (outer, EllipticalRadii::default()),
            Some((inner, EllipticalRadii::default())),
            |pixel, share| *pixel = [share; 4],
        );
        let filled = out.pixels.iter().filter(|pixel| pixel[3] > 0.0).count();
        assert_eq!(filled, 12);
        assert_eq!(out.pixels[5][3], 0.0);
    }

    #[test]
    fn images_sample_between_texels() {
        // Two texels, black and white, straight BGRA.
        let bytes = [0, 0, 0, 255, 255, 255, 255, 255];
        assert_eq!(sample_bgra(&bytes, 2, 1, 0.5, 0.5), [0.0, 0.0, 0.0, 1.0]);
        let middle = sample_bgra(&bytes, 2, 1, 1.0, 0.5);
        assert!((middle[0] - 0.5).abs() < 1.0e-6 && middle[3] == 1.0);
    }
}
