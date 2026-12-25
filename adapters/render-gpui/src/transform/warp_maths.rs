//! Matrix maths for warps: painter-scale conjugation, plane tests, similarities, the matrix to the
//! screen and the tangent affine map.

use super::depth_order;
use crate::warp_raster;
use dui_layout::BoxNode;
use dui_layout::transform::{self as t, BoxTransform, Homography, Matrix4};
use gpui::{Bounds, Pixels};

pub(super) fn local_rect(rect: Bounds<Pixels>) -> warp_raster::Rect {
    (
        f64::from(f32::from(rect.origin.x)),
        f64::from(f32::from(rect.origin.y)),
        f64::from(f32::from(rect.size.width)),
        f64::from(f32::from(rect.size.height)),
    )
}

pub(super) fn scaled(matrix: &Matrix4, scale: f64) -> Matrix4 {
    if scale == 1.0 {
        return *matrix;
    }
    let mut out = *matrix;
    // S · M · S⁻¹ with S = diag(s, s, s, 1): translations scale, perspective divides.
    for (row, cells) in out.iter_mut().enumerate() {
        for (column, cell) in cells.iter_mut().enumerate() {
            let left = if row < 3 { scale } else { 1.0 };
            let right = if column < 3 { 1.0 / scale } else { 1.0 };
            *cell *= left * right;
        }
    }
    out
}

pub(super) fn planar(m: &Matrix4) -> bool {
    m[2] == [0.0, 0.0, 1.0, 0.0] && (0..4).all(|row| row == 2 || m[row][2] == 0.0)
}

const TOLERANCE: f64 = 1e-9;

/// Whether a matrix leaves every point where it is, but for what rounding makes.
pub(super) fn changes_nothing(m: &Matrix4) -> bool {
    let cells = m.iter().flatten().zip(t::IDENTITY.iter().flatten());
    cells
        .into_iter()
        .all(|(cell, own)| (cell - own).abs() <= TOLERANCE)
}

/// Whether a matrix only moves points in their plane, or leaves them where they are.
pub(super) fn only_moves(m: &Matrix4) -> bool {
    let near = |cell: f64, own: f64| (cell - own).abs() <= TOLERANCE;
    planar(m)
        && t::affine(&t::plane(m)).is_some_and(|[a, b, c, d, ..]| {
            near(a, 1.0) && near(b, 0.0) && near(c, 0.0) && near(d, 1.0)
        })
}

/// `(horizontal scale, vertical scale, x, y)` when the homography is a translation with a
/// positive scale along each axis.
pub(super) fn along_axes(h: &Homography) -> Option<(f64, f64, f64, f64)> {
    let [a, b, c, d, e, f] = t::affine(h)?;
    (b.abs() <= TOLERANCE && c.abs() <= TOLERANCE && a > 0.0 && d > 0.0).then_some((a, d, e, f))
}

/// `(b, f)` of `y' = b · x + f`, when the homography turns `x` a quarter so that lines along
/// it run straight down or up.
pub(super) fn quarter_turn(h: &Homography) -> Option<(f64, f64)> {
    let [a, b, c, d, _, f] = t::affine(h)?;
    (a.abs() <= TOLERANCE && d.abs() <= TOLERANCE && b.abs() > TOLERANCE && c.abs() > TOLERANCE)
        .then_some((b, f))
}

/// `(scale, x, y)` when the homography is a translation with one positive scale.
pub(super) fn similarity(h: &Homography) -> Option<(f64, f64, f64)> {
    let (across, down, x, y) = along_axes(h)?;
    ((across - down).abs() <= TOLERANCE).then_some((across, x, y))
}

/// The map from the box's own coordinates to those around it, when its transform is painted at
/// painter `scale` with no transform around it. `None` when a child shares the box's 3D space.
pub(crate) fn flat_plane(
    node: &BoxNode,
    transform: &BoxTransform,
    scale: f32,
) -> Option<Homography> {
    let local = scaled(&transform.local, f64::from(scale));
    let step = t::around(&local, node.x, node.y, 0.0);
    let total = if transform.shares_depth {
        step
    } else {
        t::multiply(&FLATTEN, &step)
    };
    let children_share = node.children.iter().any(|child| {
        child
            .transform
            .as_ref()
            .is_some_and(|transform| transform.shares_depth)
    });
    (!children_share && depth_order(node).is_none()).then(|| t::plane(&total))
}

/// `(scale, x, y)` when the box's transform, painted at painter `scale` with no transform
/// around it, moves it in its own plane by a translation with one positive scale: its
/// boxes are then at `(x, y) + scale · p`, as [`crate::shared::project`] puts them. `None`
/// for any other transform, or when a child shares the box's 3D space.
pub(crate) fn similar(
    node: &BoxNode,
    transform: &BoxTransform,
    scale: f32,
) -> Option<(f64, f64, f64)> {
    similarity(&flat_plane(node, transform, scale)?)
}

const FLATTEN: Matrix4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The matrix from the untransformed coordinates of `node` to the screen, before the depth
/// is dropped. `base` is that of the box around it.
pub(super) fn accumulate(
    base: &Matrix4,
    node: &BoxNode,
    transform: &BoxTransform,
    scale: f64,
    (right, down): (f64, f64), // how far the box and its transform are moved before
) -> Matrix4 {
    let step = t::around(&scaled(&transform.local, scale), node.x, node.y, 0.0);
    let step = t::multiply(&t::translation(right, down, 0.0), &step);
    if transform.shares_depth {
        t::multiply(base, &step)
    } else {
        t::multiply(&t::multiply(base, &FLATTEN), &step)
    }
}

/// Whether the back of a box hides it. A box without a transform of its own in the 3D
/// context of a hidden box is a part of that box and goes with it.
pub(super) fn turned_away(transform: &BoxTransform, own: bool, parent: bool) -> bool {
    transform.back_face_hidden || (transform.shares_depth && !own && parent)
}

/// The affine map that agrees with `h` to first order at `p`.
pub(super) fn tangent(h: &Homography, p: (f64, f64)) -> Option<[f64; 6]> {
    let (x, y) = p;
    let (u, v) = t::map_point(h, x, y)?;
    let [a, b, c, d] = warp_raster::jacobian(h, p)?;
    Some([a, b, c, d, u - a * x - c * y, v - b * x - d * y])
}
