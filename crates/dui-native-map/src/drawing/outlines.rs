//! Drawing paths own centre arcs. Clip shapes use absolute path segments,
//! with every arc split at quarter turns before changing coordinate systems.
use super::{
    geometry::{self as g, Point as P},
    shapes::{self, Rect},
};
use crate::FactValue;
use dui_core::source_model::{DrawSegment as S, StyleValue};
use serde::Deserialize;
use serde_json::{Value as V, json};

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub fn read(v: &V) -> Option<Self> {
        let s: Self = serde_json::from_value(v.clone()).ok()?;
        (s.width > 0. && s.height > 0.).then_some(s)
    }
}

pub fn shape_segments(s: &[S]) -> Vec<V> {
    g::segments(g::subpaths(s))
        .into_iter()
        .map(|part| {
            let mut v = json!(part);
            if matches!(part, S::Quad { .. }) {
                v["kind"] = json!("quadratic");
            }
            v
        })
        .collect()
}

pub fn coordinates(mut parts: Vec<V>, size: Option<Size>) -> Vec<V> {
    for p in &mut parts {
        if let Some(fields) = p.as_object_mut() {
            for (name, v) in fields {
                if let Some(n) = v.as_f64() {
                    *v = if let Some(s) = size {
                        let axis = if name.starts_with('x') {
                            s.width
                        } else {
                            s.height
                        };
                        let amount = (n / axis * 1e8 + 0.5).floor() / 1e6;
                        json!({"value":amount,"unit":"percent"})
                    } else {
                        json!({"value":n,"unit":"px"})
                    };
                }
            }
        }
    }
    parts
}

fn clip(shape: V) -> Option<StyleValue> {
    serde_json::from_value(json!({"kind":"clipShape","clips":[{"shape":shape}]})).ok()
}

pub fn path(v: &V, layer: bool, down: bool) -> Option<StyleValue> {
    if v.is_null() {
        return Some(StyleValue::Keyword {
            value: "none".into(),
        });
    }
    if layer && !down {
        return None;
    }
    let data = match v {
        V::String(_) => json!({"data":v}),
        V::Array(_) => json!({"segments":v}),
        V::Object(_) => v.clone(),
        V::Bool(_) | V::Number(_) | V::Null => return None,
    };
    let input: FactValue = serde_json::from_value(data).ok()?;
    let parts = shapes::outline(&input, false).ok()?.path.segments;
    if parts.is_empty() {
        return None;
    }
    clip(json!({"path":{"segments":shape_segments(&parts)}}))
}

pub fn given(v: &V) -> Option<StyleValue> {
    if v.is_null() {
        return Some(StyleValue::Keyword {
            value: "none".into(),
        });
    }
    let fields = v.as_object()?;
    if fields.len() != 1 {
        return None;
    }
    let (key, value) = fields.iter().next()?;
    let op = match key.as_str() {
        "rect" => "addRect",
        "oval" => "addOval",
        "roundRect" => "addRoundRect",
        "superellipse" => "addRSuperellipse",
        "path" => "path",
        _ => return None,
    };
    let data = match op {
        "path" => value.clone(),
        "addRect" | "addOval" => json!({"segments":[{"op":op,"rect":value}]}),
        _ => json!({"segments":[{"op":op,"rect":value["rect"],"radii":value["radii"]}]}),
    };
    let input = serde_json::from_value(data).ok()?;
    let outline = shapes::outline(&input, false).ok()?;
    if outline.path.segments.is_empty() {
        return None;
    }
    let mut path = json!({"segments":coordinates(shape_segments(&outline.path.segments),None)});
    if outline.fill_rule == dui_core::source_model::DrawFillRule::Evenodd {
        path["fillRule"] = json!("evenodd")
    }
    clip(json!({"boxPath":path}))
}

fn simple(input: &[S]) -> Option<f64> {
    let paths = g::subpaths(&g::flatten(input, 0.05));
    let [c] = paths.as_slice() else { return None };
    let points: Vec<_> = std::iter::once(c.start)
        .chain(c.parts.iter().map(g::end))
        .collect();
    let n = points.len();
    let points: Vec<_> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| (points[(i + 1) % n].delta(*p).length() > 1e-6).then_some(*p))
        .collect();
    let n = points.len();
    if !(3..=1000).contains(&n) {
        return None;
    }
    let cross = |a: P, b: P, c: P| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let edge = |i: usize| (points[i], points[(i + 1) % n]);
    let mut area = 0.;
    for i in 0..n {
        let (a, b) = edge(i);
        area = area + a.x * b.y - b.x * a.y;
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (c, d) = edge(j);
            if cross(a, b, c) * cross(a, b, d) <= 0. && cross(c, d, a) * cross(c, d, b) <= 0. {
                return None;
            }
        }
    }
    Some(area)
}

pub(crate) fn joined(mut a: Vec<S>, b: Vec<S>) -> Option<Vec<S>> {
    if simple(&a)? * simple(&b)? > 0. {
        a.extend(b)
    } else {
        a.extend(g::reverse(&b))
    }
    Some(g::segments(g::subpaths(&a)))
}

pub fn inverse(input: &[S], other: &[Vec<S>]) -> Option<Vec<S>> {
    simple(input)?;
    let mut r = Rect {
        left: f64::INFINITY,
        top: f64::INFINITY,
        right: f64::NEG_INFINITY,
        bottom: f64::NEG_INFINITY,
    };
    for path in std::iter::once(input).chain(other.iter().map(Vec::as_slice)) {
        for s in g::flatten(path, 0.6) {
            if matches!(s, S::Close) {
                continue;
            }
            let p = g::end(&s);
            r.left = r.left.min(p.x - 1.);
            r.right = r.right.max(p.x + 1.);
            r.top = r.top.min(p.y - 1.);
            r.bottom = r.bottom.max(p.y + 1.);
        }
    }
    let mut out = r.outline(None);
    out.extend_from_slice(input);
    Some(out)
}
