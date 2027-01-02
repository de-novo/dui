//! The plan of an effect group: which element forms one, the steps it draws and the area they and
//! its effects reach.

use super::{
    super::{
        box_shadow, box_shape, clip_coverage, clip_path, edge_cutout, light_shadow, projected_layer,
    },
    Grain, Ramp,
    behind::Behind,
    isolation,
    masks::{mask_border, mirror, mirrored, reflection},
    turned,
};
use crate::{
    RValue, effects,
    paint_order::{Chain, Painted, Step},
    shared::{
        border_sides::{border_sides, outline},
        clips::overflow_clip,
        decorated_box::decorated_box,
        painter::{SharedPainter, paints_own_style},
        radii::EllipticalRadii,
        style_values::{Rect, Values, color_value, edges, frame, keyword, number},
    },
};
use dui_layout::BoxNode;
use gpui::{Bounds, point, px, size};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

/// What the CPU groups found out about one tree while it is painted.
#[derive(Default)]
pub(in crate::shared) struct Memo {
    /// The outlines of the glass in the tree, by the box that draws them.
    pub(super) glass: RefCell<super::glass_shapes::Outlines>,
    /// Whether the blend modes and backdrop filters inside a box reach past it.
    pub(super) reaches: RefCell<BTreeMap<String, (bool, bool)>>,
    /// The area the steps of a group paint into, before its own effects.
    pub(super) extents: RefCell<BTreeMap<String, Rect>>,
    /// The area a box and its subtree paint into.
    pub(super) boxes: RefCell<BTreeMap<String, Rect>>,
}

/// The box's own computed style. Text runs and placeholders have none: their maps list
/// what they inherit, and no box effect of the parent applies to them a second time.
pub(super) fn own<'a>(painter: &SharedPainter<'a>, node: &BoxNode) -> Option<&'a Values> {
    paints_own_style(node)
        .then(|| painter.context.styles.get(&node.id))
        .flatten()
}

/// A symbol keeps the toolkit tag of the widget that supplied it.
pub(super) fn is_picture(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    matches!(painter.tag(node), "svg" | "img")
        || painter
            .context
            .nodes
            .get(&node.id)
            .is_some_and(|entry| entry.get("symbol").is_some())
}

