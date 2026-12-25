//! A Compose mesh lists the vertices it sets. The remaining grid points
//! are clear at the origin. Handles are vectors relative to their vertex.
use super::{layer, read};
use crate::{FactValue, foundation::number::six_decimals as short};
use dui_core::source_model as sm;
use serde::Deserialize;

#[derive(Default, Clone, Copy, Deserialize)]
struct Point {
    x: f64,
    y: f64,
}

impl Point {
    fn offset(self, from: Self) -> Self {
        Self {
            x: self.x - from.x,
            y: self.y - from.y,
        }
    }

    fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    fn handle(self) -> sm::FillMeshHandle {
        sm::FillMeshHandle {
            x: short(self.x),
            y: short(self.y),
        }
    }
}

#[derive(Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Vertex {
    row: usize,
    column: usize,
    position: Point,
    color: [u8; 4],
    left_control_point: Option<Point>,
    top_control_point: Option<Point>,
    right_control_point: Option<Point>,
    bottom_control_point: Option<Point>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Mesh {
    rows: usize,
    columns: usize,
    #[serde(default)]
    has_bicubic_color: bool,
    vertices: Vec<Vertex>,
}

struct Grid {
    stride: usize,
    vertices: Vec<Vertex>,
}

impl Grid {
    fn point(&self, index: usize) -> sm::FillMeshPoint {
        let here = &self.vertices[index];
        let adjacent = |dy: isize, dx: isize| {
            let x = (index % self.stride).checked_add_signed(dx)?;
            let y = (index / self.stride).checked_add_signed(dy)?;
            if x >= self.stride {
                return None;
            }
            Some(self.vertices.get(y * self.stride + x)?.position)
        };
        let handle = |given: Option<Point>, dy: isize, dx: isize| {
            if let Some(point) = given {
                return Some(point.handle());
            }
            let next = adjacent(dy, dx)?;
            let previous = adjacent(-dy, -dx).unwrap_or(here.position);
            let line = next.offset(previous);
            let distance = line.length();
            if distance == 0. {
                return Some(Point::default().handle());
            }
            let reach = 0.33 * next.offset(here.position).length() / distance;
            Some(
                Point {
                    x: line.x * reach,
                    y: line.y * reach,
                }
                .handle(),
            )
        };
        sm::FillMeshPoint {
            x: short(here.position.x),
            y: short(here.position.y),
            color: format!("#{:08x}", u32::from_be_bytes(here.color)),
            left: handle(here.left_control_point, 0, -1),
            top: handle(here.top_control_point, -1, 0),
            right: handle(here.right_control_point, 0, 1),
            bottom: handle(here.bottom_control_point, 1, 0),
        }
    }
}

pub fn compose_mesh(value: &FactValue) -> Option<sm::FillLayer> {
    let Mesh {
        rows,
        columns,
        has_bicubic_color,
        vertices,
    } = read(value)?;
    if !(1..=64).contains(&rows) || !(1..=64).contains(&columns) {
        return None;
    }
    let stride = columns + 1;
    let mut grid = Grid {
        stride,
        vertices: vec![Vertex::default(); stride * (rows + 1)],
    };
    for v in vertices {
        if v.column > columns || v.row > rows {
            return None;
        }
        let index = v.row * stride + v.column;
        grid.vertices[index] = v;
    }
    let points = (0..grid.vertices.len()).map(|i| grid.point(i)).collect();
    let mesh = sm::FillMeshGradient {
        rows: rows as u32,
        columns: columns as u32,
        points,
        curve: if has_bicubic_color {
            sm::FillMeshCurve::Smooth
        } else {
            sm::FillMeshCurve::Linear
        },
        patch: sm::FillMeshPatch::Handles,
        interpolation: Some(sm::FillInterpolation {
            space: sm::FillColorSpace::Oklab,
            hue: None,
        }),
    };
    Some(layer(sm::FillPaint::MeshGradient(Box::new(mesh))))
}
