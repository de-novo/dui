//! Mesh gradients: colours at the points of a grid that may be bent. A point is looked up in
//! the triangles of the patches, and its colour is mixed at its own place in the patch, so the
//! picture does not depend on how finely a patch is divided.

mod colors;
mod grid;

use super::Channels;
use colors::Colors;
use grid::{Grid, Point};
use serde_json::Value;

/// The most triangles of a mesh, two for each step of a patch.
const MAX_TRIANGLES: usize = 131_072;
/// The length of a step in CSS pixels, and the least and most steps along a patch.
const STEP: f32 = 4.0;
const STEPS: (usize, usize) = (4, 64);
/// The area is divided into this many cells a side, each with the triangles that touch it.
const CELLS: usize = 48;

/// One corner of a triangle: its place in the tile and in the patch.
#[derive(Clone, Copy)]
struct Corner {
    at: Point,
    patch: Point,
}

struct Triangle {
    corners: [Corner; 3],
    /// The patch by its column and row.
    of: (usize, usize),
}

impl Triangle {
    /// The place in the patch of a point of the tile, when the triangle covers it.
    fn place(&self, [x, y]: Point) -> Option<Point> {
        let [a, b, c] = self.corners;
        let cross = |p: Point, q: Point, r: Point| {
            (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        };
        let area = cross(a.at, b.at, c.at);
        if area.abs() < 1e-9 {
            return None;
        }
        let shares = [
            cross([x, y], b.at, c.at) / area,
            cross(a.at, [x, y], c.at) / area,
            cross(a.at, b.at, [x, y]) / area,
        ];
        // Neighbours share their edge without a gap.
        shares.iter().all(|share| *share >= -1e-4).then(|| {
            [0, 1].map(|axis| {
                let sum = shares[0] * a.patch[axis]
                    + shares[1] * b.patch[axis]
                    + shares[2] * c.patch[axis];
                sum.clamp(0.0, 1.0)
            })
        })
    }
}

pub(crate) struct Mesh {
    colors: Colors,
    triangles: Vec<Triangle>,
    /// The left top corner of the area that is looked up, and its size.
    area: (Point, Point),
    cells: Vec<Vec<u32>>,
}

/// The grid of points of a paint, by its columns and rows of patches.
fn size(paint: &Value) -> Option<(usize, usize)> {
    let count = |name: &str| {
        let count = paint.get(name).and_then(Value::as_u64)?;
        (1..=64).contains(&count).then_some(count as usize)
    };
    Some((count("columns")?, count("rows")?))
}

/// Whether the patches are mixes of their sides instead of surfaces of their handles.
fn mixes_sides(paint: &Value) -> Option<bool> {
    match paint.get("patch").and_then(Value::as_str) {
        None | Some("handles") => Some(false),
        Some("sides") => Some(true),
        Some(_) => None,
    }
}

impl Mesh {
    /// The mesh of a tile, without paint outside of it.
    pub(super) fn new(paint: &Value, width: f32, height: f32) -> Option<Self> {
        let mut mesh = Self::divided(paint, (width, height), 1.0)?;
        mesh.sort_into(([0.0; 2], [width, height]));
        Some(mesh)
    }

    /// The mesh whose shares count from an area of `width` by `height`, with all it paints
    /// outside of that. `detail` is how many CSS pixels a unit takes.
    pub(crate) fn whole(paint: &Value, (width, height): (f32, f32), detail: f32) -> Option<Self> {
        let mut mesh = Self::divided(paint, (width, height), detail)?;
        let places = mesh.triangles.iter().flat_map(|triangle| triangle.corners);
        let edge = |from: f32, choose: fn(f32, f32) -> f32| {
            let places = places.clone().map(|corner| corner.at);
            places.fold([from; 2], |edge, at| {
                [choose(edge[0], at[0]), choose(edge[1], at[1])]
            })
        };
        let first = edge(f32::INFINITY, f32::min);
        let last = edge(f32::NEG_INFINITY, f32::max);
        let size = [0, 1].map(|axis| (last[axis] - first[axis]).max(f32::MIN_POSITIVE));
        mesh.sort_into((first, size));
        Some(mesh)
    }

