//! Paint-time transforms of laid-out boxes (CSS Transforms 1 and 2).
//!
//! Transforms never move a layout box (CSS Transforms 1 §2): every [`BoxNode`] keeps its
//! layout position. A transformed box carries a [`BoxTransform`] with its own matrix in
//! border-box coordinates and the matrix accumulated over its ancestors, computed once
//! here, so every renderer and every geometry reader uses the same numbers.
//!
//! Matrices are 4×4, row-major, and act on column vectors (`p' = M p`). The operations of a
//! model transform list are in paint-time order, so the list `[a, b]` is the matrix `b · a`.

use crate::corner_radii::{self, CornerRadii};
use crate::engine::BoxNode;
use crate::style::{LayoutEnvironment, value_length_px};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A row-major 4×4 matrix acting on column vectors.
pub type Matrix4 = [[f64; 4]; 4];

/// A row-major 3×3 homography of the plane acting on column vectors `(x, y, 1)`.
pub type Homography = [[f64; 3]; 3];

pub const IDENTITY: Matrix4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The paint transform of one box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxTransform {
    /// The box's transform in its own border-box coordinates (the top-left border edge is
    /// the origin), with its transform origin and the perspective of its parent box applied.
    pub local: Matrix4,
    /// Whether the parent flattens this box into its plane (`transform-style: flat` or a
    /// grouping property on the parent). A box in a shared 3D context is not flattened.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shares_depth: bool,
    /// The back face is toward the viewer and `backface-visibility` is `hidden`: the box and
    /// everything flattened into it are not painted (CSS Transforms 2 §11).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub back_face_hidden: bool,
    /// The map from layout page coordinates on this box's plane to painted page
    /// coordinates, accumulated over all ancestors. Descendants without a transform of
    /// their own use the nearest ancestor's matrix.
    pub page: Homography,
    /// The same map before the final flattening onto the page, for a renderer that keeps a
    /// shared 3D context.
    pub page_depth: Matrix4,
    /// On the root of a 3D rendering context: the ids of all its planes, itself included, in
    /// back-to-front paint order (CSS Transforms 2 §6). Planes that paint nothing are listed
    /// too. Empty when the usual paint order by `zIndex` already is that order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depth_order: Vec<String>,
    /// Beside `depth_order`, the part of the page each pass paints in, as a convex polygon in
    /// painted page coordinates: a plane that crosses another is painted in two passes, one
    /// on each side of the line where they meet. An empty polygon is the whole plane. Empty
    /// when no plane is cut.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depth_clips: Vec<Vec<[f64; 2]>>,
}

