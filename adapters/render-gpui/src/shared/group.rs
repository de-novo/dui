//! Effect groups drawn on the CPU.
//!
//! Opacity, a filter, a mask, a mask border and a reflection apply to an element and its
//! descendants as one group (CSS Color 4 §3.2, Filter Effects 1 §5, CSS Masking 1 §7). A
//! blend mode mixes a group with the backdrop of the stacking context around it, and a
//! backdrop filter reads what is painted behind the box (Compositing and Blending 1 §3,
//! Filter Effects 2 §3). When every step of the group is paint the CPU raster draws (box
//! shadows, backgrounds, solid borders and outlines, glyph coverage, images and SVG,
//! overflow clips and nested groups, turned ones too), the group is drawn into one bounded
//! raster at dui-layout geometry, and the effects apply to that raster: overlapping children under group opacity show the group, not each other.
//! Anything else keeps the GPU path, which draws every piece, and the element is reported
//! unsupported with the reason.
//!
//! The group draws the steps [`crate::paint_order`] gives (CSS 2.2 Appendix E), each under
//! its own clips, the same steps the GPU path paints; it has no order of its own.
use super::{
    box_shape, clip_coverage,
    clips::overflow_clip,
    control_lines::SetText,
    controls::is_field_tag,
    drawing, edge_cutout, glyph_ink,
    images::Image,
    painter::SharedPainter,
    projected_layer,
    style_values::{Rect, Values, frame, keyword},
    text_runs::apply_tracking,
};
use crate::{
    paint_order::{Chain, Painted, Step},
    raster::{self, Raster},
    text_shadow::{LineInk, line_ink},
    transform::Upright,
    turns,
};
use dui_layout::BoxNode;
use gpui::{App, Pixels, Point, Window, point, px};
use std::hash::{Hash, Hasher};

mod behind;
mod blending;
mod box_paint;
mod canvas;
pub(crate) mod cover;
mod description;
mod filter_passes;
mod glass;
mod glass_color;
mod glass_shapes;
mod isolation;
mod masks;
mod material;
mod phone_material;
mod plan;
mod raised_shadow;
mod ramp;
mod refusals;
mod round_clip;
mod shaped_box;
mod subtree;
mod turned;
mod vibrancy;
use behind::Behind;
use blending::{blend_into, clip_into, over_into, sub_raster, work};
pub(super) use box_paint::fill_ring;
use description::{describe, key_rect};
pub(super) use glass::is_drawn as draws_glass;
use masks::reflection;
pub(crate) use material::is_drawn as draws_material;
use plan::effect;
pub(super) use plan::{Memo, clip_areas, layer, own_effect, pending_effect};
use plan::{
    border_widths, box_extent, clipped, extent, head, layered, own, reach, same, step_area, times,
};
pub(super) use ramp::support as ramp_support;
use ramp::{Grain, Ramp};
use refusals::{check, refusal};
pub(super) use vibrancy::support as vibrancy_support;

const TOO_LARGE: &str = "the effect group is too large for the CPU raster";
const COARSE: &str = "the effect group is drawn below the device resolution to fit the CPU raster";
const UNDRAWN: &str = "the effect group could not be drawn on the CPU raster";

/// The ink of a text fragment at a raster scale, its line starting `start` device pixels
/// inside a pixel, and the line's ascent in pixels. `None` when the line cannot be shaped.
pub(super) trait Glyphs {
    fn line(
        &mut self,
        fragment: &dui_layout::TextLineFragment,
        text: &str,
        at: (f32, f32),
    ) -> Option<(LineInk, f32)>;

    /// The text of a form control, set in its box.
    fn field(&self, painter: &SharedPainter<'_>, node: &BoxNode) -> Option<SetText>;

    /// The picture of a canvas element and where it goes in the content box `area`.
    fn canvas(
        &self,
        painter: &SharedPainter<'_>,
        node: &BoxNode,
        area: Rect,
    ) -> Option<(Image, Rect)>;
}

/// Glyphs shaped by the window's text system, as `paint_fragment` shapes them.
struct WindowGlyphs<'w> {
    window: &'w Window,
    cx: &'w App,
    /// The model comes from web sources, which picks the font families as text does.
    web: bool,
    /// The painted size of a pixel of the layout.
    zoom: f32,
}

