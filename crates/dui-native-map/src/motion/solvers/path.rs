//! Android samples bounded cubic deviations. Core Animation uses the exact
//! coordinate cubics unless the layer travels at constant speed.
use super::*;
type Point = [f64; 2];
type Piece = [Point; 4];
const THIRD: f64 = 1. / 3.;
const FINE: usize = 200;
const TANGENT: f64 = 1e-4;
const SEEN: f64 = 0.05;
const TOLERANCE: f64 = 0.5;
fn point(v: &F) -> Read<Point> {
    Ok([get(v, "x")?, get(v, "y")?])
}
fn mix(a: Point, b: Point, t: f64) -> Point {
    [0, 1].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn piece(v: &F, a: Point, close: Option<Point>) -> Read<Piece> {
    let kind = v.string("kind").unwrap_or_default();
    let d = match (kind, close) {
        ("close", Some(first)) => first,
        ("line" | "quad" | "cubic", _) => point(v)?,
        _ => return Err(gap("A segment of this kind has no form in the model", kind)),
    };
    let (b, c) = if kind == "cubic" {
        (
            [get(v, "x1")?, get(v, "y1")?],
            [get(v, "x2")?, get(v, "y2")?],
        )
    } else if kind == "quad" {
        let q = [get(v, "x1")?, get(v, "y1")?];
        let handle = |p: Point| [0, 1].map(|i| p[i] + 2. * (q[i] - p[i]) * THIRD);
        (handle(a), handle(d))
    } else {
        (mix(a, d, THIRD), mix(d, a, THIRD))
    };
    for n in b.into_iter().chain(c) {
        finite(n)?;
    }
    Ok([a, b, c, d])
}
pub(super) fn cubic(v: &F) -> Read<F> {
    let [_, b, c, d] = piece(v.at("segment"), point(v.at("from"))?, None)?;
    Ok(numbers([b, c, d].into_iter().flatten()))
}
fn pieces(v: &F, reason: &str, close: bool) -> Read<Vec<Piece>> {
    if let Some(message) = v.text() {
        return Err(message.into());
    }
    let [start, rest @ ..] = v.items() else {
        return Err(reason.into());
    };
    if start.string("kind") != Some("move") || rest.is_empty() {
        return Err(reason.into());
    }
    if rest.len() > MAX_FRAMES {
        return Err(LIMIT.into());
    }
    let first = point(start)?;
    let mut from = first;
    rest.iter()
        .map(|part| {
            let curve = piece(part, from, close.then_some(first))?;
            from = curve[3];
            Ok(curve)
        })
        .collect()
}
pub(super) fn pattern(v: &F) -> Read<F> {
    let path = pieces(
        v,
        "A pattern of movement needs path data that starts at a point",
        false,
    )?;
    let [x, y] = path[0][0];
    let last = path.len() - 1;
    let [u, w] = path[last][3];
    let (dx, dy) = (u - x, w - y);
    let square = finite(dx * dx + dy * dy)?;
    if square == 0. {
        return Err("A pattern of movement must not end where it starts".into());
    }
    let mut out = vec![];
    for (i, curve) in path.iter().enumerate() {
        let mut coords = vec![];
        for (j, [a, b]) in curve.iter().enumerate().skip(1) {
            if i == last && j == 3 {
                coords.extend([1., 0.]);
                continue;
            }
            coords.push(finite(((a - x) * dx + (b - y) * dy) / square)?);
            coords.push(finite(((b - y) * dx - (a - x) * dy) / square)?);
        }
        out.push(numbers(coords))
    }
    Ok(F::List(out))
}
fn bend([a, b, c, d]: Piece) -> Read<f64> {
    let off = |p: Point, t: f64| {
        let [x, y] = [0, 1].map(|i| p[i] - a[i] - (d[i] - a[i]) * t);
        length(x, y)
    };
    finite(0.75 * off(b, THIRD).max(off(c, 2. * THIRD)))
}
fn endpoints(curve: Piece, out: &mut Vec<Point>) -> Read<()> {
    let middle = |a: Point, b: Point| [0, 1].map(|i| (a[i] + b[i]) / 2.);
    let mut stack = vec![curve];
    while let Some([a, b, c, d]) = stack.pop() {
        if out.len() + stack.len() >= MAX_FRAMES {
            return Err(LIMIT.into());
        }
        if bend([a, b, c, d])? <= TOLERANCE {
            out.push(d);
            continue;
        }
        let (ab, bc, cd) = (middle(a, b), middle(b, c), middle(c, d));
        let (left, right) = (middle(ab, bc), middle(bc, cd));
        let mid = middle(left, right);
        stack.extend([[mid, right, cd, d], [a, ab, left, mid]]);
    }
    Ok(())
}
pub(super) fn along(v: &F) -> Read<F> {
    let path = pieces(
        v,
        "A path of values needs path data that starts at a point",
        false,
    )?;
    let mut points = vec![path[0][0]];
    for curve in path {
        endpoints(curve, &mut points)?
    }
    let mut lengths = vec![0.];
    let mut total = 0.;
    for pair in points.windows(2) {
        total += length(pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        lengths.push(total)
    }
    if finite(total)? == 0. {
        return Err("A path of values must have a length".into());
    }
    let mut previous = -1.;
    let mut frames = vec![];
    for (p, way) in points.into_iter().zip(lengths) {
        let offset = way / total;
        if offset > previous {
            frames.push(F::object([
                ("offset", number(offset)),
                ("value", numbers(p)),
            ]))
        }
        previous = offset
    }
    Ok(F::List(frames))
}
fn at([a, b, c, d]: Piece, t: f64) -> Point {
    let (ab, bc, cd) = (mix(a, b, t), mix(b, c, t), mix(c, d, t));
    mix(mix(ab, bc, t), mix(bc, cd, t), t)
}
fn samples(path: &[Piece], times: &[f64], even: bool, turn: bool) -> Read<Vec<[f64; 4]>> {
    if path.len() > MAX_ROWS / (FINE + 1) {
        return Err(LIMIT.into());
    }
    let mut rows = Vec::<[f64; 4]>::with_capacity(path.len() * (FINE + 1));
    let mut way = 0.;
    let mut angle = 0.;
    for (i, &curve) in path.iter().enumerate() {
        for step in 0..=FINE {
            let t = step as f64 / FINE as f64;
            let [x, y] = at(curve, t);
            if turn {
                let a = at(curve, (t - TANGENT).max(0.));
                let b = at(curve, (t + TANGENT).min(1.));
                let degrees = (b[1] - a[1]).atan2(b[0] - a[0]) * 180. / std::f64::consts::PI;
                angle = if rows.is_empty() {
                    degrees
                } else {
                    degrees + 360. * (((angle - degrees) / 360. + 0.5).floor())
                };
            }
            let offset = if even {
                if let Some(last) = rows.last() {
                    way += length(x - last[1], y - last[2]);
                }
                way
            } else {
                times[i] + ((times[i + 1] - times[i]) * step as f64) / FINE as f64
            };
            rows.push([finite(offset)?, finite(x)?, finite(y)?, finite(angle)?])
        }
    }
    if even {
        if way == 0. {
            return Err("A path of values must have a length".into());
        }
        for row in &mut rows {
            row[0] /= way
        }
    }
    Ok(rows)
}
fn coordinate(path: &[Piece], times: &[f64], axis: usize) -> Read<F> {
    let mut frames = vec![];
    for (i, curve) in path.iter().enumerate() {
        let [a, b, c, d] = curve.map(|p| p[axis]);
        frames.extend(splines::cubic(
            [times[i], a],
            [times[i + 1], d],
            [3. * (b - a), 3. * (d - c)],
        )?);
        if frames.len() >= MAX_FRAMES {
            return Err(LIMIT.into());
        }
    }
    frames.push(frame(1., path[path.len() - 1][3][axis]));
    Ok(F::List(frames))
}
fn column(rows: &[[f64; 4]], axis: usize, extra: f64) -> Read<F> {
    let indices = rows::column(rows, axis, SEEN)?;
    if indices.len() > MAX_FRAMES {
        return Err(LIMIT.into());
    }
    Ok(F::List(
        indices
            .into_iter()
            .map(|i| frame(rows[i][0], rows[i][axis] + extra))
            .collect(),
    ))
}
pub(super) fn layer(v: &F) -> Read<F> {
    let path = pieces(v.at("segments"), "The path does not start at a point", true)?;
    let given = v.field("times").filter(|n| **n != F::Null);
    let times = if let Some(times) = given {
        if times.items().len() != path.len() + 1 {
            return Err("The path has another number of steps than the keyframes".into());
        }
        times.items().iter().map(scalar).collect::<Read<Vec<_>>>()?
    } else {
        (0..=path.len())
            .map(|i| i as f64 / path.len() as f64)
            .collect()
    };
    let even = yes(v, "paced") && given.is_none();
    let mode = v.string("rotationMode");
    let rows = if even || mode.is_some() {
        samples(&path, &times, even, mode.is_some())?
    } else {
        vec![]
    };
    let axis = |i: usize| {
        if even {
            column(&rows, i + 1, 0.)
        } else {
            coordinate(&path, &times, i)
        }
    };
    let mut result = F::object([("x", axis(0)?), ("y", axis(1)?)]);
    if let Some(name) = mode {
        let extra = match name.rsplit('.').next() {
            Some("rotateAuto" | "auto") => 0.,
            Some("rotateAutoReverse" | "autoReverse") => 180.,
            _ => return Err(gap("The way the layer turns is not known", name)),
        };
        result.put("degrees", column(&rows, 3, extra)?)
    }
    Ok(result)
}

// Source path parsing runs on the host. Resolve named angles and all fixed
// curve fields here, using only the arguments selected by the declaration.
pub(super) fn geometry(v: &F) -> Read<F> {
    let rule = v.at("rule");
    let mut curve = rule.at("curve").clone();
    if rule.has("data") {
        curve.put("segments", pattern(v.at("segments"))?);
    } else {
        for (key, value) in rule.at("curve").pairs() {
            if let Some(name) = value.text().and_then(|s| s.strip_prefix('$')) {
                let angle = numeric(
                    v.string("platform").unwrap_or_default(),
                    v.at("values").at(name),
                    name,
                )?;
                curve.put(key, crate::motion::timing::amount(angle));
            }
        }
    }
    let mut result = F::object([("curve", curve)]);
    result.assign("points", rule.field("points"));
    Ok(result)
}
