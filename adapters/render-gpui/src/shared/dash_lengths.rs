//! `borderDashLength` and `borderDashGap`: dashes of a given length, which are not fitted to
//! the box.
//!
//! Android strokes the outline of a shape with them (`GradientDrawable.setStroke`): one run
//! of dashes along the middle of the border, cut wherever it ends. It starts at the top left
//! of square corners, and at the lower end of the left side of round ones, and goes
//! clockwise (measured with layoutlib, Android 17).

use super::{
    border_sides::{Stroke, corner_points},
    borders::fill_polygons,
    line_pattern,
    radii::{EllipticalRadii, inset},
    style_values::{Rect, Values, length_px_value, with_opacity},
};
use crate::hsla;
use gpui::{Edges, Pixels, Point, Window, point, px};

/// More dashes than a border can show.
const MOST: usize = 20_000;

fn distance(a: Point<Pixels>, b: Point<Pixels>) -> f32 {
    f32::from(b.x - a.x).hypot(f32::from(b.y - a.y))
}

/// The lengths of the dashes and gaps of a border, when it has them.
fn lengths(values: &Values, width: f32, device: f32) -> Option<(f32, f32)> {
    let dash = length_px_value(values, "borderDashLength");
    let gap = length_px_value(values, "borderDashGap");
    if dash.is_none() && gap.is_none() {
        return None;
    }
    let usual = line_pattern::dash_and_gap(width, width * device);
    let (dash, gap) = (dash.unwrap_or(usual.0), gap.unwrap_or(usual.1));
    // Without a dash there is no pattern, and the line is solid.
    Some((dash.max(0.0), gap.max(0.0)))
}

/// The middle of the border from where the dashes start, closed.
fn middle(rect: Rect, radii: EllipticalRadii, width: Pixels) -> Vec<Point<Pixels>> {
    let (rect, radii) = inset(rect, radii, Edges::all(width / 2.0));
    let round = radii != EllipticalRadii::default();
    let mut points = Vec::new();
    if round {
        // The half corners before and after each side, from the left side's upper end.
        points.extend(corner_points(rect, radii, 3, 0).last().copied());
        points.extend(corner_points(rect, radii, 3, 1));
        for side in 0..3 {
            points.extend(corner_points(rect, radii, side, 0));
            points.extend(corner_points(rect, radii, side, 1));
        }
        points.extend(corner_points(rect, radii, 3, 0));
    } else {
        for side in 0..4 {
            points.extend(corner_points(rect, radii, side, 0));
        }
        points.extend(points.first().copied());
    }
    points.dedup_by(|a, b| distance(*a, *b) < 1e-4);
    points
}

/// The part of a line of points between two distances along it.
fn part(points: &[Point<Pixels>], from: f32, to: f32) -> Vec<Point<Pixels>> {
    let mut out = Vec::new();
    let mut along = 0.0;
    for pair in points.windows(2) {
        let length = distance(pair[0], pair[1]);
        let at = |distance: f32| {
            let share = (distance - along) / length;
            point(
                pair[0].x + (pair[1].x - pair[0].x) * share,
                pair[0].y + (pair[1].y - pair[0].y) * share,
            )
        };
        if along + length > from && along < to {
            if out.is_empty() {
                out.push(at(from.max(along)));
            }
            out.push(at(to.min(along + length)));
        }
        along += length;
    }
    out
}

/// The outline of a stroke `width` wide along `points`, with mitred corners.
fn stroke(points: &[Point<Pixels>], width: f32, closed: bool) -> Vec<Point<Pixels>> {
    let half = width / 2.0;
    let normals: Vec<(f32, f32)> = points
        .windows(2)
        .map(|pair| {
            let length = distance(pair[0], pair[1]).max(f32::EPSILON);
            let (x, y) = (pair[1].x - pair[0].x, pair[1].y - pair[0].y);
            (f32::from(y) / length, -f32::from(x) / length)
        })
        .collect();
    let (Some(&first), Some(&last)) = (normals.first(), normals.last()) else {
        return Vec::new();
    };
    let shifts: Vec<(f32, f32)> = (0..points.len())
        .map(|index| {
            let before = index
                .checked_sub(1)
                .map_or(if closed { last } else { first }, |index| normals[index]);
            let after = normals
                .get(index)
                .copied()
                .unwrap_or(if closed { first } else { last });
            // The mitre of two unit normals n and m is (n + m) / (1 + n·m).
            let share = half / (1.0 + before.0 * after.0 + before.1 * after.1).max(0.1);
            ((before.0 + after.0) * share, (before.1 + after.1) * share)
        })
        .collect();
    let side = |sign: f32| {
        points
            .iter()
            .zip(&shifts)
            .map(move |(at, (x, y))| point(at.x + px(sign * x), at.y + px(sign * y)))
    };
    let back: Vec<_> = side(-1.0).collect();
    side(1.0).chain(back.into_iter().rev()).collect()
}

