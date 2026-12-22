//! Pictures an app draws itself with drawing commands: Canvas 2D on the web, Compose
//! `DrawScope`, Android `Canvas`, SwiftUI `GraphicsContext`, Core Graphics, Flutter
//! `Canvas`, GTK snapshots and Win2D. Each of them is an ordered list of commands that
//! paint paths, text and images with a current transform, clip and layer stack, so one
//! list covers them all. Coordinates are in the drawing's own space, `width` by `height`
//! units mapped onto the element's content box.

use serde::{Deserialize, Serialize};

/// An ordered list of drawing commands and the space they draw in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Drawing {
    /// The API that recorded the commands.
    pub source: DrawingSource,
    pub width: f64,
    pub height: f64,
    pub commands: Vec<DrawCommand>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DrawingSource {
    #[serde(rename = "canvas-2d")]
    Canvas2d,
    ComposeDrawScope,
    AndroidCanvas,
    #[serde(rename = "swiftui-graphics-context")]
    SwiftuiGraphicsContext,
    CoreGraphics,
    FlutterCanvas,
    GtkSnapshot,
    #[serde(rename = "win2d")]
    Win2d,
}

/// One command. State commands change the transform, clip and layer stack that later
/// paint commands draw with; a `restore` or `endLayer` returns to the state of the matching
/// `save` or `beginLayer`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum DrawCommand {
    Save,
    Restore,
    /// Multiplies the current transform by `matrix` (`a b c d e f`, as in SVG).
    Transform {
        matrix: [f64; 6],
    },
    /// Replaces the current transform with `matrix`, relative to the drawing's space.
    SetTransform {
        matrix: [f64; 6],
    },
    /// Intersects the clip with the inside of `path`.
    #[serde(rename_all = "camelCase")]
    Clip {
        path: DrawPath,
        fill_rule: DrawFillRule,
    },
    #[serde(rename_all = "camelCase")]
    Fill {
        path: DrawPath,
        paint: DrawPaint,
        fill_rule: DrawFillRule,
    },
    Stroke {
        path: DrawPath,
        paint: DrawPaint,
        stroke: DrawStroke,
    },
    /// Makes a rectangle transparent, inside the clip and under the transform.
    Clear {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    /// A line of text with its start at `x`, `y`, aligned to `align` and `baseline`.
    #[serde(rename_all = "camelCase")]
    Text {
        text: String,
        x: f64,
        y: f64,
        font: DrawFont,
        align: DrawTextAlign,
        baseline: DrawTextBaseline,
        right_to_left: bool,
        paint: DrawPaint,
        /// Present when the outline of the glyphs is stroked instead of filled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stroke: Option<DrawStroke>,
        /// Text wider than this is condensed to fit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_width: Option<f64>,
    },
    /// A paragraph the platform's text system lays out (Compose `drawText` and
    /// `Paragraph.paint`, `NSString` and `NSAttributedString` `draw(in:)`, SwiftUI
    /// `GraphicsContext.draw(_:in:)` and `draw(_:at:anchor:)`): `text` broken into lines
    /// that fit `width` (only at hard breaks when absent), `lineHeight` apart (the font's
    /// normal line height when absent), each aligned by `align` inside the block. The
    /// block is placed so that its unit point `anchor` (`[0, 0]` top left, `[1, 1]` bottom
    /// right) lies at `x`, `y`, and is clipped to `height` when given. At most `maxLines`
    /// lines are drawn. Layout breaks the lines with the same measurer as the page's text.
    #[serde(rename_all = "camelCase")]
    TextBox {
        text: String,
        x: f64,
        y: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<f64>,
        anchor: [f64; 2],
        font: DrawFont,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line_height: Option<f64>,
        align: DrawTextAlign,
        right_to_left: bool,
        paint: DrawPaint,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_lines: Option<u32>,
    },
    /// Another picture drawn into the rectangle `x`, `y`, `width`, `height`.
    #[serde(rename_all = "camelCase")]
    Image {
        image: DrawImageSource,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        opacity: f64,
        blend: DrawBlend,
    },
    /// Starts a group that is composited as one picture when its `endLayer` comes.
    BeginLayer {
        opacity: f64,
        blend: DrawBlend,
        /// Filters the layer's pixels pass through, in order, before it is composited.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        filters: Vec<DrawFilter>,
    },
    EndLayer,
    /// A command the recorder saw but the model cannot express yet. A renderer reports it
    /// by name instead of drawing the picture without it.
    Unsupported {
        name: String,
        reason: String,
    },
}