    fn divided(paint: &Value, (width, height): (f32, f32), detail: f32) -> Option<Self> {
        let (columns, rows) = size(paint)?;
        let list = paint.get("points")?.as_array()?;
        if list.len() != (columns + 1) * (rows + 1) {
            return None;
        }
        let sides = mixes_sides(paint)?;
        let mut mesh = Self {
            colors: Colors::read(paint, list, (columns, rows), sides)?,
            triangles: Vec::new(),
            area: ([0.0; 2], [0.0; 2]),
            cells: Vec::new(),
        };
        let grid = Grid::new(list, (columns, rows), (width, height))?;
        let most = ((MAX_TRIANGLES / 2 / (columns * rows)) as f32).sqrt() as usize;
        let steps = ((grid.longest_side() * detail / STEP).ceil() as usize)
            .clamp(STEPS.0, STEPS.1)
            .min(most.max(1));
        for (column, row) in (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row)))
        {
            let net = grid.net(column, row);
            let net = if sides { net.mixed() } else { net };
            let steps = if sides && net.is_flat() { 1 } else { steps };
            mesh.divide((column, row), &net, steps);
        }
        Some(mesh)
    }

    /// Adds the triangles of a patch, two for each step across and down.
    fn divide(&mut self, of: (usize, usize), net: &grid::Net, steps: usize) {
        let corner = |across: usize, down: usize| {
            let patch = [across, down].map(|step| step as f32 / steps as f32);
            let at = net.at(patch);
            Corner { at, patch }
        };
        for (across, down) in
            (0..steps).flat_map(|across| (0..steps).map(move |down| (across, down)))
        {
            let (first, last) = (corner(across, down), corner(across + 1, down + 1));
            for third in [corner(across + 1, down), corner(across, down + 1)] {
                let corners = [first, third, last];
                self.triangles.push(Triangle { corners, of });
            }
        }
    }

    fn cell(&self, at: f32, axis: usize) -> f32 {
        let (first, size) = self.area;
        (at - first[axis]) / size[axis] * CELLS as f32
    }

    /// Puts the triangles into the cells of the area that they touch.
    fn sort_into(&mut self, area: (Point, Point)) {
        self.area = area;
        let mut cells = vec![Vec::new(); CELLS * CELLS];
        for (index, triangle) in self.triangles.iter().enumerate() {
            let range = |axis: usize| {
                let places = triangle
                    .corners
                    .map(|corner| self.cell(corner.at[axis], axis));
                let low = places.into_iter().fold(f32::INFINITY, f32::min) - 0.01;
                let high = places.into_iter().fold(f32::NEG_INFINITY, f32::max) + 0.01;
                let last = CELLS as f32 - 1.0;
                let (from, to) = (low.floor().max(0.0), high.floor().min(last));
                // A triangle beside the area has an empty range.
                if from <= to {
                    from as usize..to as usize + 1
                } else {
                    0..0
                }
            };
            for (row, column) in range(1).flat_map(|row| range(0).map(move |column| (row, column)))
            {
                cells[row * CELLS + column].push(index as u32);
            }
        }
        self.cells = cells;
    }

    /// The straight-alpha colour at a point.
    pub(crate) fn color(&self, x: f32, y: f32) -> Channels {
        let (column, row) = (self.cell(x, 0), self.cell(y, 1));
        let range = 0.0..CELLS as f32;
        if !range.contains(&column) || !range.contains(&row) {
            return [0.0; 4];
        }
        // A later patch lies over the ones before it.
        let cell = &self.cells[row as usize * CELLS + column as usize];
        let found = cell.iter().rev().find_map(|index| {
            let triangle = &self.triangles[*index as usize];
            Some((triangle.of, triangle.place([x, y])?))
        });
        found.map_or([0.0; 4], |(of, place)| self.colors.at(of, place))
    }
}

#[cfg(test)]
mod tests;
