//! Operations on absolute, arc-free outlines. Handles move with the vertices.
use super::{
    geometry::{Point as P, end},
    outlines::Size,
    shapes::Rect,
};
use dui_core::source_model::DrawSegment as S;
use serde_json::Value as V;
use std::{f64::consts::PI, sync::LazyLock};

pub fn map(parts: &mut [S], f: impl Fn(P) -> P) {
    let change = |x: &mut f64, y: &mut f64| {
        let p = f(P { x: *x, y: *y });
        (*x, *y) = (p.x, p.y);
    };
    for part in parts {
        match part {
            S::Move { x, y } | S::Line { x, y } => change(x, y),
            S::Quad { x1, y1, x, y } => {
                change(x1, y1);
                change(x, y)
            }
            S::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                change(x1, y1);
                change(x2, y2);
                change(x, y)
            }
            S::Close | S::Arc { .. } => {}
        }
    }
}

pub fn turn(parts: &mut [S], degrees: f64, pivot: P) {
    let (sin, cos) = (degrees * PI / 180.).sin_cos();
    map(parts, |p| {
        let P { x, y } = p.delta(pivot);
        P {
            x: pivot.x + x * cos - y * sin,
            y: pivot.y + x * sin + y * cos,
        }
    })
}

fn extrema(a: f64, b: f64, c: f64, d: f64) -> impl Iterator<Item = f64> {
    let (p, q, r) = (-a + 3. * b - 3. * c + d, 2. * (a - 2. * b + c), b - a);
    let root = (q * q - 4. * p * r).sqrt();
    let roots = if p.abs() < 1e-12 {
        [-r / q, 0.]
    } else {
        [(-q + root) / (2. * p), (-q - root) / (2. * p)]
    };
    roots
        .into_iter()
        .filter(|&t| t > 0. && t < 1.)
        .map(move |t| {
            let u = 1. - t;
            u.powi(3) * a + 3. * u * u * t * b + 3. * u * t * t * c + t.powi(3) * d
        })
}

pub fn bounds(parts: &[S], handles: bool) -> Option<Rect> {
    let mut last = end(parts.first()?);
    let mut r = Rect {
        left: last.x,
        right: last.x,
        top: last.y,
        bottom: last.y,
    };
    let mut include = |p: P| {
        r.left = r.left.min(p.x);
        r.right = r.right.max(p.x);
        r.top = r.top.min(p.y);
        r.bottom = r.bottom.max(p.y)
    };
    for part in parts {
        if matches!(part, S::Close) {
            continue;
        }
        let p = end(part);
        include(p);
        if let S::Cubic { x1, y1, x2, y2, .. } = *part {
            if handles {
                include(P { x: x1, y: y1 });
                include(P { x: x2, y: y2 })
            } else {
                for x in extrema(last.x, x1, x2, p.x) {
                    include(P { x, y: p.y })
                }
                for y in extrema(last.y, y1, y2, p.y) {
                    include(P { x: p.x, y })
                }
            }
        }
        last = p;
    }
    Some(r)
}

pub fn scale(parts: &mut [S], factor: P, pivot: P) {
    map(parts, |p| P {
        x: pivot.x + (p.x - pivot.x) * factor.x,
        y: pivot.y + (p.y - pivot.y) * factor.y,
    })
}

pub fn transform(parts: &mut [S], step: &V, size: Size, direction: &V) -> Option<()> {
    let point = |v: &V| serde_json::from_value::<P>(v.clone()).ok();
    let pivot = if let Some(p) = step.get("pivot") {
        point(p)?
    } else {
        P {
            x: size.width / 2.,
            y: size.height / 2.,
        }
    };
    if let Some(fit) = step.get("scaleToFit") {
        fit_to(parts, fit, size, direction)?
    } else if let Some(r) = step.get("rotate") {
        turn(parts, r.as_f64()?, pivot)
    } else if let Some(s) = step.get("scale") {
        scale(parts, point(s)?, pivot)
    } else {
        let d = point(&step["translate"])?;
        map(parts, |p| p.plus(d))
    }
    Some(())
}

fn alignment(name: &str, direction: &V) -> Option<P> {
    if name == "Center" {
        return Some(P { x: 0.5, y: 0.5 });
    }
    let (rest, y) = [("Top", 0.), ("Center", 0.5), ("Bottom", 1.)]
        .into_iter()
        .find_map(|(prefix, y)| name.strip_prefix(prefix).map(|s| (s, y)))?;
    let x = match (rest, direction.as_str()) {
        ("Center", _) => 0.5,
        ("Start", Some("ltr")) | ("End", Some("rtl")) => 0.,
        ("End", Some("ltr")) | ("Start", Some("rtl")) => 1.,
        _ => return None,
    };
    Some(P { x, y })
}

fn fit_to(parts: &mut [S], fit: &V, size: Size, direction: &V) -> Option<()> {
    let r = bounds(parts, true)?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = (size.width / w, size.height / h);
    let [sx, sy] = match fit["contentScale"].as_str().unwrap_or("Fit") {
        "Fit" => [x.min(y); 2],
        "Crop" => [x.max(y); 2],
        "FillBounds" => [x, y],
        "FillWidth" => [x; 2],
        "FillHeight" => [y; 2],
        "Inside" => [x.min(y).min(1.); 2],
        "None" => [1.; 2],
        _ => return None,
    };
    let a = alignment(fit["alignment"].as_str().unwrap_or("Center"), direction)?;
    let start = P {
        x: (size.width - w * sx) * a.x,
        y: (size.height - h * sy) * a.y,
    };
    map(parts, |p| P {
        x: start.x + (p.x - r.left) * sx,
        y: start.y + (p.y - r.top) * sy,
    });
    Some(())
}

pub fn named(name: &str, angle: f64) -> Option<Vec<S>> {
    if angle.fract() != 0. {
        return None;
    }
    static SHAPES: LazyLock<serde_json::Result<V>> = LazyLock::new(|| {
        serde_json::from_str(include_str!(
            "../../../../rules/input/material-shapes.v1.json"
        ))
    });
    let data = SHAPES.as_ref().ok()?;
    let (first, curves) = data["shapes"][name].as_array()?.split_first()?;
    let start = P {
        x: first[0].as_f64()?,
        y: first[1].as_f64()?,
    };
    let mut out = vec![start.start()];
    for curve in curves {
        let [x1, y1, x2, y2, x, y] = serde_json::from_value::<[f64; 6]>(curve.clone()).ok()?;
        out.push(S::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        });
    }
    out.push(S::Close);
    if angle != 0. {
        let [x, y] = serde_json::from_value::<[f64; 2]>(data["centers"][name].clone()).ok()?;
        turn(
            &mut out,
            angle - (start.y - y).atan2(start.x - x) * 180. / PI,
            P { x, y },
        );
        let r = bounds(&out, true)?;
        let d = P {
            x: 0.5 - (r.left + r.right) / 2.,
            y: 0.5 - (r.top + r.bottom) / 2.,
        };
        map(&mut out, |p| p.plus(d))
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn named_outlines_are_independent_across_rotations_and_misses() {
        let arrow = named("Arrow", 0.).expect("arrow");
        assert_ne!(named("Arrow", 90.).expect("rotated"), arrow);
        assert!(named("unknown", 0.).is_none());
        assert!(named("Arrow", 0.5).is_none());
        assert_eq!(named("Arrow", 0.).expect("original"), arrow);
    }
}