pub fn multiply(a: &Matrix4, b: &Matrix4) -> Matrix4 {
    let mut out = [[0.0; 4]; 4];
    for (row, out_row) in out.iter_mut().enumerate() {
        for (column, cell) in out_row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    out
}

pub fn translation(x: f64, y: f64, z: f64) -> Matrix4 {
    let mut m = IDENTITY;
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

/// A uniform scale in the plane.
pub fn scaling(factor: f64) -> Matrix4 {
    let mut m = IDENTITY;
    m[0][0] = factor;
    m[1][1] = factor;
    m
}

/// A turn in the plane by `degrees`, clockwise on the screen, whose y axis points down.
pub fn turn(degrees: f64) -> Matrix4 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut m = IDENTITY;
    m[0][0] = cos;
    m[0][1] = -sin;
    m[1][0] = sin;
    m[1][1] = cos;
    m
}

/// A turn by `radians` about the x axis (`vertical: true`) or the y axis that takes a point
/// in front of the plane, at positive z, toward positive y or x.
pub fn tilt(radians: f64, vertical: bool) -> Matrix4 {
    let (sin, cos) = radians.sin_cos();
    let (along, depth) = if vertical { (1, 2) } else { (0, 2) };
    let mut m = IDENTITY;
    m[along][along] = cos;
    m[along][depth] = sin;
    m[depth][along] = -sin;
    m[depth][depth] = cos;
    m
}

/// `matrix` conjugated by a translation: the same transform written for coordinates
/// whose origin is `(x, y)` in the matrix's own coordinates.
pub fn around(matrix: &Matrix4, x: f64, y: f64, z: f64) -> Matrix4 {
    multiply(
        &multiply(&translation(x, y, z), matrix),
        &translation(-x, -y, -z),
    )
}

/// The perspective projection matrix for a viewer distance in px. CSS Transforms 2 §6:
/// a distance below one pixel is used as one pixel.
pub fn perspective(distance: f64) -> Matrix4 {
    let mut m = IDENTITY;
    m[3][2] = -1.0 / distance.max(1.0);
    m
}

/// The plane homography of a matrix: points `(x, y, 0, 1)` mapped and the depth dropped.
pub fn plane(matrix: &Matrix4) -> Homography {
    let pick = [0, 1, 3];
    let mut out = [[0.0; 3]; 3];
    for (row, &r) in pick.iter().enumerate() {
        for (column, &c) in pick.iter().enumerate() {
            out[row][column] = matrix[r][c];
        }
    }
    out
}

/// `[a, b, c, d, e, f]` when the homography is affine.
pub fn affine(h: &Homography) -> Option<[f64; 6]> {
    let tolerance = 1e-12;
    ((h[2][0]).abs() <= tolerance
        && (h[2][1]).abs() <= tolerance
        && (h[2][2] - 1.0).abs() <= tolerance)
        .then_some([h[0][0], h[1][0], h[0][1], h[1][1], h[0][2], h[1][2]])
}

/// Map a point through a homography; `None` when it lands at or behind the viewer.
pub fn map_point(h: &Homography, x: f64, y: f64) -> Option<(f64, f64)> {
    let w = h[2][0] * x + h[2][1] * y + h[2][2];
    (w > 1e-9).then(|| {
        (
            (h[0][0] * x + h[0][1] * y + h[0][2]) / w,
            (h[1][0] * x + h[1][1] * y + h[1][2]) / w,
        )
    })
}

fn determinant3(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn minor(m: &Matrix4, skip_row: usize, skip_column: usize) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    let mut row = 0;
    for (r, source) in m.iter().enumerate() {
        if r == skip_row {
            continue;
        }
        let mut column = 0;
        for (c, value) in source.iter().enumerate() {
            if c == skip_column {
                continue;
            }
            out[row][column] = *value;
            column += 1;
        }
        row += 1;
    }
    out
}

fn determinant4(m: &Matrix4) -> f64 {
    (0..4)
        .map(|c| {
            let sign = if c % 2 == 0 { 1.0 } else { -1.0 };
            sign * m[0][c] * determinant3(minor(m, 0, c))
        })
        .sum()
}

/// Whether the back face of a plane drawn with this matrix faces the viewer: the depth
/// component of the inverse matrix's z column is negative (CSS Transforms 2 §11).
pub fn back_face_visible(m: &Matrix4) -> bool {
    let det = determinant4(m);
    // The (2, 2) entry of the inverse is the (2, 2) cofactor over the determinant.
    det != 0.0 && determinant3(minor(m, 2, 2)) / det < 0.0
}

/// Resolves one length of a transform function: the length and the percentage basis.
pub trait LengthResolver {
    fn px(&self, length: &sm::Length, basis: f64) -> Option<f64>;
}

impl<F: Fn(&sm::Length, f64) -> Option<f64>> LengthResolver for F {
    fn px(&self, length: &sm::Length, basis: f64) -> Option<f64> {
        self(length, basis)
    }
}

/// The matrix of one transform function. `width` and `height` are the reference box
/// size that percentages resolve against.
pub fn operation_matrix(
    operation: &sm::TransformOperation,
    width: f64,
    height: f64,
    lengths: &impl LengthResolver,
) -> Option<Matrix4> {
    use sm::TransformOperation as T;
    let mut m = IDENTITY;
    match operation {
        T::Translate(op) => {
            m[0][3] = lengths.px(&op.translate.x, width)?;
            m[1][3] = lengths.px(&op.translate.y, height)?;
            if let Some(z) = &op.translate.z {
                m[2][3] = lengths.px(z, 0.0)?;
            }
        }
        T::Scale(op) => {
            m[0][0] = op.scale.x;
            m[1][1] = op.scale.y;
            m[2][2] = op.scale.z.unwrap_or(1.0);
        }
        T::Rotate(op) => {
            let (sin, cos) = op.rotate.degrees.to_radians().sin_cos();
            m[0][0] = cos;
            m[0][1] = -sin;
            m[1][0] = sin;
            m[1][1] = cos;
        }
        T::Skew(op) => {
            m[0][1] = op.skew.x.to_radians().tan();
            m[1][0] = op.skew.y.to_radians().tan();
        }
        T::Matrix(op) => {
            let a = &op.matrix;
            m[0][0] = a.a;
            m[1][0] = a.b;
            m[0][1] = a.c;
            m[1][1] = a.d;
            m[0][3] = a.e;
            m[1][3] = a.f;
        }
        T::Rotate3d(op) => {
            // CSS Transforms 2 §13.2 rotate3d(): the axis is normalized; a zero axis is the
            // identity.
            let r = &op.rotate3d;
            let length = (r.x * r.x + r.y * r.y + r.z * r.z).sqrt();
            if length == 0.0 || !length.is_finite() {
                return Some(m);
            }
            let (x, y, z) = (r.x / length, r.y / length, r.z / length);
            let half = r.degrees.to_radians() / 2.0;
            let sc = half.sin() * half.cos();
            let sq = half.sin() * half.sin();
            m[0][0] = 1.0 - 2.0 * (y * y + z * z) * sq;
            m[0][1] = 2.0 * (x * y * sq - z * sc);
            m[0][2] = 2.0 * (x * z * sq + y * sc);
            m[1][0] = 2.0 * (x * y * sq + z * sc);
            m[1][1] = 1.0 - 2.0 * (x * x + z * z) * sq;
            m[1][2] = 2.0 * (y * z * sq - x * sc);
            m[2][0] = 2.0 * (x * z * sq - y * sc);
            m[2][1] = 2.0 * (y * z * sq + x * sc);
            m[2][2] = 1.0 - 2.0 * (x * x + y * y) * sq;
        }
        T::Perspective(op) => {
            if let Some(distance) = &op.perspective.distance {
                m = perspective(lengths.px(distance, 0.0)?);
            } else if let Some(sides) = op.perspective.longer_sides {
                m = perspective(sides * width.max(height));
            }
        }
        T::Matrix3d(op) => {
            let values: &[f64; 16] = op.matrix3d.as_slice().try_into().ok()?;
            for (index, value) in values.iter().enumerate() {
                // matrix3d() lists the matrix column by column.
                m[index % 4][index / 4] = *value;
            }
        }
        // Only a place: the offset transform needs the box and its containing block.
        T::Offset(_) => {}
        // Needs the containing block too, which `TransformStyle::own_matrix` has.
        T::TranslateInContainer(_) => return None,
    }
    m.iter()
        .flatten()
        .all(|value| value.is_finite())
        .then_some(m)
}

/// The matrix of a transform list in paint-time order.
pub fn operations_matrix(
    operations: &[sm::TransformOperation],
    width: f64,
    height: f64,
    lengths: &impl LengthResolver,
) -> Option<Matrix4> {
    operations.iter().try_fold(IDENTITY, |matrix, operation| {
        Some(multiply(
            &operation_matrix(operation, width, height, lengths)?,
            &matrix,
        ))
    })
}

/// Whether a box takes transforms (CSS Transforms 1 §3, transformable element): every
/// box except a non-replaced inline box. Replaced elements are atomic inline-level boxes
/// even with `display: inline`. `blockified` says that the parent gives the box a block-level
/// display, whatever is declared; floats and out-of-flow boxes are too (CSS 2.1 §9.7).
pub(crate) fn transformable(
    style: &crate::style::ComputedStyle,
    tag: Option<&str>,
    blockified: bool,
) -> bool {
    let keyword = |property| match style.values.get(&property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.as_str()),
        _ => None,
    };
    let out_of_line = matches!(
        keyword(sm::StyleProperty::Position),
        Some("absolute" | "fixed")
    ) || keyword(sm::StyleProperty::Float).is_some_and(|side| side != "none");
    blockified
        || out_of_line
        || replaced(tag)
        || style.inherited_display.as_deref() != Some("inline")
}

