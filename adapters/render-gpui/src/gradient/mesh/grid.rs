//! The points of a mesh and the surfaces between them.

use serde_json::Value;

pub(super) type Point = [f32; 2];

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

fn cubic(p: [f32; 4], t: f32) -> f32 {
    let s = 1.0 - t;
    s * s * s * p[0] + 3.0 * s * s * t * p[1] + 3.0 * s * t * t * p[2] + t * t * t * p[3]
}

/// The points of a mesh and their handles in the tile.
pub(super) struct Grid {
    columns: usize,
    points: Vec<Point>,
    /// Left, top, right and bottom, from the point itself.
    handles: Vec<[Point; 4]>,
}

impl Grid {
    pub(super) fn new(
        list: &[Value],
        (columns, rows): (usize, usize),
        size: (f32, f32),
    ) -> Option<Self> {
        let place = |value: &Value| {
            let read = |name: &str, length: f32| {
                Some(value.get(name)?.as_f64()? as f32 * length).filter(|value| value.is_finite())
            };
            Some([read("x", size.0)?, read("y", size.1)?])
        };
        let points = list.iter().map(place).collect::<Option<Vec<_>>>()?;
        let handles = list
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let (column, row) = (index % (columns + 1), index / (columns + 1));
                let sides = [
                    ("left", (column > 0).then(|| index - 1)),
                    ("top", (row > 0).then(|| index - columns - 1)),
                    ("right", (column < columns).then_some(index + 1)),
                    ("bottom", (row < rows).then_some(index + columns + 1)),
                ];
                let mut out = [[0.0; 2]; 4];
                for (handle, (name, neighbour)) in out.iter_mut().zip(sides) {
                    *handle = match (value.get(name), neighbour) {
                        (Some(given), _) => place(given)?,
                        (None, Some(other)) => {
                            [0, 1].map(|axis| (points[other][axis] - points[index][axis]) / 3.0)
                        }
                        (None, None) => [0.0; 2],
                    };
                }
                Some(out)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            columns,
            points,
            handles,
        })
    }

    pub(super) fn longest_side(&self) -> f32 {
        let distance = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]);
        let side = |index: usize, step: usize| {
            self.points
                .get(index + step)
                .map_or(0.0, |other| distance(self.points[index], *other))
        };
        (0..self.points.len())
            .flat_map(|index| [side(index, 1), side(index, self.columns + 1)])
            .fold(0.0, f32::max)
    }

    /// The control points of one patch.
    pub(super) fn net(&self, column: usize, row: usize) -> Net {
        const LEFT: usize = 0;
        const TOP: usize = 1;
        const RIGHT: usize = 2;
        const BOTTOM: usize = 3;
        let first = row * (self.columns + 1) + column;
        let below = first + self.columns + 1;
        let corner = |index: usize, across: usize, down: usize| {
            let (at, [x, y]) = (
                self.points[index],
                [across, down].map(|side| self.handles[index][side]),
            );
            (at, add(at, x), add(at, y), add(add(at, x), y))
        };
        let (a, ax, ay, axy) = corner(first, RIGHT, BOTTOM);
        let (b, bx, by, bxy) = corner(first + 1, LEFT, BOTTOM);
        let (c, cx, cy, cxy) = corner(below, RIGHT, TOP);
        let (d, dx, dy, dxy) = corner(below + 1, LEFT, TOP);
        Net([
            [a, ax, bx, b],
            [ay, axy, bxy, by],
            [cy, cxy, dxy, dy],
            [c, cx, dx, d],
        ])
    }
}

/// The control points of a patch, row by row. The inner ones complete the parallelogram of the
/// handles at their corner.
pub(super) struct Net([[Point; 4]; 4]);

impl Net {
    /// The surface that is the mix of the four sides: only the inner points differ.
    pub(super) fn mixed(mut self) -> Self {
        let p = self.0;
        // At the inner point beside a corner: `x` and `y` lead to it, `X` and `Y` to the far side.
        for (row, far_row) in [(0, 3), (3, 0)] {
            for (column, far_column) in [(0, 3), (3, 0)] {
                let (y, x) = (
                    if row == 0 { 1 } else { 2 },
                    if column == 0 { 1 } else { 2 },
                );
                self.0[y][x] = [0, 1].map(|axis| {
                    let at = |row: usize, column: usize| p[row][column][axis];
                    (6.0 * (at(row, x) + at(y, column))
                        + 3.0 * (at(far_row, x) + at(y, far_column))
                        - 4.0 * at(row, column)
                        - 2.0 * (at(row, far_column) + at(far_row, column))
                        - at(far_row, far_column))
                        / 9.0
                });
            }
        }
        self
    }

    /// Whether every side is straight and evenly run through.
    pub(super) fn is_flat(&self) -> bool {
        let p = &self.0;
        let even = |line: [Point; 4]| {
            [0, 1].into_iter().all(|axis| {
                let [from, near, far, to] = line.map(|point| point[axis]);
                let third = (to - from) / 3.0;
                let room = 1e-3 * third.abs().max(1e-3);
                (near - from - third).abs() < room && (to - far - third).abs() < room
            })
        };
        even(p[0]) && even(p[3]) && even(p.map(|row| row[0])) && even(p.map(|row| row[3]))
    }

    pub(super) fn at(&self, [u, v]: Point) -> Point {
        [0, 1].map(|axis| cubic(self.0.map(|row| cubic(row.map(|p| p[axis]), u)), v))
    }
}
