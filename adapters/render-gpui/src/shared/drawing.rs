//! Pictures an app draws with commands (`drawing` in the model), drawn with the code that
//! draws inline SVG: the command list becomes SVG markup that `usvg` reads and `resvg`
//! rasterizes.
//!
//! The current transform and clip of each command become a `transform` on its shape and a
//! chain of `clipPath`s on a group around it (SVG 2 §14.3.5: a clip path is in the user
//! space of the element that references it, so the group has no transform of its own).
//! `clear` masks out what was drawn before, as the HTML Standard's `clearRect` makes those
//! pixels transparent black. A command that this writer cannot draw is left out and named
//! by [`issues`]; nothing is drawn in its place.

use super::{
    draw_composite, draw_filter, draw_shadow, draw_sum,
    draw_text::{self, Letters, Words},
    image_content,
    painter::SharedPainter,
};
use crate::vector_image::Vector;
use dui_core::source_model as sm;
use dui_layout::drawing_text::TextBoxLayout;
use gpui::{App, Pixels, Window};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    f64::consts::{PI, TAU},
    fmt::Write as _,
};

/// The drawing of a model node, when it has one.
fn read(node: &Value) -> Option<sm::Drawing> {
    serde_json::from_value(node.get("drawing")?.clone()).ok()
}

/// Whether the node shows a drawing instead of its children.
pub(super) fn has_drawing(node: &Value) -> bool {
    node.get("drawing").is_some()
}

/// What the node's drawing contains that is not drawn, as (command, reason) pairs.
pub(crate) fn issues(node: &Value) -> Vec<(String, String)> {
    match node.get("drawing") {
        None => Vec::new(),
        Some(_) => match read(node) {
            Some(drawing) => {
                Markup::write(
                    &drawing,
                    (&|font| (font.families.join(", "), None), None),
                    None,
                )
                .1
            }
            None => vec![(
                "drawing".to_owned(),
                "the drawing does not match the model".to_owned(),
            )],
        },
    }
}

/// The drawing as an image and the rectangle it fills, placed in `area` like any replaced
/// content (`object-fit`, `object-position`).
pub(super) fn image(
    painter: &SharedPainter<'_>,
    node: &Value,
    values: &super::style_values::Values,
    (area, opacity): (gpui::Bounds<Pixels>, f32),
    (window, cx): (&Window, &App),
) -> Option<(super::images::Image, gpui::Bounds<Pixels>)> {
    let drawing = read(node)?;
    let natural = (drawing.width as f32, drawing.height as f32);
    let draw = super::image_paint::fitted_rect(area, natural, values, painter.env, painter.scale)?;
    let size = match drawing.source {
        // The HTML Standard: a canvas is a bitmap of `width` by `height` pixels that is
        // scaled to its box.
        sm::DrawingSource::Canvas2d => (natural.0.round() as u32, natural.1.round() as u32),
        sm::DrawingSource::ComposeDrawScope
        | sm::DrawingSource::AndroidCanvas
        | sm::DrawingSource::SwiftuiGraphicsContext
        | sm::DrawingSource::CoreGraphics
        | sm::DrawingSource::FlutterCanvas
        | sm::DrawingSource::GtkSnapshot
        | sm::DrawingSource::Win2d => {
            let device = window.scale_factor() * crate::transform::raster_stretch(draw);
            let side = |length: Pixels| crate::raster::svg_side(f32::from(length), device);
            (side(draw.size.width), side(draw.size.height))
        }
    };
    let id = node.get("id").and_then(Value::as_str)?;
    let density = draw_text::density(size.0, drawing.width);
    let upright = (draw_text::density(size.1, drawing.height) - density).abs() < 1e-3;
    let letters = Letters {
        window,
        cx,
        density,
        web: painter.context.web,
    };
    let write = || {
        let boxes = painter.context.drawing_text.get(id).unwrap_or(&NO_BOXES);
        let letters = upright.then_some(&letters);
        let (markup, _) = Markup::write(&drawing, (&font_facts, letters), Some(boxes));
        Vector::read(markup.as_bytes())
    };
    let adjust = image_content::adjust(values);
    // The glyphs in the drawing are those of its own resolution.
    let id = format!("{id}*{density:.4}");
    let image = painter
        .context
        .drawing_pixels(&id, write, size, opacity, adjust)?;
    Some((image, draw))
}

/// The families of the font as the page's text uses them, and its em box from the first
/// installed one.
fn font_facts(font: &sm::DrawFont) -> (String, Option<f64>) {
    let names = super::font_families::shared_family_names(&font.families.join(", "), true);
    let below = names.iter().find_map(|name| {
        super::text_font::em_box(&super::font_families::exact_gpui_font(
            name,
            font.weight,
            font.italic,
        ))
    });
    (names.join(", "), below.map(f64::from))
}

/// The family list a font is drawn with and the part of its em box below the baseline,
/// when the font's metrics are known.
type Fonts = dyn Fn(&sm::DrawFont) -> (String, Option<f64>);

/// The laid-out text boxes of one drawing by command index (`dui_layout::drawing_text`).
/// How an open layer is composited when it ends.
struct Look {
    opacity: f64,
    blend: sm::DrawBlend,
    filters: Vec<sm::DrawFilter>,
}

/// How a paint composites when it is not a blend SVG writes as `mix-blend-mode`.
#[derive(Clone, Copy)]
enum Composite {
    Mask(draw_composite::Operator),
    Sum(draw_sum::Sum),
}

impl Composite {
    fn of(blend: sm::DrawBlend) -> Option<Self> {
        draw_composite::Operator::of(blend)
            .map(Self::Mask)
            .or_else(|| draw_sum::Sum::of(blend).map(Self::Sum))
    }
}

type TextBoxes = BTreeMap<usize, Result<TextBoxLayout, String>>;

static NO_BOXES: TextBoxes = BTreeMap::new();