/// With touching dashes only a cap exactly on a turn interrupts the
/// stroke. Cutting every straight segment would leave antialiasing seams.
fn touching(points: &[Point<Pixels>], width: f32, dash: f32) -> Vec<Vec<Point<Pixels>>> {
    let mut along = 0.;
    let mut start = 0;
    let mut runs = Vec::new();
    for (index, pair) in points.windows(2).enumerate() {
        along += distance(pair[0], pair[1]);
        if index + 2 < points.len() && along % dash == 0. {
            runs.push(points[start..=index + 1].to_vec());
            start = index + 1;
        }
    }
    let closed = points.first() == points.last();
    if runs.is_empty() {
        return vec![stroke(points, width, closed)];
    }
    let mut tail = points[start..].to_vec();
    if closed {
        tail.extend_from_slice(&runs[0][1..]);
        runs[0] = tail;
    } else {
        runs.push(tail);
    }
    runs.iter().map(|run| stroke(run, width, false)).collect()
}

/// The dashes along a line, as outlines to fill.
fn dashes(
    points: &[Point<Pixels>],
    width: f32,
    (dash, gap): (f32, f32),
) -> Vec<Vec<Point<Pixels>>> {
    let whole: f32 = points
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum();
    if dash <= 0.0 || whole <= 0.0 {
        return Vec::new();
    }
    // A closed contour has no cap where the path starts. If the last
    // dash continues into the first, stroke them as one run to make a
    // mitre at the seam. Elsewhere even a zero gap separates two caps.
    if gap == 0. || dash >= whole {
        return touching(points, width, dash);
    }
    let period = dash + gap;
    let last = (whole / period).ceil() - 1.0;
    let join = points.first() == points.last()
        && last > 0.0
        && last < MOST as f32
        && last * period + dash >= whole;
    let mut result = Vec::new();
    for index in 0..MOST {
        let from = index as f32 * period;
        if from >= whole || (join && index as f32 == last) {
            break;
        }
        let mut run = part(points, from, (from + dash).min(whole));
        if index == 0 && join {
            let mut tail = part(points, last * period, whole);
            tail.extend(run.into_iter().skip(1));
            run = tail;
        }
        let outline = stroke(&run, width, false);
        if !outline.is_empty() {
            result.push(outline);
        }
    }
    result
}

/// The middle of one side, for a border whose sides differ.
fn side_line(rect: Rect, widths: Edges<Pixels>, side: usize) -> Vec<Point<Pixels>> {
    let (top, bottom) = (
        rect.top() + widths.top / 2.0,
        rect.bottom() - widths.bottom / 2.0,
    );
    let (left, right) = (
        rect.left() + widths.left / 2.0,
        rect.right() - widths.right / 2.0,
    );
    match side {
        0 => vec![point(rect.left(), top), point(rect.right(), top)],
        1 => vec![point(right, rect.top()), point(right, rect.bottom())],
        2 => vec![point(rect.right(), bottom), point(rect.left(), bottom)],
        _ => vec![point(left, rect.bottom()), point(left, rect.top())],
    }
}