/// Whether the box paints anything besides its own decoration.
pub(super) fn has_content(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    !node.children.is_empty()
        || !node.text_lines.is_empty()
        || !node.inline_ellipses.is_empty()
        || !node.inline_fragments.is_empty()
        || !node.formula_lines.is_empty()
        || is_picture(painter, node)
        || super::canvas::is_drawn(painter, &node.id)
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
pub(in crate::shared) fn own_effect(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
) -> Option<&'static str> {
    let values = own(painter, node)?;
    if effects::bounded_group(values) {
        return Some("opacityCompositing");
    }
    if mask_border(values).is_some() {
        return Some("maskBorder");
    }
    if reflection(values).is_some() {
        return Some("reflection");
    }
    if node.edge_fade.is_some() {
        return Some("scrollEdgeEffect");
    }
    if Ramp::of(values).is_ok_and(|ramp| ramp.is_some_and(|ramp| !ramp.backdrop)) {
        return Some("blurRamp");
    }
    if Grain::of(values).shows(&effects::steps(values, painter.env).unwrap_or_default()) {
        return Some("grainTexture");
    }
    let shaped = || {
        // Most boxes have no shape, and scaling all values of a box takes time.
        let needed =
            box_shape::applies(values) && painter.shape_needs_group(node, &painter.values(node));
        needed.then_some(box_shape::PROPERTY)
    };
    if effects::background_only(values, has_content(painter, node)) {
        // A box that paints only its background is drawn by `effects::paint_background`, or
        // on the GPU, which paints one layer after the other.
        let apart = faded(values) && effects::paints_layers_apart(values, painter.env);
        return shaped().or_else(|| apart.then_some("opacity"));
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
    // So is a drawing in place of all the element paints, which is one picture.
    let one = painter
        .context
        .nodes
        .get(&node.id)
        .is_some_and(crate::shared::replaced_element::replaces);
    if faded(values) && !one && (node.inline_fragments.is_empty() || inline_decorated(node, values))
    {
        return Some("opacity");
    }
    if node.edge_cutout.is_some()
        && has_content(painter, node)
        && edge_cutout::clip(node, values).is_some()
    {
        // The content is clipped by the share of each pixel inside the cutout.
        return Some("edgeCutoutEdge");
    }
    if let Some(property) = shaped() {
        return Some(property);
    }
    painter
        .context
        .clips
        .contains_key(&node.id)
        .then_some(clip_coverage::PROPERTY)
}

/// Whether the box is faded as a whole.
fn faded(values: &Values) -> bool {
    number(values, "opacity").is_some_and(|opacity| opacity < 1.0)
        && keyword(values, "opacityCompositing") != Some("per-draw")
}

/// The areas of a box's clip shapes, in the coordinates it is painted in.
pub(in crate::shared) fn clip_areas(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    clips: &[dui_core::source_model::ClipShapeClip],
) -> Vec<clip_path::Area> {
    let values = painter.values(node);
    let scale = painter.css_pixel(&node.id);
    clips
        .iter()
        .filter_map(|clip| clip_path::area(clip, node, &values, painter.env, scale))
        .collect()
}

/// Whether the box mixes with, or filters, the backdrop of the group around it, so it is a
/// layer of its own inside that group.
pub(in crate::shared) fn layer(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    own(painter, node).is_some_and(|values| {
        isolation::blend_mode(values).is_some() || Behind::at(painter, node, values) != Ok(None)
    })
}

/// The effect a box is drawn as a CPU group for because of what is inside it: it is the
/// stacking context of blend modes inside it, or the backdrop root of backdrop filters.
/// The page root is drawn by [`SharedPainter::paint_page`] instead.
pub(in crate::shared) fn pending_effect(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
) -> Option<&'static str> {
    own(painter, node)?;
    if painter.canvas.is_some_and(|(root, _)| root == node.id) {
        return None;
    }
    let (blend, backdrop) = isolation::inside(painter, node);
    if backdrop && isolation::backdrop_root(painter, node) {
        return Some("backdropBlur");
    }
    if blend && isolation::isolates(painter, node) {
        return isolation::Pending::of(painter, node).property();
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
pub(super) fn layered(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    own_effect(painter, node).is_some()
        // A background-only box normally masks its own paint. Inside a CPU group
        // that paint goes straight into the enclosing raster unless we isolate it.
        || own(painter, node).is_some_and(|values| !effects::layers(values, "maskLayers").is_empty())
        || layer(painter, node)
        || isolation::inside(painter, node).0 && isolation::isolates(painter, node)
}

/// `area` grown by the box's filter, then by its reflection.
pub(super) fn reach(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    values: &Values,
    area: Rect,
) -> Rect {
    let area = effects::filter_reach(area, frame(node), values, painter.env, painter.scale);
    let area = match Ramp::of(values) {
        Ok(Some(ramp)) if !ramp.backdrop => {
            area.dilate(px(2.0 * ramp.deviation() * painter.css_pixel(&node.id)))
        }
        Ok(_) | Err(()) => area,
    };
    match reflection(values)
        .and_then(|value| mirror(value, frame(node), painter.env, painter.scale))
    {
        Some(axis) => area.union(&mirrored(area, axis)),
        None => area,
    }
}

/// The border widths of a laid-out box, top, right, bottom, left, divided by `scale`.
pub(super) fn border_widths(node: &BoxNode, scale: f32) -> [f32; 4] {
    [
        node.border.top,
        node.border.right,
        node.border.bottom,
        node.border.left,
    ]
    .map(|width| width as f32 / scale)
}

/// `rect` with every coordinate times `factor`.
pub(super) fn times(rect: Rect, factor: f32) -> Rect {
    Bounds {
        origin: point(rect.origin.x * factor, rect.origin.y * factor),
        size: size(rect.size.width * factor, rect.size.height * factor),
    }
}

pub(super) fn px_value(values: &Values, name: &str) -> f32 {
    match values.get(name) {
        Some(RValue::Length(crate::LengthValue::Px(value))) => *value,
        _ => 0.0,
    }
}

/// The painted box and the clips of a step: those of its decoration and image for content.
pub(super) fn head<'s, 'a>(step: &'s Step<'a>) -> (&'s Painted<'a>, &'s Chain<'a>) {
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
pub(super) fn same(a: &Chain<'_>, b: &Chain<'_>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, Some(_)) | (Some(_), None) => false,
    }
}

/// `area` cut to the clips of `chain`.
pub(super) fn clipped(painter: &SharedPainter<'_>, chain: &Chain<'_>, mut area: Rect) -> Rect {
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
pub(super) fn line_area(container: &BoxNode, fragment: &dui_layout::TextLineFragment) -> Rect {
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
    for shadow in box_shadow::layers(&values, painter.css_pixel(&node.id), 1.0) {
        if shadow.inset {
            continue;
        }
        let reach = shadow.blur_radius * 1.5 + shadow.spread_radius.max(px(0.0));
        area = area.union(&(frame(node) + shadow.offset).dilate(reach));
    }
    let raised = light_shadow::Outline::Rounded(frame(node), EllipticalRadii::default());
    if let Some(reach) = light_shadow::reach(&values, &raised, painter.scene(&node.id, 1.0)) {
        area = area.union(&reach);
    }
    if let Some(glass) = painter.glass_area(node) {
        area = area.union(&glass);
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

/// `area` with what the inline boxes painted with the text of `parent` reach.
fn inline_area(painter: &SharedPainter<'_>, parent: &BoxNode, area: Rect) -> Rect {
    painter.inline_boxes(parent).fold(area, |area, child| {
        inline_area(painter, child, area.union(&decoration_area(painter, child)))
    })
}

/// The area one step paints into, before its clips.
pub(super) fn step_area(painter: &SharedPainter<'_>, step: &Step<'_>) -> Rect {
    match step {
        Step::Decoration(of, _) | Step::Outline(of, _) | Step::Foreground(of, _) => {
            decoration_area(painter, of.node)
        }
        Step::TableLines(of, _) => frame(of.node),
        Step::Content(of, _, _) => of
            .node
            .text_lines
            .iter()
            .map(|fragment| line_area(of.node, fragment))
            .fold(
                inline_area(painter, of.node, frame(of.node)),
                |area, line| area.union(&line),
            ),
        Step::Raised(of, container, _) => container
            .text_lines
            .iter()
            .filter(|fragment| {
                painter
                    .raised_box(container, fragment.node_id.as_deref())
                    .is_some_and(|id| id == of.node.id)
            })
            .map(|fragment| line_area(container, fragment))
            .fold(
                inline_area(painter, of.node, decoration_area(painter, of.node)),
                |area, line| area.union(&line),
            ),
        Step::Group(of, _, steps) => {
            let area = group_area(painter, of.node, steps);
            let Some(transform) = &of.node.transform else {
                return area;
            };
            match crate::transform::similar(of.node, transform, painter.scale) {
                // Every box of the subtree moves to `(x, y) + k · p`.
                Some((k, x, y)) => Bounds {
                    origin: point(
                        px((x + k * f64::from(f32::from(area.origin.x))) as f32),
                        px((y + k * f64::from(f32::from(area.origin.y))) as f32),
                    ),
                    size: size(area.size.width * k as f32, area.size.height * k as f32),
                },
                None => crate::transform::flat_plane(of.node, transform, painter.scale)
                    .map_or(area, |plane| turned::bounds(&plane, area)),
            }
        }
    }
}

/// The area the group of `node` paints into with its own effects, in its own coordinates.
pub(super) fn group_area(painter: &SharedPainter<'_>, node: &BoxNode, steps: &[Step<'_>]) -> Rect {
    let area = extent(painter, node, steps);
    match own(painter, node).map(|_| painter.values(node)) {
        Some(values) => reach(painter, node, &values, area),
        None => area,
    }
}

/// The area the steps of the group of `node` paint into, before its own effects: what
/// each visible step paints, cut to its clips.
pub(super) fn extent(painter: &SharedPainter<'_>, node: &BoxNode, steps: &[Step<'_>]) -> Rect {
    // This is the source extent before filters and transforms. A content
    // clip alone would still let the decoration and shadows escape.
    if own(painter, node).is_some_and(effects::bounded_group) {
        return frame(node);
    }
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
pub(super) fn box_extent(painter: &SharedPainter<'_>, node: &BoxNode) -> Rect {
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
