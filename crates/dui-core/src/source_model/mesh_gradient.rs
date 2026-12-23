//! Mesh gradients: colours at the points of a grid that may be bent.

use super::fill::{FillColorSpace, FillInterpolation};
use super::number::number;
use super::validate::text::is_hex_color;
use serde::{Deserialize, Serialize};

/// The most patches along a side.
const MOST: u32 = 64;

/// The surface between four neighbouring points is a patch whose sides are cubic Bézier
/// curves. The patches are painted row by row and over the ones before; outside of them there
/// is no paint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillMeshGradient {
    /// The patches side by side; one less than the points in a row.
    pub columns: u32,
    /// The patches one below the other.
    pub rows: u32,
    /// `(rows + 1) * (columns + 1)` points, row by row from the top left one.
    pub points: Vec<FillMeshPoint>,
    #[serde(default, skip_serializing_if = "FillMeshCurve::is_linear")]
    pub curve: FillMeshCurve,
    #[serde(default, skip_serializing_if = "FillMeshPatch::is_handles")]
    pub patch: FillMeshPatch,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpolation: Option<FillInterpolation>,
}

impl FillMeshGradient {
    /// What is wrong with it, each with its place in the paint.
    pub(super) fn invalid(&self) -> Vec<(String, &'static str)> {
        let mut found = Vec::new();
        for (name, count) in [("columns", self.columns), ("rows", self.rows)] {
            if !(1..=MOST).contains(&count) {
                found.push((name.to_owned(), "must be from 1 to 64"));
            }
        }
        let count = (u64::from(self.columns) + 1) * (u64::from(self.rows) + 1);
        if self.points.len() as u64 != count {
            let reason = "must have a point for each corner of the patches";
            found.push(("points".to_owned(), reason));
        }
        for (index, point) in self.points.iter().enumerate() {
            if !is_hex_color(&point.color) {
                let place = format!("points/{index}/color");
                found.push((place, "must be #rrggbb or #rrggbbaa"));
            }
            if !point.places().all(f64::is_finite) {
                let reason = "must lie at finite places";
                found.push((format!("points/{index}"), reason));
            }
        }
        if self.interpolation.is_some_and(|how| {
            use FillColorSpace as S;
            matches!(how.space, S::Lch | S::Oklch | S::Hsl | S::Hwb)
        }) {
            let reason = "a mesh mixes in a space without a hue";
            found.push(("interpolation/space".to_owned(), reason));
        }
        found
    }
}

/// What a patch makes of its four sides.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillMeshPatch {
    /// A Bézier surface: the handles of a corner span a parallelogram there. Colours run along
    /// the rows and then across them, and are not premultiplied.
    #[default]
    Handles,
    /// A mix of the sides (a Coons patch): what each pair of opposite sides gives, less what
    /// the corners give. A patch with four straight sides is two flat halves, on both sides of
    /// the line from its first corner to its last. Colours are such a mix of the runs along
    /// the sides, and are premultiplied.
    Sides,
}

impl FillMeshPatch {
    fn is_handles(&self) -> bool {
        *self == Self::Handles
    }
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

impl FillMeshPoint {
    fn places(&self) -> impl Iterator<Item = f64> {
        [self.left, self.top, self.right, self.bottom]
            .into_iter()
            .flatten()
            .flat_map(|handle| [handle.x, handle.y])
            .chain([self.x, self.y])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FillMeshHandle {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
}

/// How a colour runs from point to point along a row or a column of a mesh. The slope of a smooth run at a point is half the step between its neighbours.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillMeshCurve {
    #[default]
    Linear,
    /// The points at the ends stand in for the neighbours they lack.
    Smooth,
    /// Level at the ends and where a component turns, and no steeper than three times the
    /// smaller step beside a point, so it never runs past its points. In
    /// Oklab the components are the cube roots of the cone responses that its axes mix.
    SmoothLevel,
}

impl FillMeshCurve {
    fn is_linear(&self) -> bool {
        *self == Self::Linear
    }
}
