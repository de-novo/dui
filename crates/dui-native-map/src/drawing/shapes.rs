//! Shapes recorded by native drawing calls, resolved to model segments.
use super::{
    path::{self, Pen},
    read, superellipse,
};
use crate::FactValue as Fact;
use dui_core::source_model::{DrawFillRule, DrawPath, DrawSegment as S};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Radius {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Serialize)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

fn number(value: &Fact, key: &str) -> Option<f64> {
    value.field(key)?.number()
}

/// Edges can be incomplete in the platform tools' missing-field probes.
pub fn edges(value: &Fact) -> [Option<f64>; 4] {
    let get = |key| number(value, key);
    let left = get("left");
    let top = get("top");
    let right = get("right").or_else(|| Some(left? + get("width")?));
    let bottom = get("bottom").or_else(|| Some(top? + get("height")?));
    [left, top, right, bottom]
}

pub fn vertices<T: Copy>([left, top, right, bottom]: [T; 4]) -> [[T; 2]; 4] {
    [[left, top], [right, top], [right, bottom], [left, bottom]]
}

impl Rect {
    pub fn read(value: &Fact) -> Option<Self> {
        let [left, top, right, bottom] = edges(value);
        Some(Self {
            left: left?,
            top: top?,
            right: right?,
            bottom: bottom?,
        })
    }

    pub(crate) fn corner(self, i: usize) -> (f64, f64, f64, f64) {
        let (x, dx) = if matches!(i, 1 | 2) {
            (self.right, -1.)
        } else {
            (self.left, 1.)
        };
        let (y, dy) = if i >= 2 {
            (self.bottom, -1.)
        } else {
            (self.top, 1.)
        };
        (x, y, dx, dy)
    }

    pub fn arc(self, start: f64, sweep: f64) -> S {
        S::Arc {
            cx: (self.left + self.right) / 2.,
            cy: (self.top + self.bottom) / 2.,
            rx: (self.right - self.left) / 2.,
            ry: (self.bottom - self.top) / 2.,
            rotation: 0.,
            start,
            end: start + sweep,
            counterclockwise: sweep < 0.,
        }
    }

    /// All corners shrink by the same factor when a side is too short.
    pub fn radii(self, value: &Fact) -> Option<[Radius; 4]> {
        let rx = number(value, "rx").unwrap_or_default();
        let ry = number(value, "ry").unwrap_or(rx);
        let mut corners = [Radius { x: rx, y: ry }; 4];
        if let Some(Fact::List(values)) = value.field("radii")
            && !values.is_empty()
        {
            for (i, r) in corners.iter_mut().enumerate() {
                *r = read(&values[if values.len() == 4 { i } else { 0 }])?;
            }
        }
        Some(self.fit(corners))
    }

    pub(crate) fn fit(self, mut corners: [Radius; 4]) -> [Radius; 4] {
        for r in &mut corners {
            if r.x <= 0. || r.y <= 0. {
                *r = Radius::default()
            }
        }
        let [tl, tr, br, bl] = corners;
        let w = self.right - self.left;
        let h = self.bottom - self.top;
        let mut scale = 1_f64;
        for (length, total) in [
            (w, tl.x + tr.x),
            (w, bl.x + br.x),
            (h, tl.y + bl.y),
            (h, tr.y + br.y),
        ] {
            if total > length {
                scale = scale.min(length / total)
            }
        }
        corners.map(|r| Radius {
            x: r.x * scale,
            y: r.y * scale,
        })
    }