/// The SVG markup of a drawing and what it leaves out.
struct Markup<'f> {
    defs: String,
    /// The open layers; the last one receives the next shape.
    layers: Vec<(String, Option<Look>)>,
    state: State,
    saved: Vec<State>,
    next_id: usize,
    issues: Vec<(String, String)>,
    fonts: &'f Fonts,
    /// What draws text from its glyphs; without it the SVG rasterizer draws the outlines.
    letters: Option<&'f Letters<'f>>,
    size: (f64, f64),
    /// The text boxes as layout broke them into lines; `None` when the markup is written
    /// only to name what it leaves out, before layout.
    text_boxes: Option<&'f TextBoxes>,
    /// Chrome's canvas puts the baseline of axis-aligned text on a whole pixel (measured
    /// in Chrome 161: a baseline at 20.25 draws at 20, at 20.5 at 21); a `canvas-2d`
    /// drawing has one unit per pixel.
    whole_pixel_baselines: bool,
}

#[derive(Clone)]
struct State {
    matrix: [f64; 6],
    /// The id of the innermost clip path, which clips by the ones before it.
    clip: Option<String>,
}

const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

impl<'f> Markup<'f> {
    fn write(
        drawing: &sm::Drawing,
        (fonts, letters): (&'f Fonts, Option<&'f Letters<'f>>),
        text_boxes: Option<&'f TextBoxes>,
    ) -> (String, Vec<(String, String)>) {
        let mut markup = Markup {
            defs: String::new(),
            layers: vec![(String::new(), None)],
            state: State {
                matrix: IDENTITY,
                clip: None,
            },
            saved: Vec::new(),
            next_id: 0,
            issues: Vec::new(),
            fonts,
            letters,
            size: (drawing.width, drawing.height),
            text_boxes,
            whole_pixel_baselines: drawing.source == sm::DrawingSource::Canvas2d,
        };
        let body = markup.body(&drawing.commands);
        let (width, height) = markup.size;
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
             viewBox=\"0 0 {width} {height}\" preserveAspectRatio=\"none\"><defs>{}</defs>{body}</svg>",
            markup.defs
        );
        (svg, markup.issues)
    }

    /// The shapes of `commands`, with every layer left open closed at the end.
    fn body(&mut self, commands: &[sm::DrawCommand]) -> String {
        for (index, command) in commands.iter().enumerate() {
            if matches!(command, sm::DrawCommand::TextBox { .. }) {
                self.text_box(index, command);
            } else {
                self.command(command);
            }
        }
        while self.layers.len() > 1 {
            self.end_layer();
        }
        self.layers
            .pop()
            .map(|(content, _)| content)
            .unwrap_or_default()
    }

    fn command(&mut self, command: &sm::DrawCommand) {
        use sm::DrawCommand as C;
        match command {
            C::Save => self.saved.push(self.state.clone()),
            C::Restore => {
                if let Some(state) = self.saved.pop() {
                    self.state = state;
                }
            }
            C::Transform { matrix } => self.state.matrix = multiply(self.state.matrix, *matrix),
            C::SetTransform { matrix } => self.state.matrix = *matrix,
            C::Clip { path, fill_rule } => self.clip(path, *fill_rule),
            C::Fill {
                path,
                paint,
                fill_rule,
            } => {
                let shape = format!(
                    "<path d=\"{}\" fill-rule=\"{}\"",
                    path_data(path),
                    rule(*fill_rule)
                );
                self.shape(shape, paint, None);
            }
            C::Stroke {
                path,
                paint,
                stroke,
            } => {
                let shape = format!("<path d=\"{}\"", path_data(path));
                self.shape(shape, paint, Some(stroke));
            }
            C::Clear {
                x,
                y,
                width,
                height,
            } => self.clear([*x, *y, *width, *height]),
            C::Text { .. } => self.text(command),
            // Drawn by `text_box` with its layout, from `body`.
            C::TextBox { .. } => {}
            C::Image {
                image,
                x,
                y,
                width,
                height,
                opacity,
                blend,
            } => self.image(image, [*x, *y, *width, *height], *opacity, *blend),
            C::BeginLayer {
                opacity,
                blend,
                filters,
            } => {
                let look = Look {
                    opacity: *opacity,
                    blend: *blend,
                    filters: filters.clone(),
                };
                self.layers.push((String::new(), Some(look)));
            }
            C::EndLayer => self.end_layer(),
            C::Unsupported { name, reason } => self.issue(name, reason),
        }
    }

    fn issue(&mut self, name: &str, reason: &str) {
        let item = (name.to_owned(), reason.to_owned());
        if !self.issues.contains(&item) {
            self.issues.push(item);
        }
    }

    fn id(&mut self, kind: &str) -> String {
        self.next_id += 1;
        format!("dui-draw-{kind}-{}", self.next_id)
    }

    fn push(&mut self, content: &str) {
        if let Some((layer, _)) = self.layers.last_mut() {
            layer.push_str(content);
        }
    }

    /// Intersects the clip with `path` under the current transform.
    fn clip(&mut self, path: &sm::DrawPath, fill_rule: sm::DrawFillRule) {
        let id = self.id("clip");
        let outer = self
            .state
            .clip
            .as_ref()
            .map(|clip| format!(" clip-path=\"url(#{clip})\""))
            .unwrap_or_default();
        let _ = write!(
            self.defs,
            "<clipPath id=\"{id}\" clipPathUnits=\"userSpaceOnUse\"{outer}><path d=\"{}\" \
             clip-rule=\"{}\" transform=\"{}\"/></clipPath>",
            path_data(path),
            rule(fill_rule),
            matrix_text(self.state.matrix)
        );
        self.state.clip = Some(id);
    }

