//! Dashed and dotted lines fitted to each side of a box (CSS Backgrounds 3 §4.2).
//!
//! The specification leaves the dash and gap lengths to the user agent. The painter fits the
//! pattern to every side on its own, measured along the middle of the line from corner to
//! corner, so each side starts and ends on a whole dash or dot:
//!
//! - `dashed`: dashes twice the line width long. The number of dashes is the one whose gaps
//!   come closest to one line width; the gaps then share what is left of the side.
//! - `dotted`: round dots one line width across, one centred on each corner, the rest evenly
//!   spaced about one width apart.
//!
//! With rounded corners the middle of the line follows the curve, so the pattern does too.

use gpui::{Pixels, Point, point, px};

/// The length of a polyline.
pub(super) fn length(points: &[Point<Pixels>]) -> f32 {
    points
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum()
}

fn distance(a: Point<Pixels>, b: Point<Pixels>) -> f32 {
    let (dx, dy) = (f32::from(b.x - a.x), f32::from(b.y - a.y));
    (dx * dx + dy * dy).sqrt()
}

/// The point at `at` along a polyline (clamped to its ends).
pub(super) fn point_along(points: &[Point<Pixels>], at: f32) -> Option<Point<Pixels>> {
    let first = *points.first()?;
    let mut walked = 0.0;
    for pair in points.windows(2) {
        let step = distance(pair[0], pair[1]);
        if step > 0.0 && walked + step >= at {
            let t = ((at - walked) / step).clamp(0.0, 1.0);
            return Some(lerp(pair[0], pair[1], t));
        }
        walked += step;
    }
    Some(points.last().copied().unwrap_or(first))
}

