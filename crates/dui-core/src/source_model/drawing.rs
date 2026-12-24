//! Pictures an app draws itself with drawing commands: Canvas 2D on the web, Compose
//! `DrawScope`, Android `Canvas`, SwiftUI `GraphicsContext`, Core Graphics, Flutter
//! `Canvas`, GTK snapshots and Win2D. Each of them is an ordered list of commands that
//! paint paths, text and images with a current transform, clip and layer stack, so one
//! list covers them all. Coordinates are in the drawing's own space, `width` by `height`
//! units mapped onto the element's content box.

mod check;
mod execution;
mod image;
mod mesh;
#[cfg(test)]
mod tests;

pub use execution::{
    ExecutedProgram, ExecutionTool, PictureExecution, ProgramArgument, ProgramEffect,
};
pub use image::{DrawImagePaint, DrawImageSource, DrawInterpolation, DrawTile};
pub use mesh::{DrawMesh, DrawMeshGradient};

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
    /// The light the commands are blended in. Colors stay written in sRGB.
    #[serde(default, skip_serializing_if = "DrawColorSpace::is_srgb")]
    pub color_space: DrawColorSpace,
    /// Present when the drawing stands in place of all the element paints, its own
    /// background, borders and shadows too, and not of its content alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces_element: Option<ReplacedElement>,
}

/// The place of a drawing that is all of its element's paint: its top left corner from that
/// of the element's border box, one unit a CSS pixel, and the size of the border box it was
/// made for. For a box of another size the picture has to be made again.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplacedElement {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The space colors are mixed in: gamma-encoded sRGB, or sRGB primaries in linear light
/// (CSS Color 4 `srgb-linear`, SwiftUI `ColorRenderingMode.linear`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DrawColorSpace {
    #[default]
    Srgb,
    SrgbLinear,
}

impl DrawColorSpace {
    pub fn is_srgb(&self) -> bool {
        *self == Self::Srgb
    }
}

impl Drawing {
    /// Whether the element's own content is painted among the commands.
    pub fn paints_content(&self) -> bool {
        self.commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Content))
    }

    /// Whether a program of the app made a picture of the drawing, or the drawing replaces
    /// its element.
    pub fn has_executed(&self) -> bool {
        let mut found = self.replaces_element.is_some();
        for command in &self.commands {
            command.each_image(&mut |image| {
                found |= match image {
                    DrawImageSource::Asset { execution, .. } => execution.is_some(),
                    DrawImageSource::Drawing { drawing, .. } => drawing.has_executed(),
                    DrawImageSource::Element { .. } => false,
                };
            });
        }
        found
    }

    /// The children of the element that commands draw as pictures, in the order they are
    /// first named.
    pub fn elements(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for command in &self.commands {
            command.each_image(&mut |image| {
                if let DrawImageSource::Element { element } = image
                    && !out.contains(&element.as_str())
                {
                    out.push(element);
                }
            });
        }
        out
    }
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
        /// Glyphs stand at their exact positions instead of the text system's steps of a
        /// pixel (SwiftUI `Text.Layout.DrawingOptions.disablesSubpixelQuantization`).
        #[serde(default, skip_serializing_if = "is_false")]
        exact_positions: bool,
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
        /// Only the characters from the first to before the second UTF-16 offset are
        /// painted, at their places in the whole paragraph (Compose
        /// `TextLayoutResult.fillPathForRange`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<[u32; 2]>,
        /// Present when the outline of the glyphs is stroked instead of filled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stroke: Option<DrawStroke>,
    },
    /// Another picture drawn into the rectangle `x`, `y`, `width`, `height`. A side that is
    /// absent has the picture's own length: its pixels divided by `pixelsPerUnit`, or the
    /// units of a drawing and the layout size of an element. The rectangle is placed so
    /// that its unit point `anchor` lies at `x`, `y`.
    #[serde(rename_all = "camelCase")]
    Image {
        image: DrawImageSource,
        x: f64,
        y: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<f64>,
        #[serde(default, skip_serializing_if = "is_origin")]
        anchor: [f64; 2],
        #[serde(default = "one", skip_serializing_if = "is_one")]
        pixels_per_unit: f64,
        /// The part of the picture that is drawn, `x y width height` in its own pixels or
        /// units; the whole picture when absent. A sprite of an atlas is such a part.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_rect: Option<[f64; 4]>,
        #[serde(default, skip_serializing_if = "DrawInterpolation::is_low")]
        interpolation: DrawInterpolation,
        opacity: f64,
        blend: DrawBlend,
    },
    /// The element's own content (its children and text), painted here among the commands:
    /// Compose `ContentDrawScope.drawContent`, Flutter `CustomPaint` between its painter and
    /// foreground painter. A drawing without this command stands in place of the content.
    Content,
    /// Starts a group that is composited as one picture when its `endLayer` comes.
    #[serde(rename_all = "camelCase")]
    BeginLayer {
        opacity: f64,
        blend: DrawBlend,
        /// Filters the layer's pixels pass through, in order, before it is composited.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        filters: Vec<DrawFilter>,
        /// The space the filters mix colors in.
        #[serde(default, skip_serializing_if = "DrawColorSpace::is_srgb")]
        filter_color_space: DrawColorSpace,
        /// A 3x3 matrix in rows that maps the filtered layer's points, as `[x y 1]` columns
        /// in the drawing's space, onto the drawing, with the division by the third
        /// component: a projective transform, which `transform` cannot say.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        projection: Option<[f64; 9]>,
    },
    EndLayer,
    /// A command the recorder saw but the model cannot express yet. A renderer reports it
    /// by name instead of drawing the picture without it.
    Unsupported {
        name: String,
        reason: String,
    },
}