pub(crate) fn replaced(tag: Option<&str>) -> bool {
    matches!(
        tag,
        Some(
            "img"
                | "svg"
                | "video"
                | "canvas"
                | "iframe"
                | "embed"
                | "object"
                | "input"
                | "select"
                | "textarea"
                | "audio"
                | "picture"
        )
    )
}

/// Whether a box forms a stacking context, and contains positioned descendants, because
/// of its transform, perspective, `preserve-3d` or motion path (CSS Transforms 1 §2,
/// CSS Transforms 2 §§5, 7, 8, CSS Motion Path 1 §2.1).
pub(crate) fn transform_stacking_context(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
) -> bool {
    let transformed = matches!(
        values.get(&sm::StyleProperty::Transform),
        Some(sm::StyleValue::Transforms { operations }) if !operations.is_empty()
    );
    let perspective = match values.get(&sm::StyleProperty::PerspectiveDistance) {
        None => false,
        Some(sm::StyleValue::Keyword { value }) => value != "none",
        Some(_) => true,
    };
    let shared = matches!(
        values.get(&sm::StyleProperty::TransformDepthMode),
        Some(sm::StyleValue::Keyword { value }) if value == "shared"
    );
    transformed || perspective || shared || crate::motion::has_path(values)
}

/// Whether a property other than `overflow` makes the box a group, so that its children
/// cannot leave its plane (CSS Transforms 2 §6.1). Containment does not.
fn groups_children(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> bool {
    use sm::StyleProperty as P;
    let translucent = matches!(
        values.get(&P::Opacity),
        Some(sm::StyleValue::Number { value }) if *value < 1.0
    );
    let is = |property, normal: &str| matches!(values.get(&property), Some(sm::StyleValue::Keyword { value }) if value != normal);
    let applies = |property| match values.get(&property) {
        None | Some(sm::StyleValue::Unresolved { .. }) => false,
        Some(sm::StyleValue::Keyword { value }) => value != "none",
        Some(sm::StyleValue::Filters { operations }) => !operations.is_empty(),
        Some(sm::StyleValue::ClipShape { clips }) => !clips.is_empty(),
        Some(sm::StyleValue::FillLayers { layers }) => !layers.is_empty(),
        Some(_) => true,
    };
    translucent
        || is(P::BlendMode, "normal")
        || is(P::Isolation, "auto")
        || [P::Filter, P::BackdropBlur, P::ClipShape, P::MaskLayers]
            .into_iter()
            .any(applies)
}

/// Whether a declaration outside the model groups the children of a box: a paint effect the
/// model has no value for, or the promise of a change to a grouping property.
fn unmodeled_group(style: &sm::UnmodeledStyle) -> bool {
    let text = style.substituted_value.as_deref().unwrap_or(&style.text);
    let value = text
        .split_once(':')
        .map_or(text, |(_, value)| value)
        .trim()
        .trim_end_matches(';')
        .to_ascii_lowercase();
    match style.css_property.as_str() {
        "will-change" => value.split(',').any(|name| {
            matches!(
                name.trim(),
                "opacity"
                    | "filter"
                    | "backdrop-filter"
                    | "clip-path"
                    | "mask"
                    | "mask-image"
                    | "mix-blend-mode"
                    | "isolation"
                    | "view-transition-name"
            )
        }),
        "view-transition-name" | "-webkit-box-reflect" => value != "none",
        _ => false,
    }
}

/// The ids of the elements that a declaration outside the model makes a group.
pub(crate) fn unmodeled_groups(root: &sm::Node) -> BTreeSet<String> {
    fn walk(node: &sm::Node, out: &mut BTreeSet<String>) {
        if let sm::Node::Element(element) = node {
            if element.unmodeled_style.iter().any(unmodeled_group) {
                out.insert(element.id.clone());
            }
            for child in element.visual_children() {
                walk(child, out);
            }
        } else {
            for child in node.children() {
                walk(child, out);
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(root, &mut out);
    out
}

/// The transform inputs of one element, kept from its computed style.
#[derive(Clone, Debug)]
pub(crate) struct TransformStyle {
    values: BTreeMap<sm::StyleProperty, sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
    /// The element that establishes the containing block, for an offset path.
    pub(crate) container: Option<crate::motion::ContainerRef>,
    /// A declaration outside the model makes the element a group.
    pub(crate) grouped: bool,
    /// The place among the siblings in paint order: `zIndex` where it applies.
    z: f64,
    /// The element draws nothing around its content.
    draws_nothing: bool,
}

const CORNER_SHAPES: [sm::StyleProperty; 4] = [
    sm::StyleProperty::CornerTopLeftShape,
    sm::StyleProperty::CornerTopRightShape,
    sm::StyleProperty::CornerBottomRightShape,
    sm::StyleProperty::CornerBottomLeftShape,
];

const TRANSFORM_INPUTS: &[sm::StyleProperty] = &[
    sm::StyleProperty::Transform,
    sm::StyleProperty::TransformOriginX,
    sm::StyleProperty::TransformOriginY,
    sm::StyleProperty::TransformOriginZ,
    sm::StyleProperty::TransformReferenceBox,
    sm::StyleProperty::PerspectiveDistance,
    sm::StyleProperty::PerspectiveOriginX,
    sm::StyleProperty::PerspectiveOriginY,
    sm::StyleProperty::TransformDepthMode,
    sm::StyleProperty::BackFaceVisibility,
    sm::StyleProperty::Opacity,
    sm::StyleProperty::OverflowX,
    sm::StyleProperty::OverflowY,
    sm::StyleProperty::BlendMode,
    sm::StyleProperty::Isolation,
    sm::StyleProperty::Filter,
    sm::StyleProperty::BackdropBlur,
    sm::StyleProperty::ClipShape,
    sm::StyleProperty::MaskLayers,
    sm::StyleProperty::OffsetPath,
    sm::StyleProperty::OffsetDistance,
    sm::StyleProperty::OffsetRotateMode,
    sm::StyleProperty::OffsetRotateAngle,
    sm::StyleProperty::OffsetAnchorX,
    sm::StyleProperty::OffsetAnchorY,
    sm::StyleProperty::OffsetPositionX,
    sm::StyleProperty::OffsetPositionY,
    // The corners of a containing block that a box-shaped offset path follows, next to
    // their radii.
    sm::StyleProperty::CornerTopLeftShape,
    sm::StyleProperty::CornerTopRightShape,
    sm::StyleProperty::CornerBottomRightShape,
    sm::StyleProperty::CornerBottomLeftShape,
    sm::StyleProperty::DepthAlignment,
];

impl TransformStyle {
    /// The inputs of an element, or `None` when nothing about it transforms or flattens, it
    /// keeps its place in paint order and it has no corner radius an offset path could follow.
    /// `item` is a flex or grid item, which `zIndex` applies to without a position.
    pub(crate) fn of(
        values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
        env: LayoutEnvironment,
        font_size: f64,
        item: bool,
    ) -> Option<Self> {
        let positioned = matches!(
            values.get(&sm::StyleProperty::Position),
            Some(sm::StyleValue::Keyword { value }) if value != "static"
        );
        let z = match values.get(&sm::StyleProperty::ZIndex) {
            Some(sm::StyleValue::Number { value }) if positioned || item => *value,
            _ => 0.0,
        };
        let kept: BTreeMap<_, _> = (TRANSFORM_INPUTS.iter().copied())
            .chain(corner_radii::properties())
            .filter_map(|property| Some((property, values.get(&property)?.clone())))
            .collect();
        let relevant = [
            sm::StyleProperty::Transform,
            sm::StyleProperty::PerspectiveDistance,
            sm::StyleProperty::TransformDepthMode,
            sm::StyleProperty::BackFaceVisibility,
        ]
        .iter()
        .any(|property| kept.contains_key(property))
            || crate::motion::has_path(&kept)
            || crate::depth_alignment::Depth::of(&kept).is_some();
        let rounded = corner_radii::properties().any(|property| {
            kept.get(&property).is_some_and(
                |value| !matches!(value, sm::StyleValue::Length { value, .. } if *value == 0.0),
            )
        });
        (relevant || rounded || z != 0.0).then_some(Self {
            values: kept,
            env,
            font_size,
            container: None,
            grouped: false,
            z,
            draws_nothing: crate::depth::empty::draws_nothing(values),
        })
    }

    /// Whether the element moves its box or shares depth, which makes it contain its
    /// positioned descendants.
    pub(crate) fn holds_descendants(&self) -> bool {
        transform_stacking_context(&self.values)
    }

    /// Whether the element keeps its children in its 3D rendering context, as declared.
    pub(crate) fn asks_for_depth(&self) -> bool {
        self.keyword(sm::StyleProperty::TransformDepthMode) == Some("shared")
    }

    /// The side of its container's depth the element is aligned to (`depthAlignment`).
    pub(crate) fn depth(&self) -> Option<crate::depth_alignment::Depth> {
        crate::depth_alignment::Depth::of(&self.values)
    }

    /// Whether the element has an offset path.
    pub(crate) fn has_motion(&self) -> bool {
        crate::motion::has_path(&self.values)
    }

    /// Whether a transform of the element depends on its containing block.
    pub(crate) fn needs_container(&self) -> bool {
        let depends =
            |operation: &_| matches!(operation, sm::TransformOperation::TranslateInContainer(_));
        self.has_motion() || self.operations().iter().any(depends)
    }

    /// The corner radii a box-shaped offset path of a contained box follows, or an
    /// error when a corner is not round.
    fn radii(&self) -> Result<CornerRadii, String> {
        for shape in CORNER_SHAPES {
            match self.values.get(&shape) {
                None => {}
                Some(sm::StyleValue::Number { value }) if *value == 1.0 => {}
                Some(_) => {
                    return Err("offsetPath: a containing block corner that is not round".into());
                }
            }
        }
        Ok(CornerRadii::of(&self.values))
    }

    fn keyword(&self, property: sm::StyleProperty) -> Option<&str> {
        match self.values.get(&property) {
            Some(sm::StyleValue::Keyword { value }) => Some(value),
            _ => None,
        }
    }

    fn operations(&self) -> &[sm::TransformOperation] {
        match self.values.get(&sm::StyleProperty::Transform) {
            Some(sm::StyleValue::Transforms { operations }) => operations,
            _ => &[],
        }
    }

    fn length(&self, value: Option<&sm::StyleValue>, basis: f64, absent: f64) -> Option<f64> {
        match value {
            None => Some(absent),
            Some(value) => value_length_px(value, self.env, self.font_size, basis)
                .filter(|value| value.is_finite()),
        }
    }

    fn resolver(&self) -> impl Fn(&sm::Length, f64) -> Option<f64> + '_ {
        |length, basis| {
            crate::style::length_px(length, self.env, self.font_size, basis)
                .filter(|value| value.is_finite())
        }
    }

    /// Whether this element flattens its children into its own plane. Grouping properties
    /// force flattening (CSS Transforms 2 §6.1).
    fn flattens_children(&self) -> bool {
        if self.keyword(sm::StyleProperty::TransformDepthMode) != Some("shared") {
            return true;
        }
        let clips = [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY]
            .iter()
            .any(|property| {
                self.keyword(*property)
                    .is_some_and(|value| value != "visible")
            });
        clips || self.grouped || groups_children(&self.values)
    }

    /// The perspective this element gives its children, in its own border-box coordinates.
    fn child_perspective(&self, node: &BoxNode) -> Result<Option<Matrix4>, String> {
        let distance = match self.values.get(&sm::StyleProperty::PerspectiveDistance) {
            None => return Ok(None),
            Some(sm::StyleValue::Keyword { value }) if value == "none" => return Ok(None),
            Some(value) => value_length_px(value, self.env, self.font_size, 0.0)
                .filter(|value| value.is_finite() && *value >= 0.0)
                .ok_or("perspectiveDistance: length is unresolved")?,
        };
        let x = self
            .length(
                self.values.get(&sm::StyleProperty::PerspectiveOriginX),
                node.width,
                node.width / 2.0,
            )
            .ok_or("perspectiveOriginX: length is unresolved")?;
        let y = self
            .length(
                self.values.get(&sm::StyleProperty::PerspectiveOriginY),
                node.height,
                node.height / 2.0,
            )
            .ok_or("perspectiveOriginY: length is unresolved")?;
        Ok(Some(around(&perspective(distance), x, y, 0.0)))
    }

    /// The element's transform around its origin, in its border-box coordinates.
    /// `container` is the laid-out element that establishes its containing block.
    pub(crate) fn own_matrix(
        &self,
        node: &BoxNode,
        container: Option<&crate::motion::Container>,
    ) -> Result<Option<Matrix4>, String> {
        let operations = self.operations();
        let motion = self.has_motion();
        if operations.is_empty() && !motion {
            return Ok(None);
        }
        // CSS Transforms 1 §7: `content-box` and `fill-box` use the content box of a CSS
        // box; the other values use its border box.
        let (left, top, width, height) = if matches!(
            self.keyword(sm::StyleProperty::TransformReferenceBox),
            Some("contentBox" | "fillBox")
        ) {
            let left = node.border.left + node.padding.left;
            let top = node.border.top + node.padding.top;
            (
                left,
                top,
                (node.width - left - node.border.right - node.padding.right).max(0.0),
                (node.height - top - node.border.bottom - node.padding.bottom).max(0.0),
            )
        } else {
            (0.0, 0.0, node.width, node.height)
        };
        let x = self
            .length(
                self.values.get(&sm::StyleProperty::TransformOriginX),
                width,
                width / 2.0,
            )
            .ok_or("transformOriginX: length is unresolved")?;
        let y = self
            .length(
                self.values.get(&sm::StyleProperty::TransformOriginY),
                height,
                height / 2.0,
            )
            .ok_or("transformOriginY: length is unresolved")?;
        let z = self
            .length(
                self.values.get(&sm::StyleProperty::TransformOriginZ),
                0.0,
                0.0,
            )
            .ok_or("transformOriginZ: length is unresolved")?;
        let (origin_x, origin_y) = (left + x, top + y);
        let offset = if motion {
            let lengths = |value: &sm::StyleValue, basis: f64| {
                value_length_px(value, self.env, self.font_size, basis)
                    .filter(|value| value.is_finite())
            };
            crate::motion::offset_matrix(&crate::motion::MotionInput {
                values: &self.values,
                lengths: &lengths,
                node,
                container,
                origin: (origin_x, origin_y),
            })?
        } else {
            None
        };
        if operations.is_empty() {
            return Ok(offset);
        }
        let placed = operations
            .iter()
            .any(|operation| matches!(operation, sm::TransformOperation::Offset(_)));
        if offset.is_some() && !placed {
            return Err(
                "offsetPath: the place of the offset transform among the transform operations is unknown"
                    .into(),
            );
        }
        // The offset transform is in border-box coordinates; the list composes around the
        // origin.
        let offset = offset.map(|offset| around(&offset, -origin_x, -origin_y, -z));
        let resolver = self.resolver();
        let mut matrix = IDENTITY;
        for operation in operations {
            let step = match operation {
                sm::TransformOperation::Offset(_) => offset.unwrap_or(IDENTITY),
                sm::TransformOperation::TranslateInContainer(op) => {
                    let (width, height) = container
                        .ok_or("transform: the containing block of the move is not laid out")?
                        .content_size();
                    let by = &op.translate_in_container;
                    translation(by.x / 100.0 * width, by.y / 100.0 * height, 0.0)
                }
                operation => operation_matrix(operation, width, height, &resolver)
                    .ok_or("transform: a length is unresolved")?,
            };
            matrix = multiply(&step, &matrix);
        }
        Ok(Some(around(&matrix, origin_x, origin_y, z)))
    }
}

#[derive(Clone, Copy)]
struct Parent<'a> {
    style: Option<&'a TransformStyle>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    /// Layout page coordinates to painted page coordinates, before final flattening.
    page: Matrix4,
    /// The accumulated matrix inside the current 3D rendering context.
    context: Matrix4,
    /// The 3D rendering context the children share, as an index into `Walk::scenes`.
    scene: Option<usize>,
    /// The plane the children lie in, as an index into the planes of that context.
    plane: Option<usize>,
}

/// What a walk over the box tree keeps between boxes.
#[derive(Default)]
struct Walk {
    /// The ancestors of the current box that can establish a containing block.
    ancestors: Vec<(String, crate::motion::Container)>,
    /// The 3D rendering contexts met so far, with the id of each root.
    scenes: Vec<(String, crate::depth::Scene)>,
    /// The matrices that fit a box into its parent ([`crate::subtree_fit`]), applied after
    /// the box's own transform.
    fits: BTreeMap<String, Matrix4>,
}

/// Attach the paint transform of every transformed box. Content of an `svg` element is
/// transformed by the vector renderer itself, so only the `svg` box takes part.
pub(crate) fn apply(
    root: &mut BoxNode,
    styles: &BTreeMap<String, TransformStyle>,
    fits: BTreeMap<String, Matrix4>,
) {
    let parent = Parent {
        style: None,
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
        page: IDENTITY,
        context: IDENTITY,
        scene: None,
        plane: None,
    };
    let mut walk = Walk {
        fits,
        ..Walk::default()
    };
    visit(root, parent, styles, &mut walk);
    let mut orders = BTreeMap::new();
    for (root_id, scene) in walk.scenes {
        if let Some(order) = scene_passes(&scene) {
            orders.insert(root_id, order);
        }
    }
    if !orders.is_empty() {
        place_depth_orders(root, &mut orders);
    }
}

/// The passes of a 3D rendering context: the plane ids back to front with the page part
/// each paints in. `None` when the usual paint order already is that order.
fn scene_passes(scene: &crate::depth::Scene) -> Option<Passes> {
    // A plane inside one that paints nothing still needs a pass of its own.
    let all_paint = scene.planes.iter().all(|plane| plane.paints());
    let planes = scene.in_paint_order();
    if planes.len() < 2 {
        return None;
    }
    let parts = match crate::depth::order(&planes) {
        Ok(parts) => parts,
        Err(reason) => return Some(Err(reason)),
    };
    let usual = parts
        .iter()
        .enumerate()
        .all(|(slot, part)| slot == part.plane && part.clip.is_none());
    if all_paint && usual {
        return None;
    }
    let on_page = |point: &crate::depth::Point| {
        let (x, y) = match &scene.page {
            Some(page) => map_point(page, point.0, point.1).unwrap_or(*point),
            None => *point,
        };
        [x, y]
    };
    let ids = parts
        .iter()
        .map(|part| planes[part.plane].id.clone())
        .collect();
    let clips: Vec<Vec<[f64; 2]>> = parts
        .iter()
        .map(|part| part.clip.iter().flatten().map(on_page).collect())
        .collect();
    let cut = clips.iter().any(|clip| !clip.is_empty());
    Some(Ok((ids, if cut { clips } else { Vec::new() })))
}

/// The plane ids of a context back to front, with the page part of each pass.
type Passes = Result<(Vec<String>, Vec<Vec<[f64; 2]>>), String>;

/// Give each 3D rendering context root its plane order, or report why it has none.
fn place_depth_orders(node: &mut BoxNode, orders: &mut BTreeMap<String, Passes>) {
    if let Some(order) = orders.remove(&node.id) {
        match (order, node.transform.as_mut()) {
            (Ok((order, clips)), Some(transform)) => {
                transform.depth_order = order;
                transform.depth_clips = clips;
            }
            (Ok(_), None) => {}
            (Err(reason), _) => node.unresolved.push(format!(
                "transformDepthMode: {reason}; its planes keep the order of zIndex"
            )),
        }
    }
    for child in &mut node.children {
        if orders.is_empty() {
            return;
        }
        place_depth_orders(child, orders);
    }
}

/// The painted extent of a plane: its box and every descendant flattened into it, in layout
/// page coordinates. Descendants that are planes of their own are left out.
fn plane_extent(node: &BoxNode) -> (f64, f64, f64, f64) {
    let mut extent = (node.x, node.y, node.x + node.width, node.y + node.height);
    for child in &node.children {
        if child.transform.as_ref().is_some_and(|t| t.shares_depth) {
            continue;
        }
        let (l, t, r, b) = plane_extent(child);
        extent = (
            extent.0.min(l),
            extent.1.min(t),
            extent.2.max(r),
            extent.3.max(b),
        );
    }
    extent
}

/// Find the laid-out containing block of a box whose transform depends on it among its ancestors.
fn container_of(
    style: &TransformStyle,
    ancestors: &[(String, crate::motion::Container)],
) -> Option<crate::motion::Container> {
    match style.container.as_ref()? {
        crate::motion::ContainerRef::Unknown => None,
        crate::motion::ContainerRef::Parent => {
            ancestors.last().map(|(_, container)| container.clone())
        }
        crate::motion::ContainerRef::Viewport => Some(crate::motion::Container::viewport(
            style.env.width,
            style.env.height,
        )),
        crate::motion::ContainerRef::Element(id) => ancestors
            .iter()
            .rev()
            .find(|(ancestor, _)| ancestor == id)
            .map(|(_, container)| container.clone()),
    }
}

fn visit(
    node: &mut BoxNode,
    parent: Parent<'_>,
    styles: &BTreeMap<String, TransformStyle>,
    walk: &mut Walk,
) {
    let style = styles.get(&node.id);
    let shares_depth = parent.style.is_some_and(|style| !style.flattens_children());
    let mut problems = Vec::new();
    let local = local_matrix(node, parent, style, walk, &mut problems);
    let flatten = if shares_depth {
        IDENTITY
    } else {
        let mut f = IDENTITY;
        f[2][2] = 0.0;
        f
    };
    let in_page = local.map(|local| around(&local, node.x, node.y, 0.0));
    let step = in_page.unwrap_or(IDENTITY);
    let page = multiply(&multiply(&parent.page, &flatten), &step);
    let context = if shares_depth {
        multiply(&parent.context, &step)
    } else {
        step
    };
    let hides_back = style.is_some_and(|style| {
        style.keyword(sm::StyleProperty::BackFaceVisibility) == Some("hidden")
    });
    let back_face_hidden = hides_back && back_face_visible(&context);
    let svg = node.tag.as_deref() == Some("svg");
    // CSS Transforms 2 §6: a box that keeps its children in 3D and is not in a context
    // itself establishes one; the boxes that share its depth are its planes.
    let flattens = style.is_none_or(TransformStyle::flattens_children) || svg;
    let (scene, plane_slot) = enter_scene(
        node,
        parent,
        style,
        walk,
        flattens,
        context,
        back_face_hidden,
    );
    if local.is_some() || back_face_hidden || scene.is_some() {
        node.transform = Some(Box::new(BoxTransform {
            local: local.unwrap_or(IDENTITY),
            shares_depth,
            back_face_hidden,
            page: plane(&page),
            page_depth: page,
            depth_order: Vec::new(),
            depth_clips: Vec::new(),
        }));
    }
    node.unresolved.extend(problems);
    if svg {
        return;
    }
    let next = Parent {
        style,
        x: node.x,
        y: node.y,
        width: node.width,
        height: node.height,
        page,
        context,
        scene: scene.filter(|_| !flattens),
        plane: plane_slot.map(|(_, index)| index),
    };
    // Only a box-shaped offset path of a contained box reads these corners.
    let radii = style.map(TransformStyle::radii).transpose();
    walk.ancestors
        .push((node.id.clone(), crate::motion::Container::of(node, radii)));
    crate::depth_alignment::align_children(node, styles);
    for child in &mut node.children {
        visit(child, next, styles, walk);
    }
    walk.ancestors.pop();
    if let Some((scene, index)) = plane_slot {
        walk.scenes[scene].1.planes[index].extent = plane_extent(node);
    }
}

/// The parent's perspective, written in this box's coordinates, then the box's own
/// transform with the ones layout placed on it underneath: its place on a wheel or around
/// a point, and the scale that fits it into its container.
fn local_matrix(
    node: &mut BoxNode,
    parent: Parent<'_>,
    style: Option<&TransformStyle>,
    walk: &Walk,
    problems: &mut Vec<String>,
) -> Option<Matrix4> {
    let perspective = match parent.style.map(|style| {
        style.child_perspective(&BoxNode::at((0.0, 0.0), (parent.width, parent.height)))
    }) {
        Some(Ok(matrix)) => matrix,
        Some(Err(problem)) => {
            problems.push(problem);
            None
        }
        None => None,
    };
    let container = style.and_then(|style| container_of(style, &walk.ancestors));
    let own = match style.map(|style| style.own_matrix(node, container.as_ref())) {
        Some(Ok(matrix)) => matrix,
        Some(Err(problem)) => {
            problems.push(problem);
            None
        }
        None => None,
    };
    // A transform layout placed on the box is under its own one. Like any transform, it
    // makes the box hold its positioned descendants (CSS Transforms 1 §2), which the painter
    // reads to keep them, and the box, under the clips around it.
    if node.placed_transform.is_some() {
        node.contains_positioned = crate::containing_block::PositionedContainer {
            absolute: true,
            fixed: true,
        };
    }
    let own = match (&node.placed_transform, own) {
        (None, own) => own,
        (Some(placed), own) => Some(multiply(placed, &own.unwrap_or(IDENTITY))),
    };
    let own = match (walk.fits.get(&node.id), own) {
        (None, own) => own,
        (Some(fit), own) => Some(multiply(fit, &own.unwrap_or(IDENTITY))),
    };
    let (dx, dy) = (node.x - parent.x, node.y - parent.y);
    match (perspective, own) {
        (None, None) => None,
        (perspective, own) => {
            let own = own.unwrap_or(IDENTITY);
            Some(match perspective {
                Some(perspective) => multiply(&around(&perspective, -dx, -dy, 0.0), &own),
                None => own,
            })
        }
    }
}

/// The 3D rendering context the box lies in, and its plane there.
fn enter_scene(
    node: &BoxNode,
    parent: Parent<'_>,
    style: Option<&TransformStyle>,
    walk: &mut Walk,
    flattens: bool,
    context: Matrix4,
    back_face_hidden: bool,
) -> (Option<usize>, Option<(usize, usize)>) {
    let shares_depth = parent.style.is_some_and(|style| !style.flattens_children());
    let scene = if shares_depth {
        parent.scene
    } else if !flattens {
        walk.scenes.push((
            node.id.clone(),
            crate::depth::Scene {
                planes: Vec::new(),
                page: Some(plane(&parent.page)),
            },
        ));
        Some(walk.scenes.len() - 1)
    } else {
        None
    };
    let plane_slot = scene.map(|scene| {
        let planes = &mut walk.scenes[scene].1.planes;
        planes.push(crate::depth::Plane {
            id: node.id.clone(),
            context,
            extent: (0.0, 0.0, 0.0, 0.0),
            hidden: back_face_hidden,
            // What is in a box that flattens its children is on its plane.
            empty: !flattens
                && style.is_some_and(|style| style.draws_nothing)
                && crate::depth::empty::holds_only_boxes(node),
            // The first plane is the root, which has no plane around it.
            parent: parent.plane.filter(|_| shares_depth).unwrap_or(0),
            z: style.map_or(0.0, |style| style.z),
        });
        (scene, planes.len() - 1)
    });
    (scene, plane_slot)
}

/// The painted bounding rectangle `(x, y, width, height)` of a box's border box through
/// its page matrix, or `None` when a corner lands at or behind the viewer.
pub fn painted_bounds(node: &BoxNode, page: &Homography) -> Option<(f64, f64, f64, f64)> {
    let corners = [
        (node.x, node.y),
        (node.x + node.width, node.y),
        (node.x, node.y + node.height),
        (node.x + node.width, node.y + node.height),
    ];
    let mut points = Vec::with_capacity(4);
    for (x, y) in corners {
        points.push(map_point(page, x, y)?);
    }
    let min_x = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    Some((min_x, min_y, max_x - min_x, max_y - min_y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(value: f64) -> sm::Length {
        sm::Length {
            value,
            unit: sm::LengthUnit::Px,
        }
    }

    fn resolve(length: &sm::Length, basis: f64) -> Option<f64> {
        match length.unit {
            sm::LengthUnit::Px => Some(length.value),
            sm::LengthUnit::Percent => Some(length.value * basis / 100.0),
            _ => None,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn written_order_composes_right_to_left() {
        // transform: translate(10px) rotate(90deg) is stored as [rotate, translate].
        let ops = vec![
            sm::TransformOperation::Rotate(sm::RotateOperation {
                rotate: sm::RotateDegrees { degrees: 90.0 },
            }),
            sm::TransformOperation::Translate(sm::TranslateOperation {
                translate: sm::TranslateAxes {
                    x: px(10.0),
                    y: px(0.0),
                    z: None,
                },
            }),
        ];
        let m = operations_matrix(&ops, 0.0, 0.0, &resolve).expect("matrix");
        let h = plane(&m);
        let (x, y) = map_point(&h, 1.0, 0.0).expect("point");
        assert!(close(x, 10.0) && close(y, 1.0), "{x} {y}");
    }

    #[test]
    fn percentages_use_the_reference_box() {
        let op = sm::TransformOperation::Translate(sm::TranslateOperation {
            translate: sm::TranslateAxes {
                x: sm::Length {
                    value: 50.0,
                    unit: sm::LengthUnit::Percent,
                },
                y: sm::Length {
                    value: -100.0,
                    unit: sm::LengthUnit::Percent,
                },
                z: None,
            },
        });
        let m = operation_matrix(&op, 200.0, 40.0, &resolve).expect("matrix");
        assert!(close(m[0][3], 100.0) && close(m[1][3], -40.0));
    }

    #[test]
    fn skew_matrix_and_matrix3d_match_the_specification() {
        let skew = sm::TransformOperation::Skew(sm::SkewOperation {
            skew: sm::SkewDegrees { x: 45.0, y: 0.0 },
        });
        let m = operation_matrix(&skew, 0.0, 0.0, &resolve).expect("skew");
        assert!(close(m[0][1], 1.0) && close(m[1][0], 0.0));
        let matrix = sm::TransformOperation::Matrix(sm::MatrixOperation {
            matrix: sm::AffineMatrix {
                a: 1.0,
                b: 2.0,
                c: 3.0,
                d: 4.0,
                e: 5.0,
                f: 6.0,
            },
        });
        let m = operation_matrix(&matrix, 0.0, 0.0, &resolve).expect("matrix");
        assert_eq!(affine(&plane(&m)), Some([1.0, 2.0, 3.0, 4.0, 5.0, 6.0]));
        let mut values = vec![0.0; 16];
        for (i, v) in values.iter_mut().enumerate() {
            *v = if i % 5 == 0 { 1.0 } else { 0.0 };
        }
        values[12] = 7.0; // column 4, row 1: x translation
        let m3 = sm::TransformOperation::Matrix3d(sm::Matrix3dOperation { matrix3d: values });
        let m = operation_matrix(&m3, 0.0, 0.0, &resolve).expect("matrix3d");
        assert!(close(m[0][3], 7.0));
    }

    #[test]
    fn rotate_x_without_perspective_flattens_to_a_vertical_scale() {
        let op = sm::TransformOperation::Rotate3d(sm::Rotate3dOperation {
            rotate3d: sm::RotateAxisDegrees {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                degrees: 60.0,
            },
        });
        let m = operation_matrix(&op, 0.0, 0.0, &resolve).expect("rotateX");
        let a = affine(&plane(&m)).expect("affine");
        assert!(close(a[0], 1.0) && close(a[3], 0.5), "{a:?}");
        assert!(!back_face_visible(&m));
        let flip = sm::TransformOperation::Rotate3d(sm::Rotate3dOperation {
            rotate3d: sm::RotateAxisDegrees {
                x: 0.0,
                y: 1.0,
                z: 0.0,
                degrees: 180.0,
            },
        });
        let m = operation_matrix(&flip, 0.0, 0.0, &resolve).expect("rotateY");
        assert!(back_face_visible(&m));
        // A planar mirror is not a back face.
        let mirror = sm::TransformOperation::Scale(sm::ScaleOperation {
            scale: sm::ScaleAxes {
                x: -1.0,
                y: 1.0,
                z: None,
            },
        });
        let m = operation_matrix(&mirror, 0.0, 0.0, &resolve).expect("mirror");
        assert!(!back_face_visible(&m));
    }

    #[test]
    fn perspective_projects_toward_the_origin() {
        // translateZ(50px) under perspective(100px) doubles planar distances.
        let m = multiply(&perspective(100.0), &translation(0.0, 0.0, 50.0));
        let (x, y) = map_point(&plane(&m), 10.0, 4.0).expect("point");
        assert!(close(x, 20.0) && close(y, 8.0), "{x} {y}");
        assert!(close(perspective(0.0)[3][2], -1.0));
    }

    #[test]
    fn a_distance_in_longer_sides_follows_the_box() {
        let depth = |longer_sides| {
            sm::TransformOperation::Perspective(sm::PerspectiveOperation {
                perspective: sm::PerspectiveDepth {
                    distance: None,
                    longer_sides,
                },
            })
        };
        for (width, height) in [(120.0, 80.0), (60.0, 120.0)] {
            let m = operation_matrix(&depth(Some(2.0)), width, height, &resolve);
            assert_eq!(m, Some(perspective(240.0)));
        }
        let none = operation_matrix(&depth(None), 120.0, 80.0, &resolve);
        assert_eq!(none, Some(IDENTITY));
    }
}
