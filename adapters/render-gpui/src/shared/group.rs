//! Effect groups drawn on the CPU.
//!
//! Opacity, a filter and a mask apply to an element and its descendants as one group
//! (CSS Color 4 §3.2, Filter Effects 1 §5, CSS Masking 1 §7). When the whole subtree is
//! paint the CPU raster draws (box shadows, backgrounds, solid borders and outlines, glyph
//! coverage, images and SVG, overflow clips), it is drawn into one bounded raster at
//! dui-layout geometry, and the effects apply to that raster: overlapping children under
//! group opacity show the group, not each other. Anything else keeps the GPU path, which
//! draws every piece, and the element is reported unsupported with the reason.
//!
//! The order inside a box is the order of `paint_unfiltered_box`: outer shadows,
//! background, inset shadows, border, image, text, children by `z-index`, outline.
use super::{
    BoxNode, EllipticalRadii, Rect, SharedPainter, Values, border_sides, box_shadow, color_value,
    edges, elliptical_radii, empty_paint_leaf, fitted_rect, frame, inset, is_control_tag, keyword,
    line_glyphs, number, outline, overflow_clip, select_is_closed, styled_runs, tracked_layout,
};
use crate::raster::{self, Pixel, Raster};
use crate::{RValue, effects};
use gpui::{App, Bounds, Pixels, Point, SharedString, Window, point, px, size};
use serde_json::Value;
use std::hash::{Hash, Hasher};

/// The deepest nesting of groups inside one group.
const MAX_DEPTH: usize = 12;

const TOO_LARGE: &str = "the effect group is too large for the CPU raster";
const UNDRAWN: &str = "the effect group could not be drawn on the CPU raster";

/// Why the subtree of `node` cannot be drawn by the CPU group raster, if it cannot.
pub(super) fn refusal(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    check(painter, node, true, 0)
}