/// A path as typed segments, in the space of the current transform.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawPath {
    pub segments: Vec<DrawSegment>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum DrawSegment {
    Move {
        x: f64,
        y: f64,
    },
    Line {
        x: f64,
        y: f64,
    },
    Quad {
        x1: f64,
        y1: f64,
        x: f64,
        y: f64,
    },
    Cubic {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x: f64,
        y: f64,
    },
    /// An elliptical arc around a center from angle `start` to `end`, in radians, as Canvas
    /// 2D `ellipse()` and Core Graphics arcs describe it. It joins the current point with a
    /// line first.
    #[serde(rename_all = "camelCase")]
    Arc {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        rotation: f64,
        start: f64,
        end: f64,
        counterclockwise: bool,
    },
    Close,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawFillRule {
    Nonzero,
    Evenodd,
}

/// What a paint command puts on the pixels it covers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawPaint {
    pub source: DrawPaintSource,
    /// Multiplies the alpha of the source.
    pub opacity: f64,
    pub blend: DrawBlend,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<DrawShadow>,
}

/// Colors are `#rrggbbaa` in sRGB. Gradient coordinates are in the current transform's
/// space when the paint is used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum DrawPaintSource {
    Color {
        color: String,
    },
    LinearGradient {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        stops: Vec<DrawStop>,
        #[serde(default, skip_serializing_if = "DrawSpread::is_pad")]
        spread: DrawSpread,
    },
    /// Two circles, as Canvas 2D and SVG focal gradients describe it.
    RadialGradient {
        x0: f64,
        y0: f64,
        r0: f64,
        x1: f64,
        y1: f64,
        r1: f64,
        stops: Vec<DrawStop>,
        #[serde(default, skip_serializing_if = "DrawSpread::is_pad")]
        spread: DrawSpread,
    },
    /// Around `x`, `y`, starting at `angle` radians from the positive x axis.
    ConicGradient {
        angle: f64,
        x: f64,
        y: f64,
        stops: Vec<DrawStop>,
    },
}

/// How a gradient continues past its ends, as SVG's `spreadMethod` names it: the end colors
/// (`pad`), the stops again (`repeat`), or the stops again in turn backwards (`reflect`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawSpread {
    #[default]
    Pad,
    Repeat,
    Reflect,
}

