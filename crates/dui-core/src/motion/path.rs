//! The way of a box that does not move along a straight line at one speed (source model §9).

use crate::motion::interpolate::mix;
use crate::motion::moment::LaidOutBox;
use crate::source_model::animation::{ArcBend, GeometryPath, PathCurve, PathPoints};

type Point = (f64, f64);

const START: Point = (0.0, 0.0);
/// How finely a curve is cut to walk it at a constant speed. A pixel of a way across a large
/// screen is far shorter than a cut's distance from the curve.
const CUTS: u32 = 256;

const fn minus(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}

/// The box `p` of the way, with the size it has between the two.
pub fn frame(path: &GeometryPath, from: &LaidOutBox, to: &LaidOutBox, p: f64) -> LaidOutBox {
    if path.curve == PathCurve::Stretch {
        return stretched(from, to, p);
    }
    // A corner or the centre, as shares of the box.
    let at = |of: &LaidOutBox, share: Point| {
        (
            share.0.mul_add(of.width, of.x),
            share.1.mul_add(of.height, of.y),
        )
    };
    let moved = |share: Point| {
        let (start, end) = (at(from, share), at(to, share));
        let way = place(&path.curve, minus(end, start), p);
        (start.0 + way.0, start.1 + way.1)
    };
    let corners = |first: Point| {
        let second = (1.0 - first.0, 1.0 - first.1);
        let (a, b) = (moved(first), moved(second));
        LaidOutBox {
            x: if first.0 == 0.0 { a.0 } else { b.0 },
            y: if first.1 == 0.0 { a.1 } else { b.1 },
            width: (b.0 - a.0) * (second.0 - first.0),
            height: (b.1 - a.1) * (second.1 - first.1),
        }
    };
    match path.points {
        PathPoints::Center => {
            let (x, y) = moved((0.5, 0.5));
            let width = mix(from.width, to.width, p);
            let height = mix(from.height, to.height, p);
            LaidOutBox {
                x: x - width / 2.0,
                y: y - height / 2.0,
                width,
                height,
            }
        }
        PathPoints::Corners => corners(START),
        PathPoints::FacingCorners => {
            let way = minus(at(to, (0.5, 0.5)), at(from, (0.5, 0.5)));
            corners(facing(way))
        }
    }
}

/// The box whose side in front hurries and whose side behind takes its time.
fn stretched(from: &LaidOutBox, to: &LaidOutBox, p: f64) -> LaidOutBox {
    let (sine, cosine) = (p * std::f64::consts::FRAC_PI_2).sin_cos();
    let (ahead, behind) = (sine, 1.0 - cosine);
    // The start and the length along one axis.
    let along = |a: (f64, f64), b: (f64, f64)| {
        let forwards = b.1.mul_add(0.5, b.0) >= a.1.mul_add(0.5, a.0);
        let shares = if forwards {
            (behind, ahead)
        } else {
            (ahead, behind)
        };
        let start = mix(a.0, b.0, shares.0);
        (start, mix(a.0 + a.1, b.0 + b.1, shares.1) - start)
    };
    let (x, width) = along((from.x, from.width), (to.x, to.width));
    let (y, height) = along((from.y, from.height), (to.y, to.height));
    LaidOutBox {
        x,
        y,
        width,
        height,
    }
}

/// The corner whose diagonal points most in the direction of `way`. Along an axis two are as
/// good, and the main diagonal counts.
fn facing(way: Point) -> Point {
    let corner = |way: f64, other: f64| {
        let back = if way == 0.0 { other < 0.0 } else { way < 0.0 };
        if back { 1.0 } else { 0.0 }
    };
    (corner(way.0, way.1), corner(way.1, way.0))
}

