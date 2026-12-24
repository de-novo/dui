//! The background of a run of text that is not the plain boxes of its lines:
//! `textBackgroundJoin`, `textBackgroundHeight` and the four `textBackgroundSpread` lengths.
//!
//! The outline follows AndroidX `BoundingBoxesPath.kt` (`BackgroundAnnotation`). The boxes of
//! lines that follow each other and overlap are one outline when they are joined. Then only
//! its top and bottom move by the spread above and below, and lines that end at different
//! places meet halfway between them. A corner is as round as half its shorter side at most;
//! those of a joined outline are quadratic curves, also where it turns inwards.

use super::{
    background::paint_fill,
    border_sides::outline,
    borders::fill_polygons,
    box_shape::mitred,
    clip_path::{self, Area},
    continuous_corner,
    painter::SharedPainter,
    radii::elliptical_radii,
    style_values::{Values, color_value, frame, keyword, length_px_value, with_opacity},
};
use crate::hsla;
use dui_layout::BoxNode;
use gpui::{Pixels, Window, point, px};

type Point = (f64, f64);

pub(super) const PROPERTIES: &[&str] = &[
    "textBackgroundSpreadTop",
    "textBackgroundSpreadBottom",
    "textBackgroundSpreadStart",
    "textBackgroundSpreadEnd",
    "textBackgroundJoin",
    "textBackgroundHeight",
];

/// Lines closer than this are at the same place.
const SAME: f64 = 0.5;
/// The straight pieces of a rounded corner.
const STEPS: usize = 12;

/// The part of a run on one line.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    line: usize,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

/// How far the background reaches past the text, in the direction of each side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spread {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

/// A closed outline from its top left corner clockwise, and whether it is one box.
#[derive(Clone, Debug, PartialEq)]
struct Outline {
    points: Vec<Point>,
    single: bool,
}

fn rtl(values: &Values) -> bool {
    keyword(values, "writingDirection") == Some("rtl")
}

fn spread(values: &Values) -> Spread {
    let length = |name: &str| f64::from(length_px_value(values, name).unwrap_or(0.0));
    let start = length("textBackgroundSpreadStart");
    let end = length("textBackgroundSpreadEnd");
    let (left, right) = if rtl(values) {
        (end, start)
    } else {
        (start, end)
    };
    Spread {
        left,
        top: length("textBackgroundSpreadTop"),
        right,
        bottom: length("textBackgroundSpreadBottom"),
    }
}

/// Whether the background of a box differs from the plain boxes of its lines.
pub(super) fn applies(node: &BoxNode, values: &Values) -> bool {
    !node.inline_fragments.is_empty()
        && (keyword(values, "textBackgroundJoin") == Some("merged")
            || keyword(values, "textBackgroundHeight") == Some("line")
            || spread(values) != Spread::default())
}

/// The boxes of the run, as wide as the spread makes them. Boxes of one line that come to
/// touch are one box, and those without a width are left out. The spaces that hang after a line
/// are not part of it.
fn lines(node: &BoxNode, whole: bool, spread: Spread, rtl: bool) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for part in &node.inline_fragments {
        let (above, below) = if whole {
            (part.line_above, part.line_below)
        } else {
            (0.0, 0.0)
        };
        let (hang_left, hang_right) = if rtl {
            (part.hang, 0.0)
        } else {
            (0.0, part.hang)
        };
        if part.hang > 0.0 && part.width - part.hang < SAME {
            continue;
        }
        let left = node.x + part.x + hang_left - spread.left;
        let top = node.y + part.y - above;
        let next = Line {
            line: part.line,
            left,
            top,
            right: node.x + part.x + part.width - hang_right + spread.right,
            bottom: node.y + part.y + part.height + below,
        };
        if next.right <= next.left {
            continue;
        }
        match lines.last_mut() {
            Some(last) if last.line == next.line && next.left <= last.right + SAME => {
                last.left = last.left.min(next.left);
                last.right = last.right.max(next.right);
                last.top = last.top.min(next.top);
                last.bottom = last.bottom.max(next.bottom);
            }
            _ => lines.push(next),
        }
    }
    lines
}

/// Whether two lines that follow each other overlap.
fn meet(above: Line, below: Line) -> bool {
    below.line == above.line + 1 && above.left.max(below.left) < above.right.min(below.right)
}

fn outlines(lines: &[Line], joined: bool, spread: Spread) -> Vec<Outline> {
    let alone = |index: usize| {
        let same = |line: Option<&Line>| line.is_some_and(|line| line.line == lines[index].line);
        !same(lines.get(index + 1)) && !same(index.checked_sub(1).and_then(|at| lines.get(at)))
    };
    let mut out = Vec::new();
    let mut start = 0;
    while start < lines.len() {
        let mut end = start + 1;
        while joined
            && end < lines.len()
            && alone(end - 1)
            && alone(end)
            && meet(lines[end - 1], lines[end])
        {
            end += 1;
        }
        out.extend(outline_of(&lines[start..end], spread));
        start = end;
    }
    out
}