    pub fn outline(self, radii: Option<[Radius; 4]>) -> Vec<S> {
        let (x, y) = (self.left, self.top);
        let Some(r) = radii else {
            let [start, a, b, c] = vertices([x, y, self.right, self.bottom]);
            let line = |[x, y]: [f64; 2]| S::Line { x, y };
            return vec![
                S::Move {
                    x: start[0],
                    y: start[1],
                },
                line(a),
                line(b),
                line(c),
                S::Close,
            ];
        };
        let mut out = vec![S::Move { x: x + r[0].x, y }];
        for (i, start) in [(1, -FRAC_PI_2), (2, 0.), (3, FRAC_PI_2), (0, PI)] {
            let (x, y, dx, dy) = self.corner(i);
            let Radius { x: rx, y: ry } = r[i];
            out.push(if rx > 0. && ry > 0. {
                S::Arc {
                    cx: x + dx * rx,
                    cy: y + dy * ry,
                    rx,
                    ry,
                    rotation: 0.,
                    start,
                    end: start + FRAC_PI_2,
                    counterclockwise: false,
                }
            } else {
                S::Line { x, y }
            });
        }
        out.push(S::Close);
        out
    }
}

pub fn radians(angle: f64, degrees: bool) -> f64 {
    if degrees { angle * PI / 180. } else { angle }
}

fn shape(n: &Fact, op: &str, pen: &mut Pen, degrees: bool) -> Option<Vec<S>> {
    let rect = Rect::read(n.field("rect")?)?;
    match op {
        "addRect" => Some(rect.outline(None)),
        "addRoundRect" => Some(rect.outline(Some(rect.radii(n)?))),
        "addRSuperellipse" => superellipse::outline(rect, rect.radii(n)?),
        "addOval" => Some(vec![rect.arc(0., TAU), S::Close]),
        "addArc" | "arcTo" => {
            let angle = |name| Some(radians(number(n, name)?, degrees));
            let arc = rect.arc(angle("start")?, angle("sweep")?);
            let S::Arc {
                cx,
                cy,
                rx,
                ry,
                start,
                end,
                ..
            } = arc
            else {
                return None;
            };
            pen.x = cx + rx * end.cos();
            pen.y = cy + ry * end.sin();
            let mut out = vec![];
            if op == "addArc" || n.field("forceMoveTo") == Some(&Fact::Bool(true)) {
                out.push(S::Move {
                    x: cx + rx * start.cos(),
                    y: cy + ry * start.sin(),
                })
            }
            out.push(arc);
            Some(out)
        }
        _ => None,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outline {
    pub path: DrawPath,
    pub fill_rule: DrawFillRule,
}

pub fn outline(value: &Fact, degrees: bool) -> Result<Outline, String> {
    trace(value, degrees, |_, _| false)
}

/// A diagnostic caller can collect incomplete rectangles separately, at
/// the index where each would have appeared. Model conversion rejects them.
pub fn trace(
    value: &Fact,
    degrees: bool,
    mut missing: impl FnMut(usize, &Fact) -> bool,
) -> Result<Outline, String> {
    let mut pen = Pen::default();
    let mut segments = Vec::new();
    let unsupported = |op: &str| format!("the path segment {op} is not modeled");
    if let Some(data @ Fact::Text(_)) = value.field("data") {
        segments = path::segments(data, &mut pen).map_err(|_| unsupported("svg"))?;
    } else if let Some(Fact::List(nodes)) = value.field("segments") {
        for node in nodes {
            let op = node.field("op").and_then(Fact::text).unwrap_or("undefined");
            if path::append(node, &mut pen, &mut segments) {
                continue;
            }
            if op == "svg" {
                pen = Pen::default();
                if let Some(data) = node.field("data") {
                    segments.extend(path::segments(data, &mut pen).map_err(|_| unsupported(op))?);
                }
            } else if let Some(parts) = shape(node, op, &mut pen, degrees) {
                segments.extend(parts);
            } else if op != "addRect"
                || !node
                    .field("rect")
                    .is_some_and(|r| missing(segments.len(), r))
            {
                return Err(unsupported(op));
            }
            pen.clear_controls();
        }
    }
    let fill_rule = if value.field("fillType").and_then(Fact::text) == Some("evenodd") {
        DrawFillRule::Evenodd
    } else {
        DrawFillRule::Nonzero
    };
    Ok(Outline {
        path: DrawPath { segments },
        fill_rule,
    })
}