/// Paints the dashed sides that have lengths of their own and takes them from `sides`.
pub(super) fn paint(
    values: &Values,
    (rect, radii): (Rect, EllipticalRadii),
    sides: &mut [Stroke<'_>; 4],
    opacity: f32,
    window: &mut Window,
) {
    let device = window.scale_factor();
    let widths = {
        let [top, right, bottom, left] = sides.map(|side| side.width);
        Edges {
            top,
            right,
            bottom,
            left,
        }
    };
    let ours = |side: &Stroke<'_>| side.style == "dashed" && side.width > px(0.0);
    let first = sides[0];
    if ours(&first) && sides.iter().all(|side| *side == first) {
        let width = f32::from(first.width);
        let Some(lengths) = lengths(values, width, device) else {
            return;
        };
        if lengths.0 == 0.0 {
            sides.iter_mut().for_each(|side| side.style = "solid");
            return;
        }
        let ink = with_opacity(hsla(first.color), opacity);
        let line = middle(rect, radii, first.width);
        for outline in dashes(&line, width, lengths) {
            fill_polygons(&[outline], ink, window);
        }
        sides.iter_mut().for_each(|side| side.width = px(0.0));
        return;
    }
    for (index, side) in sides.iter_mut().enumerate().filter(|(_, side)| ours(side)) {
        let width = f32::from(side.width);
        let Some(lengths) = lengths(values, width, device) else {
            return;
        };
        if lengths.0 == 0.0 {
            side.style = "solid";
            continue;
        }
        let ink = with_opacity(hsla(side.color), opacity);
        let line = side_line(rect, widths, index);
        fill_polygons(&dashes(&line, width, lengths), ink, window);
        side.width = px(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::{
        radii::elliptical_radii,
        tests::{rect, values_with_radius},
    };

    /// Whether the middle of a pixel is in one of the outlines.
    fn covered(outlines: &[Vec<Point<Pixels>>], x: f32, y: f32) -> bool {
        outlines.iter().any(|points| {
            let mut inside = false;
            for (index, a) in points.iter().enumerate() {
                let b = points[(index + 1) % points.len()];
                let (ax, ay, bx, by) = (a.x.into(), a.y.into(), b.x.into(), b.y.into());
                let (ax, ay, bx, by): (f32, f32, f32, f32) = (ax, ay, bx, by);
                if (ay <= y) != (by <= y) && ax + (y - ay) / (by - ay) * (bx - ax) > x {
                    inside = !inside;
                }
            }
            inside
        })
    }

    fn drawn(
        outlines: &[Vec<Point<Pixels>>],
        at: &dyn Fn(f32) -> (f32, f32),
        count: u32,
    ) -> String {
        (0..count)
            .map(|index| {
                let (x, y) = at(index as f32 + 0.5);
                if covered(outlines, x, y) { '#' } else { '.' }
            })
            .collect()
    }

    #[test]
    fn dashes_start_at_the_top_left_and_run_clockwise() {
        // The outer pixels of a 60 by 40 shape with a 2px stroke, dash 7 and gap 3, as
        // Android draws them.
        let line = middle(rect(60., 40.), EllipticalRadii::default(), px(2.0));
        let outlines = dashes(&line, 2.0, (7.0, 3.0));
        let top = drawn(&outlines, &|x| (x, 0.5), 60);
        // The last dash wraps across the first corner.
        assert_eq!(
            top,
            "########...#######...#######...#######...#######...#######.."
        );
        let right = drawn(&outlines, &|y| (59.5, y), 40);
        assert_eq!(right, "...#######...#######...#######...#######");
        let bottom = drawn(&outlines, &|x| (x, 39.5), 60);
        assert_eq!(
            bottom,
            "#####...#######...#######...#######...#######...#######...##"
        );
        let left = drawn(&outlines, &|y| (0.5, y), 40);
        assert_eq!(left, "###...#######...#######...#######...####");
    }

    #[test]
    fn closing_mitre_depends_on_the_remaining_dash() {
        let line = middle(rect(90., 50.), EllipticalRadii::default(), px(2.));
        for lengths in [(7., 3.), (7., 8.), (12., 3.), (7., 0.), (280., 3.)] {
            let outlines = dashes(&line, 2., lengths);
            assert!(covered(&outlines, 0.5, 0.5));
            assert!(covered(&outlines, 1.5, 1.5));
        }
        // 272 px around. The last two pixels fall in this pattern's gap.
        assert!(!covered(&dashes(&line, 2., (6., 2.)), 0.5, 0.5));
        // With a zero gap, a dash ends exactly at the lower left turn.
        assert!(!covered(&dashes(&line, 2., (7., 0.)), 0.5, 49.5));
    }

    #[test]
    fn dashes_of_a_round_shape_start_at_the_foot_of_the_left_side() {
        let rect = rect(60., 40.);
        let radii = elliptical_radii(&values_with_radius(crate::LengthValue::Px(11.0)), rect);
        let outlines = dashes(&middle(rect, radii, px(2.0)), 2.0, (7.0, 3.0));
        let left = drawn(&outlines, &|y| (0.5, y), 40);
        // Rows 12 to 21 and the gap below them, as Android draws them.
        assert_eq!(left[12..22], *"#######...", "{left}");
        assert_eq!(left[22..29], *"#######", "{left}");
    }
}