/// The outline around lines that follow each other.
fn outline_of(lines: &[Line], spread: Spread) -> Option<Outline> {
    let (first, last) = (lines.first()?, lines.last()?);
    let (top, bottom) = (first.top - spread.top, last.bottom + spread.bottom);
    if bottom <= top {
        return None;
    }
    let seam =
        |above: &Line, below: &Line| f64::midpoint(above.bottom, below.top).clamp(top, bottom);
    let mut right = first.right;
    let mut points = vec![(first.left, top), (right, top)];
    for pair in lines.windows(2) {
        let next = pair[1].right;
        if (right - next).abs() >= SAME {
            let y = seam(&pair[0], &pair[1]);
            points.extend([(right, y), (next, y)]);
            right = next;
        }
    }
    let snapped = |left: f64| {
        if (left - first.left).abs() < SAME {
            first.left
        } else {
            left
        }
    };
    let mut left = snapped(last.left);
    points.extend([(right, bottom), (left, bottom)]);
    for pair in lines.windows(2).rev() {
        let next = snapped(pair[0].left);
        if (left - next).abs() >= SAME {
            let y = seam(&pair[0], &pair[1]);
            points.extend([(left, y), (next, y)]);
            left = next;
        }
    }
    Some(Outline {
        single: lines.len() == 1,
        points,
    })
}

/// The outline moved `grow` outwards with its corners rounded. The radii `(x, y)` are those
/// before it moved.
fn rounded(outline: &Outline, radii: Point, grow: f64) -> Vec<Point> {
    let points = mitred(&outline.points, grow);
    let count = points.len();
    let mut out = Vec::new();
    for index in 0..count {
        let own = outline.points[index];
        let before = outline.points[(index + count - 1) % count];
        let after = outline.points[(index + 1) % count];
        let into = (own.0 - before.0, own.1 - before.1);
        let away = (after.0 - own.0, after.1 - own.1);
        // A corner that turns left is a hollow one, which gets narrower outside.
        let hollow = into.0 * away.1 - into.1 * away.0 < 0.0;
        let most = (
            (into.0.abs() + away.0.abs()) / 2.0,
            (into.1.abs() + away.1.abs()) / 2.0,
        );
        let share = |radius: f64, most: f64| if radius > most { most / radius } else { 1.0 };
        let scale = share(radii.0, most.0).min(share(radii.1, most.1));
        let grown = |radius: f64| {
            let radius = radius * scale;
            if radius <= 0.0 {
                0.0
            } else if hollow {
                (radius - grow).max(0.0)
            } else {
                (radius + grow).max(0.0)
            }
        };
        let (rx, ry) = (grown(radii.0), grown(radii.1));
        let at = points[index];
        if rx <= 0.0 || ry <= 0.0 {
            out.push(at);
            continue;
        }
        let toward = |from: Point| {
            let sign = |value: f64| if value == 0.0 { 0.0 } else { value.signum() };
            (rx * sign(from.0), ry * sign(from.1))
        };
        let (enter, leave) = (toward((-into.0, -into.1)), toward(away));
        for step in 0..=STEPS {
            let t = step as f64 / STEPS as f64;
            // The shares of the way to the start and to the end of the corner.
            let (a, b) = if outline.single {
                let (sine, cosine) = (t * std::f64::consts::FRAC_PI_2).sin_cos();
                (1.0 - sine, 1.0 - cosine)
            } else {
                ((1.0 - t) * (1.0 - t), t * t)
            };
            out.push((
                at.0 + enter.0 * a + leave.0 * b,
                at.1 + enter.1 * a + leave.1 * b,
            ));
        }
    }
    out
}

fn pixels(points: &[Point]) -> Vec<gpui::Point<Pixels>> {
    points
        .iter()
        .map(|(x, y)| point(px(*x as f32), px(*y as f32)))
        .collect()
}

/// The outlines of the background of a box with their corner radii.
fn shape(node: &BoxNode, values: &Values) -> (Vec<Outline>, Point) {
    let spread = spread(values);
    let whole = keyword(values, "textBackgroundHeight") == Some("line");
    let joined = keyword(values, "textBackgroundJoin") == Some("merged");
    let corner = continuous_corner::plain(elliptical_radii(values, frame(node)).top_left);
    let radii = (f64::from(corner.horizontal), f64::from(corner.vertical));
    let lines = lines(node, whole, spread, rtl(values));
    (outlines(&lines, joined, spread), radii)
}

/// The box around the outlines, on which a gradient or an image is laid out.
fn around(node: &BoxNode, outlines: &[Outline]) -> BoxNode {
    let points = || outlines.iter().flat_map(|outline| &outline.points);
    let least = |of: fn(&Point) -> f64| points().map(of).fold(f64::INFINITY, f64::min);
    let most = |of: fn(&Point) -> f64| points().map(of).fold(f64::NEG_INFINITY, f64::max);
    let mut out = node.clone();
    (out.x, out.y) = (least(|at| at.0), least(|at| at.1));
    out.width = most(|at| at.0) - out.x;
    out.height = most(|at| at.1) - out.y;
    out.inline_fragments.clear();
    out.children.clear();
    out.text_lines.clear();
    out
}