    /// Puts a shape that `open` starts (an element without its end) into the current layer
    /// with the paint, transform and clip of the moment.
    fn shape(&mut self, open: String, paint: &sm::DrawPaint, stroke: Option<&sm::DrawStroke>) {
        let operator = Composite::of(paint.blend);
        let blend = match operator {
            Some(_) => String::new(),
            None => match self.blend(paint.blend) {
                Some(blend) => blend,
                None => return,
            },
        };
        if operator.is_some() && paint.shadow.is_some() {
            self.issue(
                "shadow",
                "a shadow under a masking compositing operator is not drawn",
            );
            return;
        }
        let Some(fill) = self.paint(paint) else {
            return;
        };
        let attributes = match stroke {
            None => format!(
                " fill=\"{}\" fill-opacity=\"{}\" stroke=\"none\"",
                fill.0, fill.1
            ),
            Some(stroke) => format!(
                " fill=\"none\" stroke=\"{}\" stroke-opacity=\"{}\"{}",
                fill.0,
                fill.1,
                stroke_attributes(stroke)
            ),
        };
        let content = format!(
            "{open}{attributes} transform=\"{}\"{blend}/>",
            matrix_text(self.state.matrix)
        );
        let content = self.shadowed(paint, &blend, &content);
        match operator {
            Some(Composite::Mask(operator)) => self.composite(operator, &content),
            Some(Composite::Sum(sum)) => self.sum(sum, &content),
            None => self.clipped(&content),
        }
    }

    /// Replaces what the current layer holds with `source` added onto it (`draw_sum`).
    fn sum(&mut self, sum: draw_sum::Sum, source: &str) {
        let id = self.id("sum");
        let clip = self.state.clip.clone();
        let Some((layer, _)) = self.layers.last_mut() else {
            return;
        };
        let destination = std::mem::take(layer);
        let summed = draw_sum::composite(
            sum,
            (&mut self.defs, &id),
            self.size,
            (&destination, source),
            clip.as_deref(),
        );
        match summed {
            Some(summed) => *layer = summed,
            None => {
                *layer = destination;
                self.issue(
                    sum.name(),
                    "this compositing operator under a clip mixes two colors by the clip's \
                     coverage and is not drawn",
                );
            }
        }
    }

    /// `content` with the paint's shadow under it (`draw_shadow`).
    fn shadowed(&mut self, paint: &sm::DrawPaint, blend: &str, content: &str) -> String {
        let Some(shadow) = &paint.shadow else {
            return content.to_owned();
        };
        let id = self.id("shadow");
        draw_shadow::shadowed(&mut self.defs, (&id, blend), shadow, self.size, content)
    }

    /// Replaces what the current layer holds with `source` composited onto it.
    fn composite(&mut self, operator: draw_composite::Operator, source: &str) {
        let Some((layer, _)) = self.layers.last_mut() else {
            return;
        };
        let destination = std::mem::take(layer);
        let composited = draw_composite::Masks {
            defs: &mut self.defs,
            next_id: &mut self.next_id,
            size: self.size,
        }
        .composite(operator, &destination, source, self.state.clip.as_deref());
        match composited {
            Some(composited) => *layer = composited,
            None => {
                *layer = destination;
                self.issue(
                    operator.name(),
                    "this compositing operator under a clip mixes two colors by the clip's \
                     coverage and is not drawn",
                );
            }
        }
    }

    fn clipped(&mut self, content: &str) {
        match self.state.clip.clone() {
            Some(clip) => self.push(&format!("<g clip-path=\"url(#{clip})\">{content}</g>")),
            None => self.push(content),
        }
    }

    /// The `style` of a blend, or `None` with an issue for an operator SVG has no
    /// equivalent of.
    fn blend(&mut self, blend: sm::DrawBlend) -> Option<String> {
        match blend_mode(blend) {
            Ok(None) => Some(String::new()),
            Ok(Some(mode)) => Some(format!(" style=\"mix-blend-mode:{mode}\"")),
            Err(name) => {
                self.issue(
                    name,
                    "this compositing operator has no SVG equivalent and is not drawn",
                );
                None
            }
        }
    }

    /// The paint server or color of `paint` and its opacity.
    fn paint(&mut self, paint: &sm::DrawPaint) -> Option<(String, f64)> {
        use sm::DrawPaintSource as P;
        let (stops, open, spread) = match &paint.source {
            P::Color { color } => {
                let (rgb, alpha) = rgba(color);
                return Some((rgb, alpha * paint.opacity));
            }
            P::LinearGradient {
                x0,
                y0,
                x1,
                y1,
                stops,
                spread,
            } => (
                stops.clone(),
                format!("linearGradient x1=\"{x0}\" y1=\"{y0}\" x2=\"{x1}\" y2=\"{y1}\""),
                *spread,
            ),
            P::RadialGradient {
                x0,
                y0,
                r0,
                x1,
                y1,
                r1,
                stops,
                spread,
            } => {
                // Past the start circle the cone of a repeated gradient goes on repeating,
                // which an SVG gradient from the apex cannot say.
                if !spread.is_pad() && *r0 != 0.0 {
                    self.issue(
                        "radialGradient",
                        "a repeated radial gradient whose start circle has a radius is not drawn",
                    );
                    return None;
                }
                let Some((stops, open)) = cone_apex([*x0, *y0, *r0], [*x1, *y1, *r1], stops) else {
                    self.issue(
                        "radialGradient",
                        "a start circle that is not inside the end circle and smaller has no \
                         SVG equivalent",
                    );
                    return None;
                };
                (stops, open, *spread)
            }
            P::ConicGradient { .. } => {
                self.issue(
                    "conicGradient",
                    "SVG has no conic gradient; the shape is not drawn",
                );
                return None;
            }
        };
        let id = self.id("paint");
        let kind = open.split(' ').next().unwrap_or_default().to_owned();
        let spread = match spread {
            sm::DrawSpread::Pad => "pad",
            sm::DrawSpread::Repeat => "repeat",
            sm::DrawSpread::Reflect => "reflect",
        };
        let _ = write!(
            self.defs,
            "<{open} id=\"{id}\" gradientUnits=\"userSpaceOnUse\" spreadMethod=\"{spread}\">"
        );
        for stop in &stops {
            let (rgb, alpha) = rgba(&stop.color);
            let _ = write!(
                self.defs,
                "<stop offset=\"{}\" stop-color=\"{rgb}\" stop-opacity=\"{alpha}\"/>",
                stop.offset
            );
        }
        let _ = write!(self.defs, "</{kind}>");
        Some((format!("url(#{id})"), paint.opacity))
    }

