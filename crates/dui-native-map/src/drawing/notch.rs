//! Flutter bar cut-outs. The surrounding control supplies the bar size,
//! button rectangle and margin. The output is recorded path data.
use super::shapes::Rect;
use serde_json::{Value as V, json};

type Result<T> = std::result::Result<T, String>;
const UNSUPPORTED: &str =
    "The shape is code of the app, and the facts do not include the outline it returns";

fn number(v: &V, name: &str) -> Result<f64> {
    v.get("value")
        .unwrap_or(v)
        .as_f64()
        .ok_or_else(|| format!("{name} is not one number"))
}

fn start(x: f64, y: f64) -> V {
    json!({"op":"moveTo","x":x,"y":y})
}

fn line(x: f64, y: f64) -> V {
    json!({"op":"lineTo","x":x,"y":y})
}

fn arc(r: f64, x: f64, y: f64, sweep: bool) -> V {
    json!({"op":"arcTo","rx":r,"ry":r,"x":x,"y":y,"rotation":0,"largeArc":false,"sweep":sweep})
}

fn round([w, h]: [f64; 2], g: Rect, inverted: bool) -> Vec<V> {
    let r = (g.right - g.left) / 2.;
    let (x, y) = (g.left + r, (g.top + g.bottom) / 2.);
    let from = -r - 1.;
    let edge = if inverted { h } else { 0. } - y;
    let square = from * from + edge * edge;
    let root = (edge * edge * r * r * (square - r * r)).sqrt();
    let [a, b] = [-1., 1.].map(|sign| {
        let u = (from * r * r + sign * root) / square;
        let v = (r * r - u * u).sqrt() * if inverted { -1. } else { 1. };
        (u, v)
    });
    let (u, v) = if (edge < 0.) == (a.1 <= b.1) { a } else { b };
    let p = from - 15.;
    let curve = |side: f64, dx: f64, dy: f64| json!({"op":"quadTo","x1":x+side*from,"y1":y+edge,"x":x+dx,"y":y+dy});
    if inverted {
        vec![
            start(0., 0.),
            line(w, 0.),
            line(w, h),
            line(x - p, y + edge),
            curve(-1., -u, v),
            arc(r, x + u, y + v, false),
            curve(1., p, edge),
            line(0., h),
        ]
    } else {
        vec![
            start(0., 0.),
            line(x + p, y + edge),
            curve(1., u, v),
            arc(r, x - u, y + v, false),
            curve(-1., -p, edge),
            line(w, 0.),
            line(w, h),
            line(0., h),
        ]
    }
}

fn radii(shape: &V, w: f64, h: f64) -> Result<[f64; 4]> {
    let most = w.min(h) / 2.;
    match shape["type"].as_str().unwrap_or("RoundedRectangleBorder") {
        "CircleBorder" | "StadiumBorder" => return Ok([most; 4]),
        "RoundedRectangleBorder" => {}
        other => {
            return Err(format!(
                "The outline of a bar with a {other} is not a rule yet"
            ));
        }
    }
    let mut values = [0.; 4];
    for (i, key) in ["topLeft", "topRight", "bottomRight", "bottomLeft"]
        .into_iter()
        .enumerate()
    {
        let x = shape[key].get("x").map_or(Ok(0.), |n| number(n, key))?;
        let y = shape[key].get("y").map_or(Ok(x), |n| number(n, key))?;
        if x != y {
            return Err(format!("The {key} corner of the shape has two radii"));
        }
        values[i] = x.min(most);
    }
    Ok(values)
}

fn auto([w, h]: [f64; 2], shape: &V, guest: Option<Rect>) -> Result<Vec<V>> {
    let [tl, tr, br, bl] = radii(&shape["host"], w, h)?;
    let mut path = vec![start(tl, 0.)];
    if let Some(Rect {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }) = guest
    {
        let [top, _, right, left] = radii(&shape["guest"], r - l, b - t)?;
        if t + top > 0. || l <= tl || r >= w - tr || b >= h {
            return Err(
                "The button does not lie across the straight part of the top edge of the bar"
                    .into(),
            );
        }
        let inset = |radius: f64| {
            let d = b - radius;
            if d >= 0. {
                0.
            } else {
                radius - (radius * radius - d * d).sqrt()
            }
        };
        path.push(line(l + inset(left), 0.));
        if b > left {
            path.push(line(l, b - left))
        }
        if left != 0. {
            path.push(arc(left, l + left, b, false))
        }
        path.push(line(r - right, b));
        if right != 0. {
            path.push(arc(right, r - inset(right), (b - right).max(0.), false))
        }
        path.push(line(r - inset(right), 0.));
    }
    for (radius, x, y, a, b) in [
        (tr, w - tr, 0., w, tr),
        (br, w, h - br, w - br, h),
        (bl, bl, h, 0., h - bl),
        (tl, 0., tl, tl, 0.),
    ] {
        path.push(line(x, y));
        if radius != 0. {
            path.push(arc(radius, a, b, true))
        }
    }
    Ok(path)
}

pub fn outline(shape: &V, size: &V, area: &V, margin: &V) -> Result<V> {
    let w = number(&size["width"], "width")?;
    let h = number(&size["height"], "height")?;
    let circular = shape["type"] == "CircularNotchedRectangle";
    if !circular && shape["type"] != "AutomaticNotchedShape" {
        return Err(UNSUPPORTED.into());
    }
    let mut guest = None;
    if circular || !shape["guest"].is_null() {
        let d = if margin.is_null() {
            4.
        } else {
            number(margin, "notchMargin")?
        };
        if !area.is_null() {
            let r = Rect {
                left: number(&area["left"], "left")? - d,
                top: number(&area["top"], "top")? - d,
                right: number(&area["right"], "right")? + d,
                bottom: number(&area["bottom"], "bottom")? + d,
            };
            guest = (r.left < w && r.right > 0. && r.top < h && r.bottom > 0.).then_some(r);
        }
    }
    let mut path = if !circular {
        auto([w, h], shape, guest)?
    } else if let Some(g) = guest {
        round([w, h], g, shape["inverted"] == true)
    } else {
        vec![start(0., 0.), line(w, 0.), line(w, h), line(0., h)]
    };
    path.push(json!({"op":"close"}));
    Ok(json!({"path":{"segments":path}}))
}
