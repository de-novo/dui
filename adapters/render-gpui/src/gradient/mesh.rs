//! Mesh gradients: colours at the points of a grid that may be bent. A point of the tile is
//! looked up in the triangles of the patches, and its colour is mixed at its own place in the
//! patch, so the picture does not depend on how finely a patch is divided.
use super::{Channels, Space};
use crate::parse_fill_color;
use serde_json::Value;

/// The most triangles of a mesh, two for each step of a patch.
const MAX_TRIANGLES: usize = 131_072;
/// The length of a step in CSS pixels, and the least and most steps along a patch.
const STEP: f32 = 4.0;
const STEPS: (usize, usize) = (4, 64);
/// The tile is divided into this many cells a side, each with the triangles that touch it.
const CELLS: usize = 48;

type Point = [f32; 2];

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

fn cubic(p: [f32; 4], t: f32) -> f32 {
    let s = 1.0 - t;
    s * s * s * p[0] + 3.0 * s * s * t * p[1] + 3.0 * s * t * t * p[2] + t * t * t * p[3]
}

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

#[derive(Clone, Copy, PartialEq)]
enum Curve {
    Linear,
    Smooth,
    SmoothLevel,
}

impl Curve {
    fn read(paint: &Value) -> Option<Self> {
        match paint.get("curve").and_then(Value::as_str) {
            None | Some("linear") => Some(Self::Linear),
            Some("smooth") => Some(Self::Smooth),
            Some("smoothLevel") => Some(Self::SmoothLevel),
            Some(_) => None,
        }
    }

    /// The slope between a point's neighbours. One at an end lacks a neighbour.
    fn slope(self, before: Option<f32>, at: f32, after: Option<f32>) -> f32 {
        match (self, before, after) {
            (Self::Linear, ..) => 0.0,
            (Self::Smooth, ..) => (after.unwrap_or(at) - before.unwrap_or(at)) / 2.0,
            (Self::SmoothLevel, Some(before), Some(after))
                if (at - before) * (after - at) > 0.0 =>
            {
                (after - before) / 2.0
            }
            (Self::SmoothLevel, ..) => 0.0,
        }
    }

    /// The value at `t` between two points, from those and the ones beside them.
    fn run(self, [before, from, to, after]: [Option<f32>; 4], t: f32) -> f32 {
        let (Some(from), Some(to)) = (from, to) else {
            return 0.0;
        };
        if self == Self::Linear {
            return from + (to - from) * t;
        }
        let start = self.slope(before, from, Some(to));
        let end = self.slope(Some(from), to, after);
        let s = 1.0 - t;
        from + t * t * (3.0 - 2.0 * t) * (to - from) + t * s * s * start - t * t * s * end
    }
}

pub(super) struct Mesh {
    columns: usize,
    rows: usize,
    colors: Vec<Channels>,
    curve: Curve,
    space: Space,
    size: (f32, f32),
    triangles: Vec<Triangle>,
    cells: Vec<Vec<u32>>,
}

impl Mesh {
    pub(super) fn new(paint: &Value, width: f32, height: f32) -> Option<Self> {
        let count = |name: &str| {
            let count = paint.get(name).and_then(Value::as_u64)?;
            (1..=64).contains(&count).then_some(count as usize)
        };
        let (columns, rows) = (count("columns")?, count("rows")?);
        let list = paint.get("points")?.as_array()?;
        let (space, _) = Space::read(paint)?;
        if list.len() != (columns + 1) * (rows + 1) || space.hue_channel().is_some() {
            return None;
        }
        let colors = list
            .iter()
            .map(|point| {
                let (red, green, blue, alpha) = parse_fill_color(point.get("color")?.as_str()?)?;
                let [red, green, blue, alpha] =
                    [red, green, blue, alpha].map(|channel| f32::from(channel) / 255.0);
                let [first, second, third] = space.encode([red, green, blue]);
                Some([first, second, third, alpha])
            })
            .collect::<Option<Vec<_>>>()?;
        let mut mesh = Self {
            columns,
            rows,
            colors,
            curve: Curve::read(paint)?,
            space,
            size: (width, height),
            triangles: Vec::new(),
            cells: vec![Vec::new(); CELLS * CELLS],
        };
        mesh.divide(&Grid::new(list, (columns, rows), (width, height))?);
        Some(mesh)
    }

    fn divide(&mut self, grid: &Grid) {
        let patches = self.columns * self.rows;
        let most = ((MAX_TRIANGLES / 2 / patches) as f32).sqrt() as usize;
        let steps = ((grid.longest_side() / STEP).ceil() as usize)
            .clamp(STEPS.0, STEPS.1)
            .min(most.max(1));
        for row in 0..self.rows {
            for column in 0..self.columns {
                let net = grid.net(column, row);
                let corner = |across: usize, down: usize| {
                    let patch = [across, down].map(|step| step as f32 / steps as f32);
                    Corner {
                        at: [0, 1].map(|axis| {
                            cubic(
                                net.map(|row| cubic(row.map(|p| p[axis]), patch[0])),
                                patch[1],
                            )
                        }),
                        patch,
                    }
                };
                for (across, down) in
                    (0..steps).flat_map(|across| (0..steps).map(move |down| (across, down)))
                {
                    let (first, last) = (corner(across, down), corner(across + 1, down + 1));
                    for third in [corner(across + 1, down), corner(across, down + 1)] {
                        self.insert(Triangle {
                            corners: [first, third, last],
                            of: (column, row),
                        });
                    }
                }
            }
        }
    }

