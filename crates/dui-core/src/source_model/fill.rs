//! Fill layers: paint, size, position and blending.

use super::length_sum::LengthSum;
use super::number::{number, numbers, optional_number};
use serde::{Deserialize, Serialize};

/// One background fill layer. Geometry fields are optional because they are meaningful
/// for image and gradient tiles but usually meaningless for a solid fill.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillLayer {
    pub paint: FillPaint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<FillSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<FillPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<FillRepeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<FillBox>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<FillBox>,
    /// Mask layers only: which channel of the image is the coverage. Absent means the image
    /// kind decides (`matchSource`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<MaskMode>,
    /// Mask layers only: how this layer combines with the layers below it. Absent means `add`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composite: Option<MaskComposite>,
    /// Fill layers only: how this layer mixes with the layers and the color below it inside
    /// the element's own background. Absent means `normal`.
    #[serde(default, rename = "blendMode", skip_serializing_if = "Option::is_none")]
    pub blend_mode: Option<FillBlendMode>,
    /// Image layers only: how many pixels of the picture stand on one length unit. Its
    /// natural size is its pixel size divided by this. Absent means 1.
    #[serde(
        default,
        serialize_with = "optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub resolution: Option<f64>,
    /// Image layers only: color filters the picture goes through, in order, before it mixes
    /// with what is below.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filter: Vec<FilterOperation>,
}

/// CSS Masking 1 mask-mode: the channel of a mask image that becomes its coverage.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MaskMode {
    Alpha,
    Luminance,
    /// Alpha for images and gradients; the referenced element's own mask channel for an
    /// SVG mask element.
    MatchSource,
}

/// CSS Masking 1 mask-composite, as the Porter-Duff operator of this layer (source) over the
/// layers below it (destination).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MaskComposite {
    Add,
    Subtract,
    Intersect,
    Exclude,
}

/// CSS Compositing 1 separable and non-separable blend modes for background layers.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillBlendMode {
    Normal,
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

