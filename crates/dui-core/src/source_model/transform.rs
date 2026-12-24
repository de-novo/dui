//! Transform operations.

use super::length::Length;
use super::number::{number, optional_number};
use serde::{Deserialize, Serialize};

/// One ordered paint-time transform operation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TransformOperation {
    Translate(TranslateOperation),
    Scale(ScaleOperation),
    Rotate(RotateOperation),
    /// CSS Transforms 1 §12 `skew()`, `skewX()` and `skewY()`.
    Skew(SkewOperation),
    /// CSS Transforms 1 §12 `matrix(a, b, c, d, e, f)`.
    Matrix(MatrixOperation),
    /// CSS Transforms 2 §12 `rotate3d()`, `rotateX()` and `rotateY()`.
    Rotate3d(Rotate3dOperation),
    /// CSS Transforms 2 §12 `perspective()`.
    Perspective(PerspectiveOperation),
    /// CSS Transforms 2 §12 `matrix3d()`.
    Matrix3d(Matrix3dOperation),
    /// Where the offset transform of CSS Motion Path 1 §2.7 composes among the other
    /// operations: after `transform` and before `scale`, `rotate` and `translate` in
    /// written order (CSS Transforms 2 §6). It is no transform by itself; layout computes
    /// the offset transform from the offset properties.
    Offset(OffsetOperation),
    /// A move by percentages of the content box of the element that establishes the containing
    /// block. Native transitions slide by such distances (Compose `slideIntoContainer`,
    /// Android `Slide` and `%p`); layout knows that box.
    TranslateInContainer(TranslateInContainerOperation),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranslateOperation {
    pub translate: TranslateAxes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranslateAxes {
    pub x: Length,
    pub y: Length,
    /// The depth translation of a 3D translation. Percentages are not allowed (CSS
    /// Transforms 2 §12); absent is zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<Length>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScaleOperation {
    pub scale: ScaleAxes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScaleAxes {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
    /// The depth factor of a 3D scale; absent is one.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub z: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RotateOperation {
    pub rotate: RotateDegrees,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RotateDegrees {
    #[serde(serialize_with = "number")]
    pub degrees: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkewOperation {
    pub skew: SkewDegrees,
}

/// Skew angles along the x and y axes, in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkewDegrees {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MatrixOperation {
    pub matrix: AffineMatrix,
}

/// A 2D affine matrix `[a c e; b d f; 0 0 1]`. `e` and `f` are CSS pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AffineMatrix {
    #[serde(serialize_with = "number")]
    pub a: f64,
    #[serde(serialize_with = "number")]
    pub b: f64,
    #[serde(serialize_with = "number")]
    pub c: f64,
    #[serde(serialize_with = "number")]
    pub d: f64,
    #[serde(serialize_with = "number")]
    pub e: f64,
    #[serde(serialize_with = "number")]
    pub f: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rotate3dOperation {
    pub rotate3d: RotateAxisDegrees,
}

/// A rotation around the direction vector `[x, y, z]`, clockwise when looking along it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RotateAxisDegrees {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
    #[serde(serialize_with = "number")]
    pub z: f64,
    #[serde(serialize_with = "number")]
    pub degrees: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PerspectiveOperation {
    pub perspective: PerspectiveDepth,
}

/// The viewer's distance from the plane. Without either it is infinite, the identity.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PerspectiveDepth {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<Length>,
    /// The distance as a multiple of the longer side of the box, in place of `distance`
    /// (SwiftUI `rotation3DEffect`, whose `perspective` is its inverse).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longer_sides: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Matrix3dOperation {
    /// The 16 values of CSS `matrix3d()` in written (column-major) order.
    pub matrix3d: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranslateInContainerOperation {
    pub translate_in_container: ContainerPercentages,
}

/// Percentages of the width and the height of a containing block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContainerPercentages {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
}

/// The place of the offset transform in a transform list.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OffsetOperation {
    pub offset: OffsetSlot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OffsetSlot {
    Path,
}
