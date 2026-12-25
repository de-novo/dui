//! A contour keeps its starting point and closing edge separate. Arcs
//! become at most four cubics before length or winding operations.
use dui_core::source_model::DrawSegment as S;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, TAU};

// (4 / 3) tan(π / 8). Native and Wasm libm round this tangent
// differently. Keep quarter arcs and circular corners identical.
pub(crate) const QUARTER_HANDLE: f64 = 0.552_284_749_830_793_3;

mod measure;
pub use measure::{Entry, contours, flatten, length, measured, parameter, point_at, trim};

#[derive(Default, Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn line(self) -> S {
        S::Line {
            x: self.x,
            y: self.y,
        }
    }

    pub fn start(self) -> S {
        S::Move {
            x: self.x,
            y: self.y,
        }
    }

    pub fn delta(self, from: Self) -> Self {
        Self {
            x: self.x - from.x,
            y: self.y - from.y,
        }
    }

    pub fn plus(self, p: Self) -> Self {
        Self {
            x: self.x + p.x,
            y: self.y + p.y,
        }
    }

    pub fn times(self, scale: f64) -> Self {
        Self {
            x: self.x * scale,
            y: self.y * scale,
        }
    }

    pub fn length(self) -> f64 {
        let m = self.x.abs().max(self.y.abs());
        if m == 0. {
            return 0.;
        }
        let (x, y) = (self.x / m, self.y / m);
        m * (x * x + y * y).sqrt()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contour {
    pub start: Point,
    pub parts: Vec<S>,
    pub closed: bool,
}

pub fn end(s: &S) -> Point {
    match *s {
        S::Move { x, y } | S::Line { x, y } | S::Quad { x, y, .. } | S::Cubic { x, y, .. } => {
            Point { x, y }
        }
        S::Arc { .. } | S::Close => Point::default(),
    }
}

pub fn sweep(start: f64, end: f64, ccw: bool) -> f64 {
    let full = if ccw { -TAU } else { TAU };
    let span = end - start;
    if span / full >= 1. {
        return full;
    }
    let turn = span % TAU;
    if turn / full < 0. { turn + full } else { turn }
}

fn arc(s: &S) -> Option<(Point, Vec<S>)> {
    let S::Arc {
        cx,
        cy,
        rx,
        ry,
        rotation,
        start,
        end,
        counterclockwise,
    } = *s
    else {
        return None;
    };
    let span = sweep(start, end, counterclockwise);
    let count = ((span.abs() / FRAC_PI_2 - 1e-9).ceil() as usize).max(1);
    let step = span / count as f64;
    let k = if step.abs() == FRAC_PI_2 {
        QUARTER_HANDLE.copysign(step)
    } else {
        4. / 3. * (step / 4.).tan()
    };
    let (sin, cos) = rotation.sin_cos();
    let at = |angle: f64, d: f64| {
        let (a, b) = angle.sin_cos();
        let (x, y) = (b - d * a, a + d * b);
        Point {
            x: cx + cos * rx * x - sin * ry * y,
            y: cy + sin * rx * x + cos * ry * y,
        }
    };
    let parts = (0..count)
        .map(|i| {
            let a = start + i as f64 * step;
            let b = a + step;
            let [p, q, r] = [at(a, k), at(b, -k), at(b, 0.)];
            S::Cubic {
                x1: p.x,
                y1: p.y,
                x2: q.x,
                y2: q.y,
                x: r.x,
                y: r.y,
            }
        })
        .collect();
    Some((at(start, 0.), parts))
}

impl Contour {
    fn open(start: Point) -> Self {
        Self {
            start,
            parts: vec![],
            closed: false,
        }
    }

    fn last(&self) -> Point {
        self.parts.last().map_or(self.start, end)
    }

    pub fn segments(self) -> impl Iterator<Item = S> {
        std::iter::once(self.start.start())
            .chain(self.parts)
            .chain(self.closed.then_some(S::Close))
    }

    fn reverse(mut self) -> Self {
        let mut next = self.start;
        for s in &mut self.parts {
            let Point { x, y } = std::mem::replace(&mut next, end(s));
            *s = match *s {
                S::Cubic { x1, y1, x2, y2, .. } => S::Cubic {
                    x1: x2,
                    y1: y2,
                    x2: x1,
                    y2: y1,
                    x,
                    y,
                },
                S::Quad { x1, y1, .. } => S::Quad { x1, y1, x, y },
                S::Line { .. } | S::Close | S::Arc { .. } | S::Move { .. } => S::Line { x, y },
            };
        }
        self.start = next;
        self.parts.reverse();
        self
    }
}

pub fn subpaths(segments: &[S]) -> Vec<Contour> {
    let mut out = vec![];
    let mut active = None::<Contour>;
    let mut pen = Point::default();
    for s in segments {
        match s {
            S::Move { .. } => {
                pen = end(s);
                out.extend(active.replace(Contour::open(pen)))
            }
            S::Close => {
                if let Some(mut path) = active.take() {
                    path.closed = true;
                    pen = path.start;
                    out.push(path);
                }
            }
            S::Arc { .. } => {
                if let Some((from, parts)) = arc(s) {
                    let c = active.get_or_insert_with(|| Contour::open(from));
                    if from != c.last() {
                        c.parts.push(from.line());
                    }
                    c.parts.extend(parts);
                }
            }
            S::Line { .. } | S::Quad { .. } | S::Cubic { .. } => active
                .get_or_insert_with(|| Contour::open(pen))
                .parts
                .push(s.clone()),
        }
    }
    out.extend(active);
    out
}

pub fn segments(paths: Vec<Contour>) -> Vec<S> {
    paths.into_iter().flat_map(Contour::segments).collect()
}

pub fn reverse(input: &[S]) -> Vec<S> {
    segments(
        subpaths(input)
            .into_iter()
            .rev()
            .map(Contour::reverse)
            .collect(),
    )
}
