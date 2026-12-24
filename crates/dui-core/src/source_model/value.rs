//! The style values of the model.

use super::clip_shape::ClipShapeClip;
use super::fill::{FillAxisPosition, FillLayer, FillPaint, FilterOperation};
use super::font::{FontFeatureSetting, FontVariationAxis};
use super::length::{Length, LengthExpressionNode, LengthUnit};
use super::length_sum::LengthSum;
use super::number::{is_false, number};
use super::text_shadow::TextShadowLayer;
use super::transform::TransformOperation;
use serde::{Deserialize, Serialize};

/// The winning declaration is known, but CSS math still needs a length basis.
/// Other unresolved reasons (such as uncertain cascade winners) are not this proof.
pub const PENDING_CSS_CALCULATION: &str = "CSS calculation requires cascade-time evaluation";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum StyleValue {
    Length {
        #[serde(serialize_with = "number")]
        value: f64,
        unit: LengthUnit,
    },
    /// A bounded CSS clamp() made of three literal lengths.
    Clamp {
        min: Length,
        preferred: Length,
        max: Length,
    },
    /// A typed CSS math-function expression whose result is a length or a
    /// length-resolving percentage. Subtraction and division are represented
    /// with the specification's Negate and Invert operator nodes.
    LengthExpression {
        expression: LengthExpressionNode,
    },
    /// Horizontal and vertical border spacing in the separated table borders model
    /// (CSS 2.1 §17.6.1). Literal lengths are dimension leaves so calculations keep
    /// the same typed tree as other length math.
    BorderSpacing {
        horizontal: LengthExpressionNode,
        vertical: LengthExpressionNode,
    },
    /// Shadows of the glyphs and their decorations, in back-to-front paint order.
    /// An empty list clears inherited shadows.
    TextShadows {
        layers: Vec<TextShadowLayer>,
    },
    /// Lowercase sRGB hex, `#rrggbb` or `#rrggbbaa`. `css` is the exact CSS
    /// computed-value serialization when a color was computed in a non-sRGB
    /// interpolation space; it is evidence for CSS renderers, while `value`
    /// remains the platform-neutral sRGB approximation.
    Color {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        css: Option<String>,
    },
    Number {
        #[serde(serialize_with = "number")]
        value: f64,
    },
    Keyword {
        value: String,
    },
    /// Ordered grid track definitions.
    Tracks {
        tracks: Vec<GridTrack>,
    },
    /// Rectangular matrix of named grid areas and unnamed null cells (`None`) per
    /// CSS Grid 1 §7.3. Every named area covers a single filled rectangle.
    GridAreas {
        rows: Vec<Vec<Option<String>>>,
    },
    /// Named grid-line or named-area placement per CSS Grid 1 §8.3:
    /// `<custom-ident>` (`index: None, span: false`),
    /// `<integer> <custom-ident>` (`index: Some(n), span: false`), or
    /// `span <integer>? <custom-ident>` (`span: true`).
    GridLine {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<i32>,
        #[serde(default, skip_serializing_if = "is_false")]
        span: bool,
    },
    /// Ordered paint-time transform operations. They do not move the layout box.
    Transforms {
        operations: Vec<TransformOperation>,
    },
    /// Ordered background fill layers in painter order: the first layer is farthest
    /// back and the last layer is closest to the content. An empty list is an explicit
    /// empty fill and resets earlier layers.
    FillLayers {
        layers: Vec<FillLayer>,
    },
    /// Filter functions in the order they apply. An empty list is `none`.
    Filters {
        operations: Vec<FilterOperation>,
    },
    /// One image used as content rather than as a background layer. Intrinsic
    /// dimensions and ratio are expansion resource evidence; their absence means
    /// the resource has not been proven, never a zero size.
    Image {
        paint: FillPaint,
        #[serde(
            default,
            rename = "intrinsicWidth",
            skip_serializing_if = "Option::is_none"
        )]
        intrinsic_width: Option<f64>,
        #[serde(
            default,
            rename = "intrinsicHeight",
            skip_serializing_if = "Option::is_none"
        )]
        intrinsic_height: Option<f64>,
        #[serde(
            default,
            rename = "intrinsicRatio",
            skip_serializing_if = "Option::is_none"
        )]
        intrinsic_ratio: Option<f64>,
    },
    /// Ordered clip shapes. Each entry clips the painted output of the element and its
    /// descendants to one shape, so several entries intersect. The list order does not
    /// change the result.
    ClipShape {
        clips: Vec<ClipShapeClip>,
    },
    /// Scroll-indicator thumb and track colors. Both colors use the same sRGB
    /// representation as [`StyleValue::Color`]; the optional CSS strings retain exact
    /// computed-value serializations for CSS renderers.
    ScrollbarColor {
        thumb: String,
        #[serde(default, rename = "thumbCss", skip_serializing_if = "Option::is_none")]
        thumb_css: Option<String>,
        track: String,
        #[serde(default, rename = "trackCss", skip_serializing_if = "Option::is_none")]
        track_css: Option<String>,
    },
    /// Sorted, de-duplicated glyph-shaping feature settings. Tags and values follow
    /// OpenType feature semantics; the list order is canonical and does not itself
    /// encode precedence.
    FontFeatures {
        settings: Vec<FontFeatureSetting>,
    },
    /// Sorted, de-duplicated font variation axis settings. Values are requests before
    /// font-specific clamping; shaping proves support and clamps against the selected font.
    FontVariationAxes {
        axes: Vec<FontVariationAxis>,
    },
    /// The alternating on/off lengths of a stroked outline's dash pattern (SVG 2
    /// §13.5.6). Odd-count lists are the written pattern; the doubling that makes the
    /// pattern even is a painting-time repetition of this same list, not model data.
    /// Entries are nonnegative lengths; percentages stay symbolic against the normalized
    /// diagonal of the current SVG viewport.
    DashPattern {
        dashes: Vec<LengthSum>,
    },
    /// An image cut into nine regions and drawn around a box (CSS Backgrounds 3 §5
    /// `border-image`, CSS Masking 1 `mask-border`). `slice` cuts the source by four inward
    /// offsets into four corners, four edges and a middle. `width` and `outset` place the
    /// drawing area: its outer edge is the border box moved out by `outset`, and its inner
    /// edge is `width` inside that. Corners are scaled into the corner regions, edges are
    /// stretched, tiled, rounded or spaced along their side as `repeat` says, and the
    /// middle is drawn only with `fill`.
    NineSlice {
        source: FillPaint,
        slice: Box<NineSliceEdges>,
        #[serde(default, skip_serializing_if = "is_false")]
        fill: bool,
        width: Box<NineSliceEdges>,
        outset: Box<NineSliceEdges>,
        repeat: NineSliceRepeatAxes,
    },
    /// The cut of a content image into nine parts (UIKit `capInsets` and
    /// `resizableImage(withCapInsets:resizingMode:)`, Core Animation `contentsCenter`,
    /// Flutter `centerSlice`). `slice` cuts the image as a nine-slice does: numbers are image
    /// pixels and percentages are of the image's size. The image is then drawn over the
    /// content box: the corners keep their natural size, the edges and the middle fill
    /// what is left between them as `repeat` says.
    ImageSlice {
        slice: Box<NineSliceEdges>,
        repeat: ImageSliceRepeatAxes,
    },
    /// A mirror image of the box's painting beside it: flipped across the side named by
    /// `direction`, moved `offset` further out (a percentage is of the box's size along
    /// that axis), and seen through `mask`, a nine-slice value, when there is one.
    Reflection {
        direction: ReflectionDirection,
        offset: Length,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mask: Option<Box<StyleValue>>,
    },
    /// A two-axis alignment point. `alignment` is the fraction of the positioning
    /// area's free space (0 start, 0.5 center, 1 end), plus an optional signed length
    /// offset. This is the `<position>` value reduced to axes.
    Position {
        x: FillAxisPosition,
        y: FillAxisPosition,
    },
    /// A design token, with its value when the adapter resolved it.
    Token {
        token: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resolved: Option<Box<StyleValue>>,
    },
    Unresolved {
        text: String,
        reason: String,
        /// Typed value for readers that understand the newer shape. The unresolved
        /// text remains the fallback for readers that do not.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refinement: Option<Box<StyleValue>>,
    },
}