fn lerp(a: Point<Pixels>, b: Point<Pixels>, t: f32) -> Point<Pixels> {
    point(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// The part of a polyline between two fractions of its length.
pub(super) fn slice(points: &[Point<Pixels>], from: f32, to: f32) -> Vec<Point<Pixels>> {
    let total = length(points);
    let (start, end) = (from * total, to * total);
    let mut out = Vec::new();
    if let Some(first) = point_along(points, start) {
        out.push(first);
    }
    let mut walked = 0.0;
    for pair in points.windows(2) {
        walked += distance(pair[0], pair[1]);
        if walked > start && walked < end {
            out.push(pair[1]);
        }
    }
    if let Some(last) = point_along(points, end) {
        out.push(last);
    }
    out
}

/// The dashes of a dashed side `length` long, as spans along it.
pub(super) fn dashes(length: f32, width: f32) -> Vec<(f32, f32)> {
    let (dash, gap) = (2.0 * width, width);
    if length <= 0.0 || width <= 0.0 {
        return Vec::new();
    }
    if length <= dash + gap {
        return vec![(0.0, length)];
    }
    // n dashes and n - 1 gaps: the count whose gaps come closest to one width.
    let mut count = ((length + gap) / (dash + gap)).round().max(2.0);
    while count > 2.0 && count * dash > length {
        count -= 1.0;
    }
    let spare = ((length - count * dash) / (count - 1.0)).max(0.0);
    (0..count as usize)
        .map(|index| {
            let start = index as f32 * (dash + spare);
            (start, (start + dash).min(length))
        })
        .collect()
}

/// The dot centres of a dotted side `length` long, both corners included.
pub(super) fn dots(length: f32, width: f32) -> Vec<f32> {
    if width <= 0.0 {
        return Vec::new();
    }
    if length <= 0.0 {
        return vec![0.0];
    }
    let intervals = (length / (2.0 * width)).round().max(1.0);
    let spacing = length / intervals;
    (0..=intervals as usize)
        .map(|index| index as f32 * spacing)
        .collect()
}

/// The dot centres of a dotted side whose start or end corner has no neighbouring line
/// (`open`): there the end dot moves half a width in, so it stays inside the line.
pub(super) fn inset_dots(length: f32, width: f32, open: (bool, bool)) -> Vec<f32> {
    let start = if open.0 { width / 2.0 } else { 0.0 };
    let end = if open.1 { width / 2.0 } else { 0.0 };
    dots((length - start - end).max(0.0), width)
        .into_iter()
        .map(|at| at + start)
        .collect()
}

/// A dash between `from` and `to` along the middle of a side, as a polygon between the
/// outer and the inner edge of the line.
pub(super) fn dash_polygon(
    outer: &[Point<Pixels>],
    inner: &[Point<Pixels>],
    from: f32,
    to: f32,
) -> Vec<Point<Pixels>> {
    let mut polygon = slice(outer, from, to);
    polygon.extend(slice(inner, from, to).into_iter().rev());
    polygon
}

/// The square around a dot, for a quad with fully rounded corners.
pub(super) fn dot_bounds(centre: Point<Pixels>, width: f32) -> gpui::Bounds<Pixels> {
    gpui::Bounds {
        origin: point(centre.x - px(width / 2.0), centre.y - px(width / 2.0)),
        size: gpui::size(px(width), px(width)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dashed_side_starts_and_ends_on_a_whole_dash() {
        // Regression: the pattern ran on around the box and broke the corners.
        let spans = dashes(200.0, 12.0);
        assert_eq!(spans.first(), Some(&(0.0, 24.0)));
        assert_eq!(spans.last().map(|span| span.1), Some(200.0));
        assert!(
            spans
                .iter()
                .all(|(from, to)| (to - from - 24.0).abs() < 1e-3)
        );
        // 6 dashes leave gaps of 11.2, the closest to one width.
        assert_eq!(spans.len(), 6);
        let gap = spans[1].0 - spans[0].1;
        assert!((gap - 11.2).abs() < 1e-3, "{gap}");
    }

    #[test]
    fn a_short_dashed_side_is_one_dash() {
        assert_eq!(dashes(30.0, 12.0), vec![(0.0, 30.0)]);
        assert!(dashes(30.0, 0.0).is_empty());
    }

    #[test]
    fn a_dotted_side_has_a_dot_on_each_corner() {
        // Regression: dots started half a width in and missed the corners.
        let centres = dots(100.0, 4.0);
        assert_eq!(centres.first(), Some(&0.0));
        assert_eq!(centres.last(), Some(&100.0));
        assert_eq!(centres.len(), 14);
        let spacing = centres[1] - centres[0];
        assert!(
            centres
                .windows(2)
                .all(|p| (p[1] - p[0] - spacing).abs() < 1e-3)
        );
    }

    #[test]
    fn a_dot_next_to_a_side_without_a_line_stays_inside_its_own() {
        let centres = inset_dots(160.0, 12.0, (true, true));
        assert_eq!(centres.first(), Some(&6.0));
        assert_eq!(centres.last(), Some(&154.0));
        assert_eq!(inset_dots(160.0, 12.0, (false, false)), dots(160.0, 12.0));
    }

    #[test]
    fn a_pattern_follows_a_curved_side() {
        let quarter: Vec<_> = (0..=16)
            .map(|i| {
                let a = i as f32 / 16.0 * std::f32::consts::FRAC_PI_2;
                point(px(10.0 * a.cos()), px(10.0 * a.sin()))
            })
            .collect();
        let middle = point_along(&quarter, length(&quarter) / 2.0).expect("point");
        let radius = (f32::from(middle.x).powi(2) + f32::from(middle.y).powi(2)).sqrt();
        assert!((radius - 10.0).abs() < 0.05, "{radius}");
        let part = slice(&quarter, 0.25, 0.75);
        assert!((length(&part) - length(&quarter) / 2.0).abs() < 1e-3);
    }

    #[test]
    fn a_dash_spans_the_line_width_and_fills_its_corner() {
        let outer = [point(px(0.0), px(0.0)), point(px(100.0), px(0.0))];
        let inner = [point(px(10.0), px(10.0)), point(px(90.0), px(10.0))];
        let polygon = dash_polygon(&outer, &inner, 0.0, 0.2);
        assert_eq!(polygon.first(), Some(&point(px(0.0), px(0.0))));
        assert_eq!(polygon.last(), Some(&point(px(10.0), px(10.0))));
        assert!(polygon.contains(&point(px(20.0), px(0.0))));
        assert!(polygon.contains(&point(px(26.0), px(10.0))));
    }
}
