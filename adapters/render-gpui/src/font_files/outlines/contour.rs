//! Contour geometry for rewritten outlines: cubic curves as quadratic ones, and the slant and
//! outset of synthetic styles.

use super::Shape;

/// The points of one contour: x, y in font units and whether the point is on the curve.
pub(crate) type Contour = Vec<(f32, f32, bool)>;

/// Points of a quadratic curve per flattened piece when an outline is emboldened.
const PIECES_PER_CURVE: usize = 6;
/// The longest miter, as a multiple of the outset, before a sharp corner is cut.
const MITER_LIMIT: f32 = 4.0;

/// A cubic curve from `p[0]` as four quadratic curves, without its start point. Each quarter
/// keeps the ends and tangents of the cubic; the control point is the mean of the two that
/// each tangent alone gives.
pub(crate) fn cubic_as_quadratics(p: [(f32, f32); 4]) -> Vec<(f32, f32, bool)> {
    let at = |t: f32| {
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        (
            a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0,
            a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1,
        )
    };
    let slope = |t: f32| {
        let u = 1.0 - t;
        let (a, b, c) = (3.0 * u * u, 6.0 * u * t, 3.0 * t * t);
        (
            a * (p[1].0 - p[0].0) + b * (p[2].0 - p[1].0) + c * (p[3].0 - p[2].0),
            a * (p[1].1 - p[0].1) + b * (p[2].1 - p[1].1) + c * (p[3].1 - p[2].1),
        )
    };
    let mut points = Vec::new();
    for quarter in 0..4 {
        let (t0, t1) = (quarter as f32 / 4.0, (quarter + 1) as f32 / 4.0);
        let (start, end, third) = (at(t0), at(t1), (t1 - t0) / 3.0);
        let (s0, s1) = (slope(t0), slope(t1));
        let first = (start.0 + s0.0 * third, start.1 + s0.1 * third);
        let second = (end.0 - s1.0 * third, end.1 - s1.1 * third);
        let control = (
            (3.0 * (first.0 + second.0) - start.0 - end.0) / 4.0,
            (3.0 * (first.1 + second.1) - start.1 - end.1) / 4.0,
        );
        points.extend([(control.0, control.1, false), (end.0, end.1, true)]);
    }
    points
}

/// The contours of a glyph changed by `shape`: moved outward, then slanted.
pub(crate) fn shaped(contours: Vec<Contour>, shape: Shape) -> Vec<Contour> {
    let mut contours = if shape.outset > 0.0 {
        let outward = if glyph_area(&contours) < 0.0 {
            1.0
        } else {
            -1.0
        };
        contours
            .iter()
            .map(|contour| offset(&flattened(contour), shape.outset * outward))
            .filter(|contour| contour.len() > 2)
            .collect()
    } else {
        contours
    };
    if shape.slant != 0.0 {
        for point in contours.iter_mut().flatten() {
            point.0 += shape.slant * point.1;
        }
    }
    contours
}