/// One Filter Effects 1 filter function. Amounts are the computed values: a fraction where
/// the function takes a percentage, degrees for a hue rotation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FilterOperation {
    Brightness {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Contrast {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Grayscale {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    HueRotate {
        #[serde(serialize_with = "number")]
        degrees: f64,
    },
    Invert {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Opacity {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Saturate {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Sepia {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    /// The 20 numbers of a matrix by which red, green, blue and alpha between 0 and 1, and a
    /// constant 1, give each new channel (`feColorMatrix`, SwiftUI `ColorMatrix`, Compose
    /// `ColorFilter.colorMatrix`). Colors are straight sRGB and results are clamped.
    ColorMatrix {
        #[serde(serialize_with = "numbers")]
        values: Vec<f64>,
    },
    /// One color where alpha lies from `min` to `max`, and nothing elsewhere (SwiftUI
    /// `alphaThreshold`).
    AlphaThreshold {
        #[serde(serialize_with = "number")]
        min: f64,
        #[serde(serialize_with = "number")]
        max: f64,
        color: String,
    },
    /// A Gaussian blur whose standard deviation is `radius`.
    Blur { radius: LengthSum },
    /// A blurred, offset copy of the alpha channel in `color` drawn below the input. An
    /// absent color is the element's text color.
    DropShadow {
        x: LengthSum,
        y: LengthSum,
        blur: LengthSum,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<String>,
    },
    /// The picture of the border box pulled away from one edge, most of all beside it, as
    /// Android and Flutter show a scroller that is pulled past its end. Along each axis `s` is
    /// how much, from -1 to 1: a positive one holds the start edge (left or top), a negative
    /// one the end edge. The point at the share `y` of the length from the held edge shows the
    /// one at `1 / (1 + |s|) - (1 - y) / (1 + |s| (0.3 + 0.7 (1 - y)))`. What leaves the box is
    /// cut off.
    EdgeStretch {
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    /// The outermost pixels of the border box repeated past its edges by these lengths, and
    /// the pixel of a corner between two of them (Android `<extend>`).
    EdgeExtend {
        top: LengthSum,
        right: LengthSum,
        bottom: LengthSum,
        left: LengthSum,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FillPaint {
    /// A uniform colour over the layer's clip area.
    Solid { color: String },
    /// A linear colour interpolation. `angle` is degrees clockwise from upward.
    LinearGradient {
        #[serde(serialize_with = "number")]
        angle: f64,
        /// The line points at this corner and its angle follows the tile's aspect ratio, so
        /// the halfway colour crosses the two neighbouring corners. `angle` then holds the
        /// value for a square tile.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        corner: Option<FillCorner>,
        stops: Vec<FillColorStop>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        repeating: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interpolation: Option<FillInterpolation>,
    },
    /// A radial colour interpolation around `center`.
    RadialGradient {
        shape: FillRadialShape,
        extent: FillRadialExtent,
        /// Explicit radii. When present they replace `extent`; percentages are proportional
        /// to the tile's width and height.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        radius: Option<FillRadius>,
        center: FillPosition,
        stops: Vec<FillColorStop>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        repeating: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interpolation: Option<FillInterpolation>,
    },
    /// A conic colour interpolation around `center`, starting at `from_angle` degrees
    /// clockwise from upward.
    ConicGradient {
        #[serde(rename = "fromAngle", alias = "from_angle", serialize_with = "number")]
        from_angle: f64,
        center: FillPosition,
        stops: Vec<FillColorStop>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        repeating: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interpolation: Option<FillInterpolation>,
    },
    /// Colours at the points of a grid that may be bent. The surface between four
    /// neighbouring points is a cubic Bézier patch, painted row by row and over the patches
    /// before it; outside of the patches there is no paint.
    MeshGradient {
        /// The patches side by side; one less than the points in a row.
        columns: u32,
        /// The patches one below the other.
        rows: u32,
        /// `(rows + 1) * (columns + 1)` points, row by row from the top left one.
        points: Vec<FillMeshPoint>,
        #[serde(default, skip_serializing_if = "FillMeshCurve::is_linear")]
        curve: FillMeshCurve,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interpolation: Option<FillInterpolation>,
    },
    /// An image resource. Project assets remain source references; materialized archive
    /// bytes use the content-addressed `asset` form.
    Image { reference: FillImageReference },
}

/// One point of a mesh gradient. Places are shares of the tile's width and height.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillMeshPoint {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
    pub color: String,
    /// The Bézier handles of the edges to the neighbours, from the point itself. An absent
    /// handle lies a third of the way to the neighbour, so two of them make a straight edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<FillMeshHandle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<FillMeshHandle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<FillMeshHandle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<FillMeshHandle>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FillMeshHandle {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
}

/// How a colour runs through the points of a mesh, first along a row and then across the
/// rows. The slope of a smooth run at a point is half the step between its neighbours.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillMeshCurve {
    #[default]
    Linear,
    /// The points at the ends stand in for the neighbours they lack.
    Smooth,
    /// Level at the ends and where the colour turns, so it never runs past its points.
    SmoothLevel,
}

impl FillMeshCurve {
    fn is_linear(&self) -> bool {
        *self == Self::Linear
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillRadius {
    pub x: LengthSum,
    pub y: LengthSum,
}

/// The colour space a gradient blends its stops in. Absent means gamma-encoded sRGB.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillInterpolation {
    pub space: FillColorSpace,
    /// The way around the hue circle, for spaces with a hue. Absent means the shorter arc.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<FillHueDirection>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillColorSpace {
    Srgb,
    /// Linear light. Blending in CIE XYZ gives the same colours.
    SrgbLinear,
    DisplayP3,
    A98Rgb,
    ProphotoRgb,
    Rec2020,
    Lab,
    Oklab,
    Lch,
    Oklch,
    Hsl,
    Hwb,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillHueDirection {
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillRadialShape {
    Circle,
    Ellipse,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillRadialExtent {
    ClosestSide,
    FarthestSide,
    ClosestCorner,
    FarthestCorner,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FillImageReference {
    /// A project-relative asset path. Readers that cannot access project bytes keep it unrendered.
    Project { path: String },
    /// A content-addressed archive asset `asset-<sha256>.<extension>`.
    Asset {
        asset: String,
        sha256: String,
        bytes: u64,
    },
    /// A remote URL declared by source. Archive rendering must not fetch it.
    External { url: String },
}

/// One colour stop. Positions are lengths along the gradient line; percentages are
/// proportional to that line. Missing positions participate in even distribution.
/// Along a conic gradient, 100% is one full turn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillColorStop {
    /// Lowercase sRGB hex, `#rrggbb` or `#rrggbbaa`.
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<LengthSum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<LengthSum>,
    /// Where the halfway colour between this stop and the next one falls. Absent means the
    /// middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<LengthSum>,
}

/// The tile size of one fill layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FillSize {
    /// Use the paint's intrinsic size when it has one.
    Auto,
    /// Scale proportionally until the paint covers the positioning area.
    Cover,
    /// Scale proportionally until the whole paint fits inside the positioning area.
    Contain,
    /// As `Contain`, but never larger than the paint's intrinsic size.
    ScaleDown,
    /// Explicit axis sizes; an absent axis keeps intrinsic or proportional sizing.
    Explicit {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<LengthSum>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<LengthSum>,
    },
}

/// A position inside the positioning area. `alignment` is the fraction of leftover free
/// space placed before the paint (0 start, 0.5 centre, 1 end), plus an optional offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillPosition {
    pub x: FillAxisPosition,
    pub y: FillAxisPosition,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillAxisPosition {
    #[serde(serialize_with = "number")]
    pub alignment: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<LengthSum>,
}

/// How one fill layer tiles on each axis.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillRepeat {
    pub x: FillRepeatMode,
    pub y: FillRepeatMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillRepeatMode {
    Repeat,
    NoRepeat,
    Space,
    Round,
}

/// The element box used for positioning/origin or clipping.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillBox {
    BorderBox,
    PaddingBox,
    ContentBox,
    /// Mask layers only: the layer is not clipped to a box.
    NoClip,
}