    fn cell(&self, at: f32, length: f32) -> f32 {
        at / length * CELLS as f32
    }

    fn insert(&mut self, triangle: Triangle) {
        let range = |axis: usize, length: f32| {
            let places = triangle.corners.map(|corner| corner.at[axis]);
            let low = places.into_iter().fold(f32::INFINITY, f32::min) - 0.01;
            let high = places.into_iter().fold(f32::NEG_INFINITY, f32::max) + 0.01;
            let last = CELLS as f32 - 1.0;
            let from = self.cell(low, length).floor().max(0.0);
            let to = self.cell(high, length).floor().min(last);
            // A triangle beside the tile has an empty range.
            (from <= to).then_some(from as usize..to as usize + 1)
        };
        let (Some(across), Some(down)) = (range(0, self.size.0), range(1, self.size.1)) else {
            return;
        };
        let index = self.triangles.len() as u32;
        for row in down {
            for column in across.clone() {
                self.cells[row * CELLS + column].push(index);
            }
        }
        self.triangles.push(triangle);
    }

    /// The straight-alpha colour at a point of the tile. Alpha runs like the other channels.
    pub(super) fn color(&self, x: f32, y: f32) -> Channels {
        let (column, row) = (self.cell(x, self.size.0), self.cell(y, self.size.1));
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
        found.map_or([0.0; 4], |(of, place)| self.mix(of, place))
    }

    fn mix(&self, (column, row): (usize, usize), [u, v]: Point) -> Channels {
        // Along each of the four rows around the place, then across them.
        let near = |at: usize, last: usize| -> [Option<usize>; 4] {
            let after = at + 2;
            [
                at.checked_sub(1),
                Some(at),
                Some(at + 1),
                (after <= last).then_some(after),
            ]
        };
        let (columns, rows) = (near(column, self.columns), near(row, self.rows));
        let mixed: Channels = std::array::from_fn(|channel| {
            let line = rows.map(|row| {
                let row = row? * (self.columns + 1);
                let values =
                    columns.map(|column| Some(*self.colors.get(row + column?)?.get(channel)?));
                Some(self.curve.run(values, u))
            });
            self.curve.run(line, v)
        });
        let [red, green, blue] = self.space.decode([mixed[0], mixed[1], mixed[2]]);
        [red, green, blue, mixed[3]]
    }
}

/// The points of a mesh and their handles in the tile.
struct Grid {
    columns: usize,
    points: Vec<Point>,
    /// Left, top, right and bottom, from the point itself.
    handles: Vec<[Point; 4]>,
}

