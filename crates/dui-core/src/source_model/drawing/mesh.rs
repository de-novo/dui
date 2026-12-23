//! Colors spread over triangles or over a bent grid.

use crate::source_model::FillMeshGradient;
use serde::{Deserialize, Serialize};

/// Colors at the corners of triangles, as the `drawVertices` of Compose, Android
/// and Flutter paint them. Inside a triangle the premultiplied sRGB colors
/// of its corners are weighted by the barycentric coordinates of the point. Where triangles
/// overlap the later one shows, and nothing is painted outside of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawMesh {
    /// `x y` in the space of the current transform.
    pub points: Vec<[f64; 2]>,
    /// One color for each point.
    pub colors: Vec<String>,
    /// The three points of each triangle, by index.
    pub triangles: Vec<[u32; 3]>,
}

impl DrawMesh {
    pub(super) fn first_invalid(&self) -> Option<&'static str> {
        if self.colors.len() != self.points.len() {
            return Some("a mesh has one color for each point");
        }
        if self
            .triangles
            .iter()
            .flatten()
            .any(|index| *index as usize >= self.points.len())
        {
            return Some("a triangle names points of its mesh");
        }
        self.colors
            .iter()
            .find_map(|color| super::check::rgba(color))
    }
}

/// The mesh gradient of a fill layer as the paint of a command. The shares of its points count
/// from a rectangle in the space of the current transform, and its paint may reach past that.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawMeshGradient {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub gradient: FillMeshGradient,
}

impl DrawMeshGradient {
    pub(super) fn first_invalid(&self) -> Option<&'static str> {
        if !(self.width > 0.0 && self.height > 0.0) {
            return Some("a mesh gradient has a rectangle with an area");
        }
        self.gradient
            .invalid()
            .first()
            .map(|_| "a mesh gradient has a grid of points with a color each")
    }
}