/// The effect a group is drawn for, as the model property it is reported under.
pub(super) fn effect(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<&'static str> {
    let values = painter.context.styles.get(&node.id)?;
    let tag = painter
        .context
        .nodes
        .get(&node.id)
        .and_then(|entry| entry.get("tag"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let content = !node.children.is_empty()
        || !node.text_lines.is_empty()
        || !node.inline_ellipses.is_empty()
        || matches!(tag, "svg" | "img");
    if effects::background_only(values, content) {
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
    if number(values, "opacity").is_some_and(|opacity| opacity < 1.0) {
        return Some("opacity");
    }
    None
}

/// Whether the box needs a group of its own inside another group.
fn grouped(values: &Values, env: &crate::RenderEnv) -> bool {
    number(values, "opacity").is_some_and(|opacity| opacity < 1.0)
        || !effects::layers(values, "maskLayers").is_empty()
        || effects::steps(values, env).is_some_and(|steps| !steps.is_empty())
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

fn check(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    root: bool,
    depth: usize,
) -> Option<&'static str> {
    if depth > MAX_DEPTH {
        return Some("effect groups are nested too deeply for the CPU raster");
    }
    if empty_paint_leaf(node) {
        return None;
    }
    if node.kind == "placeholder" {
        return Some("placeholders are not drawn by the CPU group raster");
    }
    let context = painter.context;
    let empty = Values::new();
    let values = context.styles.get(&node.id).unwrap_or(&empty);
    let model_node = context.nodes.get(&node.id);
    let tag = model_node
        .and_then(|entry| entry.get("tag"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if is_control_tag(tag) || matches!(tag, "video" | "canvas" | "iframe" | "object" | "embed") {
        return Some("form controls and embedded content are not drawn by the CPU group raster");
    }
    if !root && context.clips.contains_key(&node.id) {
        return Some("clip paths inside an effect group are not drawn on the CPU");
    }
    if [
        "transform",
        "transforms",
        "translate",
        "rotate",
        "scale",
        "backdropBlur",
    ]
    .iter()
    .any(|name| values.contains_key(*name))
    {
        return Some("transforms and backdrop filters inside an effect group are not drawn");
    }
    if keyword(values, "blendMode").is_some_and(|mode| mode != "normal") {
        return Some("blend modes inside an effect group are not drawn on the CPU");
    }
    if matches!(keyword(values, "visibility"), Some("hidden" | "collapse")) {
        return Some("hidden boxes inside an effect group are not drawn on the CPU");
    }
    if matches!(values.get("borderImage"), Some(RValue::NineSlice(_))) {
        return Some("border images inside an effect group are not drawn on the CPU");
    }
    if values.contains_key("boxShadow") && !box_shadow::paints(values) {
        return Some("a box shadow inside an effect group cannot be read");
    }
    if keyword(values, "outlineStyle").is_some_and(|style| style != "none" && style != "solid") {
        return Some("patterned outlines inside an effect group are not drawn on the CPU");
    }
    if let Some(reason) = text_refusal(values) {
        return Some(reason);
    }
    let sides = border_sides(values, edges(node.border));
    let drawn: Vec<_> = sides.iter().filter(|side| side.width > px(0.0)).collect();
    if drawn.iter().any(|side| side.style != "solid")
        || drawn.windows(2).any(|pair| pair[0].color != pair[1].color)
    {
        return Some("patterned or multicoloured borders inside an effect group are not drawn");
    }
    if !node.inline_fragments.is_empty()
        && (color_value(values, "backgroundColor").is_some()
            || !effects::layers(values, "fillLayers").is_empty()
            || !drawn.is_empty()
            || values.contains_key("boxShadow"))
    {
        return Some("inline box decorations inside an effect group are not drawn on the CPU");
    }
    if !node.inline_ellipses.is_empty() {
        return Some("text overflow ellipses inside an effect group are not drawn on the CPU");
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
    for fragment in &node.text_lines {
        if fragment.list_marker {
            return Some("list markers inside an effect group are not drawn on the CPU");
        }
        let owner_id = fragment.node_id.as_deref().unwrap_or(&node.id);
        if context.decorations.contains_key(owner_id)
            || context.inline_effects.contains_key(owner_id)
        {
            return Some("decorated or inline-filtered text inside an effect group is not drawn");
        }
        if let Some(reason) = context.styles.get(owner_id).and_then(text_refusal) {
            return Some(reason);
        }
    }
    if tag == "svg" || model_node.is_some_and(select_is_closed) {
        return None;
    }
    let nested = usize::from(!root && grouped(values, painter.env));
    node.children
        .iter()
        .find_map(|child| check(painter, child, false, depth + nested))
}

/// The area the subtree paints into, before the root's own filter.
fn extent(painter: &SharedPainter<'_>, node: &BoxNode, root: bool) -> Rect {
    let empty = Values::new();
    let values = painter.context.styles.get(&node.id).unwrap_or(&empty);
    let values = painter.scaled(values);
    let mut area = frame(node);
    if let Some(list) = keyword(&values, "boxShadow") {
        for shadow in crate::parse_box_shadow(list, painter.scale, 1.0).0 {
            if shadow.inset {
                continue;
            }
            let reach = shadow.blur_radius * 1.5 + shadow.spread_radius.max(px(0.0));
            area = area.union(&(frame(node) + shadow.offset).dilate(reach));
        }
    }
    if let Some((outer, _, _)) = outline(&values, frame(node), EllipticalRadii::default()) {
        area = area.union(&outer);
    }
    for fragment in &node.text_lines {
        // Glyph ink may reach past the line box by about a font size.
        let line = Bounds {
            origin: point(
                px((node.x + fragment.x) as f32),
                px((node.y + fragment.y) as f32),
            ),
            size: size(px(fragment.width as f32), px(fragment.height as f32)),
        };
        area = area.union(&line.dilate(px(fragment.style.font.size.max(0.0) as f32)));
    }
    for child in &node.children {
        area = area.union(&extent(painter, child, false));
    }
    if !root {
        area = effects::filter_reach(area, &values, painter.env, painter.scale);
    }
    area
}

/// Writes everything the drawn raster depends on, relative to `offset`.
fn describe(painter: &SharedPainter<'_>, node: &BoxNode, offset: Point<Pixels>, out: &mut String) {
    use std::fmt::Write as _;
    let (dx, dy) = (
        f64::from(f32::from(offset.x)),
        f64::from(f32::from(offset.y)),
    );
    let _ = write!(
        out,
        "[{}|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}",
        node.id,
        node.kind,
        node.x - dx,
        node.y - dy,
        node.width,
        node.height,
        node.border,
        node.padding,
        painter.context.styles.get(&node.id),
        painter.context.opacities.get(&node.id),
        node.inline_fragments,
    );
    if let Some(entry) = painter.context.nodes.get(&node.id)
        && matches!(
            entry.get("tag").and_then(Value::as_str),
            Some("svg" | "img")
        )
    {
        let _ = write!(out, "|{entry}");
    }
    for fragment in &node.text_lines {
        let owner = fragment.node_id.as_deref().unwrap_or(&node.id);
        let _ = write!(
            out,
            "|{fragment:?}{:?}{:?}",
            painter.context.styles.get(owner),
            painter.context.opacities.get(owner)
        );
    }
    for child in &node.children {
        describe(painter, child, offset, out);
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

/// Fills the part of `outer` rounded by `radii` that is outside `inner` rounded by
/// `inner_radii`, through `paint`.
fn fill_ring(
    raster: &mut Raster,
    (outer, radii): (Rect, EllipticalRadii),
    inner: Option<(Rect, EllipticalRadii)>,
    mut paint: impl FnMut(&mut Pixel),
) {
    for row in 0..raster.height {
        let device_row = raster.top + row;
        let (start, end) = super::clip_row(outer, radii, device_row, raster.scale);
        let (hole_start, hole_end) = inner.map_or((0, 0), |(inner, inner_radii)| {
            super::clip_row(inner, inner_radii, device_row, raster.scale)
        });
        for device_column in start.max(raster.left)..end.min(raster.left + raster.width) {
            if device_column >= hole_start && device_column < hole_end {
                continue;
            }
            let index = (row * raster.width + device_column - raster.left) as usize;
            paint(&mut raster.pixels[index]);
        }
    }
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
}

impl Glyphs for WindowGlyphs<'_> {
    fn coverage(
        &mut self,
        fragment: &dui_layout::TextLineFragment,
        text: &str,
        scale: f32,
    ) -> Option<(image::GrayImage, i32, i32, f32)> {
        let runs = styled_runs(self.window.text_system(), text, &fragment.style);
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

struct Drawer<'p, 'a> {
    painter: &'p SharedPainter<'a>,
    /// Added to layout geometry to reach the raster's coordinates.
    shift: Point<Pixels>,
}

impl Drawer<'_, '_> {
    fn at(&self, rect: Rect) -> Rect {
        rect + self.shift
    }

    fn values(&self, node: &BoxNode) -> Values {
        self.painter
            .context
            .styles
            .get(&node.id)
            .map(|values| self.painter.scaled(values).into_owned())
            .unwrap_or_default()
    }

    /// The opacity of `id` relative to the group whose cumulative opacity is `base`.
    fn alpha(&self, id: &str, base: f32) -> f32 {
        let own = self
            .painter
            .context
            .opacities
            .get(id)
            .copied()
            .unwrap_or(base);
        if base <= 0.0 {
            0.0
        } else {
            (own / base).clamp(0.0, 1.0)
        }
    }

    /// Draws `node` and its subtree as a group: its content, then its filter, mask and
    /// own opacity, composited over `out`. The root's opacity is applied by the caller.
    fn group(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        root: bool,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let values = self.values(node);
        let base = self
            .painter
            .context
            .opacities
            .get(&node.id)
            .copied()
            .unwrap_or(1.0);
        if base <= 0.0 && !root {
            return Some(());
        }
        let area = self.at(extent(self.painter, node, true));
        let Some(mut layer) = sub_raster(out, area) else {
            return Some(());
        };
        self.contents(&mut layer, node, &values, base, glyphs)?;
        let steps = effects::steps(&values, self.painter.env)?;
        let current = color_value(&values, "color").unwrap_or(0x000000ff);
        // Filter lengths are in model pixels; the raster has `scale` pixels per model pixel.
        let mut filtered = match sub_raster(
            out,
            effects::filter_reach(area, &values, self.painter.env, self.painter.scale),
        ) {
            Some(mut wide) => {
                over_into(&mut wide, &layer, 1.0);
                wide
            }
            None => layer,
        };
        let filter_scale = self.painter.scale * filtered.scale;
        crate::effect_group::apply(&mut filtered, &steps, filter_scale, current);
        if !effects::layers(&values, "maskLayers").is_empty() {
            let coverage =
                effects::mask(&filtered, self.at(frame(node)), &values, self.painter.env)?;
            for (pixel, coverage) in filtered.pixels.iter_mut().zip(coverage) {
                *pixel = pixel.map(|value| value * coverage);
            }
        }
        let own = if root {
            1.0
        } else {
            number(&values, "opacity").map_or(1.0, |value| value.clamp(0.0, 1.0) as f32)
        };
        over_into(out, &filtered, own);
        Some(())
    }

    /// Draws a box that is not a group of its own: its paint, then its content.
    fn node(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        if empty_paint_leaf(node) {
            return Some(());
        }
        let values = self.values(node);
        if grouped(&values, self.painter.env) {
            return self.group(out, node, false, glyphs);
        }
        self.contents(out, node, &values, base, glyphs)
    }

    fn contents(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        values: &Values,
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let alpha = self.alpha(&node.id, base);
        let rect = self.at(frame(node));
        let radii = elliptical_radii(values, rect);
        let element = node.kind != "text";
        let inline_box = !node.inline_fragments.is_empty();
        let model_node = self.painter.context.nodes.get(&node.id);
        let tag = model_node
            .and_then(|entry| entry.get("tag"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let shadows = keyword(values, "boxShadow")
            .filter(|_| element && !inline_box)
            .map(|list| crate::parse_box_shadow(list, self.painter.scale, 1.0).0)
            .unwrap_or_default();
        if element && !inline_box {
            for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
                self.outer_shadow(out, rect, radii, shadow, alpha);
            }
            if let Some(mut background) = sub_raster(out, rect) {
                effects::background(&mut background, rect, values, self.painter.env)?;
                over_into(out, &background, alpha);
            }
            let (padding, padding_radii) = inset(rect, radii, edges(node.border));
            for shadow in shadows.iter().filter(|shadow| shadow.inset) {
                self.inset_shadow(out, (padding, padding_radii), shadow, alpha);
            }
            let sides = border_sides(values, edges(node.border));
            if let Some(side) = sides.iter().find(|side| side.width > px(0.0)) {
                let ink = raster::color_pixel(side.color).map(|value| value * alpha);
                fill_ring(
                    out,
                    (rect, radii),
                    Some((padding, padding_radii)),
                    |pixel| raster::over(pixel, ink),
                );
            }
        }
        if matches!(tag, "svg" | "img")
            && let Some(entry) = model_node
        {
            self.image(out, node, entry, values, alpha)?;
        }
        if keyword(values, "contentVisibility") != Some("hidden") {
            let draw = |out: &mut Raster, glyphs: &mut dyn Glyphs| -> Option<()> {
                for fragment in &node.text_lines {
                    self.fragment(out, node, fragment, base, glyphs)?;
                }
                if tag == "svg" || model_node.is_some_and(select_is_closed) {
                    return Some(());
                }
                let mut children: Vec<_> = node.children.iter().collect();
                children.sort_by_key(|child| {
                    self.painter
                        .context
                        .styles
                        .get(&child.id)
                        .and_then(|v| number(v, "zIndex"))
                        .unwrap_or(0.) as i64
                });
                for child in children {
                    self.node(out, child, base, glyphs)?;
                }
                Some(())
            };
            let clip = overflow_clip(node, values, out.bounds() - self.shift)
                .filter(|_| element)
                .map(|(area, radii)| (self.at(area), radii));
            match clip {
                Some((area, clip_radii)) => {
                    if let Some(mut inside) = sub_raster(out, area) {
                        draw(&mut inside, glyphs)?;
                        // Keep only the pixels inside the rounded clip.
                        let mut clipped = inside.empty_like();
                        clip_into(&mut clipped, &inside, area, clip_radii);
                        over_into(out, &clipped, 1.0);
                    }
                }
                None => draw(out, glyphs)?,
            }
        }
        if element
            && !inline_box
            && let Some((outer, outer_radii, stroke)) = outline(values, rect, radii)
        {
            let inner = inset(outer, outer_radii, gpui::Edges::all(stroke.width));
            let ink = raster::color_pixel(stroke.color).map(|value| value * alpha);
            fill_ring(out, (outer, outer_radii), Some(inner), |pixel| {
                raster::over(pixel, ink)
            });
        }
        Some(())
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
        let shape_radii = box_shadow::spread_radii(radii, shadow.spread_radius.into(), shape);
        // CSS Backgrounds 3 §7.1: the blur is a Gaussian with half the blur radius as its
        // standard deviation.
        let deviation = f32::from(shadow.blur_radius) / 2.0;
        let Some(mut layer) = sub_raster(out, shape.dilate(px(deviation * 3.0 + 1.0))) else {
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
        let Some(mut layer) = sub_raster(out, padding.dilate(px(deviation * 3.0 + 1.0))) else {
            return;
        };
        let ink = raster::premultiply(shadow_color(shadow)).map(|value| value * alpha);
        layer.pixels.fill(ink);
        let hole = (padding + shadow.offset).dilate(-shadow.spread_radius);
        if !hole.is_empty() {
            let hole_radii =
                box_shadow::spread_radii(radii, -f32::from(shadow.spread_radius), hole);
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

    fn image(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        entry: &Value,
        values: &Values,
        alpha: f32,
    ) -> Option<()> {
        let rect = self.at(frame(node));
        let (padding, radii) = inset(rect, elliptical_radii(values, rect), edges(node.border));
        let (area, radii) = inset(padding, radii, edges(node.padding));
        if area.is_empty() {
            return Some(());
        }
        let context = self.painter.context;
        let env = self.painter.env;
        let (image, draw) = if entry.get("tag").and_then(Value::as_str) == Some("svg") {
            let image = context.svg(
                entry,
                env,
                area.size.width.into(),
                color_value(values, "color"),
                1.0,
            )?;
            (image, area)
        } else {
            let image = context.image(entry, env, 1.0)?;
            let pixels = image.size(0);
            let draw = fitted_rect(
                area,
                (pixels.width.0 as f32, pixels.height.0 as f32),
                values,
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
        let alpha = self.alpha(owner_id, base);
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

fn shadow_color(shadow: &gpui::BoxShadow) -> Pixel {
    let rgba = shadow.color.to_rgb();
    [rgba.r, rgba.g, rgba.b, rgba.a]
}

impl SharedPainter<'_> {
    /// Draws `node` as one CPU group when its opacity, filter or mask applies to content.
    /// Returns `false` when the normal path should paint it.
    pub(super) fn paint_group(&self, node: &BoxNode, window: &mut Window, cx: &App) -> bool {
        let Some(property) = effect(self, node) else {
            return false;
        };
        if let Some(reason) = refusal(self, node) {
            raster::report(property, reason);
            return false;
        }
        let opacity = self.context.opacities.get(&node.id).copied().unwrap_or(1.0);
        if opacity <= 0.0 {
            return true;
        }
        let empty = Values::new();
        let values = self.context.styles.get(&node.id).unwrap_or(&empty);
        let area = effects::filter_reach(extent(self, node, true), values, self.env, self.scale);
        let device = window.scale_factor();
        let Some(scale) = raster::fitting_scale(area, device) else {
            raster::report(property, TOO_LARGE);
            return false;
        };
        if property == "opacity" && scale < device {
            // A coarser group would blur crisp content; the GPU path keeps it sharp.
            raster::report(property, TOO_LARGE);
            return false;
        }
        let (local, offset) = raster::local(area, scale);
        let mut description = String::new();
        describe(self, node, offset, &mut description);
        let mut hasher = std::hash::DefaultHasher::new();
        description.hash(&mut hasher);
        let key = format!(
            "group:{:016x}:{}@{scale}/{}x{}/{}/{}",
            hasher.finish(),
            description.len(),
            self.env.width,
            self.env.height,
            self.env.root_font_size,
            self.scale,
        );
        let painted = raster::paint_cached_with(key, offset, window, |window| {
            let mut out = Raster::new(local, scale)?;
            let drawer = Drawer {
                painter: self,
                shift: -offset,
            };
            drawer.group(&mut out, node, true, &mut WindowGlyphs { window, cx })?;
            for pixel in &mut out.pixels {
                *pixel = pixel.map(|value| value * opacity);
            }
            Some(out)
        });
        if painted.is_none() {
            raster::report(property, UNDRAWN);
            return false;
        }
        true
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

    fn model_node(specs: &[Spec<'_>], id: &str) -> Value {
        let (_, _, _, styles) = specs.iter().find(|spec| spec.0 == id).expect("spec");
        let style: Vec<Value> = styles
            .as_object()
            .into_iter()
            .flatten()
            .map(|(property, value)| json!({"property": property, "value": value}))
            .collect();
        let children: Vec<Value> = specs
            .iter()
            .filter(|spec| spec.1 == Some(id))
            .map(|spec| model_node(specs, spec.0))
            .collect();
        json!({"kind":"element","id":id,"tag":"div","style":style,"children":children})
    }

    fn layout_node(specs: &[Spec<'_>], id: &str) -> Value {
        let (_, _, [x, y, width, height, border], _) =
            specs.iter().find(|spec| spec.0 == id).expect("spec");
        let children: Vec<Value> = specs
            .iter()
            .filter(|spec| spec.1 == Some(id))
            .map(|spec| layout_node(specs, spec.0))
            .collect();
        json!({"id":id,"kind":"element","x":x,"y":y,"width":width,"height":height,
            "border":{"left":border,"top":border,"right":border,"bottom":border},
            "children":children})
    }

    /// Draws the scene's first box as a CPU group over `area` at `scale`, the way
    /// `paint_group` does, without a window.
    pub(in crate::shared) fn draw(specs: &[Spec<'_>], area: Rect, scale: f32) -> Raster {
        let root = specs[0].0;
        let model = json!({"components":[{"root": model_node(specs, root)}]});
        let env = crate::RenderEnv::default();
        let context = super::super::shared_paint_context(&model, &env).expect("context");
        let node: BoxNode = serde_json::from_value(layout_node(specs, root)).expect("tree");
        let coverage = super::super::GlyphCoverage::default();
        let painter = SharedPainter {
            scale: 1.0,
            context: &context,
            env: &env,
            coverage: &coverage,
        };
        assert_eq!(refusal(&painter, &node), None);
        let mut out = Raster::new(area, scale).expect("raster");
        let drawer = Drawer {
            painter: &painter,
            shift: point(px(0.0), px(0.0)),
        };
        drawer
            .group(&mut out, &node, true, &mut Blocks)
            .expect("drawn");
        let opacity = context.opacities.get(root).copied().unwrap_or(1.0);
        for pixel in &mut out.pixels {
            *pixel = pixel.map(|value| value * opacity);
        }
        out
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
        let painter = SharedPainter {
            scale: 1.0,
            context: &context,
            env: &env,
            coverage: &coverage,
        };
        assert_eq!(effect(&painter, &node), Some("opacity"));
        assert!(refusal(&painter, &node).is_some());
        let leaf: BoxNode = serde_json::from_value(json!({"id":"i","kind":"element",
            "x":0.0,"y":0.0,"width":5.0,"height":5.0,"children":[]}))
        .expect("leaf");
        assert_eq!(effect(&painter, &leaf), None);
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
            let out = draw(&specs, area(width, height), 2.0);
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
            |pixel| *pixel = [1.0; 4],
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