/// The rounded box of all points, as `glyf` records it.
pub(crate) fn bounds(contours: &[Contour]) -> Option<(i16, i16, i16, i16)> {
    let mut points = contours.iter().flatten();
    let first = points.next()?;
    let round = |value: f32| value.round() as i16;
    let start = (
        round(first.0),
        round(first.1),
        round(first.0),
        round(first.1),
    );
    Some(points.fold(start, |(x0, y0, x1, y1), point| {
        let (x, y) = (round(point.0), round(point.1));
        (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
    }))
}

/// The signed area of all contours (positive when counter-clockwise with y up). TrueType
/// draws outer contours clockwise, CFF counter-clockwise; the sign says which way is out.
fn glyph_area(contours: &[Contour]) -> f32 {
    contours
        .iter()
        .map(|contour| {
            let points = flattened(contour);
            let next = points.iter().cycle().skip(1);
            points
                .iter()
                .zip(next)
                .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
                .sum::<f32>()
                / 2.0
        })
        .sum()
}

/// A contour as corners only: each quadratic curve becomes straight pieces. TrueType allows
/// two off-curve points in a row, with an implied on-curve point between them.
fn flattened(contour: &Contour) -> Vec<(f32, f32)> {
    let Some(start) = contour.iter().position(|point| point.2) else {
        return Vec::new();
    };
    let count = contour.len();
    let mut corners = Vec::new();
    let mut from = (contour[start].0, contour[start].1);
    let mut control: Option<(f32, f32)> = None;
    for step in 1..=count {
        let (x, y, on) = contour[(start + step) % count];
        match (on, control) {
            (true, None) => corners.push(from),
            (true, Some(c)) => corners.extend(curve(from, c, (x, y))),
            (false, None) => {
                control = Some((x, y));
                continue;
            }
            (false, Some(c)) => {
                let middle = ((c.0 + x) / 2.0, (c.1 + y) / 2.0);
                corners.extend(curve(from, c, middle));
                from = middle;
                control = Some((x, y));
                continue;
            }
        }
        from = (x, y);
        control = None;
    }
    corners.dedup();
    corners
}

/// The start and inner points of a quadratic curve, without its end.
fn curve(from: (f32, f32), control: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    (0..PIECES_PER_CURVE)
        .map(|piece| {
            let t = piece as f32 / PIECES_PER_CURVE as f32;
            let u = 1.0 - t;
            (
                u * u * from.0 + 2.0 * u * t * control.0 + t * t * to.0,
                u * u * from.1 + 2.0 * u * t * control.1 + t * t * to.1,
            )
        })
        .collect()
}

/// A closed polygon with every edge moved `distance` to its left (y up), corners joined by
/// miters no longer than [`MITER_LIMIT`] times the distance.
fn offset(points: &[(f32, f32)], distance: f32) -> Contour {
    let count = points.len();
    if count < 3 {
        return Vec::new();
    }
    let normal = |a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = (dx * dx + dy * dy).sqrt().max(f32::EPSILON);
        (-dy / length, dx / length)
    };
    (0..count)
        .map(|at| {
            let (before, point, after) = (
                points[(at + count - 1) % count],
                points[at],
                points[(at + 1) % count],
            );
            let (n0, n1) = (normal(before, point), normal(point, after));
            let (mx, my) = (n0.0 + n1.0, n0.1 + n1.1);
            let length = (mx * mx + my * my).sqrt();
            let (mx, my) = if length < 1e-4 {
                n0
            } else {
                (mx / length, my / length)
            };
            let reach = (distance / (mx * n0.0 + my * n0.1).max(1.0 / MITER_LIMIT))
                .clamp(-MITER_LIMIT * distance.abs(), MITER_LIMIT * distance.abs());
            (point.0 + mx * reach, point.1 + my * reach, true)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(clockwise: bool) -> Contour {
        let mut points = vec![
            (0.0, 0.0, true),
            (0.0, 100.0, true),
            (100.0, 100.0, true),
            (100.0, 0.0, true),
        ];
        if !clockwise {
            points.reverse();
        }
        points
    }

    #[test]
    fn emboldening_moves_every_edge_out_whatever_the_outline_direction() {
        for clockwise in [true, false] {
            let shape = Shape {
                slant: 0.0,
                outset: 10.0,
            };
            let grown = shaped(vec![square(clockwise)], shape);
            assert_eq!(bounds(&grown), Some((-10, -10, 110, 110)), "{clockwise}");
        }
    }

    #[test]
    fn a_counter_shrinks_when_the_glyph_grows() {
        // A ring: the outer square clockwise, the hole counter-clockwise, as TrueType has it.
        let hole: Contour = square(false)
            .into_iter()
            .map(|(x, y, on)| (25.0 + x / 2.0, 25.0 + y / 2.0, on))
            .collect();
        let grown = shaped(
            vec![square(true), hole],
            Shape {
                slant: 0.0,
                outset: 5.0,
            },
        );
        assert_eq!(bounds(&grown[1..]), Some((30, 30, 70, 70)));
    }

    #[test]
    fn slanting_shifts_points_by_their_height() {
        let slanted = shaped(
            vec![square(true)],
            Shape {
                slant: 0.25,
                outset: 0.0,
            },
        );
        assert_eq!(slanted[0][1], (25.0, 100.0, true));
        assert_eq!(slanted[0][0], (0.0, 0.0, true));
    }

    #[test]
    fn a_cubic_quarter_keeps_the_curve() {
        // A straight cubic stays on its line.
        let points = cubic_as_quadratics([(0.0, 0.0), (30.0, 0.0), (60.0, 0.0), (90.0, 0.0)]);
        assert_eq!(points.len(), 8);
        assert!(points.iter().all(|point| point.1.abs() < 1e-4));
        assert_eq!(points[7], (90.0, 0.0, true));
    }
}
