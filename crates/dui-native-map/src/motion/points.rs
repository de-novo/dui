//! Android PathInterpolator reads sampled points in single precision.
//! Bound both the input and the subdivision of one easing. Reject an
//! unrepresentable curve in full instead of publishing a truncated table.
use super::*;
use crate::drawing::path;
use dui_core::source_model::DrawSegment;
const MAX_POINTS: usize = 8192;
const LIMIT: &str = "The motion curve needs too many points";
const INVALID: &str = "The curve points are not known";
type Point = [f32; 2];

fn pair([x, y]: [f64; 2]) -> F {
    F::object([("input", number(x)), ("output", number(y))])
}
fn table(points: Vec<F>) -> F {
    F::object([("kind", text("points")), ("points", F::List(points))])
}
pub(super) fn threshold(at: f64) -> F {
    table([[0., 0.], [at, 0.], [at, 1.], [1., 1.]].map(pair).to_vec())
}

#[derive(Clone, Copy)]
struct Entry {
    time: f32,
    point: Point,
}

fn sample(control: &[Point], time: f32) -> Entry {
    let t = time;
    let r = 1. - t;
    let point = std::array::from_fn(|i| {
        let (a, b, c) = (control[0][i], control[1][i], control[2][i]);
        if let Some(d) = control.get(3) {
            (r * r * r) * a + 3. * (r * r) * t * b + 3. * r * (t * t) * c + (t * t * t) * d[i]
        } else {
            r * (r * a + t * b) + t * (r * b + t * c)
        }
    });
    Entry { time, point }
}
fn half(control: &[Point], lo: Entry, hi: Entry, error: f32) -> (Entry, bool) {
    let mid = sample(control, (lo.time + hi.time) / 2.);
    let [x, y] = [0, 1].map(|i| mid.point[i] - (hi.point[i] + lo.point[i]) / 2.);
    (mid, x * x + y * y > error)
}

// Traverse left halves first. A cubic can pass a midpoint test at its
// inflection, so check its first quarter until that catches a deviation.
fn subdivide(control: &[Point], error: f32, out: &mut Vec<Point>) -> Read<()> {
    let mut quarter = control.len() == 4;
    let mut pending = vec![(sample(control, 0.), sample(control, 1.))];
    while let Some((a, b)) = pending.pop() {
        let (mid, mut far) = half(control, a, b, error);
        if !far && quarter {
            far = half(control, a, mid, error).1;
            if far {
                quarter = false
            }
        }
        if far {
            if mid.time == a.time || mid.time == b.time || pending.len() + out.len() >= MAX_POINTS {
                return Err(LIMIT.into());
            }
            pending.push((mid, b));
            pending.push((a, mid))
        } else {
            if out.len() >= MAX_POINTS {
                return Err(LIMIT.into());
            }
            out.push(b.point);
        }
    }
    Ok(())
}

pub(super) fn approximate(segments: &F, near: f64) -> Read<F> {
    if segments.items().len() >= MAX_POINTS {
        return Err(LIMIT.into());
    }
    let near = near as f32;
    if !near.is_finite() || near <= 0. {
        return Err(INVALID.into());
    }
    let mut points = vec![[0., 0.]];
    let mut start = [0., 0.];
    for segment in segments.items() {
        if !matches!(segment.items().len(), 2 | 4 | 6) {
            return Err(INVALID.into());
        }
        let mut controls = vec![start];
        for coords in segment.items().as_chunks::<2>().0 {
            let coordinate = |v: &F| {
                v.number()
                    .map(|n| n as f32)
                    .filter(|v| v.is_finite())
                    .ok_or(INVALID)
            };
            start = [coordinate(&coords[0])?, coordinate(&coords[1])?];
            controls.push(start)
        }
        if points.len() >= MAX_POINTS {
            return Err(LIMIT.into());
        }
        if controls.len() == 2 {
            points.push(start)
        } else {
            subdivide(&controls, near * near, &mut points)?
        }
    }
    points.dedup();
    Ok(table(
        points.into_iter().map(|p| pair(p.map(f64::from))).collect(),
    ))
}