/// How far a point is from its start, `p` of a way that ends at `way`.
fn place(curve: &PathCurve, way: Point, p: f64) -> Point {
    match curve {
        PathCurve::CircleArc => circle(way, p),
        // A point that is on no side: `stretched` moves the sides.
        PathCurve::Stretch => (way.0 * p, way.1 * p),
        PathCurve::QuarterEllipse { bend } => {
            let across = match bend {
                ArcBend::Above => way.1 >= 0.0,
                ArcBend::Below => way.1 < 0.0,
            };
            walk(p, |t| {
                let (sine, cosine) = (t * std::f64::consts::FRAC_PI_2).sin_cos();
                let (long, short) = (sine, 1.0 - cosine);
                let shares = if across { (long, short) } else { (short, long) };
                (way.0 * shares.0, way.1 * shares.1)
            })
        }
        PathCurve::LimitedArc {
            min_across,
            min_down,
            max,
        } => {
            let tip = tip(way, *min_across, *min_down, *max);
            let first = (tip.0 / 2.0, tip.1 / 2.0);
            let second = (f64::midpoint(tip.0, way.0), f64::midpoint(tip.1, way.1));
            walk(p, |t| cubic(START, first, second, way, t))
        }
        PathCurve::Pattern { segments } => {
            // The pattern runs from (0, 0) to (1, 0): turned and scaled onto the way.
            let turned =
                |x: f64, y: f64| (x.mul_add(way.0, -(y * way.1)), x.mul_add(way.1, y * way.0));
            #[expect(clippy::cast_precision_loss, reason = "a pattern has few segments")]
            let count = segments.len() as f64;
            walk(p, |t| {
                let mut start = START;
                let mut left = t * count;
                for &[x1, y1, x2, y2, x, y] in segments {
                    if left <= 1.0 {
                        let (at_x, at_y) = cubic(start, (x1, y1), (x2, y2), (x, y), left);
                        return turned(at_x, at_y);
                    }
                    left -= 1.0;
                    start = (x, y);
                }
                turned(start.0, start.1)
            })
        }
    }
}

/// The angle of the circle that leaves along the longer side of the way and meets its end.
fn sweep(way: Point) -> f64 {
    let (across, down) = (way.0.abs(), way.1.abs());
    2.0 * across.min(down).atan2(across.max(down))
}

/// A part of a circle at a constant angular speed: across at the start of a wide way, and
/// upright at the end of a tall one.
fn circle(way: Point, p: f64) -> Point {
    let angle = sweep(way);
    if angle == 0.0 {
        return (way.0 * p, way.1 * p);
    }
    let long = |t: f64| (angle * t).sin() / angle.sin();
    let short = |t: f64| (1.0 - (angle * t).cos()) / (1.0 - angle.cos());
    if way.0.abs() >= way.1.abs() {
        (way.0 * long(p), way.1 * short(p))
    } else {
        let back = 1.0 - p;
        (way.0 * (1.0 - short(back)), way.1 * (1.0 - long(back)))
    }
}

/// Where the tangents at both ends meet: below the way, and right of an upright one. The
/// angles are in degrees.
fn tip(way: Point, min_across: f64, min_down: f64, max: f64) -> Point {
    let min = if way.0.abs() >= way.1.abs() {
        min_across
    } else {
        min_down
    };
    let angle = sweep(way).to_degrees().max(min).min(max);
    let rise = (angle.to_radians() / 2.0).tan() / 2.0;
    let side = if way.0 > 0.0 || (way.0 == 0.0 && way.1 < 0.0) {
        rise
    } else {
        -rise
    };
    (
        way.0.mul_add(0.5, -(way.1 * side)),
        way.1.mul_add(0.5, way.0 * side),
    )
}

fn cubic(start: Point, first: Point, second: Point, end: Point, t: f64) -> Point {
    let back = 1.0 - t;
    let shares = [
        back * back * back,
        3.0 * back * back * t,
        3.0 * back * t * t,
        t * t * t,
    ];
    let along = |values: [f64; 4]| {
        values
            .iter()
            .zip(shares)
            .map(|(value, share)| value * share)
            .sum()
    };
    (
        along([start.0, first.0, second.0, end.0]),
        along([start.1, first.1, second.1, end.1]),
    )
}

/// The point after `p` of the length of `curve`, which goes on straight past its ends.
fn walk(p: f64, curve: impl Fn(f64) -> Point) -> Point {
    let cuts: Vec<Point> = (0..=CUTS)
        .map(|cut| curve(f64::from(cut) / f64::from(CUTS)))
        .collect();
    let pieces: Vec<(Point, Point, f64)> = (cuts.iter().zip(cuts.iter().skip(1)))
        .map(|(&a, &b)| {
            let way = minus(b, a);
            (a, b, way.0.hypot(way.1))
        })
        .filter(|(.., length)| *length > 0.0)
        .collect();
    let mut left = p * pieces.iter().map(|(.., length)| length).sum::<f64>();
    let last = pieces.len().saturating_sub(1);
    for (index, (a, b, length)) in pieces.iter().enumerate() {
        if left <= *length || index == last {
            let share = left / length;
            return (mix(a.0, b.0, share), mix(a.1, b.1, share));
        }
        left -= length;
    }
    START
}

#[cfg(test)]
mod tests;