    /// Makes the rectangle transparent in what the current layer holds so far.
    fn clear(&mut self, [x, y, width, height]: [f64; 4]) {
        let (full_width, full_height) = self.size;
        let covers = self.state.clip.is_none()
            && self.state.matrix == IDENTITY
            && x <= 0.0
            && y <= 0.0
            && x + width >= full_width
            && y + height >= full_height;
        if covers {
            if let Some((layer, _)) = self.layers.last_mut() {
                layer.clear();
            }
            return;
        }
        let id = self.id("clear");
        let clip = self
            .state
            .clip
            .as_ref()
            .map(|clip| format!(" clip-path=\"url(#{clip})\""))
            .unwrap_or_default();
        let _ = write!(
            self.defs,
            "<mask id=\"{id}\" maskUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"{full_width}\" \
             height=\"{full_height}\"><rect width=\"{full_width}\" height=\"{full_height}\" fill=\"white\"/>\
             <g{clip}><rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" fill=\"black\" \
             transform=\"{}\"/></g></mask>",
            matrix_text(self.state.matrix)
        );
        if let Some((layer, _)) = self.layers.last_mut() {
            *layer = format!("<g mask=\"url(#{id})\">{layer}</g>");
        }
    }

    fn end_layer(&mut self) {
        if self.layers.len() < 2 {
            return;
        }
        let Some((content, look)) = self.layers.pop() else {
            return;
        };
        let Look {
            opacity,
            blend,
            filters,
        } = look.unwrap_or(Look {
            opacity: 1.0,
            blend: sm::DrawBlend::SourceOver,
            filters: Vec::new(),
        });
        let Some(blend) = self.blend(blend) else {
            return;
        };
        let id = self.id("filter");
        let content = draw_filter::filtered(&mut self.defs, &id, &filters, self.size, &content);
        let group = format!(
            "<g opacity=\"{opacity}\"{blend}><g style=\"isolation:isolate\">{content}</g></g>"
        );
        self.push(&group);
    }

    /// The lines layout broke a text box into, each drawn as a line of text, inside the
    /// box's clip when it has a height.
    fn text_box(&mut self, index: usize, command: &sm::DrawCommand) {
        let sm::DrawCommand::TextBox {
            font,
            paint,
            right_to_left,
            ..
        } = command
        else {
            return;
        };
        let Some(boxes) = self.text_boxes else {
            return;
        };
        let layout = match boxes.get(&index) {
            Some(Ok(layout)) => layout,
            Some(Err(reason)) => return self.issue("textBox", reason),
            None => return self.issue("textBox", "the text box was not laid out"),
        };
        let state = self.state.clone();
        if let Some([x, y, width, height]) = layout.clip {
            let rect = rectangle(x, y, width, height);
            self.clip(&rect, sm::DrawFillRule::Nonzero);
        }
        for line in &layout.lines {
            self.text(&sm::DrawCommand::Text {
                text: line.text.clone(),
                x: line.x,
                y: line.baseline,
                font: font.clone(),
                align: sm::DrawTextAlign::Left,
                baseline: sm::DrawTextBaseline::Alphabetic,
                right_to_left: *right_to_left,
                paint: paint.clone(),
                stroke: None,
                max_width: None,
            });
        }
        self.state = state;
    }

    /// The start of an image of the text drawn from its glyphs with the baseline at `y`, `None`
    /// when it is drawn as `<text>`.
    fn letters_image(&self, command: &sm::DrawCommand, y: f64) -> Option<String> {
        let sm::DrawCommand::Text {
            text,
            x,
            font,
            align,
            paint,
            stroke,
            ..
        } = command
        else {
            return None;
        };
        let sm::DrawPaintSource::Color { color } = &paint.source else {
            return None;
        };
        let (rgb, alpha) = rgba(color);
        let rgb = u32::from_str_radix(rgb.trim_start_matches('#'), 16).ok()?;
        let alpha = (alpha * paint.opacity).clamp(0.0, 1.0) * 255.0;
        self.letters?.image(&Words {
            text,
            font,
            at: (*x, y),
            before: match anchor(*align, command) {
                "middle" => 0.5,
                "end" => 1.0,
                _ => 0.0,
            },
            matrix: self.state.matrix,
            color: rgb << 8 | alpha.round() as u32,
            stroke: stroke.as_ref(),
        })
    }

    fn text(&mut self, command: &sm::DrawCommand) {
        let sm::DrawCommand::Text {
            text,
            x,
            y,
            font,
            align,
            baseline,
            paint,
            stroke,
            max_width,
            ..
        } = command
        else {
            return;
        };
        if max_width.is_some() {
            self.issue(
                "maxWidth",
                "condensing text to a maximum width needs its measured width",
            );
            return;
        }
        let (families, below) = (self.fonts)(font);
        // Chrome's canvas puts `top` and `bottom` on the em box from the font's typographic
        // metrics scaled to the font size, and `middle` halfway between them.
        let (y, baseline) = match (baseline, below) {
            (sm::DrawTextBaseline::Top, Some(below)) => {
                (y + font.size * (1.0 - below), "alphabetic")
            }
            (sm::DrawTextBaseline::Bottom, Some(below)) => (y - font.size * below, "alphabetic"),
            (sm::DrawTextBaseline::Middle, Some(below)) => {
                (y + font.size * (0.5 - below), "alphabetic")
            }
            (other, _) => (*y, dominant_baseline(*other)),
        };
        let y = if self.whole_pixel_baselines && baseline == "alphabetic" {
            whole_pixel_baseline(self.state.matrix, y)
        } else {
            y
        };
        let drawn = (baseline == "alphabetic")
            .then(|| self.letters_image(command, y))
            .flatten();
        if let Some(open) = drawn {
            let Some(blend) = self.blend(paint.blend) else {
                return;
            };
            let content = self.shadowed(paint, &blend, &format!("{open}{blend}/>"));
            return self.clipped(&content);
        }
        let open = format!(
            "<text x=\"{x}\" y=\"{y}\" font-family=\"{}\" font-size=\"{}\" font-weight=\"{}\" \
             font-style=\"{}\" text-anchor=\"{}\" dominant-baseline=\"{}\" xml:space=\"preserve\"",
            escape(&families),
            font.size,
            font.weight,
            if font.italic { "italic" } else { "normal" },
            anchor(*align, command),
            baseline,
        );
        let Some(blend) = self.blend(paint.blend) else {
            return;
        };
        let Some(ink) = self.paint(paint) else {
            return;
        };
        let attributes = match stroke {
            None => format!(" fill=\"{}\" fill-opacity=\"{}\"", ink.0, ink.1),
            Some(stroke) => format!(
                " fill=\"none\" stroke=\"{}\" stroke-opacity=\"{}\"{}",
                ink.0,
                ink.1,
                stroke_attributes(stroke)
            ),
        };
        let content = format!(
            "{open}{attributes} transform=\"{}\"{blend}>{}</text>",
            matrix_text(self.state.matrix),
            escape(text)
        );
        let content = self.shadowed(paint, &blend, &content);
        self.clipped(&content);
    }

