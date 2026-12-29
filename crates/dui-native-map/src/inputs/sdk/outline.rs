//! Composed outlines keep shape identity down to each leaf. Apply
//! insets at the innermost shape and mirror the result only once.
use crate::drawing::{
    geometry::{self as g, Point},
    moves,
    outlines::{self, Size},
    shapes::{self, Radius, Rect},
};
use dui_core::source_model::{DrawFillRule as Fill, DrawSegment as S};
use serde_json::{Value as V, json};
pub(crate) mod corners;

struct Part {
    segments: Vec<S>,
    fill: Fill,
}

fn tag(v: &V) -> Option<&str> {
    v["\0sdk"].as_str()
}

fn arg<'a>(v: &'a V, k: &str) -> &'a V {
    &v[k]["value"]
}

fn scalar(v: &V) -> Option<f64> {
    if v.get("unit").is_some() {
        None
    } else {
        v["value"].as_f64()
    }
}

fn length(v: &V) -> Option<f64> {
    (v["unit"] == "dp").then_some(())?;
    v["value"].as_f64()
}

fn pair(v: &V, k: &str, a: &str, b: &str) -> Option<Point> {
    let read = |key: &str, side: &str| {
        let field = if v.get(k).is_some() {
            &arg(v, k)[side]
        } else if k == "scale" {
            v.get(key).unwrap_or(&v["by"])
        } else {
            &v[key]
        };
        if k == "scale" {
            scalar(field).or_else(|| length(field))
        } else {
            length(field)
        }
    };
    Some(Point {
        x: read(a, "width")?,
        y: read(b, "height")?,
    })
}

fn anchor(v: &V, r: Rect) -> Option<Point> {
    let p = arg(v, "anchor");
    Some(Point {
        x: r.left + (r.right - r.left) * scalar(&p["x"])?,
        y: r.top + (r.bottom - r.top) * scalar(&p["y"])?,
    })
}

fn basic(v: &V, r: Rect, inset: f64) -> Option<Vec<S>> {
    let mut rect = Rect {
        left: r.left + inset,
        right: r.right - inset,
        top: r.top + inset,
        bottom: r.bottom - inset,
    };
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w <= 0. || h <= 0. {
        return None;
    }
    let kind = arg(v, "kind").as_str()?;
    if matches!(kind, "circle" | "ellipse") {
        if kind == "circle" {
            let half = w.min(h) / 2.;
            let (x, y) = ((rect.right + rect.left) / 2., (rect.top + rect.bottom) / 2.);
            rect = Rect {
                left: x - half,
                top: y - half,
                right: x + half,
                bottom: y + half,
            };
        }
        let arc = rect.arc(0., std::f64::consts::TAU);
        let path = [
            S::Move {
                x: rect.right,
                y: (rect.top + rect.bottom) / 2.,
            },
            arc,
            S::Close,
        ];
        return Some(g::segments(g::subpaths(&path)));
    }
    let mut sizes = [0.; 4];
    match kind {
        "rectangle" => return Some(rect.outline(None)),
        "capsule" => sizes.fill((r.right - r.left).min(r.bottom - r.top) / 2.),
        "roundedRectangle" => sizes.fill(length(&v["cornerRadius"])?),
        "unevenRoundedRectangle" if arg(v, "physical") != true => {
            for (n, name) in sizes.iter_mut().zip([
                "topLeading",
                "topTrailing",
                "bottomTrailing",
                "bottomLeading",
            ]) {
                *n = v.get(format!("{name}Radius")).map_or(Some(0.), length)?;
            }
        }
        _ => return None,
    }
    let radii = sizes.map(|n| (n - inset).max(0.));
    if radii == [0.; 4] {
        return Some(rect.outline(None));
    }
    let radii = rect.fit(radii.map(|n| Radius { x: n, y: n }));
    let continuous = arg(v, "style").as_str().unwrap_or("continuous") == "continuous";
    Some(corners::segments(rect, radii, continuous))
}

fn combined(step: &str, v: &V, r: Rect) -> Option<Vec<Part>> {
    let read = |key| {
        let mut out = parts(arg(v, key), r, 0.)?;
        if arg(v, "eoFill") == true {
            for p in &mut out {
                p.fill = Fill::Evenodd;
            }
        }
        Some(out)
    };
    let mut a = read("of")?;
    let mut b = read("other")?;
    match step {
        "intersection" => a.extend(b),
        "subtracting" if b.len() == 1 => {
            let paths = a.iter().map(|p| p.segments.clone()).collect::<Vec<_>>();
            let segments = outlines::inverse(&b[0].segments, &paths)?;
            a.push(Part {
                segments,
                fill: Fill::Evenodd,
            });
        }
        "union" | "symmetricDifference" if a.len() == 1 && b.len() == 1 => {
            let segments = outlines::joined(a.pop()?.segments, b.pop()?.segments)?;
            a.push(Part {
                segments,
                fill: if step == "union" {
                    Fill::Nonzero
                } else {
                    Fill::Evenodd
                },
            });
        }
        _ => return None,
    }
    Some(a)
}

fn changed(step: &str, v: &V, r: Rect, path: &mut Vec<S>) -> Option<()> {
    match step {
        "offset" => {
            let by = pair(v, "offset", "x", "y")?;
            moves::map(path, |p| p.plus(by));
        }
        "rotation" => moves::turn(path, scalar(&arg(v, "angle")["degrees"])?, anchor(v, r)?),
        "scale" => {
            let by = pair(v, "scale", "x", "y")?;
            if by.x == 0. || by.y == 0. {
                return None;
            }
            moves::scale(path, by, anchor(v, r)?);
        }
        "transform" => {
            let [a, b, c, d, x, y]: [f64; 6] =
                serde_json::from_value(arg(v, "matrix").clone()).ok()?;
            if a * d == b * c {
                return None;
            }
            moves::map(path, |p| Point {
                x: a * p.x + c * p.y + x,
                y: b * p.x + d * p.y + y,
            });
        }
        "trim" => *path = g::trim(path, scalar(&v["from"])?, scalar(&v["to"])?),
        _ => return None,
    }
    Some(())
}

