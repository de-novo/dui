//! Circular corner cuts share the available side with their neighbours.
use super::{
    geometry::Point as P,
    moves, only,
    outlines::{self, Size},
};
use dui_core::source_model::DrawSegment as S;
use serde_json::{Value as V, json};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub fn corners(v: &V) -> Option<V> {
    if v["shape"] != "PolygonShape" {
        return None;
    }
    let (shape, names) = match v["factory"].as_str()? {
        "pill"
            if only(v, &["shape", "factory", "smoothing"])
                && v["smoothing"].as_f64().unwrap_or_default() == 0. =>
        {
            return Some(json!({"shape":"RoundedCornerShape","corners":50}));
        }
        "rectangle" => (
            "RoundedCornerShape",
            ["topStart", "topEnd", "bottomEnd", "bottomStart"],
        ),
        "absoluteRectangle" => (
            "AbsoluteRoundedCornerShape",
            ["topLeft", "topRight", "bottomRight", "bottomLeft"],
        ),
        _ => return None,
    };
    if !only(v, &["shape", "factory", "corners"]) || !only(&v["corners"], &names) {
        return None;
    }
    let mut result = json!({"shape":shape,"corners":{}});
    for key in names {
        let spec = &v["corners"][key];
        if !spec.is_null() && spec != "Unrounded" && !only(&spec["radius"], &["unit", "value"]) {
            return None;
        }
        let val = radius(spec, 100.)?;
        let unit = if spec["radius"]["unit"] == "fraction" {
            "percent"
        } else {
            "dp"
        };
        result["corners"][key] = json!({"value":val,"unit":unit});
    }
    Some(result)
}

pub fn radius(v: &V, base: f64) -> Option<f64> {
    if v.is_null() || v == "Unrounded" {
        return Some(0.);
    }
    if !only(v, &["radius", "smoothing"]) || v["smoothing"].as_f64().unwrap_or_default() != 0. {
        return None;
    }
    let amount = v["radius"]["value"].as_f64()?;
    if amount < 0. {
        return None;
    }
    match v["radius"]["unit"].as_str()? {
        "dp" => Some(amount),
        "fraction" => Some(amount * base),
        _ => None,
    }
}

fn pill(size: Size, spacing: f64, distance: f64, reach: f64) -> P {
    let Size {
        width: w,
        height: h,
    } = size;
    let (flat, high) = ((w - h).max(0.), (h - w).max(0.));
    let q = FRAC_PI_2 * (w.min(h) / 2.) * spacing;
    let runs = [high / 2., q, flat, q, high, q, flat, q, high / 2.];
    let mut left = distance * runs.iter().sum::<f64>();
    for (i, len) in runs.into_iter().enumerate() {
        if left > len && i != 8 {
            left -= len;
            continue;
        }
        let x = w / 2.
            + if (3..=6).contains(&i) {
                -flat / 2.
            } else {
                flat / 2.
            };
        let y = h / 2. + if i >= 5 { -high / 2. } else { high / 2. };
        return match i {
            0 => P {
                x: x + reach,
                y: h / 2. + left,
            },
            2 => P {
                x: x - left,
                y: y + reach,
            },
            4 => P {
                x: x - reach,
                y: y - left,
            },
            6 => P {
                x: x + left,
                y: y - reach,
            },
            8 => P {
                x: x + reach,
                y: y + left,
            },
            _ => {
                let (sin, cos) = (FRAC_PI_2 * ((i / 2) as f64 + left / len)).sin_cos();
                P {
                    x: x + reach * cos,
                    y: y + reach * sin,
                }
            }
        };
    }
    P::default()
}

#[derive(serde::Serialize)]
pub struct Polygon {
    vertices: Vec<P>,
    radii: Vec<f64>,
}