impl Glyphs for WindowGlyphs<'_> {
    fn line(
        &mut self,
        fragment: &dui_layout::TextLineFragment,
        text: &str,
        (scale, start): (f32, f32),
    ) -> Option<(LineInk, f32)> {
        let (runs, mut line, _) = super::system_ui::shape(
            self.window.text_system(),
            text,
            (&fragment.style, self.zoom),
            self.web,
            None,
        );
        super::vertical_forms::apply(&mut line, (text, &runs), &fragment.style);
        super::formula_text::apply(&mut line, fragment);
        apply_tracking(&mut line, text, &fragment.style.font);
        if glyph_ink::may_change_form(
            (&line, &runs),
            &fragment.style,
            scale,
            (self.window, self.cx),
        ) {
            // Glyphs in another form than their font's are not in its coverage.
            return None;
        }
        let ink = line_ink(&line, scale, start, self.cx)?;
        Some((ink, f32::from(line.ascent)))
    }

    fn field(&self, painter: &SharedPainter<'_>, node: &BoxNode) -> Option<SetText> {
        painter.field_text(node, self.window)
    }

    fn canvas(
        &self,
        painter: &SharedPainter<'_>,
        node: &BoxNode,
        area: Rect,
    ) -> Option<(Image, Rect)> {
        let entry = painter.context.nodes.get(&node.id)?;
        drawing::image(
            painter,
            (node, entry, drawing::Part::Whole),
            &painter.values(node),
            (area, 1.0),
            (self.window, self.cx),
        )
    }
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
    /// The raster is finer than the screen and is resampled through a turn, which Chrome fills
    /// the outlines of glyphs for: their ink is their bare coverage.
    resampled: bool,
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
        let shown: Vec<&Step<'_>> = steps
            .iter()
            .filter(|step| head(step).0.opacity > 0.0 && !self.culled(out, step))
            .collect();
        for run in shown.chunk_by(|a, b| same(head(a).1, head(b).1)) {
            self.within(out, head(run[0]).1, &None, &mut |out: &mut Raster| {
                for step in run {
                    self.step(out, step, base, glyphs)?;
                }
                Some(())
            })?;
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
            match edge_cutout::clip(node, &values) {
                Some(cut) => clip_coverage::mix_into(out, &inside, &cut, -self.shift),
                None => clip_into(out, &inside, area, radii),
            }
            Some(())
        })
    }

    /// The layout area whose paint can reach the pixels of `out`. An edge is rounded to whole
    /// device pixels, so it may reach into the next one.
    fn shown(&self, out: &Raster) -> Rect {
        (out.bounds() - self.shift).dilate(px(1.0 / out.scale))
    }

    /// Whether nothing of a step reaches the pixels of `out`, or the area to draw.
    fn culled(&self, out: &Raster, step: &Step<'_>) -> bool {
        let area = clipped(self.painter, head(step).1, step_area(self.painter, step));
        !area.intersects(&self.shown(out)) || self.cull.is_some_and(|cull| !area.intersects(&cull))
    }

    fn step(
        &self,
        out: &mut Raster,
        step: &Step<'_>,
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let of = head(step).0;
        let alpha = self.alpha(of.opacity, base);
        match step {
            Step::Decoration(of, _) => {
                if self.painter.decorates(of) {
                    self.decoration(out, of.node, alpha)?;
                }
            }
            // Refused by `check`.
            Step::TableLines(..) => {}
            // Of a foreground, `check` lets only light through.
            Step::Foreground(of, _) => self.painter.draw_light(out, self.shift, of.node, alpha),
            Step::Content(of, own, inside) => {
                let node = of.node;
                if plan::is_picture(self.painter, node)
                    && let Some(entry) = self.painter.context.nodes.get(&node.id)
                {
                    self.image(out, node, entry, alpha)?;
                }
                if canvas::is_drawn(self.painter, &node.id) {
                    self.canvas(out, node, alpha, glyphs)?;
                }
                if is_field_tag(self.painter.tag(node)) {
                    return self.field(out, node, alpha, glyphs);
                }
                if self.painter.has_content(node) {
                    self.within(out, inside, own, &mut |out: &mut Raster| {
                        // An inline box is drawn with the block container that holds its text.
                        if node.inline_fragments.is_empty() {
                            self.inline_boxes(out, node, (of.opacity, base))?;
                        }
                        self.lines(out, node, None, base, glyphs)
                    })?;
                }
            }
            Step::Raised(of, container, _) => {
                self.inline_box(out, of.node, alpha)?;
                self.inline_boxes(out, of.node, (of.opacity, base))?;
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
        let Some(transform) = &of.node.transform else {
            return self.untransformed(out, of, steps, base, glyphs);
        };
        // A move and an equal scale place the pixels of `out` anew in the coordinates of the
        // box, whose edges are snapped there before they move (CSS Transforms 1 §6).
        let scale = self.painter.scale;
        let Some((k, x, y)) = crate::transform::similar(of.node, transform, scale) else {
            let plane = crate::transform::flat_plane(of.node, transform, scale)?;
            return self.turned(out, (of, steps, base), &plane, glyphs);
        };
        let outer = (out.scale, out.place);
        let origin = (
            x as f32 + f32::from(self.shift.x),
            y as f32 + f32::from(self.shift.y),
        );
        let (x, y) = out.device(origin.0, origin.1);
        let zoom = out.place.zoom * k;
        out.place = raster::Place { x, y, zoom };
        out.scale *= k as f32;
        let drawer = Drawer {
            painter: self.painter,
            shift: Point::default(),
            page: None,
            cull: None,
            resampled: self.resampled,
        };
        let drawn = drawer.untransformed(out, of, steps, base, glyphs);
        (out.scale, out.place) = outer;
        drawn
    }

    /// [`Self::nested`] in the coordinates of the group itself.
    fn untransformed(
        &self,
        out: &mut Raster,
        of: &Painted<'_>,
        steps: &[Step<'_>],
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        if !layered(self.painter, of.node) && self.page != Some(of.node.id.as_str()) {
            return self.steps(out, steps, base, glyphs);
        }
        self.group(out, of, steps, Some(base), glyphs)
    }

    /// Draws the steps of `of` as a group: its content, then its filter, reflection, mask
    /// and own opacity and blend mode, composited over `out`. The root fades by all the
    /// opacity around it as well.
    fn group(
        &self,
        out: &mut Raster,
        of: &Painted<'_>,
        steps: &[Step<'_>],
        parent_alpha: Option<f32>,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let node = of.node;
        let root = parent_alpha.is_none();
        if of.opacity <= 0.0 && !root {
            return Some(());
        }
        let painter = self.painter;
        let empty = Values::new();
        let raw = own(painter, node).unwrap_or(&empty);
        let values = painter.values(node);
        // An effect (a clip, for example) may need a raster even for
        // per-draw opacity. In that case keep the fade in each paint step.
        let parent = parent_alpha.unwrap_or(1.0);
        let (base, own_opacity) = if keyword(raw, "opacityCompositing") == Some("per-draw") {
            (parent, 1.0)
        } else {
            (of.opacity, self.alpha(of.opacity, parent))
        };
        let border_box = self.at(frame(node));
        // The paint that reaches `out` once the filter and reflection have spread it.
        let needed = self.at(reach(painter, node, raw, out.bounds() - self.shift));
        let area = self.at(extent(painter, node, steps)).intersect(&needed);
        let Some(mut layer) = work(out, area) else {
            return Some(());
        };
        let mode = isolation::blend_mode(raw).filter(|_| !root);
        if self.page == Some(node.id.as_str()) && mode.is_none() {
            // The page root's group starts from the canvas, unless it blends with it.
            over_into(&mut layer, out, 1.0);
        }
        let behind = Behind::at(painter, node, raw)
            .ok()
            .flatten()
            .filter(|_| !root);
        if let Some(behind) = &behind {
            self.show_behind(&mut layer, out, node, behind);
        }
        match &node.edge_fade {
            Some(fade) => {
                self.edge_faded(&mut layer, (node, base), (fade, border_box), steps, glyphs)?
            }
            None => self.steps(&mut layer, steps, base, glyphs)?,
        }
        let mut filtered = self.filtered(out, layer, node, (raw, &values), (border_box, needed))?;
        let widths = border_widths(node, painter.scale);
        let before = filtered.bounds();
        // The reflection, with its own mask, is painted below the box; the box's mask and
        // opacity then apply to both together.
        if let Some(value) = reflection(raw) {
            filtered = self.reflected(out, filtered, value, border_box, widths)?;
        }
        self.masked(&mut filtered, raw, border_box, widths, before)?;
        if let Some(Behind::Vibrancy(vibrancy)) = behind {
            vibrancy.color(&mut filtered, out);
        }
        self.shadow_apart(out, node, own_opacity)?;
        blend_into(out, &filtered, own_opacity, mode);
        Some(())
    }

    /// The steps of a scroll container whose content fades at its edges: its own background,
    /// border and shadow stand unfaded below the content, and its foreground above it.
    fn edge_faded(
        &self,
        layer: &mut Raster,
        (node, base): (&BoxNode, f32),
        (fade, border_box): (&dui_layout::EdgeFade, Rect),
        steps: &[Step<'_>],
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let of_box = |step: &Step<'_>| head(step).0.node.id == node.id;
        let below = steps
            .iter()
            .take_while(|step| matches!(step, Step::Decoration(..)) && of_box(step))
            .count();
        let (below, inside) = steps.split_at(below);
        let above = inside
            .iter()
            .rev()
            .take_while(|step| matches!(step, Step::Foreground(..)) && of_box(step))
            .count();
        let (inside, above) = inside.split_at(inside.len() - above);
        self.steps(layer, below, base, glyphs)?;
        if let Some(mut content) = sub_raster(layer, layer.bounds()) {
            self.steps(&mut content, inside, base, glyphs)?;
            super::edge_fade::apply(&mut content, fade, border_box, self.painter.scale);
            over_into(layer, &content, 1.0);
        }
        self.steps(layer, above, base, glyphs)
    }
}

/// The raster a group is drawn on: the area it covers, moved by `-offset`, its pixels, and
/// the rectangle around the group that cuts it.
struct Sheet {
    area: Rect,
    offset: Point<Pixels>,
    scale: f32,
    place: raster::Place,
    cut: Option<Rect>,
}

/// Where the pixels of a group's raster lie in its coordinates, which start at `offset`, and
/// where the raster is painted: on the pixels of the screen when the transform around the
/// group moves it by `(x, y)` and scales it by `k`.
fn screen_place(
    upright: Option<Upright>,
    offset: Point<Pixels>,
    device: f32,
) -> (raster::Place, Point<Pixels>) {
    let Some(Upright { k, x, y, .. }) = upright else {
        return (raster::Place::default(), offset);
    };
    let device = f64::from(device);
    let origin = |at: Pixels, moved: f64| (moved + k * f64::from(f32::from(at))) * device;
    let (x, y) = (origin(offset.x, x), origin(offset.y, y));
    // Noise in a whole position must not turn into a pixel's edge.
    let whole = |at: f64| (at + 1.0 / 1024.0).floor();
    (
        raster::Place {
            x: x - whole(x),
            y: y - whole(y),
            zoom: k,
        },
        point(
            px((whole(x) / device) as f32),
            px((whole(y) / device) as f32),
        ),
    )
}

/// Whether a box inside the group is a projected layer of its own.
fn holds_projected_layer(steps: &[Step<'_>]) -> bool {
    steps.iter().any(|step| {
        matches!(step, Step::Group(of, _, inner)
            if projected_layer::applies(of.node) || holds_projected_layer(inner))
    })
}

impl SharedPainter<'_> {
    /// `values` with every pixel length at the painted scale.
    pub(super) fn scaled_values<'v>(&self, values: &'v Values) -> std::borrow::Cow<'v, Values> {
        super::style_values::at_scale(values, self.scale)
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
        turns::group(|| self.paint_as_one((of, property), steps, window, cx))
    }

    /// Reports a group that is not drawn, and that something shows then which it covers.
    fn refuse(
        &self,
        (node, property): (&BoxNode, &'static str),
        steps: &[Step<'_>],
        reason: &'static str,
    ) {
        raster::report(property, reason);
        if let Some(words) = cover::missing(self, (node, property), steps) {
            raster::report(cover::PROPERTY, words);
        }
    }

    fn paint_as_one(
        &self,
        (of, property): (&Painted<'_>, &'static str),
        steps: &[Step<'_>],
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if property == projected_layer::PROPERTY && holds_projected_layer(steps) {
            // Without an effect that needs its picture, each layer goes to the screen by itself.
            return false;
        }
        let node = of.node;
        if let Some(reason) = refusal(self, of, steps) {
            // Without the group, a shape still clips by device pixels.
            if ![clip_coverage::PROPERTY, box_shape::PROPERTY].contains(&property) {
                self.refuse((node, property), steps, reason);
            }
            return false;
        }
        self.draw_group((of, property), steps, window, cx)
    }

    /// Draws the group on the CPU and paints its picture; `false` when it cannot be drawn.
    fn draw_group(
        &self,
        (of, property): (&Painted<'_>, &'static str),
        steps: &[Step<'_>],
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let node = of.node;
        let empty = Values::new();
        let values = own(self, node).unwrap_or(&empty);
        let area = reach(self, node, values, extent(self, node, steps));
        if !area.intersects(&crate::transform::local_mask(window)) {
            return true;
        }
        let device = window.scale_factor();
        // Under a move and an equal scale the group is drawn on the pixels of the screen.
        let upright = crate::transform::upright(area).filter(|upright| upright.stretch == 1.0);
        let texels = device
            * match upright {
                Some(upright) => upright.k as f32,
                // Near the viewer a plane is stretched without bound.
                None => {
                    let finest = raster::finest_scale(area).map_or(1.0, |most| most / device);
                    projected_layer::raster_scale(node).min(finest.floor().max(1.0))
                }
            };
        let Some(scale) = raster::fitting_scale(area, texels) else {
            self.refuse((node, property), steps, TOO_LARGE);
            return false;
        };
        if scale < texels {
            if matches!(
                property,
                "opacity"
                    | "blendMode"
                    | "surfaceLightingBlend"
                    | "backdropBlur"
                    | "lensMagnification"
                    | "surfaceMaterial"
            ) {
                // A coarser group would blur crisp content; the GPU path keeps it sharp.
                self.refuse((node, property), steps, TOO_LARGE);
                return false;
            }
            raster::report(property, COARSE);
        }
        let (local, offset) = raster::local(area, scale);
        let mut description = String::new();
        describe(self, node, offset, None, &mut description);
        let upright = upright.filter(|_| scale == texels);
        let (place, at) = screen_place(upright, offset, device);
        let cut = upright
            .and_then(|upright| upright.clip)
            .map(|clip| clip - offset);
        let key = format!(
            "{}+{:.3},{:.3}*{:.5}/{:?}",
            self.group_key(&description, scale),
            place.x,
            place.y,
            place.zoom,
            cut
        );
        let viewport = (f64::from(self.env.width), f64::from(self.env.height));
        let sampling = projected_layer::sampling(node, viewport);
        let sheet = Sheet {
            area: local,
            offset,
            scale,
            place,
            cut,
        };
        let build = |window: &mut Window| {
            let mut out = self.group_sheet(&sheet, of, steps, window, cx)?;
            if upright.is_some() {
                (out.scale, out.place) = (device, raster::Place::default());
            }
            Some(out)
        };
        let on_screen = |draw: &mut dyn FnMut()| match upright {
            Some(_) => crate::transform::on_screen(draw),
            None => draw(),
        };
        let mut build = Some(build);
        let mut image = None;
        on_screen(&mut || {
            image = build
                .take()
                .and_then(|build| raster::cached_image(key.clone(), window, build));
        });
        let Some(image) = image else {
            self.refuse((node, property), steps, UNDRAWN);
            return false;
        };
        let sampling = match upright {
            Some(_) => crate::warp_raster::Sampling::Supersampled,
            None => sampling,
        };
        on_screen(&mut || {
            raster::paint_at(image.clone(), (at, sampling), window);
        });
        true
    }

    /// The group of `of` drawn on `sheet`, with its opacity, clip shapes and the cut around it.
    fn group_sheet(
        &self,
        sheet: &Sheet,
        of: &Painted<'_>,
        steps: &[Step<'_>],
        window: &mut Window,
        cx: &App,
    ) -> Option<Raster> {
        let mut out = Raster::placed(sheet.area, sheet.scale, sheet.place)?;
        let drawer = Drawer {
            painter: self,
            shift: -sheet.offset,
            page: None,
            cull: None,
            resampled: false,
        };
        let (web, zoom) = (self.context.web, self.scale);
        let glyphs = &mut WindowGlyphs {
            window,
            cx,
            web,
            zoom,
        };
        drawer.group(&mut out, of, steps, None, glyphs)?;
        if let Some(clips) = self.context.clips.get(&of.node.id) {
            let areas = clip_areas(self, of.node, clips);
            clip_coverage::apply(&mut out, &areas, sheet.offset);
        }
        let Some(cut) = sheet.cut else {
            return Some(out);
        };
        let mut inside = out.empty_like();
        clip_into(&mut inside, &out, cut, Default::default());
        Some(inside)
    }

    /// Blend modes, that of the root element too, and backdrop filters whose backdrop is the
    /// page: the root element's steps over the canvas colour. The page is painted as usual,
    /// then the page is drawn again on the CPU over the area those elements paint, where it
    /// differs.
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
        let blended = own(self, node).is_some_and(|own| isolation::blend_mode(own).is_some());
        let Some(property) = pending.property().or(blended.then_some("blendMode")) else {
            return;
        };
        if canvas & 0xff != 0xff {
            self.refuse(
                (node, property),
                steps,
                "the canvas below the page is translucent",
            );
            return;
        }
        // The area the result differs in, and the area it is drawn from: a backdrop blur
        // reads the backdrop around the box, a lens the place it looks at.
        let Some(area) = pending
            .blend
            .iter()
            .chain(&pending.lit)
            .copied()
            .chain(pending.backdrop.iter().map(|(element, _)| *element))
            // A root that blends with the canvas differs everywhere.
            .chain(blended.then_some(node))
            .map(|element| box_extent(self, element))
            .reduce(|a, b| a.union(&b))
        else {
            return;
        };
        let source = (pending.backdrop.iter())
            .map(|(element, behind)| behind.area(frame(element), self.css_pixel(&element.id)))
            .fold(area, |all, read| all.union(&read));
        if let Some(reason) = check(self, steps, 0, Some(source)) {
            self.refuse((node, property), steps, reason);
            return;
        }
        if !area.intersects(&crate::transform::local_mask(window)) {
            return;
        }
        let device = window.scale_factor();
        if raster::fitting_scale(source, device) != Some(device) {
            self.refuse((node, property), steps, TOO_LARGE);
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
                resampled: false,
            };
            drawer.steps(
                &mut page,
                steps,
                1.0,
                &mut WindowGlyphs {
                    window,
                    cx,
                    web: self.context.web,
                    zoom: self.scale,
                },
            )?;
            let mut out = Raster::new(local, device)?;
            over_into(&mut out, &page, 1.0);
            Some(out)
        });
        if painted.is_none() {
            self.refuse((node, property), steps, UNDRAWN);
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