    fn image(
        &mut self,
        image: &sm::DrawImageSource,
        [x, y, width, height]: [f64; 4],
        opacity: f64,
        blend: sm::DrawBlend,
    ) {
        let sm::DrawImageSource::Drawing { drawing } = image else {
            self.issue(
                "image",
                "an archive image inside a drawing is not drawn yet",
            );
            return;
        };
        let Some(blend) = self.blend(blend) else {
            return;
        };
        let mut inner = Markup {
            defs: String::new(),
            layers: vec![(String::new(), None)],
            state: State {
                matrix: IDENTITY,
                clip: None,
            },
            saved: Vec::new(),
            next_id: self.next_id,
            issues: Vec::new(),
            fonts: self.fonts,
            letters: None,
            size: (drawing.width, drawing.height),
            // Layout breaks only the text boxes of an element's own drawing into lines.
            text_boxes: self.text_boxes.map(|_| &NO_BOXES),
            // A drawing inside a drawing is scaled to its rectangle, off the pixel grid.
            whole_pixel_baselines: false,
        };
        let body = inner.body(&drawing.commands);
        self.next_id = inner.next_id;
        self.defs.push_str(&inner.defs);
        for (name, reason) in inner.issues {
            self.issue(&name, &reason);
        }
        let content = format!(
            "<g transform=\"{}\" opacity=\"{opacity}\"{blend}><svg x=\"{x}\" y=\"{y}\" width=\"{width}\" \
             height=\"{height}\" viewBox=\"0 0 {} {}\" preserveAspectRatio=\"none\">{body}</svg></g>",
            matrix_text(self.state.matrix),
            drawing.width,
            drawing.height
        );
        self.clipped(&content);
    }
}

/// A two-circle gradient (the HTML Standard's `createRadialGradient`) as an SVG radial
/// gradient from a focal point. The circles of the gradient form a cone; drawn from its
/// apex, where the radius is zero, the same circles carry the stops at offsets moved by
/// the part of the cone before the start circle, and that part keeps the first color.
/// `usvg` reads no `fr`, so the start radius cannot be given directly. `None` when the
/// apex is not inside the end circle, which SVG would move.
fn cone_apex(
    [x0, y0, r0]: [f64; 3],
    [x1, y1, r1]: [f64; 3],
    stops: &[sm::DrawStop],
) -> Option<(Vec<sm::DrawStop>, String)> {
    if r1 <= r0 {
        return None;
    }
    let apex = -r0 / (r1 - r0);
    let (fx, fy) = (x0 + apex * (x1 - x0), y0 + apex * (y1 - y0));
    if (fx - x1).hypot(fy - y1) >= r1 {
        return None;
    }
    let moved = |offset: f64| (offset - apex) / (1.0 - apex);
    let mut out: Vec<sm::DrawStop> = stops
        .first()
        .map(|first| sm::DrawStop {
            offset: 0.0,
            color: first.color.clone(),
        })
        .into_iter()
        .collect();
    out.extend(stops.iter().map(|stop| sm::DrawStop {
        offset: moved(stop.offset),
        color: stop.color.clone(),
    }));
    Some((
        out,
        format!("radialGradient fx=\"{fx}\" fy=\"{fy}\" cx=\"{x1}\" cy=\"{y1}\" r=\"{r1}\""),
    ))
}

/// `a · b`, both as `a b c d e f`.
fn multiply(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn matrix_text(m: [f64; 6]) -> String {
    format!(
        "matrix({} {} {} {} {} {})",
        m[0], m[1], m[2], m[3], m[4], m[5]
    )
}

fn rule(rule: sm::DrawFillRule) -> &'static str {
    match rule {
        sm::DrawFillRule::Nonzero => "nonzero",
        sm::DrawFillRule::Evenodd => "evenodd",
    }
}

/// `#rrggbbaa` as an SVG color and its alpha.
fn rgba(color: &str) -> (String, f64) {
    let digits = color.trim_start_matches('#');
    let alpha = digits
        .get(6..8)
        .and_then(|alpha| u8::from_str_radix(alpha, 16).ok())
        .map_or(1.0, |alpha| f64::from(alpha) / 255.0);
    (format!("#{}", digits.get(..6).unwrap_or("000000")), alpha)
}

fn stroke_attributes(stroke: &sm::DrawStroke) -> String {
    let cap = match stroke.cap {
        sm::DrawLineCap::Butt => "butt",
        sm::DrawLineCap::Round => "round",
        sm::DrawLineCap::Square => "square",
    };
    let join = match stroke.join {
        sm::DrawLineJoin::Miter => "miter",
        sm::DrawLineJoin::Round => "round",
        sm::DrawLineJoin::Bevel => "bevel",
    };
    let mut text = format!(
        " stroke-width=\"{}\" stroke-linecap=\"{cap}\" stroke-linejoin=\"{join}\" stroke-miterlimit=\"{}\"",
        stroke.width, stroke.miter_limit
    );
    if stroke.dash.iter().any(|dash| *dash > 0.0) {
        let dashes: Vec<String> = stroke.dash.iter().map(f64::to_string).collect();
        let _ = write!(
            text,
            " stroke-dasharray=\"{}\" stroke-dashoffset=\"{}\"",
            dashes.join(" "),
            stroke.dash_offset
        );
    }
    text
}