impl Grid {
    fn new(list: &[Value], (columns, rows): (usize, usize), size: (f32, f32)) -> Option<Self> {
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

    fn longest_side(&self) -> f32 {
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

    /// The control points of one patch. The inner ones complete the parallelogram of the
    /// handles at their corner.
    fn net(&self, column: usize, row: usize) -> [[Point; 4]; 4] {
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
        [
            [a, ax, bx, b],
            [ay, axy, bxy, by],
            [cy, cxy, dxy, dy],
            [c, cx, dx, d],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mesh(points: &[(f64, f64, &str)], columns: usize, more: Value) -> Mesh {
        let points = points
            .iter()
            .map(|(x, y, color)| json!({"x": x, "y": y, "color": color}))
            .collect::<Vec<_>>();
        let mut paint = json!({"kind": "meshGradient", "columns": columns,
            "rows": points.len() / (columns + 1) - 1, "points": points});
        for (name, value) in more.as_object().into_iter().flatten() {
            paint[name] = value.clone();
        }
        Mesh::new(&paint, 100.0, 100.0).expect("mesh")
    }

    fn close(actual: Channels, expected: Channels) {
        for (a, b) in actual.iter().zip(expected) {
            assert!((a - b).abs() < 0.004, "{actual:?} {expected:?}");
        }
    }

    #[test]
    fn colors_run_between_the_four_corners() {
        let square = [
            (0.0, 0.0, "#000000"),
            (1.0, 0.0, "#ff0000"),
            (0.0, 1.0, "#0000ff"),
            (1.0, 1.0, "#ff00ff00"),
        ];
        let mesh = mesh(&square, 1, json!({}));
        close(mesh.color(50.0, 0.5), [0.5, 0.0, 0.005, 0.9975]);
        close(mesh.color(25.0, 75.0), [0.25, 0.0, 0.75, 0.8125]);
        close(mesh.color(99.9, 99.9), [0.999, 0.0, 0.999, 0.002]);
    }

    #[test]
    fn a_smooth_run_differs_at_its_ends_and_where_it_turns() {
        let line = |curve: &str| {
            let row = |y: f64| {
                [
                    (0.0, y, "#000000"),
                    (0.5, y, "#cccccc"),
                    (1.0, y, "#000000"),
                ]
            };
            let points = [row(0.0), row(1.0)].concat();
            mesh(&points, 2, json!({"curve": curve})).color(25.0, 50.0)[0]
        };
        assert!((line("linear") - 0.4).abs() < 0.004);
        // The slope is 0.4 at the first point and none at the second.
        assert!((line("smooth") - 0.45).abs() < 0.004);
        assert!((line("smoothLevel") - 0.4).abs() < 0.004);
        let ends = mesh(
            &[
                (0.0, 0.0, "#000000"),
                (1.0, 0.0, "#ffffff"),
                (0.0, 1.0, "#000000"),
                (1.0, 1.0, "#ffffff"),
            ],
            1,
            json!({"curve": "smoothLevel"}),
        );
        assert!((ends.color(25.0, 50.0)[0] - 0.15625).abs() < 0.004);
    }

    #[test]
    fn level_runs_are_those_that_swiftui_drew() {
        // rules/controls/measured/swiftui-drawing.v1.json, `columns [0.0, 1.0, 0.5, 0.0]
        // smoothed`: 40 pixels with columns at 0, 10, 20 and 40.
        const DRAWN: [f32; 40] = [
            2., 16., 40., 72., 108., 147., 182., 215., 240., 252., 254., 250., 241., 229., 215.,
            200., 182., 165., 149., 135., 125., 117., 110., 102., 94., 85., 78., 68., 61., 52.,
            43., 37., 30., 23., 17., 12., 7., 4., 1., 0.,
        ];
        let row = |y: f64| {
            [
                (0.0, y, "#000000"),
                (0.25, y, "#ffffff"),
                (0.5, y, "#808080"),
                (1.0, y, "#000000"),
            ]
        };
        let points = [row(0.0), row(1.0)].concat();
        let mesh = mesh(&points, 3, json!({"curve": "smoothLevel"}));
        for (pixel, drawn) in DRAWN.iter().enumerate() {
            let own = mesh.color((pixel as f32 + 0.5) * 2.5, 50.0)[0] * 255.0;
            assert!((own - drawn).abs() <= 2.0, "{pixel}: {own} {drawn}");
        }
    }

    #[test]
    fn the_meshes_of_compose_have_the_pixels_that_it_drew() {
        // The desktop host mixes a color at the corners of triangles about 8 pixels apart and
        // fills them in sRGB, which is up to 12 levels off the exact color where a mix leaves
        // sRGB. An edge of the mesh is as coarse, so a few pixels beside it are not compared.
        let file = "../../rules/controls/measured/compose-drawing.v1.json";
        let text = std::fs::read_to_string(file).expect("measured file");
        let measured: Value = serde_json::from_str(&text).expect("measured facts");
        let meshes = measured["measured"]["meshes"].as_object().expect("meshes");
        for (name, facts) in meshes {
            let mesh = Mesh::new(&facts["paint"], 160.0, 160.0).expect("mesh");
            let rows = facts["argb"].as_array().expect("rows");
            let mut far = 0;
            for (row, line) in rows.iter().enumerate() {
                for (column, argb) in line.as_str().expect("row").split(' ').enumerate() {
                    let argb = u32::from_str_radix(argb, 16).expect("color");
                    let [alpha, red, green, blue] = argb.to_be_bytes().map(f32::from);
                    let own = mesh
                        .color(column as f32 * 10.0 + 5.5, row as f32 * 10.0 + 5.5)
                        .map(|channel| channel.clamp(0.0, 1.0) * 255.0);
                    // Weak pixels hold their color in few levels.
                    let inked = alpha.max(own[3]) / 255.0;
                    let away = [red - own[0], green - own[1], blue - own[2]]
                        .map(|channel| channel.abs() * inked)
                        .into_iter()
                        .fold((alpha - own[3]).abs(), f32::max);
                    far += usize::from(away > 12.0);
                }
            }
            assert!(far <= 2, "{name}: {far} pixels");
        }
    }

    #[test]
    fn a_bent_edge_leaves_the_tile_without_paint() {
        let points = json!([
            {"x": 0, "y": 0.5, "color": "#ff0000", "right": {"x": 0.25, "y": -0.5}},
            {"x": 1, "y": 0.5, "color": "#ff0000", "left": {"x": -0.25, "y": -0.5}},
            {"x": 0, "y": 1, "color": "#ff0000"},
            {"x": 1, "y": 1, "color": "#ff0000"},
        ]);
        let mesh = mesh(&[(0.0, 0.0, "#000000"); 4], 1, json!({ "points": points }));
        // The top of the edge is three quarters of the way to its handles.
        assert_eq!(mesh.color(50.0, 11.0)[3], 0.0);
        assert_eq!(mesh.color(50.0, 14.0)[3], 1.0);
        assert_eq!(mesh.color(2.0, 40.0)[3], 0.0);
    }
}