pub fn factory(v: &V, size: Size) -> Option<Polygon> {
    let kind = v["factory"].as_str()?;
    let count = v["count"].as_u64()? as usize;
    let regular = kind == "regularPolygon";
    if !(2..=128).contains(&count) || (regular && count < 3) {
        return None;
    }
    let r = size.width.min(size.height) / 2.;
    let outer = radius(&v["rounding"], r)?;
    let inner = if let Some(spec) = v.get("innerRounding") {
        radius(spec, r)?
    } else {
        outer
    };
    let fraction = v["innerRadius"].as_f64().unwrap_or(0.5);
    let spacing = v["vertexSpacing"].as_f64().unwrap_or(0.5);
    let start = v["startLocation"].as_f64().unwrap_or_default();
    if !regular
        && (!(0. < fraction && fraction < 1.)
            || !(0.0..=1.).contains(&spacing)
            || !(0.0..=1.).contains(&start))
    {
        return None;
    }
    let mut vertices = vec![];
    let mut radii = vec![];
    for i in (0..2 * count).step_by(if regular { 2 } else { 1 }) {
        let reach = if i % 2 == 0 { r } else { r * fraction };
        let p = match kind {
            "star" | "regularPolygon" => {
                let (sin, cos) = (PI * i as f64 / count as f64).sin_cos();
                P {
                    x: size.width / 2. + reach * cos,
                    y: size.height / 2. + reach * sin,
                }
            }
            "pillStar" => pill(
                size,
                fraction + (1. - fraction) * spacing,
                (start + i as f64 / (2 * count) as f64) % 1.,
                reach,
            ),
            _ => return None,
        };
        vertices.push(p);
        radii.push(if i % 2 == 0 { outer } else { inner });
    }
    Some(Polygon { vertices, radii })
}

fn literal(v: &V) -> Option<Polygon> {
    if !only(v, &["vertices", "rounding", "perVertexRounding"]) {
        return None;
    }
    let points = v["vertices"].as_array()?;
    if !(3..=256).contains(&points.len()) || !points.iter().all(|p| only(p, &["x", "y"])) {
        return None;
    }
    let vertices: Vec<P> = serde_json::from_value(v["vertices"].clone()).ok()?;
    let bounds = moves::bounds(&vertices.iter().map(|p| p.line()).collect::<Vec<_>>(), true)?;
    let base = (bounds.right - bounds.left).min(bounds.bottom - bounds.top);
    let radii = if v["perVertexRounding"].is_null() {
        vec![radius(&v["rounding"], base)?; vertices.len()]
    } else {
        let items = v["perVertexRounding"].as_array()?;
        if items.len() != vertices.len() {
            return None;
        }
        items
            .iter()
            .map(|s| radius(s, base))
            .collect::<Option<_>>()?
    };
    Some(Polygon { vertices, radii })
}

struct Corner {
    back: P,
    on: P,
    half: f64,
    cut: f64,
}

impl Corner {
    fn new(before: P, here: P, after: P, r: f64) -> Self {
        let toward = |p: P| {
            let d = p.delta(here);
            d.divided(d.length())
        };
        let (back, on) = (toward(before), toward(after));
        let half = (back.x * on.x + back.y * on.y).clamp(-1., 1.).acos() / 2.;
        let cut = if r == 0. || back.plus(on).length() < 1e-9 {
            0.
        } else {
            r / half.tan()
        };
        Self {
            back,
            on,
            half,
            cut,
        }
    }

    fn trace(&self, here: P, portion: f64, split: bool, out: &mut Vec<S>) {
        let cut = self.cut * portion;
        let from = if cut < 1e-9 {
            here
        } else {
            here.plus(self.back.times(cut))
        };
        out.push(if out.is_empty() {
            from.start()
        } else {
            from.line()
        });
        if cut < 1e-9 {
            return;
        }
        let r = cut * self.half.tan();
        let sum = self.back.plus(self.on);
        let center = here.plus(sum.times(r / self.half.sin() / sum.length()));
        let angle = |p: P| (p.y - center.y).atan2(p.x - center.x);
        let start = angle(from);
        let delta = angle(here.plus(self.on.times(cut))) - start;
        let n = if split { 2 } else { 1 };
        let sweep = (delta - TAU * (delta / TAU + 0.5).floor()) / f64::from(n);
        let handle = 4. / 3. * (sweep / 4.).tan() * r;
        let point = |a: f64, d: f64| {
            let (s, c) = a.sin_cos();
            P {
                x: center.x + r * c - d * s,
                y: center.y + r * s + d * c,
            }
        };
        for i in 0..n {
            let a = start + f64::from(i) * sweep;
            let (p, q, t) = (
                point(a, handle),
                point(a + sweep, -handle),
                point(a + sweep, 0.),
            );
            out.push(S::Cubic {
                x1: p.x,
                y1: p.y,
                x2: q.x,
                y2: q.y,
                x: t.x,
                y: t.y,
            });
        }
    }
}