/// The `mix-blend-mode` of a blend, `None` for plain source-over, or the name of an
/// operator SVG has no equivalent of.
fn blend_mode(blend: sm::DrawBlend) -> Result<Option<&'static str>, &'static str> {
    use sm::DrawBlend as B;
    Ok(Some(match blend {
        B::SourceOver => return Ok(None),
        B::Multiply => "multiply",
        B::Screen => "screen",
        B::Overlay => "overlay",
        B::Darken => "darken",
        B::Lighten => "lighten",
        B::ColorDodge => "color-dodge",
        B::ColorBurn => "color-burn",
        B::HardLight => "hard-light",
        B::SoftLight => "soft-light",
        B::Difference => "difference",
        B::Exclusion => "exclusion",
        B::Hue => "hue",
        B::Saturation => "saturation",
        B::Color => "color",
        B::Luminosity => "luminosity",
        B::SourceIn => return Err("source-in"),
        B::SourceOut => return Err("source-out"),
        B::SourceAtop => return Err("source-atop"),
        B::DestinationOver => return Err("destination-over"),
        B::DestinationIn => return Err("destination-in"),
        B::DestinationOut => return Err("destination-out"),
        B::DestinationAtop => return Err("destination-atop"),
        B::Copy => return Err("copy"),
        B::Xor => return Err("xor"),
        B::Lighter => return Err("lighter"),
        B::Clear => return Err("clear"),
    }))
}

/// The SVG anchor of a text alignment. `usvg` places `start` at the left edge whatever
/// the direction, so physical alignments map to it directly.
fn anchor(align: sm::DrawTextAlign, command: &sm::DrawCommand) -> &'static str {
    let right_to_left = matches!(
        command,
        sm::DrawCommand::Text {
            right_to_left: true,
            ..
        }
    );
    match (align, right_to_left) {
        (sm::DrawTextAlign::Left, _)
        | (sm::DrawTextAlign::Start, false)
        | (sm::DrawTextAlign::End, true) => "start",
        (sm::DrawTextAlign::Right, _)
        | (sm::DrawTextAlign::End, false)
        | (sm::DrawTextAlign::Start, true) => "end",
        (sm::DrawTextAlign::Center, _) => "middle",
    }
}

/// The HTML Standard's text baselines as SVG 2 `dominant-baseline` values: `top` and
/// `bottom` are the edges of the em square, `middle` its middle.
fn dominant_baseline(baseline: sm::DrawTextBaseline) -> &'static str {
    match baseline {
        sm::DrawTextBaseline::Alphabetic => "alphabetic",
        sm::DrawTextBaseline::Top => "text-before-edge",
        sm::DrawTextBaseline::Hanging => "hanging",
        sm::DrawTextBaseline::Middle => "central",
        sm::DrawTextBaseline::Ideographic => "ideographic",
        sm::DrawTextBaseline::Bottom => "text-after-edge",
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The SVG path data of a path.
fn path_data(path: &sm::DrawPath) -> String {
    let mut data = String::new();
    let mut open = false;
    for segment in &path.segments {
        match segment {
            sm::DrawSegment::Move { x, y } => {
                let _ = write!(data, "M{x} {y}");
                open = true;
            }
            sm::DrawSegment::Line { x, y } => {
                let _ = write!(data, "{}{x} {y}", if open { "L" } else { "M" });
                open = true;
            }
            sm::DrawSegment::Quad { x1, y1, x, y } => {
                let _ = write!(data, "Q{x1} {y1} {x} {y}");
            }
            sm::DrawSegment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let _ = write!(data, "C{x1} {y1} {x2} {y2} {x} {y}");
            }
            sm::DrawSegment::Arc { .. } => {
                arc_data(&mut data, segment, open);
                open = true;
            }
            sm::DrawSegment::Close => data.push('Z'),
        }
    }
    data
}

/// The baseline `y` moved so that it lies on a whole pixel under `matrix`, when the matrix
/// keeps text upright and unskewed; otherwise `y` itself.
fn whole_pixel_baseline([a, b, c, d, _, f]: [f64; 6], y: f64) -> f64 {
    if b != 0.0 || c != 0.0 || a <= 0.0 || d <= 0.0 {
        return y;
    }
    ((d * y + f).round() - f) / d
}

/// The path of an axis-aligned rectangle.
fn rectangle(x: f64, y: f64, width: f64, height: f64) -> sm::DrawPath {
    let corner = |x, y| sm::DrawSegment::Line { x, y };
    sm::DrawPath {
        segments: vec![
            sm::DrawSegment::Move { x, y },
            corner(x + width, y),
            corner(x + width, y + height),
            corner(x, y + height),
            sm::DrawSegment::Close,
        ],
    }
}

