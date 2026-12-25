//! Rounded superellipses measured in rules/controls/measured/flutter-drawing.v1.json.
//! Each half-corner joins a superellipse to a circular arc at a common tangent.
//! The diagonal of that arc is the same as for a conventional rounded corner.
use super::shapes::{Radius, Rect};
use crate::foundation::number::six_decimals as short;
use dui_core::source_model::DrawSegment as S;
use std::f64::consts::{FRAC_1_SQRT_2 as D, FRAC_PI_4, PI, SQRT_2};

type Point = [f64; 2];
type Cubic = [Point; 4];

fn exponent(side: f64, table: &[[f64; 2]]) -> f64 {
    let index = table
        .partition_point(|pair| pair[0] < side)
        .clamp(1, table.len() - 1);
    let [a, low] = table[index - 1];
    let [b, high] = table[index];
    low + (side - a) / (b - a) * (high - low)
}

struct Touch {
    x: f64,
    y: f64,
    slope: f64,
    center: f64,
    radius: f64,
}

fn touch(x: f64, n: f64) -> Touch {
    let y = (1. - x.powf(n)).powf(1. / n);
    let (nx, ny) = (x.powf(n - 1.), y.powf(n - 1.));
    let center = x - (y - x) / (ny - nx) * nx;
    Touch {
        x,
        y,
        center,
        radius: (x - center).hypot(y - center),
        slope: -nx / ny,
    }
}

/// Find the first bracket starting near the diagonal, then bisect it.
fn tangent(n: f64, diagonal: f64) -> Option<Touch> {
    let distance = |x| {
        let t = touch(x, n);
        t.radius - SQRT_2 * (diagonal - t.center)
    };
    let limit = 0.5_f64.powf(1. / n) * 0.9999;
    let sign = distance(limit).signum();
    let i = (1..400)
        .rev()
        .find(|&i| distance(limit * f64::from(i) / 400.).signum() != sign)?;
    let mut low = limit * f64::from(i) / 400.;
    let mut high = limit * f64::from(i + 1) / 400.;
    for _ in 0..50 {
        let mid = (high + low) / 2.;
        if distance(mid).signum() == sign {
            high = mid
        } else {
            low = mid
        }
    }
    Some(touch(high, n))
}

fn half(length: f64, table: &[[f64; 2]]) -> Vec<Cubic> {
    let n = exponent(2. * length, table);
    let join = (length > 1.005)
        .then(|| tangent(n, (length - (1. - D)) / length))
        .flatten();
    let Some(t) = join else {
        let mut result = vec![];
        if length > 1. {
            result.push([[length, 0.], [length, 0.], [1., 0.], [1., 0.]])
        }
        let k = 4. / 3. * (PI / 16.).tan();
        result.push([
            [1., 0.],
            [1. - k, 0.],
            [1. - D + k * D, 1. - D - k * D],
            [1. - D, 1. - D],
        ]);
        return result;
    };
    let mut curves = Vec::with_capacity(7);
    let (mut x, mut y, mut slope) = (0., 1., 0.);
    for i in 1..=6 {
        let next = touch(1. - (1. - t.x).powf(f64::from(i) / 6.), n);
        let d = (next.x - x) / 3.;
        curves.push([
            [x, y],
            [x + d, y + d * slope],
            [next.x - d, next.y - d * next.slope],
            [next.x, next.y],
        ]);
        (x, y, slope) = (next.x, next.y, next.slope);
    }
    let angle = (t.y - t.center).atan2(t.x - t.center);
    let k = 4. / 3. * ((angle - FRAC_PI_4) / 4.).tan() * t.radius;
    let end = t.center + t.radius * D;
    curves.push([
        [t.x, t.y],
        [t.x + k * angle.sin(), t.y - k * angle.cos()],
        [end - k * D, end + k * D],
        [end, end],
    ]);
    for point in curves.iter_mut().flatten() {
        *point = point.map(|n| length - n * length);
    }
    curves
}

fn share(length: f64, a: f64, b: f64) -> f64 {
    if a + b > 0. {
        length * a / (a + b)
    } else {
        length / 2.
    }
}

pub fn outline(rect: Rect, radii: [Radius; 4]) -> Option<Vec<S>> {
    let table: [[f64; 2]; 17] =
        serde_json::from_str(include_str!("../../../../rules/superellipse.v1.json")).ok()?;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let start = share(width, radii[0].x, radii[1].x);
    let mut segments = vec![S::Move {
        x: short(rect.left + start),
        y: short(rect.top),
    }];
    for index in [1, 2, 3, 0] {
        let (x, y, dx, dy) = rect.corner(index);
        let r = radii[index];
        if r.x <= 0. || r.y <= 0. {
            segments.push(S::Line {
                x: short(x),
                y: short(y),
            });
            continue;
        }
        let along = share(width, r.x, radii[index ^ 1].x) / r.x;
        let down = share(height, r.y, radii[index ^ 3].y) / r.y;
        let mut first = true;
        for reverse in [false, true] {
            let vertical = (index % 2 == 0) != reverse;
            let mut curves = half(if vertical { down } else { along }, &table);
            if reverse {
                curves.reverse()
            }
            for mut curve in curves {
                if reverse {
                    curve.reverse()
                }
                let [[sx, sy], [x1, y1], [x2, y2], [x, y]] = curve.map(|p| {
                    let [u, v] = if vertical { [p[1], p[0]] } else { p };
                    [short(x + dx * u * r.x), short(y + dy * v * r.y)]
                });
                if first {
                    segments.push(S::Line { x: sx, y: sy });
                    first = false
                }
                segments.push(S::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                });
            }
        }
    }
    segments.push(S::Close);
    Some(segments)
}