impl Polygon {
    fn trace(&self, split: bool) -> Vec<S> {
        let p = &self.vertices;
        let n = p.len();
        let corners = (0..n)
            .map(|i| Corner::new(p[(i + n - 1) % n], p[i], p[(i + 1) % n], self.radii[i]))
            .collect::<Vec<_>>();
        let shares = (0..n)
            .map(|i| {
                let j = (i + 1) % n;
                let len = p[j].delta(p[i]).length();
                (len / (corners[i].cut + corners[j].cut)).min(1.)
            })
            .collect::<Vec<_>>();
        let mut out = vec![];
        for (i, c) in corners.iter().enumerate() {
            c.trace(
                p[i],
                shares[i].min(shares[(i + n - 1) % n]),
                split && i == 0,
                &mut out,
            )
        }
        out.push(S::Close);
        out
    }
}

pub fn needs_size(v: &V, size: &V) -> bool {
    Size::read(size).is_none()
        && (!v["transformed"].is_null()
            || v["shape"] == "PolygonShape"
                && matches!(
                    v["factory"].as_str(),
                    Some("regularPolygon" | "star" | "pillStar")
                ))
}

pub fn points(value: &V, box_size: &V, direction: &V) -> Option<V> {
    let mut owned;
    let v = if let Some(inner) = value.get("transformed") {
        owned = inner.clone();
        owned["transforms"] = value["transforms"].clone();
        &owned
    } else {
        value
    };
    match v["shape"].as_str()? {
        "Outline" => {
            return json!(outlines::given(&v["outline"])?)
                .pointer("/clips/0/shape")
                .cloned();
        }
        "MaterialShapes" if only(v, &["shape", "polygon", "startAngle"]) => {
            let angle = v.get("startAngle").map_or(Some(0.), V::as_f64)?;
            let path = moves::named(v["polygon"].as_str()?, angle)?;
            let parts = outlines::coordinates(
                outlines::shape_segments(&path),
                Some(Size {
                    width: 1.,
                    height: 1.,
                }),
            );
            return Some(json!({"boxPath":{"segments":parts}}));
        }
        "PolygonShape" => {}
        _ => return None,
    }
    let steps = match v.get("transforms") {
        None => &[][..],
        Some(s) => s.as_array()?.as_slice(),
    };
    let circle = v["factory"] == "circle";
    if circle && steps.is_empty() {
        return Some(json!({"circle":{"radius":"closestSide"}}));
    }
    let size = Size::read(box_size);
    let mut parts = if let Some(geometry) = v.get("geometry") {
        let polygon = literal(geometry)?;
        if steps.is_empty() && polygon.radii.iter().all(|r| *r == 0.) {
            let px = |n| json!({"value":n,"unit":"px"});
            let points = polygon
                .vertices
                .iter()
                .map(|p| json!({"x":px(p.x),"y":px(p.y)}))
                .collect::<Vec<_>>();
            return Some(json!({"polygon":{"points":points}}));
        }
        let path = polygon.trace(!steps.is_empty());
        if steps.is_empty() {
            return Some(json!({"path":{"segments":path}}));
        }
        path
    } else if circle {
        let Size { width, height } = size?;
        let (cx, cy, r) = (width / 2., height / 2., width.min(height) / 2.);
        let arc = S::Arc {
            cx,
            cy,
            rx: r,
            ry: r,
            rotation: 0.,
            start: 0.,
            end: TAU,
            counterclockwise: false,
        };
        super::geometry::segments(super::geometry::subpaths(&[
            S::Move { x: cx + r, y: cy },
            arc,
            S::Close,
        ]))
    } else {
        factory(v, size?)?.trace(!steps.is_empty())
    };
    for step in steps {
        moves::transform(&mut parts, step, size?, direction)?
    }
    let segments = outlines::coordinates(outlines::shape_segments(&parts), size);
    Some(json!({"boxPath":{"segments":segments}}))
}
