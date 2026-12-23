//! Paths and matrices of a drawing as SVG writes them.

use dui_core::source_model as sm;
use std::{
    f64::consts::{PI, TAU},
    fmt::Write as _,
};

/// `a · b`, both as `a b c d e f`.
pub(super) fn multiply(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

pub(super) fn matrix_text(m: [f64; 6]) -> String {
    format!(
        "matrix({} {} {} {} {} {})",
        m[0], m[1], m[2], m[3], m[4], m[5]
    )
}

pub(super) fn rule(rule: sm::DrawFillRule) -> &'static str {
    match rule {
        sm::DrawFillRule::Nonzero => "nonzero",
        sm::DrawFillRule::Evenodd => "evenodd",
    }
}

/// The SVG path data of a path.
pub(super) fn path_data(path: &sm::DrawPath) -> String {
    let mut data = String::new();
    let mut open = false;
    for segment in &path.segments {
        match segment {
            sm::DrawSegment::Move { x, y } => {
                let _ = write!(data, "M{x} {y}");
                open = true;
            }
            sm::DrawSegment::Line { x, y } => {
                let _ = write!(data, "{}{x} {y}", if open { "L" } else { "M" });
                open = true;
            }
            sm::DrawSegment::Quad { x1, y1, x, y } => {
                let _ = write!(data, "Q{x1} {y1} {x} {y}");
            }
            sm::DrawSegment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let _ = write!(data, "C{x1} {y1} {x2} {y2} {x} {y}");
            }
            sm::DrawSegment::Arc { .. } => {
                arc_data(&mut data, segment, open);
                open = true;
            }
            sm::DrawSegment::Close => data.push('Z'),
        }
    }
    data
}

/// The path of an axis-aligned rectangle.
pub(super) fn rectangle(x: f64, y: f64, width: f64, height: f64) -> sm::DrawPath {
    let corner = |x, y| sm::DrawSegment::Line { x, y };
    sm::DrawPath {
        segments: vec![
            sm::DrawSegment::Move { x, y },
            corner(x + width, y),
            corner(x + width, y + height),
            corner(x, y + height),
            sm::DrawSegment::Close,
        ],
    }
}

/// An arc as the HTML Standard's `ellipse()` draws it: a line to its start, then the
/// sweep from `start` to `end`, a whole turn when the angles are a turn or more apart.
pub(super) fn arc_data(data: &mut String, segment: &sm::DrawSegment, open: bool) {
    let sm::DrawSegment::Arc {
        cx,
        cy,
        rx,
        ry,
        rotation,
        start,
        end,
        counterclockwise,
    } = *segment
    else {
        return;
    };
    let sweep = if counterclockwise {
        let turn = start - end;
        if turn >= TAU {
            -TAU
        } else {
            -turn.rem_euclid(TAU)
        }
    } else {
        let turn = end - start;
        if turn >= TAU {
            TAU
        } else {
            turn.rem_euclid(TAU)
        }
    };
    let at = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        let (rs, rc) = rotation.sin_cos();
        (
            cx + rx * cos * rc - ry * sin * rs,
            cy + rx * cos * rs + ry * sin * rc,
        )
    };
    let first = at(start);
    let _ = write!(
        data,
        "{}{} {}",
        if open { "L" } else { "M" },
        first.0,
        first.1
    );
    if rx <= 0.0 || ry <= 0.0 || sweep == 0.0 {
        let last = at(start + sweep);
        let _ = write!(data, "L{} {}", last.0, last.1);
        return;
    }
    // Pieces of at most a quarter turn need no large-arc flag.
    let pieces = (sweep.abs() / (PI / 2.0)).ceil().max(1.0);
    let flag = u8::from(sweep > 0.0);
    let degrees = rotation.to_degrees();
    for piece in 1..=(pieces as u32) {
        let point = at(start + sweep * f64::from(piece) / pieces);
        let _ = write!(
            data,
            "A{rx} {ry} {degrees} 0 {flag} {} {}",
            point.0, point.1
        );
    }
}

/// The point `matrix` moves `point` to.
pub(super) fn transformed([a, b, c, d, e, f]: [f64; 6], (x, y): (f64, f64)) -> (f64, f64) {
    (a * x + c * y + e, b * x + d * y + f)
}

/// The matrix that undoes `matrix`, or `None` when nothing does.
pub(super) fn invert([a, b, c, d, e, f]: [f64; 6]) -> Option<[f64; 6]> {
    let determinant = a * d - b * c;
    if determinant == 0.0 || !determinant.is_finite() {
        return None;
    }
    let [a, b, c, d] = [d, -b, -c, a].map(|value| value / determinant);
    Some([a, b, c, d, -(a * e + c * f), -(b * e + d * f)])
}
