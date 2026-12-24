//! The SVG markup of a drawing: each command as a shape under the transform and clip of the
//! moment.

use super::{
    super::{draw_composite, draw_filter, draw_shadow, draw_sum, draw_text::Letters},
    ink::stroke_attributes,
    paths::{matrix_text, multiply, path_data, rule},
    words::Fonts,
};
use dui_core::source_model as sm;
use dui_layout::drawing_text::TextBoxLayout;
use std::{collections::BTreeMap, fmt::Write as _};

/// How an open layer is composited when it ends.
pub(super) struct Look {
    opacity: f64,
    blend: sm::DrawBlend,
    filters: Vec<sm::DrawFilter>,
}

/// How a paint composites when it is not a blend SVG writes as `mix-blend-mode`.
#[derive(Clone, Copy)]
pub(super) enum Composite {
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

/// The laid-out text boxes of one drawing by command index (`dui_layout::drawing_text`).
pub(super) type TextBoxes = BTreeMap<usize, Result<TextBoxLayout, String>>;

pub(super) static NO_BOXES: TextBoxes = BTreeMap::new();

/// The SVG markup of a drawing and what it leaves out.
pub(super) struct Markup<'f> {
    pub(super) defs: String,
    /// The open layers; the last one receives the next shape.
    pub(super) layers: Vec<(String, Option<Look>)>,
    pub(super) state: State,
    pub(super) saved: Vec<State>,
    pub(super) next_id: usize,
    pub(super) issues: Vec<(String, String)>,
    pub(super) fonts: &'f Fonts,
    /// What draws text from its glyphs; without it the SVG rasterizer draws the outlines.
    pub(super) letters: Option<&'f Letters<'f>>,
    pub(super) size: (f64, f64),
    /// The text boxes as layout broke them into lines; `None` when the markup is written
    /// only to name what it leaves out, before layout.
    pub(super) text_boxes: Option<&'f TextBoxes>,
    /// Chrome's canvas puts the baseline of axis-aligned text on a whole pixel (measured
    /// in Chrome 161: a baseline at 20.25 draws at 20, at 20.5 at 21); a `canvas-2d`
    /// drawing has one unit per pixel.
    pub(super) whole_pixel_baselines: bool,
}

#[derive(Clone)]
pub(super) struct State {
    pub(super) matrix: [f64; 6],
    /// The id of the innermost clip path, which clips by the ones before it.
    pub(super) clip: Option<String>,
}

pub(super) const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

impl<'f> Markup<'f> {
    pub(super) fn write(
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
        if !drawing.color_space.is_srgb() {
            markup.issue("colorSpace", "SVG shapes do not blend in linear light");
        }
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
            C::Image { .. } => self.image(command),
            C::Content => self.issue("content", "the element's content is not an SVG shape"),
            C::BeginLayer {
                opacity,
                blend,
                filters,
                filter_color_space,
                projection,
            } => {
                if projection.is_some() {
                    self.issue("projection", "SVG has no projective transform");
                }
                if !filter_color_space.is_srgb() || !filters.iter().all(draw_filter::writes) {
                    self.issue(
                        "filters",
                        "the layer's filters are not written as an SVG filter",
                    );
                }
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

    pub(super) fn issue(&mut self, name: &str, reason: &str) {
        let item = (name.to_owned(), reason.to_owned());
        if !self.issues.contains(&item) {
            self.issues.push(item);
        }
    }

    pub(super) fn id(&mut self, kind: &str) -> String {
        self.next_id += 1;
        format!("dui-draw-{kind}-{}", self.next_id)
    }

    fn push(&mut self, content: &str) {
        if let Some((layer, _)) = self.layers.last_mut() {
            layer.push_str(content);
        }
    }

    /// Intersects the clip with `path` under the current transform.
    pub(super) fn clip(&mut self, path: &sm::DrawPath, fill_rule: sm::DrawFillRule) {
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
        let edges = if paint.antialias {
            ""
        } else {
            " shape-rendering=\"crispEdges\""
        };
        let content = format!(
            "{open}{attributes}{edges} transform=\"{}\"{blend}/>",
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
    pub(super) fn shadowed(&mut self, paint: &sm::DrawPaint, blend: &str, content: &str) -> String {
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

    pub(super) fn clipped(&mut self, content: &str) {
        match self.state.clip.clone() {
            Some(clip) => self.push(&format!("<g clip-path=\"url(#{clip})\">{content}</g>")),
            None => self.push(content),
        }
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

    fn image(&mut self, command: &sm::DrawCommand) {
        let sm::DrawCommand::Image {
            image,
            source_rect,
            opacity,
            blend,
            ..
        } = command
        else {
            return;
        };
        let sm::DrawImageSource::Drawing {
            drawing,
            pixels_per_unit: None,
        } = image
        else {
            self.issue("image", "the picture's pixels are not SVG shapes");
            return;
        };
        let part = source_rect.unwrap_or([0.0, 0.0, drawing.width, drawing.height]);
        let Some([x, y, width, height]) = placed(command, (part[2], part[3])) else {
            return;
        };
        let Some(blend) = self.blend(*blend) else {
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
        if !drawing.color_space.is_srgb() {
            self.issue("colorSpace", "SVG shapes do not blend in linear light");
        }
        for (name, reason) in inner.issues {
            self.issue(&name, &reason);
        }
        let content = format!(
            "<g transform=\"{}\" opacity=\"{opacity}\"{blend}><svg x=\"{x}\" y=\"{y}\" width=\"{width}\" \
             height=\"{height}\" viewBox=\"{} {} {} {}\" preserveAspectRatio=\"none\">{body}</svg></g>",
            matrix_text(self.state.matrix),
            part[0],
            part[1],
            part[2],
            part[3],
        );
        self.clipped(&content);
    }
}

/// The rectangle an image command draws into: a side it does not give is the picture's
/// `natural` one, in pixels or units, over the pixels per unit.
pub(super) fn placed(command: &sm::DrawCommand, natural: (f64, f64)) -> Option<[f64; 4]> {
    let sm::DrawCommand::Image {
        x,
        y,
        width,
        height,
        anchor,
        pixels_per_unit,
        ..
    } = command
    else {
        return None;
    };
    let width = width.unwrap_or(natural.0 / pixels_per_unit);
    let height = height.unwrap_or(natural.1 / pixels_per_unit);
    Some([x - anchor[0] * width, y - anchor[1] * height, width, height])
}