fn can_inset(mut v: &V) -> bool {
    while tag(v) == Some("outline") {
        if !matches!(
            arg(v, "step").as_str(),
            Some("inset" | "offset" | "rotation")
        ) {
            return false;
        }
        v = arg(v, "of");
    }
    true
}

fn parts(v: &V, r: Rect, inset: f64) -> Option<Vec<Part>> {
    match tag(v)? {
        "box" | "inscribed" => {
            return Some(vec![Part {
                segments: basic(v, r, inset)?,
                fill: Fill::Nonzero,
            }]);
        }
        "outline" => {}
        _ => return None,
    }
    let inner = arg(v, "of");
    let Some(step) = arg(v, "step").as_str() else {
        if inset != 0. || v.get("step").is_some() {
            return None;
        }
        let path =
            shapes::outline(&serde_json::from_value(arg(v, "path").clone()).ok()?, false).ok()?;
        return Some(vec![Part {
            segments: g::segments(g::subpaths(&path.path.segments)),
            fill: path.fill_rule,
        }]);
    };
    match step {
        "inset" if can_inset(inner) => parts(inner, r, inset + length(&v["by"])?),
        "size" => {
            let Point { x: w, y: h } = pair(v, "size", "width", "height")?;
            let p = anchor(
                v,
                Rect {
                    right: r.right - w,
                    bottom: r.bottom - h,
                    ..r
                },
            )?;
            parts(
                inner,
                Rect {
                    left: p.x,
                    top: p.y,
                    right: p.x + w,
                    bottom: p.y + h,
                },
                inset,
            )
        }
        "intersection" | "subtracting" | "union" | "symmetricDifference" => combined(step, v, r),
        _ => {
            let mut p = parts(inner, r, inset)?;
            for part in &mut p {
                changed(step, v, r, &mut part.segments)?;
            }
            Some(p)
        }
    }
}

fn mirrored(v: &V) -> bool {
    if tag(v) == Some("outline") {
        return ["of", "other"].iter().any(|k| mirrored(arg(v, k)));
    }
    arg(v, "kind") == "unevenRoundedRectangle"
        && ["top", "bottom"]
            .iter()
            .any(|k| arg(v, &format!("{k}LeadingRadius")) != arg(v, &format!("{k}TrailingRadius")))
}

fn size(v: &V) -> Option<Size> {
    let (width, height) = (v["width"].as_f64()?, v["height"].as_f64()?);
    (width > 0. && height > 0.).then_some(Size { width, height })
}

pub fn gap(tags: &V, box_size: &V) -> Option<&'static str> {
    (tags.as_array()?.iter().any(|t| t == "outline") && size(box_size).is_none())
        .then_some("The outline of a composed shape needs the laid-out size of the box")
}

fn outline(v: &V, size: Size, direction: &V) -> Option<Vec<Part>> {
    let mut result = parts(
        v,
        Rect {
            left: 0.,
            top: 0.,
            right: size.width,
            bottom: size.height,
        },
        0.,
    )?;
    if result.is_empty() || result.iter().any(|p| p.segments.is_empty()) {
        return None;
    }
    if mirrored(v) {
        if direction == "rtl" {
            for p in &mut result {
                moves::map(&mut p.segments, |p| Point {
                    x: size.width - p.x,
                    y: p.y,
                });
            }
        } else if direction != "ltr" {
            return None;
        }
    }
    Some(result)
}

fn segments(path: Vec<S>) -> Vec<V> {
    path.into_iter()
        .map(|s| {
            let mut v = json!(s);
            if matches!(s, S::Quad { .. }) {
                v["kind"] = json!("quadratic");
            }
            v
        })
        .collect()
}

pub(crate) fn read(kind: &str, v: &V, o: &V) -> Option<V> {
    let direction = &o["direction"];
    if kind == "shapePath" {
        let rect = arg(v, "rect");
        let n = |k: &str| rect[k].as_f64().or_else(|| length(&rect[k]));
        let origin = Point {
            x: n("x")?,
            y: n("y")?,
        };
        let size = Size {
            width: n("width")?,
            height: n("height")?,
        };
        if size.width <= 0. || size.height <= 0. {
            return None;
        }
        let mut path = outline(arg(v, "shape"), size, direction)?;
        if path.len() != 1 || path[0].fill != Fill::Nonzero {
            return None;
        }
        let mut path = path.pop()?.segments;
        moves::map(&mut path, |p| p.plus(origin));
        return Some(
            json!({"kind":"clipShape","clips":[{"shape":{"path":{"segments":segments(path)}}}]}),
        );
    }
    let size = size(&o["size"])?;
    let parts = outline(v, size, direction)?;
    if tag(v) != Some("outline") || kind == "outlineBox" && parts.len() != 1 {
        return None;
    }
    let clips = parts
        .into_iter()
        .map(|p| {
            let mut path =
                json!({"segments":outlines::coordinates(segments(p.segments),Some(size))});
            if p.fill == Fill::Evenodd {
                path["fillRule"] = json!(p.fill);
            }
            json!({"shape":{"boxPath":path}})
        })
        .collect::<Vec<_>>();
    Some(json!({"kind":"clipShape","clips":clips}))
}
