//! SwiftUI meshes mix their sides. An unspecified handle bisects the
//! directions of adjacent edges, with a third of the next edge's length.
use super::geometry::Point as P;
use crate::foundation::{color::color, number::six_decimals as round};
use dui_core::source_model as sm;
use serde_json::{Value as V, json};

const COUNT: &str = "a mesh gradient needs a point for each of its rows and columns";
const COLOR: &str = "a color of the mesh gradient was not recorded";
const HANDLE: &str = "a handle of the mesh gradient was not recorded";
const SIDES: [(&str, isize, isize); 4] = [
    ("leading", -1, 0),
    ("top", 0, -1),
    ("trailing", 1, 0),
    ("bottom", 0, 1),
];

fn ink(v: &V) -> Option<String> {
    color(&serde_json::from_value(v.clone()).ok()?)
}

fn handle(edge: P, before: P) -> Option<P> {
    let unit = |v: P| {
        if v.length() == 0. {
            v
        } else {
            v.times(1. / v.length())
        }
    };
    let tiny = |p: P| p.x.abs() < 1e-6 && p.y.abs() < 1e-6;
    let way = unit(before).plus(unit(edge));
    let h = unit(way).times(edge.length() / 3.);
    (!tiny(way) && !tiny(h.delta(edge.times(1. / 3.)))).then_some(h)
}

struct Grid<'a> {
    points: &'a [V],
    coordinates: Vec<P>,
    width: usize,
    height: usize,
    bent: bool,
    origin: P,
    size: P,
}

impl<'a> Grid<'a> {
    fn read(v: &'a V, absolute: bool) -> Result<Self, &'static str> {
        let width = v["width"].as_u64().ok_or(COUNT)? as usize;
        let height = v["height"].as_u64().ok_or(COUNT)? as usize;
        let points = v["points"].as_array().ok_or(COUNT)?;
        if width < 2 || height < 2 || width.checked_mul(height) != Some(points.len()) {
            return Err(COUNT);
        }
        let coordinates: Vec<P> = serde_json::from_value(v["points"].clone()).map_err(|_| COUNT)?;
        let bent = points
            .iter()
            .any(|p| SIDES.iter().any(|&(k, _, _)| !p[k].is_null()));
        let (mut origin, mut size) = (P::default(), P { x: 1., y: 1. });
        if absolute {
            origin = coordinates[0];
            let mut end = origin;
            for p in &coordinates {
                origin.x = origin.x.min(p.x);
                origin.y = origin.y.min(p.y);
                end.x = end.x.max(p.x);
                end.y = end.y.max(p.y);
            }
            size = end.delta(origin);
            if size.x == 0. {
                size.x = 1.
            }
            if size.y == 0. {
                size.y = 1.
            }
        }
        Ok(Self {
            points,
            coordinates,
            width,
            height,
            bent,
            origin,
            size,
        })
    }

    fn vertex(&self, i: usize, color: String) -> Result<sm::FillMeshPoint, &'static str> {
        let (x, y) = (i % self.width, i / self.width);
        let p = self.coordinates[i];
        let neighbor = |a: isize, b: isize| {
            let x = x.checked_add_signed(a)?;
            let y = y.checked_add_signed(b)?;
            if x >= self.width || y >= self.height {
                return None;
            }
            self.coordinates.get(y * self.width + x).copied()
        };
        let place = |p: P| sm::FillMeshHandle {
            x: round(p.x / self.size.x),
            y: round(p.y / self.size.y),
        };
        let one = |(key, dx, dy): (&str, isize, isize)| -> Result<_, &'static str> {
            let next = neighbor(dx, dy);
            let h = if self.bent {
                let control: P =
                    serde_json::from_value(self.points[i][key].clone()).map_err(|_| HANDLE)?;
                next.map(|_| control.delta(p))
            } else {
                next.zip(neighbor(-dx, -dy))
                    .and_then(|(n, b)| handle(n.delta(p), p.delta(b)))
            };
            Ok(h.map(place))
        };
        let sm::FillMeshHandle { x, y } = place(p.delta(self.origin));
        Ok(sm::FillMeshPoint {
            x,
            y,
            color,
            left: one(SIDES[0])?,
            top: one(SIDES[1])?,
            right: one(SIDES[2])?,
            bottom: one(SIDES[3])?,
        })
    }

    fn gradient(&self, v: &V) -> Result<sm::FillMeshGradient, &'static str> {
        let colors = v["colors"].as_array().ok_or(COLOR)?;
        if colors.len() != self.points.len() {
            return Err(COLOR);
        }
        let colors = colors
            .iter()
            .map(ink)
            .collect::<Option<Vec<_>>>()
            .ok_or(COLOR)?;
        let points = colors
            .into_iter()
            .enumerate()
            .map(|(i, c)| self.vertex(i, c))
            .collect::<Result<_, _>>()?;
        Ok(sm::FillMeshGradient {
            columns: (self.width - 1) as u32,
            rows: (self.height - 1) as u32,
            points,
            curve: if v["smoothsColors"] == false {
                sm::FillMeshCurve::Linear
            } else {
                sm::FillMeshCurve::SmoothLevel
            },
            patch: sm::FillMeshPatch::Sides,
            interpolation: (v["colorSpace"] == "perceptual").then_some(sm::FillInterpolation {
                space: sm::FillColorSpace::Oklab,
                hue: None,
            }),
        })
    }
}

pub fn mesh(v: &V, source: bool) -> Result<V, &'static str> {
    let background = if v["background"].is_null() {
        None
    } else {
        Some(ink(&v["background"]).ok_or("the background of the mesh gradient was not recorded")?)
            .filter(|c| !c.ends_with("00"))
    };
    let grid = Grid::read(v, source)?;
    let gradient = grid.gradient(v)?;
    if source {
        let paint = json!({"kind":"meshGradient","x":grid.origin.x,"y":grid.origin.y,"width":grid.size.x,"height":grid.size.y,"gradient":gradient});
        return Ok(if let Some(color) = background {
            json!({"kind":"composite","destination":{"kind":"color","color":color},"source":paint,"blend":"source-over"})
        } else {
            paint
        });
    }
    let mut layers = vec![];
    if let Some(color) = background {
        layers.push(json!({"paint":{"kind":"solid","color":color}}))
    }
    layers.push(json!(super::layer(sm::FillPaint::MeshGradient(Box::new(
        gradient
    )))));
    Ok(json!({"kind":"fillLayers","layers":layers}))
}

pub fn points(v: &V) -> Option<V> {
    let args = |p: &V| p.get("arguments").cloned().unwrap_or_else(|| p.clone());
    let held = args(&v["locations"]);
    let get = |k: &str| v.get(k).or_else(|| held.get(k)).and_then(V::as_array);
    let point = |v: &V| {
        if v.is_array() {
            json!({"x":v[0],"y":v[1]})
        } else {
            v.clone()
        }
    };
    if let Some(items) = get("bezierPoints") {
        let mut points = vec![];
        for item in items {
            let given = args(item);
            let own = point(&given["position"]);
            let mut p = own.clone();
            if !p.is_object() {
                return None;
            }
            for (side, _, _) in SIDES {
                p[side] = point(given.get(format!("{side}ControlPoint")).unwrap_or(&own));
            }
            points.push(p)
        }
        Some(V::Array(points))
    } else {
        Some(V::Array(get("points")?.iter().map(point).collect()))
    }
}

pub fn view(v: &V) -> Option<V> {
    let mut input = v.clone();
    input["points"] = points(v)?;
    if v["colors"].is_null() {
        input["colors"] = v["resolvedColors"].clone()
    }
    mesh(&input, false).ok()
}