/// An arc as the HTML Standard's `ellipse()` draws it: a line to its start, then the
/// sweep from `start` to `end`, a whole turn when the angles are a turn or more apart.
fn arc_data(data: &mut String, segment: &sm::DrawSegment, open: bool) {
    let sm::DrawSegment::Arc {
        cx,
        cy,
        rx,
        ry,
        rotation,
        start,
        end,
        counterclockwise,
    } = *segment
    else {
        return;
    };
    let sweep = if counterclockwise {
        let turn = start - end;
        if turn >= TAU {
            -TAU
        } else {
            -turn.rem_euclid(TAU)
        }
    } else {
        let turn = end - start;
        if turn >= TAU {
            TAU
        } else {
            turn.rem_euclid(TAU)
        }
    };
    let at = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        let (rs, rc) = rotation.sin_cos();
        (
            cx + rx * cos * rc - ry * sin * rs,
            cy + rx * cos * rs + ry * sin * rc,
        )
    };
    let first = at(start);
    let _ = write!(
        data,
        "{}{} {}",
        if open { "L" } else { "M" },
        first.0,
        first.1
    );
    if rx <= 0.0 || ry <= 0.0 || sweep == 0.0 {
        let last = at(start + sweep);
        let _ = write!(data, "L{} {}", last.0, last.1);
        return;
    }
    // Pieces of at most a quarter turn need no large-arc flag.
    let pieces = (sweep.abs() / (PI / 2.0)).ceil().max(1.0);
    let flag = u8::from(sweep > 0.0);
    let degrees = rotation.to_degrees();
    for piece in 1..=(pieces as u32) {
        let point = at(start + sweep * f64::from(piece) / pieces);
        let _ = write!(
            data,
            "A{rx} {ry} {degrees} 0 {flag} {} {}",
            point.0, point.1
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing(commands: serde_json::Value) -> sm::Drawing {
        serde_json::from_value(serde_json::json!({
            "source": "canvas-2d", "width": 20.0, "height": 10.0, "commands": commands
        }))
        .expect("drawing")
    }

    fn markup(commands: serde_json::Value) -> (String, Vec<(String, String)>) {
        Markup::write(
            &drawing(commands),
            (&|font| (font.families.join(", "), None), None),
            Some(&NO_BOXES),
        )
    }

    #[test]
    fn a_fill_keeps_its_transform_clip_and_paint() {
        let rect = serde_json::json!({"segments": [
            {"kind": "move", "x": 0.0, "y": 0.0}, {"kind": "line", "x": 10.0, "y": 0.0},
            {"kind": "line", "x": 10.0, "y": 5.0}, {"kind": "close"}]});
        let paint = serde_json::json!({"source": {"kind": "color", "color": "#ff000080"},
            "opacity": 0.5, "blend": "source-over"});
        let (svg, issues) = markup(serde_json::json!([
            {"op": "transform", "matrix": [2.0, 0.0, 0.0, 2.0, 1.0, 1.0]},
            {"op": "clip", "path": rect, "fillRule": "evenodd"},
            {"op": "fill", "path": rect, "paint": paint, "fillRule": "nonzero"}
        ]));
        assert!(issues.is_empty());
        assert!(svg.contains("<clipPath id=\"dui-draw-clip-1\""), "{svg}");
        assert!(svg.contains("clip-rule=\"evenodd\" transform=\"matrix(2 0 0 2 1 1)\""));
        assert!(svg.contains(
            "<g clip-path=\"url(#dui-draw-clip-1)\"><path d=\"M0 0L10 0L10 5Z\" fill-rule=\"nonzero\" \
             fill=\"#ff0000\" fill-opacity=\"0.25098039215686274\""
        ), "{svg}");
    }

    #[test]
    fn an_arc_is_drawn_in_quarter_turns_from_a_line_to_its_start() {
        let mut data = String::new();
        arc_data(
            &mut data,
            &sm::DrawSegment::Arc {
                cx: 10.0,
                cy: 10.0,
                rx: 5.0,
                ry: 5.0,
                rotation: 0.0,
                start: 0.0,
                end: TAU,
                counterclockwise: false,
            },
            true,
        );
        assert!(data.starts_with("L15 10A5 5 0 0 1 "), "{data}");
        assert_eq!(data.matches('A').count(), 4);
    }

    /// The BGRA pixel at `x`, `y` of the drawing's markup drawn at its own size.
    fn pixel(svg: &str, x: usize, y: usize) -> [u8; 4] {
        let pixels = Vector::read(svg.as_bytes())
            .and_then(|vector| vector.pixels(20, 10))
            .expect("pixels");
        let at = (y * 20 + x) * 4;
        [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
    }

    #[test]
    fn mask_operators_weigh_the_layer_and_the_shape_by_each_other() {
        let rect = |x0: f64, x1: f64| {
            serde_json::json!({"segments": [
                {"kind": "move", "x": x0, "y": 0.0}, {"kind": "line", "x": x1, "y": 0.0},
                {"kind": "line", "x": x1, "y": 10.0}, {"kind": "line", "x": x0, "y": 10.0},
                {"kind": "close"}]})
        };
        let paint = |color: &str, blend: &str| {
            serde_json::json!({"source": {"kind": "color", "color": color},
                "opacity": 1.0, "blend": blend})
        };
        let fill = |path, paint| {
            serde_json::json!({"op": "fill", "path": path, "paint": paint,
            "fillRule": "nonzero"})
        };
        // Red on the left half, then blue over everything with `source-in`: blue where
        // red was, nothing elsewhere.
        let (svg, issues) = markup(serde_json::json!([
            fill(rect(0.0, 10.0), paint("#ff0000ff", "source-over")),
            fill(rect(0.0, 20.0), paint("#0000ffff", "source-in"))
        ]));
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(pixel(&svg, 5, 5), [255, 0, 0, 255]);
        assert_eq!(pixel(&svg, 15, 5)[3], 0);
        // `destination-out` inside a clip of the right quarter erases only there.
        let (svg, issues) = markup(serde_json::json!([
            fill(rect(0.0, 20.0), paint("#ff0000ff", "source-over")),
            {"op": "clip", "path": rect(15.0, 20.0), "fillRule": "nonzero"},
            fill(rect(10.0, 20.0), paint("#000000ff", "destination-out"))
        ]));
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(pixel(&svg, 12, 5), [0, 0, 255, 255]);
        assert_eq!(pixel(&svg, 17, 5)[3], 0);
        // `destination-over` draws under what is there.
        let (svg, _) = markup(serde_json::json!([
            fill(rect(0.0, 10.0), paint("#ff0000ff", "source-over")),
            fill(rect(0.0, 20.0), paint("#00ff00ff", "destination-over"))
        ]));
        assert_eq!(pixel(&svg, 5, 5), [0, 0, 255, 255]);
        assert_eq!(pixel(&svg, 15, 5), [0, 255, 0, 255]);
    }

    #[test]
    fn a_text_box_draws_the_lines_layout_gave_it_inside_its_clip() {
        let command = serde_json::json!({"op": "textBox", "text": "one two", "x": 2.0,
            "y": 1.0, "width": 16.0, "height": 8.0, "anchor": [0.0, 0.0], "align": "left",
            "rightToLeft": false,
            "font": {"families": ["serif"], "size": 4.0, "weight": 400.0, "italic": false},
            "paint": {"source": {"kind": "color", "color": "#000000ff"}, "opacity": 1.0,
                      "blend": "source-over"}});
        let line = |text: &str, baseline| dui_layout::drawing_text::TextBoxLine {
            text: text.to_owned(),
            x: 2.0,
            baseline,
            width: 12.0,
        };
        let boxes = TextBoxes::from([(
            0,
            Ok(TextBoxLayout {
                lines: vec![line("one", 4.0), line("two", 8.0)],
                clip: Some([2.0, 1.0, 16.0, 8.0]),
            }),
        )]);
        let commands = serde_json::json!([command]);
        let fonts = |font: &sm::DrawFont| (font.families.join(", "), None);
        let (svg, issues) = Markup::write(&drawing(commands.clone()), (&fonts, None), Some(&boxes));
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(svg.matches("<text").count(), 2, "{svg}");
        assert!(svg.contains("M2 1L18 1L18 9L2 9Z"), "{svg}");
        assert!(
            svg.contains(">one</text>") && svg.contains(">two</text>"),
            "{svg}"
        );
        // Without its layout the box is named, not drawn.
        let (svg, issues) = Markup::write(&drawing(commands), (&fonts, None), Some(&NO_BOXES));
        assert!(!svg.contains("<text"));
        assert_eq!(issues[0].0, "textBox");
    }

    #[test]
    fn canvas_text_sits_on_a_whole_pixel_when_it_is_upright() {
        assert_eq!(whole_pixel_baseline(IDENTITY, 20.25), 20.0);
        assert_eq!(whole_pixel_baseline(IDENTITY, 20.5), 21.0);
        assert_eq!(
            whole_pixel_baseline([2.0, 0.0, 0.0, 2.0, 0.0, 1.0], 10.1),
            10.0
        );
        assert_eq!(
            whole_pixel_baseline([0.0, 1.0, -1.0, 0.0, 0.0, 0.0], 3.3),
            3.3
        );
    }

    #[test]
    fn what_cannot_be_drawn_is_named() {
        let paint = serde_json::json!({"source": {"kind": "color", "color": "#000000ff"},
            "opacity": 1.0, "blend": "destination-atop"});
        let clip = serde_json::json!({"segments": [{"kind": "move", "x": 0.0, "y": 0.0},
            {"kind": "line", "x": 20.0, "y": 10.0}]});
        let (svg, issues) = markup(serde_json::json!([
            {"op": "clip", "path": clip, "fillRule": "nonzero"},
            {"op": "fill", "path": {"segments": []}, "paint": paint, "fillRule": "nonzero"},
            {"op": "unsupported", "name": "filter", "reason": "a filter is not modeled"}
        ]));
        assert!(!svg.contains("fill-opacity"));
        let names: Vec<&str> = issues.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["destination-atop", "filter"]);
    }

    #[test]
    fn a_clear_masks_what_was_drawn_before() {
        let paint = serde_json::json!({"source": {"kind": "color", "color": "#000000ff"},
            "opacity": 1.0, "blend": "source-over"});
        let rect = serde_json::json!({"segments": [{"kind": "move", "x": 0.0, "y": 0.0},
            {"kind": "line", "x": 20.0, "y": 10.0}]});
        let (svg, _) = markup(serde_json::json!([
            {"op": "fill", "path": rect, "paint": paint, "fillRule": "nonzero"},
            {"op": "clear", "x": 1.0, "y": 1.0, "width": 2.0, "height": 2.0},
            {"op": "fill", "path": rect, "paint": paint, "fillRule": "nonzero"},
            {"op": "clear", "x": 0.0, "y": 0.0, "width": 20.0, "height": 10.0}
        ]));
        assert!(
            !svg.contains("<path d"),
            "a full clear removes everything: {svg}"
        );
        let (svg, _) = markup(serde_json::json!([
            {"op": "fill", "path": rect, "paint": paint, "fillRule": "nonzero"},
            {"op": "clear", "x": 1.0, "y": 1.0, "width": 2.0, "height": 2.0}
        ]));
        assert!(
            svg.contains("<g mask=\"url(#dui-draw-clear-1)\"><path"),
            "{svg}"
        );
    }

    #[test]
    fn canvas_baselines_sit_on_the_em_box() {
        // Chrome, 24px Arial (OS/2 typo ascent 1491, descent 431): `top` is 18.625px above
        // the alphabetic baseline, `bottom` 5.375px below it and `middle` 6.625px above.
        let below = 431.0 / (1491.0 + 431.0);
        let fonts = move |_: &sm::DrawFont| ("Arial".to_owned(), Some(below));
        let text = |baseline: &str| {
            serde_json::json!({"op": "text", "text": "A", "x": 0.0, "y": 50.0,
                "font": {"families": ["Arial"], "size": 24.0, "weight": 400.0, "italic": false},
                "align": "start", "baseline": baseline, "rightToLeft": false,
                "paint": {"source": {"kind": "color", "color": "#000000ff"},
                          "opacity": 1.0, "blend": "source-over"}})
        };
        // A canvas then draws the baseline on a whole pixel.
        for (baseline, y) in [("top", 69.0), ("bottom", 45.0), ("middle", 57.0)] {
            let (svg, _) = Markup::write(
                &drawing(serde_json::json!([text(baseline)])),
                (&fonts, None),
                None,
            );
            let at = svg
                .split("y=\"")
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .and_then(|y| y.parse::<f64>().ok())
                .expect("y");
            assert!((at - y).abs() < 0.01, "{baseline}: {at}");
            assert!(svg.contains("dominant-baseline=\"alphabetic\""));
        }
    }

    #[test]
    fn a_start_radius_moves_the_stops_along_the_cone() {
        let stops = [
            sm::DrawStop {
                offset: 0.0,
                color: "#ffffffff".into(),
            },
            sm::DrawStop {
                offset: 1.0,
                color: "#000000ff".into(),
            },
        ];
        let (moved, open) =
            cone_apex([10.0, 10.0, 10.0], [10.0, 10.0, 50.0], &stops).expect("apex");
        // The start circle of radius 10 lies a fifth of the way to the end circle.
        assert_eq!(
            moved.iter().map(|stop| stop.offset).collect::<Vec<_>>(),
            [0.0, 0.2, 1.0]
        );
        assert!(open.contains("fx=\"10\" fy=\"10\""), "{open}");
        assert!(cone_apex([0.0, 0.0, 5.0], [100.0, 0.0, 10.0], &stops).is_none());
    }
}