impl DrawSpread {
    pub fn is_pad(&self) -> bool {
        *self == Self::Pad
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawStop {
    pub offset: f64,
    pub color: String,
}

/// Porter-Duff operators and separable and non-separable blend modes (Compositing and
/// Blending 1), the union of what the platforms offer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DrawBlend {
    SourceOver,
    SourceIn,
    SourceOut,
    SourceAtop,
    DestinationOver,
    DestinationIn,
    DestinationOut,
    DestinationAtop,
    Copy,
    Xor,
    Lighter,
    Clear,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

/// A filter of a layer. Its lengths are in the drawing's own space, which the transform
/// does not change, as the HTML Standard measures canvas filters; the layer's pixels end at
/// the drawing's edges, so a blur reads transparent black beyond them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum DrawFilter {
    /// A Gaussian blur with these standard deviations (Filter Effects 1 `feGaussianBlur`).
    #[serde(rename_all = "camelCase")]
    Blur {
        std_deviation_x: f64,
        std_deviation_y: f64,
    },
    /// Moves the pixels by `dx`, `dy` (`feOffset`).
    Offset { dx: f64, dy: f64 },
    /// A 4×5 matrix in rows, applied to the unpremultiplied sRGB components in 0..=1 with
    /// offsets in the same unit, and clamped (`feColorMatrix` in sRGB).
    ColorMatrix { values: Vec<f64> },
}

impl DrawFilter {
    fn first_invalid(&self) -> Option<&'static str> {
        match self {
            Self::Blur {
                std_deviation_x,
                std_deviation_y,
            } => (*std_deviation_x < 0.0 || *std_deviation_y < 0.0)
                .then_some("a blur's standard deviation cannot be negative"),
            Self::Offset { .. } => None,
            Self::ColorMatrix { values } => {
                (values.len() != 20).then_some("a color matrix has 20 values")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawShadow {
    pub color: String,
    /// The standard deviation of the blur, in drawing units.
    pub blur: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawStroke {
    pub width: f64,
    pub cap: DrawLineCap,
    pub join: DrawLineJoin,
    pub miter_limit: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dash: Vec<f64>,
    #[serde(default)]
    pub dash_offset: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawLineCap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawLineJoin {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawFont {
    /// Families in order of preference, generic names (`sans-serif`) included.
    pub families: Vec<String>,
    pub size: f64,
    pub weight: f64,
    pub italic: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawTextAlign {
    Start,
    End,
    Left,
    Right,
    Center,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawTextBaseline {
    Alphabetic,
    Top,
    Hanging,
    Middle,
    Ideographic,
    Bottom,
}

/// The picture an image command draws.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum DrawImageSource {
    /// Another drawing, such as a canvas drawn onto this one.
    Drawing { drawing: Box<Drawing> },
    /// An image file of the archive, by its asset path.
    Asset { asset: String },
}

impl Drawing {
    /// The first number of the drawing that is not finite, as a JSON pointer below the
    /// drawing, or `None` when all are.
    pub fn first_non_finite(&self) -> Option<String> {
        let value = serde_json::to_value(self).ok()?;
        non_finite(&value, String::new())
    }
}

impl Drawing {
    /// The first value of the drawing outside its range, as a JSON pointer below the
    /// drawing and a message, or `None` when all are in range.
    pub fn first_invalid(&self) -> Option<(String, &'static str)> {
        if self.width <= 0.0 || self.height <= 0.0 {
            return Some((String::new(), "a drawing needs a positive width and height"));
        }
        let mut layers = 0usize;
        for (index, command) in self.commands.iter().enumerate() {
            let at = format!("/commands/{index}");
            let problem = match command {
                DrawCommand::BeginLayer {
                    opacity, filters, ..
                } => {
                    layers += 1;
                    fraction(*opacity)
                        .or_else(|| filters.iter().find_map(DrawFilter::first_invalid))
                }
                DrawCommand::EndLayer => match layers.checked_sub(1) {
                    Some(open) => {
                        layers = open;
                        None
                    }
                    None => Some("an endLayer needs an open beginLayer"),
                },
                DrawCommand::Fill { paint, .. } => paint.first_invalid(),
                DrawCommand::Stroke { paint, stroke, .. } => {
                    paint.first_invalid().or_else(|| stroke.first_invalid())
                }
                DrawCommand::Text {
                    paint,
                    stroke,
                    font,
                    ..
                } => paint
                    .first_invalid()
                    .or_else(|| stroke.as_ref().and_then(DrawStroke::first_invalid))
                    .or_else(|| (font.size < 0.0).then_some("a font size cannot be negative")),
                DrawCommand::TextBox {
                    paint,
                    font,
                    width,
                    height,
                    line_height,
                    anchor,
                    ..
                } => paint
                    .first_invalid()
                    .or_else(|| (font.size < 0.0).then_some("a font size cannot be negative"))
                    .or_else(|| {
                        [*width, *height, *line_height]
                            .iter()
                            .flatten()
                            .any(|length| *length < 0.0)
                            .then_some("a text box's sizes cannot be negative")
                    })
                    .or_else(|| {
                        anchor
                            .iter()
                            .any(|unit| !(0.0..=1.0).contains(unit))
                            .then_some("a text box's anchor lies in 0..=1")
                    }),
                DrawCommand::Image { image, opacity, .. } => {
                    fraction(*opacity).or_else(|| match image {
                        DrawImageSource::Drawing { drawing } => {
                            drawing.first_invalid().map(|(_, message)| message)
                        }
                        DrawImageSource::Asset { .. } => None,
                    })
                }
                DrawCommand::Save
                | DrawCommand::Restore
                | DrawCommand::Transform { .. }
                | DrawCommand::SetTransform { .. }
                | DrawCommand::Clip { .. }
                | DrawCommand::Clear { .. }
                | DrawCommand::Unsupported { .. } => None,
            };
            if let Some(message) = problem {
                return Some((at, message));
            }
        }
        (layers > 0).then(|| {
            (
                "/commands".to_owned(),
                "every beginLayer needs its endLayer",
            )
        })
    }
}

impl DrawPaint {
    fn first_invalid(&self) -> Option<&'static str> {
        let stops = match &self.source {
            DrawPaintSource::Color { color } => return fraction(self.opacity).or(rgba(color)),
            DrawPaintSource::LinearGradient { stops, .. }
            | DrawPaintSource::RadialGradient { stops, .. }
            | DrawPaintSource::ConicGradient { stops, .. } => stops,
        };
        fraction(self.opacity)
            .or_else(|| {
                stops
                    .iter()
                    .find_map(|stop| fraction(stop.offset).or(rgba(&stop.color)))
            })
            .or_else(|| self.shadow.as_ref().and_then(|shadow| rgba(&shadow.color)))
    }
}

impl DrawStroke {
    fn first_invalid(&self) -> Option<&'static str> {
        (self.width < 0.0 || self.miter_limit < 0.0 || self.dash.iter().any(|dash| *dash < 0.0))
            .then_some("stroke widths, miter limits and dashes cannot be negative")
    }
}

fn fraction(value: f64) -> Option<&'static str> {
    (!(0.0..=1.0).contains(&value)).then_some("opacities and stop offsets lie in 0..=1")
}

fn rgba(color: &str) -> Option<&'static str> {
    let digits = color.strip_prefix('#').unwrap_or_default();
    (digits.len() != 8
        || !digits
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
    .then_some("a drawing color is #rrggbbaa in lower case")
}

fn non_finite(value: &serde_json::Value, at: String) -> Option<String> {
    match value {
        serde_json::Value::Number(number) => {
            number.as_f64().is_none_or(|n| !n.is_finite()).then_some(at)
        }
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .find_map(|(index, item)| non_finite(item, format!("{at}/{index}"))),
        serde_json::Value::Object(fields) => fields
            .iter()
            .find_map(|(name, item)| non_finite(item, format!("{at}/{name}"))),
        // JSON has no non-finite numbers; the serializer writes them as null.
        serde_json::Value::Null => Some(at),
        serde_json::Value::Bool(_) | serde_json::Value::String(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_read_and_write_their_json_form() {
        let json = serde_json::json!({
            "source": "canvas-2d", "width": 300.0, "height": 150.0,
            "commands": [
                {"op": "setTransform", "matrix": [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]},
                {"op": "fill", "fillRule": "nonzero",
                 "path": {"segments": [{"kind": "move", "x": 0.0, "y": 0.0},
                                       {"kind": "line", "x": 10.0, "y": 0.0}, {"kind": "close"}]},
                 "paint": {"source": {"kind": "color", "color": "#ff0000ff"},
                           "opacity": 1.0, "blend": "source-over"}},
                {"op": "unsupported", "name": "filter", "reason": "a filter is not modeled"}
            ]
        });
        let drawing: Drawing = serde_json::from_value(json.clone()).expect("drawing");
        assert_eq!(drawing.commands.len(), 3);
        assert_eq!(serde_json::to_value(&drawing).expect("json"), json);
        assert_eq!(drawing.first_non_finite(), None);
    }

    #[test]
    fn out_of_range_values_are_found_with_their_pointer() {
        let paint = |color: &str, opacity| DrawPaint {
            source: DrawPaintSource::Color {
                color: color.into(),
            },
            opacity,
            blend: DrawBlend::SourceOver,
            shadow: None,
        };
        let fill = |paint| DrawCommand::Fill {
            path: DrawPath::default(),
            paint,
            fill_rule: DrawFillRule::Nonzero,
        };
        let drawing = |commands| Drawing {
            source: DrawingSource::Canvas2d,
            width: 10.0,
            height: 10.0,
            commands,
        };
        assert_eq!(
            drawing(vec![fill(paint("#000000ff", 1.0))]).first_invalid(),
            None
        );
        assert_eq!(
            drawing(vec![DrawCommand::Save, fill(paint("red", 1.0))])
                .first_invalid()
                .map(|(at, _)| at),
            Some("/commands/1".to_owned())
        );
        assert!(
            drawing(vec![fill(paint("#000000ff", 2.0))])
                .first_invalid()
                .is_some()
        );
        assert!(
            drawing(vec![DrawCommand::BeginLayer {
                opacity: 1.0,
                blend: DrawBlend::SourceOver,
                filters: Vec::new(),
            }])
            .first_invalid()
            .is_some()
        );
        let layer = |filter| {
            drawing(vec![
                DrawCommand::BeginLayer {
                    opacity: 1.0,
                    blend: DrawBlend::SourceOver,
                    filters: vec![filter],
                },
                DrawCommand::EndLayer,
            ])
            .first_invalid()
        };
        assert_eq!(layer(DrawFilter::Offset { dx: 1.0, dy: 2.0 }), None);
        assert!(
            layer(DrawFilter::Blur {
                std_deviation_x: -1.0,
                std_deviation_y: 1.0
            })
            .is_some()
        );
        assert!(
            layer(DrawFilter::ColorMatrix {
                values: vec![1.0; 4]
            })
            .is_some()
        );
        assert!(
            drawing(vec![DrawCommand::EndLayer])
                .first_invalid()
                .is_some()
        );
        let mut infinite = drawing(Vec::new());
        infinite.commands.push(DrawCommand::Transform {
            matrix: [1.0, 0.0, 0.0, f64::INFINITY, 0.0, 0.0],
        });
        assert_eq!(
            infinite.first_non_finite(),
            Some("/commands/0/matrix/3".to_owned())
        );
    }
}