impl DrawCommand {
    /// Calls `visit` for each picture the command draws or paints with.
    pub fn each_image<'a>(&'a self, visit: &mut dyn FnMut(&'a DrawImageSource)) {
        match self {
            Self::Image { image, .. } => visit(image),
            Self::Fill { paint, .. }
            | Self::Stroke { paint, .. }
            | Self::Text { paint, .. }
            | Self::TextBox { paint, .. } => paint.source.each_image(visit),
            Self::Save
            | Self::Restore
            | Self::Transform { .. }
            | Self::SetTransform { .. }
            | Self::Clip { .. }
            | Self::Clear { .. }
            | Self::Content
            | Self::BeginLayer { .. }
            | Self::EndLayer
            | Self::Unsupported { .. } => {}
        }
    }
}

impl DrawPaintSource {
    fn each_image<'a>(&'a self, visit: &mut dyn FnMut(&'a DrawImageSource)) {
        match self {
            Self::Image(paint) => visit(&paint.image),
            Self::Composite {
                destination,
                source,
                ..
            } => {
                destination.each_image(visit);
                source.each_image(visit);
            }
            Self::Color { .. }
            | Self::LinearGradient { .. }
            | Self::RadialGradient { .. }
            | Self::ConicGradient { .. }
            | Self::Mesh(_)
            | Self::MeshGradient(_)
            | Self::Backdrop => {}
        }
    }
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
    /// Whether the edges of what is painted are smoothed. Without it a pixel is painted
    /// whole when its center is inside.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub antialias: bool,
    /// Whether colors between two steps of the bitmap are dithered. It moves a component
    /// by less than one step of 8 bits.
    #[serde(default, skip_serializing_if = "is_false")]
    pub dither: bool,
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
        #[serde(
            default,
            rename = "colorSpace",
            skip_serializing_if = "DrawColorSpace::is_srgb"
        )]
        color_space: DrawColorSpace,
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
        #[serde(
            default,
            rename = "colorSpace",
            skip_serializing_if = "DrawColorSpace::is_srgb"
        )]
        color_space: DrawColorSpace,
    },
    /// Around `x`, `y`, starting at `angle` radians from the positive x axis.
    ConicGradient {
        angle: f64,
        x: f64,
        y: f64,
        stops: Vec<DrawStop>,
        #[serde(
            default,
            rename = "colorSpace",
            skip_serializing_if = "DrawColorSpace::is_srgb"
        )]
        color_space: DrawColorSpace,
    },
    /// Colors spread over triangles.
    Mesh(Box<DrawMesh>),
    /// Colors at the points of a grid that may be bent.
    MeshGradient(Box<DrawMeshGradient>),
    /// A picture as paint, repeated or continued past its rectangle.
    Image(Box<DrawImagePaint>),
    /// Two paints mixed by a blend mode before they are painted as one (Android
    /// `ComposeShader`, Compose `CompositeShader`).
    Composite {
        destination: Box<DrawPaintSource>,
        source: Box<DrawPaintSource>,
        blend: DrawBlend,
    },
    /// What the drawing holds so far under the shape (SwiftUI
    /// `GraphicsContext.Shading.backdrop`).
    Backdrop,
}

/// How a gradient continues past its ends, as SVG's `spreadMethod` names it: the end colors
/// (`pad`), the stops again (`repeat`), or the stops again in turn backwards (`reflect`);
/// or nothing at all past them (`decal`, as Android's tile mode names it).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawSpread {
    #[default]
    Pad,
    Repeat,
    Reflect,
    Decal,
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
    /// Every premultiplied component of the source times that of the destination, alpha
    /// too, with nothing where either has nothing (Compose, Android and Flutter `modulate`).
    Modulate,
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
        /// How the layer goes on past the drawing's edges for the blur, and in its result
        /// (Compose `TileMode`, Flutter `ImageFilter.blur`); not at all by default.
        #[serde(default, skip_serializing_if = "DrawTile::is_decal")]
        past: DrawTile,
    },
    /// Moves the pixels by `dx`, `dy` (`feOffset`).
    Offset { dx: f64, dy: f64 },
    /// A 4×5 matrix in rows, applied to the unpremultiplied sRGB components in 0..=1 with
    /// offsets in the same unit, and clamped (`feColorMatrix` in sRGB).
    ColorMatrix { values: Vec<f64> },
    /// A copy of the layer in one color, blurred and moved, under the layer (SwiftUI
    /// `GraphicsContext.Filter.shadow`, CSS `drop-shadow`).
    #[serde(rename_all = "camelCase")]
    Shadow {
        color: String,
        std_deviation: f64,
        dx: f64,
        dy: f64,
        /// The shadow lies over the layer instead of under it.
        #[serde(default, skip_serializing_if = "is_false")]
        above: bool,
        /// The layer itself is not drawn.
        #[serde(default, skip_serializing_if = "is_false")]
        only: bool,
        /// The shadow of what the layer leaves empty, inside the layer and around it. Above a
        /// layer and clipped to it, an inner shadow.
        #[serde(default, skip_serializing_if = "is_false")]
        inverted: bool,
    },
    /// Pixels with an alpha from `min` to `max` become `color`, all others transparent
    /// (SwiftUI `GraphicsContext.Filter.alphaThreshold`).
    AlphaThreshold { min: f64, max: f64, color: String },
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

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}

// `skip_serializing_if` hands over a reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_one(value: &f64) -> bool {
    *value == 1.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true(value: &bool) -> bool {
    *value
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

fn is_origin(anchor: &[f64; 2]) -> bool {
    *anchor == [0.0, 0.0]
}