pub(super) fn path(data: &F, near: f64) -> Read<F> {
    let source = data
        .text()
        .ok_or("The path data of the curve is not known")?;
    // Limit the parser's input too, before it builds a vector of commands.
    if source.len() > MAX_POINTS * 64 {
        return Err(LIMIT.into());
    }
    let all = path::segments(data, &mut path::Pen::default())
        .map_err(|e| gap("The path data of the curve is not known", &e))?;
    let mut segments = vec![];
    let mut previous = [0., 0.];
    for (i, segment) in all.into_iter().enumerate() {
        use DrawSegment::*;
        let invalid = |kind| {
            gap(
                "A path interpolator has one contour of lines and curves",
                kind,
            )
        };
        let (coords, end) = match segment {
            Move { x, y } if i == 0 => {
                if x != 0. || y != 0. {
                    return Err("A path interpolator starts at (0, 0)".into());
                }
                continue;
            }
            Move { .. } => return Err(invalid("move")),
            Close => return Err(invalid("close")),
            Arc { .. } => return Err(invalid("arc")),
            Line { x, y } => (numbers([x, y]), [x, y]),
            Quad { x1, y1, x, y } => (numbers([x1, y1, x, y]), [x, y]),
            Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => (numbers([x1, y1, x2, y2, x, y]), [x, y]),
        };
        if end[0] < previous[0] {
            return Err("A path interpolator does not go back in time".into());
        }
        if segments.len() >= MAX_POINTS {
            return Err(LIMIT.into());
        }
        segments.push(coords);
        previous = end;
    }
    if previous != [1., 1.] {
        return Err("A path interpolator ends at (1, 1)".into());
    }
    approximate(&F::List(segments), near)
}

// AndroidFlingSpline samples the horizontal Bézier parameter by bisection.
pub(super) fn spline(rule: &F) -> Read<F> {
    let count = rule.at("samples").number().ok_or(INVALID)? as usize;
    if count >= MAX_POINTS {
        return Err(LIMIT.into());
    }
    let [one, two] = rule.at("handles").items() else {
        return Err(INVALID.into());
    };
    let (one, two) = (one.number().ok_or(INVALID)?, two.number().ok_or(INVALID)?);
    let near = rule.at("near").number().ok_or(INVALID)?;
    let tension = rule.at("tension").number().ok_or(INVALID)?;
    let mut points = vec![];
    for i in 0..count {
        let input = i as f64 / count as f64;
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        let output = (0..64)
            .find_map(|_| {
                let t = lo + (hi - lo) / 2.;
                let along = |a, b| 3. * t * (1. - t) * ((1. - t) * a + t * b) + t.powf(3.);
                let found = along(one, two);
                if (found - input).abs() < near {
                    return Some(along(tension, 1.));
                }
                if found > input {
                    hi = t
                } else {
                    lo = t
                }
                None
            })
            .ok_or(INVALID)?;
        points.push(pair([input, output]))
    }
    points.push(pair([1., 1.]));
    Ok(table(points))
}

fn knot(a: [f64; 2], b: [f64; 2]) -> f64 {
    let [x, y] = [0, 1].map(|i| (a[i] - b[i]).abs());
    let scale = x.max(y);
    (scale * ((x / scale).powi(2) + (y / scale).powi(2)).sqrt()).sqrt()
}

// Centripetal Catmull-Rom. Mirror the end points so the tangents continue
// straight, then convert the two tangents of each interval to cubic handles.
pub(super) fn through(platform: &str, input: &[F], tension: f64) -> Read<F> {
    if input.len() > MAX_POINTS - 4 {
        return Err(LIMIT.into());
    }
    let mut points = vec![[0., 0.], [0., 0.]];
    for v in input {
        points.push([
            numeric(platform, v.at("dx"), "dx")?,
            numeric(platform, v.at("dy"), "dy")?,
        ])
    }
    points.push([1., 1.]);
    points[0] = points[2].map(|n| -n);
    points.push(points[points.len() - 2].map(|n| 2. - n));
    let mut segments = vec![];
    for window in points.windows(4) {
        let [a, b, c, d] = [window[0], window[1], window[2], window[3]];
        let (before, here, after) = (knot(a, b), knot(b, c), knot(c, d));
        let [x, y] = [0, 1].map(|i| {
            let tangent = |p: f64, q: f64, r: f64, t: f64, u: f64| {
                ((q - p) / t - (r - p) / (t + u) + (r - q) / u) * here * (1. - tension) * (1. / 3.)
            };
            [
                b[i] + tangent(a[i], b[i], c[i], before, here),
                c[i] - tangent(b[i], c[i], d[i], here, after),
            ]
        });
        if !x.into_iter().all(|n| (b[0]..=c[0]).contains(&n)) {
            return Err("The curve through the points goes back in time".into());
        }
        segments.push(numbers([x[0], y[0], x[1], y[1], c[0], c[1]]))
    }
    Ok(F::List(segments))
}