impl SharedPainter<'_> {
    /// Draws the background of a run of text along its outline. `false` when it is that of
    /// the plain boxes of its lines.
    pub(super) fn paint_text_background(
        &self,
        node: &BoxNode,
        values: &Values,
        opacity: f32,
        window: &mut Window,
    ) -> bool {
        if !applies(node, values) {
            return false;
        }
        let (outlines, radii) = shape(node, values);
        if outlines.is_empty() || crate::glyph_paint::clips_text(values) {
            return true;
        }
        let contours: Vec<_> = outlines
            .iter()
            .map(|outline| rounded(outline, radii, 0.0))
            .collect();
        if let Some(color) =
            color_value(values, "backgroundColor").or_else(|| color_value(values, "background"))
        {
            for contour in &contours {
                fill_polygons(
                    &[pixels(contour)],
                    with_opacity(hsla(color), opacity),
                    window,
                );
            }
        }
        if !values.contains_key("fillLayers") {
            return true;
        }
        let mut layers = values.clone();
        for painted in ["backgroundColor", "background", "borderRadius"] {
            layers.remove(painted);
        }
        let area = Area::Shape {
            contours,
            even_odd: false,
        };
        let whole = around(node, &outlines);
        clip_path::with_all(window, &[area], &mut |window| {
            paint_fill(&whole, &layers, self.env, opacity, window);
        });
        true
    }

    /// Draws the outline of a run of text along its background. `false` when it goes around
    /// the box.
    pub(super) fn paint_text_outline(
        &self,
        node: &BoxNode,
        values: &Values,
        opacity: f32,
        window: &mut Window,
    ) -> bool {
        if !applies(node, values) || keyword(values, "outlineStyle") != Some("solid") {
            return false;
        }
        let rect = frame(node);
        let Some((outer, _, stroke)) =
            outline(values, rect, Default::default(), self.css_pixel(&node.id))
        else {
            return true;
        };
        let reach = f64::from(f32::from(rect.origin.x - outer.origin.x));
        let inner = reach - f64::from(f32::from(stroke.width));
        let (outlines, radii) = shape(node, values);
        for outline in &outlines {
            let ring = [reach, inner].map(|grow| pixels(&rounded(outline, radii, grow)));
            fill_polygons(&ring, with_opacity(hsla(stroke.color), opacity), window);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(line: usize, left: f64, right: f64) -> Line {
        let top = line as f64 * 20.0;
        Line {
            line,
            left,
            top,
            right,
            bottom: top + 20.0,
        }
    }

    #[test]
    fn overlapping_lines_are_one_outline_and_only_its_ends_spread() {
        let lines = [line(0, 50.0, 100.0), line(1, 0.0, 60.0)];
        let spread = Spread {
            top: 2.0,
            bottom: 3.0,
            ..Default::default()
        };
        let joined = outlines(&lines, true, spread);
        assert_eq!(joined.len(), 1);
        assert_eq!(
            joined[0].points,
            [
                (50.0, -2.0),
                (100.0, -2.0),
                (100.0, 20.0),
                (60.0, 20.0),
                (60.0, 43.0),
                (0.0, 43.0),
                (0.0, 20.0),
                (50.0, 20.0),
            ]
        );
        let apart = outlines(&lines, false, spread);
        assert_eq!(apart.len(), 2);
        assert_eq!(apart[1].points[0], (0.0, 18.0));
        // Lines that do not overlap, or with two parts, stay apart.
        let gap = [line(0, 80.0, 100.0), line(1, 0.0, 60.0)];
        assert_eq!(outlines(&gap, true, spread).len(), 2);
        let parts = [line(0, 0.0, 20.0), line(0, 40.0, 60.0), line(1, 0.0, 60.0)];
        assert_eq!(outlines(&parts, true, spread).len(), 3);
    }

    #[test]
    fn a_corner_is_no_rounder_than_half_its_side_and_a_hollow_one_shrinks_outwards() {
        let lines = [line(0, 0.0, 100.0), line(1, 0.0, 90.0)];
        let outline = &outlines(&lines, true, Spread::default())[0];
        let points = rounded(outline, (8.0, 8.0), 0.0);
        // The step of 10px takes 5px of radius from each of its two corners.
        assert!(points.contains(&(95.0, 20.0)));
        assert!(points.contains(&(100.0, 15.0)));
        assert!(points.contains(&(0.0, 8.0)));
        let outside = rounded(outline, (8.0, 8.0), 2.0);
        let near = |x: f64, y: f64| {
            outside
                .iter()
                .any(|at| (at.0 - x).abs() < 1e-9 && (at.1 - y).abs() < 1e-9)
        };
        assert!(near(-2.0, 8.0) && near(92.0, 25.0));
    }

    #[test]
    fn a_single_box_has_circular_corners() {
        let outline = &outlines(&[line(0, 0.0, 40.0)], true, Spread::default())[0];
        let points = rounded(outline, (10.0, 10.0), 0.0);
        for at in &points[..=STEPS] {
            assert!(
                ((at.0 - 10.0).hypot(at.1 - 10.0) - 10.0).abs() < 1e-9,
                "{at:?}"
            );
        }
    }
}