/// The side of the border box a reflection is placed beyond.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReflectionDirection {
    Above,
    Below,
    Left,
    Right,
}

/// One edge amount of a nine-slice value. A number is a multiple: image pixels of the source
/// for a slice, and border widths for a width or an outset. A length is absolute; a
/// percentage is of the source size for a slice and of the drawing area for a width.
/// `auto` is a width taken from the slice, and is valid only there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NineSliceAmount {
    Number(#[serde(serialize_with = "number")] f64),
    Length(LengthSum),
    Keyword(NineSliceKeyword),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NineSliceKeyword {
    Auto,
}

/// The four edge amounts of a nine-slice value, in physical order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NineSliceEdges {
    pub top: NineSliceAmount,
    pub right: NineSliceAmount,
    pub bottom: NineSliceAmount,
    pub left: NineSliceAmount,
}

impl NineSliceEdges {
    pub fn iter(&self) -> impl Iterator<Item = &NineSliceAmount> {
        [&self.top, &self.right, &self.bottom, &self.left].into_iter()
    }
}

/// How the edge and middle slices fill their regions along one axis (CSS Backgrounds 3
/// §5.5): scaled to the region, tiled from its center, tiled after scaling to a whole count,
/// or tiled whole with the remainder shared between the tiles.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NineSliceRepeat {
    Stretch,
    Repeat,
    Round,
    Space,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NineSliceRepeatAxes {
    pub x: NineSliceRepeat,
    pub y: NineSliceRepeat,
}

/// How the edges and the middle of an image slice fill their regions along one axis: as a
/// nine-slice's do, or tiled whole from the region's start (UIKit, SwiftUI and the
/// horizontal axis of AppKit) or from its end (AppKit's vertical axis).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageSliceRepeat {
    Stretch,
    Repeat,
    Round,
    Space,
    RepeatStart,
    RepeatEnd,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImageSliceRepeatAxes {
    pub x: ImageSliceRepeat,
    pub y: ImageSliceRepeat,
}

/// One grid track in a `tracks` value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GridTrack {
    Length(LengthSum),
    Fraction(FractionTrack),
    Keyword(GridTrackKeyword),
    MinMax(MinMaxTrack),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FractionTrack {
    #[serde(serialize_with = "number")]
    pub fr: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GridTrackKeyword {
    Auto,
    MinContent,
    MaxContent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MinMaxTrack {
    pub min: Box<GridTrack>,
    pub max: Box<GridTrack>,
}
