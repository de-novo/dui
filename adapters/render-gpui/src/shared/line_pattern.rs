//! Dashed and dotted lines fitted to a box (CSS Backgrounds 3 §4.2).
//!
//! The specification leaves the dash and gap lengths to the user agent. The painter uses the
//! lengths browsers draw:
//!
//! - `dashed`: dashes twice and gaps once the line width long; lines thinner than three
//!   device pixels take three and two widths, or they would look like a dotted line.
//! - `dotted`: dots and gaps one line width long. Dots are round above three device pixels
//!   and square up to them, where a circle would only blur.
//!
//! A side whose inner edge is straight is fitted on its own along its whole outer edge: it
//! starts and ends on a whole dash or dot, and the number of dashes is the one whose gaps
//! come closest to the nominal gap. The dashes are perpendicular to the side. A corner that
//! is rounded only on the outside cuts them.
//!
//! A side whose inner edge ends in a curve takes its part of one closed pattern around the
//! middle of the whole line, which starts where the top left corner ends. Every side uses
//! its own width for that pattern.
//!
//! Each side is cut at the seam from its outer to its inner corner, so a neighbour of
//! another color or style keeps its own half of the corner. Straight sides that differ only
//! in width cover their corner instead, as long as the color hides what it covers.

use super::{
    border_sides::{Stroke, corner_points},
    corner_shape,
    radii::{EllipticalRadii, inset},
    style_values::Rect,
};
use gpui::{Edges, Pixels, Point, point, px};

/// Lengths closer than this are equal.
const NEAR: f32 = 1e-3;

/// The widest line, in device pixels, whose dots are square.
const SQUARE_DOTS: f32 = 3.0;

fn distance(a: Point<Pixels>, b: Point<Pixels>) -> f32 {
    let (dx, dy) = (f32::from(b.x - a.x), f32::from(b.y - a.y));
    (dx * dx + dy * dy).sqrt()
}

fn lerp(a: Point<Pixels>, b: Point<Pixels>, t: f32) -> Point<Pixels> {
    point(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// Whether the dots of a line `device_width` device pixels wide are round.
pub(super) fn round_dots(device_width: f32) -> bool {
    device_width > SQUARE_DOTS + NEAR
}

/// The nominal dash and gap of a dashed line.
pub(super) fn dash_and_gap(width: f32, device_width: f32) -> (f32, f32) {
    if device_width < SQUARE_DOTS - NEAR {
        (3.0 * width, 2.0 * width)
    } else {
        (2.0 * width, width)
    }
}

/// How many dashes leave gaps closest to `gap`, and the distance from one dash to the next.
/// An open line has one gap less than dashes. Of two equally close counts the larger wins.
fn fit(length: f32, (dash, gap): (f32, f32), closed: bool) -> (usize, f32) {
    let ends = if closed { 0.0 } else { 1.0 };
    let least = if closed { 1.0 } else { 2.0 };
    let space = |count: f32| (length - count * dash) / (count - ends);
    let few = ((length + ends * gap) / (dash + gap)).floor().max(least);
    let many = few + 1.0;
    let count = if space(many) > 0.0 && (space(many) - gap).abs() <= (space(few) - gap).abs() + NEAR
    {
        many
    } else {
        few
    };
    (count as usize, dash + space(count).max(0.0))
}

/// The dashes of a dashed side `length` long, as spans along it.
pub(super) fn dashes(length: f32, width: f32, device_width: f32) -> Vec<(f32, f32)> {
    let (dash, gap) = dash_and_gap(width, device_width);
    if length <= 0.0 || width <= 0.0 {
        return Vec::new();
    }
    if length <= 2.0 * dash {
        return vec![(0.0, length)];
    }
    if length < 2.0 * dash + gap {
        // Too short for two dashes and a gap: all three shrink alike.
        let dash = dash * length / (2.0 * dash + gap);
        return vec![(0.0, dash), (length - dash, length)];
    }
    let (count, step) = fit(length, (dash, gap), false);
    (0..count)
        .map(|index| {
            let start = index as f32 * step;
            (start, (start + dash).min(length))
        })
        .collect()
}

/// Where the dots of a dotted side `length` long start; each is one `width` long.
pub(super) fn dots(length: f32, width: f32) -> Vec<f32> {
    if length <= 0.0 || width <= 0.0 {
        return Vec::new();
    }
    if length < 2.0 * width {
        return vec![0.0];
    }
    let (count, step) = fit(length, (width, width), false);
    (0..count).map(|index| index as f32 * step).collect()
}

/// The dots of a dotted side `length` long, as spans along it. Square dots are not fitted:
/// browsers put a whole dot on each end and, between those two, dots one width apart around
/// the middle, so only the first and the last gap differ. Where the space between takes an
/// even number of widths the middle is a dot that has no room there: at three device pixels
/// half a dot then joins each end, and thinner lines move by half a width.
pub(super) fn dot_spans(length: f32, width: f32, device_width: f32) -> Vec<(f32, f32)> {
    if round_dots(device_width) || length < 2.0 * width || width <= 0.0 {
        return dots(length, width)
            .into_iter()
            .map(|start| (start, start + width))
            .collect();
    }
    let device = device_width / width;
    let dot = device_width.round().max(1.0) as i32;
    let whole = (length * device).round() as i32;
    let between = whole - 2 * dot;
    let mut spans = vec![(0, dot)];
    let slots = (between + dot - 1) / dot;
    let even = slots % 2 == 0 && between % dot == 0;
    let joined = even && dot == SQUARE_DOTS as i32 && slots > 0;
    let count = if even && !joined {
        slots / 2
    } else {
        ((slots - 1) / 2).max(0)
    };
    let first = dot + (between - (2 * count - 1) * dot) / 2;
    if joined {
        spans[0].1 += dot / 2;
    }
    spans.extend((0..count).map(|index| {
        let start = first + 2 * dot * index;
        (start, start + dot)
    }));
    let last = whole - dot - if joined { dot / 2 } else { 0 };
    spans.push((last.max(dot), whole));
    spans
        .into_iter()
        .filter(|(start, end)| start < end)
        .map(|(start, end)| (start as f32 / device, end as f32 / device))
        .collect()
}

/// One filled piece of a patterned line.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Shape {
    Polygon(Vec<Point<Pixels>>),
    /// The square around a dot, and its corner radius.
    Dot(Rect, f32),
}

/// How a side ends at a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// The pattern runs on into the next side; both parts are one shape.
    Joins,
    /// The next side has the same style and opaque color, so both cover the corner.
    Covers,
    /// The side is cut at the seam.
    Cut,
}

/// The shapes of the dashed and dotted sides of a line that are filled together.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    pub(super) color: u32,
    pub(super) shapes: Vec<Shape>,
}

/// The shapes of every dashed or dotted side of a line. `sides` start at the top and go
/// clockwise; `device` is the number of device pixels per pixel. `opaque` is whether
/// painting a place twice leaves it as it is.
pub(super) fn shapes(
    rect: Rect,
    radii: EllipticalRadii,
    sides: [Stroke<'_>; 4],
    (device, opaque): (f32, bool),
) -> Vec<Group> {
    let [top, right, bottom, left] = sides.map(|side| side.width);
    let widths = Edges {
        top,
        right,
        bottom,
        left,
    };
    let (_, inner) = inset(rect, radii, widths);
    let rounded = [
        inner.top_left,
        inner.top_right,
        inner.bottom_right,
        inner.bottom_left,
    ]
    .map(|r| r.horizontal > 0.0 && r.vertical > 0.0);
    let curved = |side: usize| rounded[side] || rounded[(side + 1) % 4];
    let end = |index: usize, other: usize| {
        let (side, next) = (sides[index], sides[other]);
        if side == next && curved(index) == curved(other) {
            End::Joins
        } else if (side.style, side.color) == (next.style, next.color) && opaque && !curved(index) {
            End::Covers
        } else {
            End::Cut
        }
    };
    let mut ring = None;
    let mut out: Vec<Group> = Vec::new();
    // Sides that join are one path, so no seam shows where two dashes meet.
    let mut group_of: [Option<usize>; 4] = [None; 4];
    for (index, side) in sides.into_iter().enumerate() {
        if side.width <= px(0.0) || !super::line_style::patterned(side.style) {
            continue;
        }
        let device_width = f32::from(side.width) * device;
        let ends = [end(index, (index + 3) % 4), end(index, (index + 1) % 4)];
        let mut pieces = Vec::new();
        if curved(index) {
            let ring = ring.get_or_insert_with(|| Ring::new(rect, radii, widths));
            ring.pattern(index, side, device_width, ends, &mut pieces);
        } else {
            let line = Straight::new(rect, widths, index);
            let arcs = [0, 1].map(|end| outer_corner(rect, radii, (index + end) % 4));
            line.pattern(side, device_width, ends, &arcs, &mut pieces);
        }
        let group = [(ends[0], (index + 3) % 4), (ends[1], (index + 1) % 4)]
            .into_iter()
            .find_map(|(end, other)| group_of[other].filter(|_| end == End::Joins))
            .unwrap_or_else(|| {
                out.push(Group {
                    color: side.color,
                    shapes: Vec::new(),
                });
                out.len() - 1
            });
        group_of[index] = Some(group);
        out[group].shapes.append(&mut pieces);
    }
    out
}

/// The outer edge of a convex rounded corner, clockwise; empty for a square one.
fn outer_corner(rect: Rect, radii: EllipticalRadii, corner: usize) -> Vec<Point<Pixels>> {
    let radius = [
        radii.top_left,
        radii.top_right,
        radii.bottom_right,
        radii.bottom_left,
    ][corner];
    if corner_shape::concave(radius.curve) {
        return Vec::new();
    }
    let mut points = corner_points(rect, radii, (corner + 3) % 4, 1);
    // Both halves have the point between them.
    points.extend(corner_points(rect, radii, corner, 0).into_iter().skip(1));
    points
}

/// The part of a polygon on the right of the line from `a` to `b`, seen with y down.
pub(super) fn cut(
    polygon: &[Point<Pixels>],
    (a, b): (Point<Pixels>, Point<Pixels>),
) -> Vec<Point<Pixels>> {
    let side = |p: Point<Pixels>| {
        f32::from(b.x - a.x) * f32::from(p.y - a.y) - f32::from(b.y - a.y) * f32::from(p.x - a.x)
    };
    let mut out = Vec::new();
    for (index, &p) in polygon.iter().enumerate() {
        let next = polygon[(index + 1) % polygon.len()];
        let (here, there) = (side(p), side(next));
        if here >= 0.0 {
            out.push(p);
        }
        if (here < 0.0 && there > 0.0) || (here > 0.0 && there < 0.0) {
            out.push(lerp(p, next, here / (here - there)));
        }
    }
    out
}

/// A line with the part to keep on its right.
type Seam = (Point<Pixels>, Point<Pixels>);

/// The circular outline of a dot, including dots smaller than a device pixel.
pub(super) fn round_dot(centre: Point<Pixels>, half: f32) -> Vec<Point<Pixels>> {
    (0..32)
        .map(|step| {
            let a = step as f32 / 32.0 * std::f32::consts::TAU;
            centre + point(px(a.cos() * half), px(a.sin() * half))
        })
        .collect()
}

/// Adds a dot around `centre`, cut at `seams`.
fn push_dot(centre: Point<Pixels>, width: f32, round: bool, seams: &[Seam], out: &mut Vec<Shape>) {
    let half = width / 2.0;
    let square = Rect {
        origin: point(centre.x - px(half), centre.y - px(half)),
        size: gpui::size(px(width), px(width)),
    };
    if seams.is_empty() {
        out.push(Shape::Dot(square, if round { half } else { 0.0 }));
        return;
    }
    let mut polygon: Vec<Point<Pixels>> = if round {
        round_dot(centre, half)
    } else {
        vec![
            square.origin,
            square.top_right(),
            square.bottom_right(),
            square.bottom_left(),
        ]
    };
    for &seam in seams {
        polygon = cut(&polygon, seam);
    }
    push_polygon(polygon, out);
}

fn push_polygon(mut polygon: Vec<Point<Pixels>>, out: &mut Vec<Shape>) {
    polygon.dedup();
    if polygon.len() > 2 {
        out.push(Shape::Polygon(polygon));
    }
}

/// A side of a box in its own axes: along its outer edge and inward.
struct Straight {
    start: Point<Pixels>,
    along: (f32, f32),
    length: f32,
    /// The widths of the line before, of this one and of the one after.
    widths: [f32; 3],
}

impl Straight {
    fn new(rect: Rect, widths: Edges<Pixels>, side: usize) -> Self {
        let corners = [
            rect.origin,
            rect.top_right(),
            rect.bottom_right(),
            rect.bottom_left(),
        ];
        let width = |side: usize| {
            f32::from([widths.top, widths.right, widths.bottom, widths.left][side % 4])
        };
        Self {
            start: corners[side],
            along: [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][side],
            length: distance(corners[side], corners[(side + 1) % 4]),
            widths: [width(side + 3), width(side), width(side + 1)],
        }
    }

    fn at(&self, along: f32, inward: f32) -> Point<Pixels> {
        let (x, y) = self.along;
        self.start + point(px(x * along - y * inward), px(y * along + x * inward))
    }

    fn position(&self, p: Point<Pixels>) -> f32 {
        let offset = p - self.start;
        f32::from(offset.x) * self.along.0 + f32::from(offset.y) * self.along.1
    }

    fn seams(&self) -> [Seam; 2] {
        let [before, own, after] = self.widths;
        [
            (self.at(before, own), self.at(0.0, 0.0)),
            (self.at(self.length, 0.0), self.at(self.length - after, own)),
        ]
    }

    fn pattern(
        &self,
        side: Stroke<'_>,
        device_width: f32,
        ends: [End; 2],
        arcs: &[Vec<Point<Pixels>>; 2],
        out: &mut Vec<Shape>,
    ) {
        let [before, width, after] = self.widths;
        let [first, last] = self.seams();
        // How far the outer curve of each corner reaches along the side.
        let reach = [
            arcs[0].last().map_or(0.0, |&p| self.position(p)),
            arcs[1]
                .first()
                .map_or(0.0, |&p| self.length - self.position(p)),
        ];
        // What cuts the part of the side from `from` to `to`.
        let cuts = |from: f32, to: f32, seams: [bool; 2]| {
            let mut out = Vec::new();
            if seams[0] && from < before {
                out.push(first);
            }
            if seams[1] && to > self.length - after {
                out.push(last);
            }
            for (arc, near) in arcs
                .iter()
                .zip([from < reach[0], to > self.length - reach[1]])
            {
                if near {
                    out.extend(arc.windows(2).map(|pair| (pair[0], pair[1])));
                }
            }
            out
        };
        if side.style != "dotted" {
            let seams = ends.map(|end| end != End::Covers);
            for (from, to) in dashes(self.length, width, device_width) {
                let mut polygon = vec![
                    self.at(from, 0.0),
                    self.at(to, 0.0),
                    self.at(to, width),
                    self.at(from, width),
                ];
                for seam in cuts(from, to, seams) {
                    polygon = cut(&polygon, seam);
                }
                push_polygon(polygon, out);
            }
            return;
        }
        let round = round_dots(device_width);
        let seams = ends.map(|end| end == End::Cut);
        let mut dots = dot_spans(self.length, width, device_width);
        // The next side draws the dot on the corner they share.
        if ends[1] == End::Joins && dots.len() > 1 {
            if round {
                dots.pop();
            } else if let Some(last) = dots.last_mut() {
                last.1 = self.length - width;
            }
        }
        for (from, to) in dots {
            let cuts = cuts(from, to, seams);
            if round {
                push_dot(
                    self.at((from + to) / 2.0, width / 2.0),
                    width,
                    true,
                    &cuts,
                    out,
                );
            } else if to - from > NEAR {
                let (a, b) = (self.at(from, 0.0), self.at(to, width));
                let square = Rect::from_corners(
                    point(a.x.min(b.x), a.y.min(b.y)),
                    point(a.x.max(b.x), a.y.max(b.y)),
                );
                if cuts.is_empty() {
                    out.push(Shape::Dot(square, 0.0));
                    continue;
                }
                let mut polygon = vec![
                    square.origin,
                    square.top_right(),
                    square.bottom_right(),
                    square.bottom_left(),
                ];
                for seam in cuts {
                    polygon = cut(&polygon, seam);
                }
                push_polygon(polygon, out);
            }
        }
    }
}

/// The outer edge, the middle and the inner edge of a line at one place, and how far along
/// the middle it is.
#[derive(Clone, Copy)]
struct Sample {
    at: f32,
    outer: Point<Pixels>,
    middle: Point<Pixels>,
    inner: Point<Pixels>,
}

/// One side of a rounded line, from seam to seam.
struct Arc {
    /// The second half of the corner before and the first half of the one after. A square
    /// corner is one sample.
    corners: [Vec<Sample>; 2],
    line: Straight,
}

/// A whole line around a box with rounded corners.
struct Ring {
    sides: [Arc; 4],
    length: f32,
}

impl Ring {
    fn new(rect: Rect, radii: EllipticalRadii, widths: Edges<Pixels>) -> Self {
        let (middle, middle_radii) = inset(rect, radii, widths.map(|w| *w * 0.5));
        let (inner, inner_radii) = inset(rect, radii, widths);
        let half = |side: usize, end: usize| -> Vec<Sample> {
            let outer = corner_points(rect, radii, side, end);
            let middle = corner_points(middle, middle_radii, side, end);
            let inner = corner_points(inner, inner_radii, side, end);
            // A corner that is square further in keeps its one point.
            let of = |points: &[Point<Pixels>], index: usize| {
                points[index.min(points.len().saturating_sub(1))]
            };
            (0..outer.len())
                .map(|index| Sample {
                    at: 0.0,
                    outer: of(&outer, index),
                    middle: of(&middle, index),
                    inner: of(&inner, index),
                })
                .collect()
        };
        let mut sides: [Arc; 4] = std::array::from_fn(|side| Arc {
            corners: [half(side, 0), half(side, 1)],
            line: Straight::new(rect, widths, side),
        });
        // Zero is where the top left corner ends, so the top side starts before it.
        let first = &sides[0].corners[0];
        let mut at = -first
            .windows(2)
            .map(|pair| distance(pair[0].middle, pair[1].middle))
            .sum::<f32>();
        let start = at;
        let mut last: Option<Point<Pixels>> = None;
        for sample in sides
            .iter_mut()
            .flat_map(|side| &mut side.corners)
            .flatten()
        {
            at += last.map_or(0.0, |last| distance(last, sample.middle));
            last = Some(sample.middle);
            sample.at = at;
        }
        Self {
            sides,
            length: at - start,
        }
    }

    fn pattern(
        &self,
        index: usize,
        side: Stroke<'_>,
        device_width: f32,
        ends: [End; 2],
        out: &mut Vec<Shape>,
    ) {
        let width = f32::from(side.width);
        let arc = &self.sides[index];
        let (Some(first), Some(last)) = (arc.corners[0].first(), arc.corners[1].last()) else {
            return;
        };
        let dotted = side.style == "dotted";
        let round = dotted && round_dots(device_width);
        let (dash, gap) = if dotted {
            (width, width)
        } else {
            dash_and_gap(width, device_width)
        };
        if self.length <= dash {
            out.extend(arc.piece(first.at, last.at).map(Shape::Polygon));
            return;
        }
        let (_, step) = fit(self.length, (dash, gap), true);
        // The dashes and dots that can reach this side.
        let from = ((first.at - dash) / step).floor() as i32;
        let to = ((last.at + dash) / step).ceil() as i32;
        for number in from..=to {
            let at = number as f32 * step;
            if !round {
                // A dash that only touches the end still turns a square corner there.
                if at <= last.at + NEAR && at + dash >= first.at - NEAR {
                    let from = at.clamp(first.at, last.at);
                    let piece = arc.piece(from, (at + dash).clamp(first.at, last.at));
                    out.extend(piece.map(Shape::Polygon));
                }
                continue;
            }
            // Round dots are centred on the start of their dash. The side a dot is
            // centred on draws it; a neighbour that differs draws its own part.
            let cut = ends.map(|end| end != End::Joins);
            let reach = cut.map(|cut| if cut { width / 2.0 } else { 0.0 });
            if at < first.at - reach[0] || at >= last.at + reach[1] {
                continue;
            }
            let mut seams = Vec::new();
            if cut[0] && at < first.at + width {
                seams.push((first.inner, first.outer));
            }
            if cut[1] && at > last.at - width {
                seams.push((last.outer, last.inner));
            }
            push_dot(arc.sample(at).middle, width, true, &seams, out);
        }
    }
}

impl Arc {
    /// The line at `at`, between the samples around it.
    fn sample(&self, at: f32) -> Sample {
        let [before, after] = &self.corners;
        let samples = before.iter().chain(after);
        let mut last: Option<(usize, Sample)> = None;
        for (index, &sample) in samples.enumerate() {
            if let Some((_, previous)) = last
                && sample.at >= at
            {
                let span = sample.at - previous.at;
                let t = if span > 0.0 {
                    ((at - previous.at) / span).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let middle = lerp(previous.middle, sample.middle, t);
                if index != before.len() {
                    return Sample {
                        at,
                        outer: lerp(previous.outer, sample.outer, t),
                        middle,
                        inner: lerp(previous.inner, sample.inner, t),
                    };
                }
                // Between the corners a dash is perpendicular to the side. A rounded corner
                // that is square on the inside keeps the inner edge clear of it.
                let along = self.line.position(middle);
                let mut low = f32::NEG_INFINITY;
                let mut high = f32::INFINITY;
                if before.len() > 1 {
                    low = self.line.position(previous.inner);
                }
                if after.len() > 1 {
                    high = self.line.position(sample.inner);
                }
                let inner = along.min(high).max(low);
                return Sample {
                    at,
                    outer: self.line.at(along, 0.0),
                    middle,
                    inner: self.line.at(inner, self.line.widths[1]),
                };
            }
            if last.is_none() && sample.at >= at {
                return sample;
            }
            last = Some((index, sample));
        }
        last.map_or(
            Sample {
                at,
                outer: self.line.start,
                middle: self.line.start,
                inner: self.line.start,
            },
            |(_, sample)| sample,
        )
    }

    /// The part of the line between two places, from its outer to its inner edge.
    fn piece(&self, from: f32, to: f32) -> Option<Vec<Point<Pixels>>> {
        let [before, after] = &self.corners;
        let square = [before.len() == 1, after.len() == 1];
        let mut samples = Vec::new();
        // A dash that reaches a square corner turns it, and so fills it.
        let turns = |corner: &[Sample], square: bool| {
            corner
                .first()
                .filter(|sample| square && sample.at >= from - NEAR && sample.at <= to + NEAR)
                .copied()
        };
        if let Some(corner) = turns(before, square[0]) {
            samples.push(corner);
        }
        samples.push(self.sample(from));
        samples.extend(
            before
                .iter()
                .chain(after)
                .filter(|sample| sample.at > from && sample.at < to)
                .copied(),
        );
        samples.push(self.sample(to));
        if let Some(corner) = turns(after, square[1]) {
            samples.push(corner);
        }
        let mut polygon: Vec<Point<Pixels>> = samples.iter().map(|sample| sample.outer).collect();
        polygon.extend(samples.iter().rev().map(|sample| sample.inner));
        polygon.dedup();
        for (seam, square) in self.line.seams().into_iter().zip(square) {
            if square {
                polygon = cut(&polygon, seam);
            }
        }
        (polygon.len() > 2).then_some(polygon)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::radii::EllipticalRadius;

    const RED: u32 = 0xff00_00ff;
    const BLUE: u32 = 0x0000_ffff;
    const BLACK: u32 = 0x0000_00ff;

    fn line(width: f32, style: &'static str, color: u32) -> Stroke<'static> {
        Stroke {
            width: px(width),
            style,
            color,
        }
    }

    fn drawn(
        (width, height): (f32, f32),
        corners: [f32; 4],
        sides: [Stroke<'_>; 4],
        device: f32,
    ) -> Vec<Group> {
        let [top_left, top_right, bottom_right, bottom_left] =
            corners.map(|radius| EllipticalRadius {
                horizontal: radius,
                vertical: radius,
                curve: None,
                beyond: (0.0, 0.0),
            });
        let rect = Rect::new(point(px(0.0), px(0.0)), gpui::size(px(width), px(height)));
        let radii = EllipticalRadii {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        };
        shapes(rect, radii, sides, (device, true))
    }

    fn inside(shape: &Shape, x: f32, y: f32) -> bool {
        match shape {
            Shape::Polygon(points) => {
                let mut inside = false;
                for (index, a) in points.iter().enumerate() {
                    let b = points[(index + 1) % points.len()];
                    let [ax, ay, bx, by] = [a.x, a.y, b.x, b.y].map(f32::from);
                    if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
                        inside = !inside;
                    }
                }
                inside
            }
            Shape::Dot(square, radius) => {
                let half = f32::from(square.size.width) / 2.0;
                let centre = square.center();
                let (dx, dy) = (f32::from(centre.x) - x, f32::from(centre.y) - y);
                if *radius > 0.0 {
                    dx * dx + dy * dy < radius * radius
                } else {
                    dx.abs() < half && dy.abs() < half
                }
            }
        }
    }

    /// The painted spans of the row at `y`, or with `upright` of the column there.
    fn spans(groups: &[Group], y: f32, length: f32, upright: bool) -> Vec<(f32, f32, u32)> {
        let step = 1.0 / 32.0;
        let mut out: Vec<(f32, f32, u32)> = Vec::new();
        for index in 0..(length / step) as usize {
            let at = (index as f32 + 0.5) * step;
            let (px, py) = if upright { (y, at) } else { (at, y) };
            let color = groups
                .iter()
                .rev()
                .find(|group| group.shapes.iter().any(|shape| inside(shape, px, py)))
                .map(|group| group.color);
            let Some(color) = color else { continue };
            match out.last_mut() {
                Some(last) if last.2 == color && (last.1 - index as f32 * step).abs() < 1e-3 => {
                    last.1 = (index + 1) as f32 * step;
                }
                Some(_) | None => {
                    out.push((index as f32 * step, (index + 1) as f32 * step, color));
                }
            }
        }
        out
    }

    fn assert_spans(actual: Vec<(f32, f32, u32)>, expected: &[(f32, f32)], within: f32) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (actual, expected) in actual.iter().zip(expected) {
            assert!(
                (actual.0 - expected.0).abs() < within && (actual.1 - expected.1).abs() < within,
                "{actual:?} is not {expected:?}"
            );
        }
    }

    /// Dash, gap and number of dashes of a fitted side.
    fn pattern(length: f32, width: f32, device_width: f32) -> (f32, f32, usize) {
        let spans = dashes(length, width, device_width);
        assert_eq!(spans.first().map(|span| span.0), Some(0.0));
        assert!(
            spans
                .last()
                .is_some_and(|span| (span.1 - length).abs() < 1e-3)
        );
        let gap = spans.get(1).map_or(0.0, |next| next.0 - spans[0].1);
        (spans[0].1, gap, spans.len())
    }

    #[test]
    fn thin_dashes_are_three_widths_and_their_gaps_two() {
        // Regression: every line had dashes of two widths and gaps of one.
        let near = |(dash, gap, count): (f32, f32, usize), other: (f32, f32, usize)| {
            assert!(
                (dash - other.0).abs() < 0.01 && (gap - other.1).abs() < 0.01 && count == other.2,
                "{dash} {gap} {count} is not {other:?}"
            );
        };
        near(pattern(100.0, 1.0, 1.0), (3.0, 2.105, 20));
        near(pattern(100.0, 2.0, 2.0), (6.0, 4.444, 10));
        near(pattern(100.0, 3.0, 3.0), (6.0, 3.4, 11));
        near(pattern(200.0, 12.0, 12.0), (24.0, 11.2, 6));
        // The width counts in device pixels: at scale 2 one pixel is thin, 1.5 is not.
        near(pattern(100.0, 1.0, 2.0), (3.0, 2.105, 20));
        near(pattern(99.0, 1.5, 3.0), (3.0, 1.571, 22));
        // Of 3 dashes with gaps of 6 and 4 with gaps of 2 the larger number wins.
        near(pattern(30.0, 2.0, 2.0), (6.0, 2.0, 4));
        // Two dashes without a gap are solid; a little more shrinks them.
        near(pattern(12.0, 2.0, 2.0), (12.0, 0.0, 1));
        near(pattern(13.0, 2.0, 2.0), (4.875, 3.25, 2));
        near(pattern(33.0, 8.0, 8.0), (13.2, 6.6, 2));
        assert!(dashes(30.0, 0.0, 0.0).is_empty());
    }

    #[test]
    fn square_corners_fit_the_whole_side_with_upright_dashes() {
        // Regression: the pattern was fitted to the shorter middle of the line, so the
        // sides of a 40px box closed up, and dashes slanted.
        let dashed = [line(8.0, "dashed", BLACK); 4];
        let small = drawn((40.0, 40.0), [0.0; 4], dashed, 1.0);
        for y in [0.5, 7.5] {
            assert_spans(
                spans(&small, y, 40.0, false),
                &[(0.0, 16.0), (24.0, 40.0)],
                0.05,
            );
            assert_spans(
                spans(&small, y, 40.0, true),
                &[(0.0, 16.0), (24.0, 40.0)],
                0.05,
            );
        }
        let wide = drawn((120.0, 60.0), [0.0; 4], dashed, 1.0);
        let top = [
            (0.0, 16.0),
            (26.0, 42.0),
            (52.0, 68.0),
            (78.0, 94.0),
            (104.0, 120.0),
        ];
        assert_spans(spans(&wide, 0.5, 120.0, false), &top, 0.05);
        assert_spans(spans(&wide, 7.5, 120.0, false), &top, 0.05);
        let left = [(0.0, 16.0), (22.0, 38.0), (44.0, 60.0)];
        assert_spans(spans(&wide, 0.5, 60.0, true), &left, 0.05);
        // All four sides are one path, or a seam would show in the corners.
        assert_eq!(wide.len(), 1);
    }

    #[test]
    fn dots_fill_the_side_from_end_to_end() {
        // Regression: a side between two others put its end dots past its ends.
        assert_eq!(dots(24.0, 8.0), [0.0, 16.0]);
        assert_eq!(dots(20.0, 8.0), [0.0, 12.0]);
        assert_eq!(dots(12.0, 8.0), [0.0]);
        let last = dots(100.0, 4.0).last().copied();
        assert!(last.is_some_and(|last| (last - 96.0).abs() < 1e-3));
        // Up to three device pixels a dot is a square.
        for (width, device, round) in [(3.0, 1.0, false), (4.0, 1.0, true), (1.5, 2.0, false)] {
            let line = [line(width, "dotted", BLACK); 4];
            let groups = drawn((100.0, 40.0), [0.0; 4], line, device);
            let expected = if round { width / 2.0 } else { 0.0 };
            assert!(
                groups
                    .iter()
                    .flat_map(|group| &group.shapes)
                    .all(|shape| matches!(shape, Shape::Dot(_, radius) if *radius == expected))
            );
        }
        // Chrome, `border-top: 3px dotted` and 2px on short lines, dots as `#`.
        for (length, width, expected) in [
            (30, 3, "####...###...###...###....####"),
            (31, 3, "###..###...###...###...###..###"),
            (33, 3, "###...###...###...###...###...###"),
            (35, 3, "###....###...###...###...###....###"),
            (10, 3, "###....###"),
            (30, 2, "##..##..##..##..##..##..##..##"),
            (32, 2, "##.##..##..##..##..##..##..##.##"),
            (12, 2, "##.##..##.##"),
            (33, 1, "#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#"),
        ] {
            let mut drawn = vec![b'.'; length];
            for (from, to) in dot_spans(length as f32, width as f32, width as f32) {
                drawn[from as usize..to as usize].fill(b'#');
            }
            let drawn = String::from_utf8(drawn).expect("ascii");
            // Half a pixel falls to either side.
            let shifted = drawn
                .bytes()
                .zip(expected.bytes())
                .filter(|(a, b)| a != b)
                .count();
            assert!(shifted <= 2, "{length} {width}: {drawn} for {expected}");
        }
        // Equal sides share the dot on their corner.
        let equal = drawn(
            (103.0, 43.0),
            [0.0; 4],
            [line(5.0, "dotted", BLACK); 4],
            1.0,
        );
        let count: usize = equal.iter().map(|group| group.shapes.len()).sum();
        assert_eq!(
            count,
            2 * (dots(103.0, 5.0).len() + dots(43.0, 5.0).len() - 2)
        );
    }

    #[test]
    fn a_dot_is_cut_where_another_color_or_style_begins() {
        // Regression: the dot covered the whole corner of its neighbour.
        let red = line(12.0, "dotted", RED);
        let sides = [red, line(12.0, "solid", BLUE), red, red];
        let groups = drawn((120.0, 60.0), [0.0; 4], sides, 1.0);
        for (y, end) in [(2.5, 117.5), (4.5, 115.5), (8.5, 111.5)] {
            let last = spans(&groups, y, 120.0, false).last().map(|span| span.1);
            assert!(
                last.is_some_and(|last| (last - end).abs() < 0.05),
                "{last:?}"
            );
        }
        // Two dotted sides each draw their half of the dot.
        let sides = [red, line(12.0, "dotted", BLUE), red, red];
        let groups = drawn((120.0, 60.0), [0.0; 4], sides, 1.0);
        let row = spans(&groups, 4.5, 120.0, false);
        let [.., first, second] = row.as_slice() else {
            panic!("{row:?}");
        };
        assert_eq!((first.2, second.2), (RED, BLUE));
        assert!((first.1 - 115.5).abs() < 0.05 && (second.0 - 115.5).abs() < 0.05);
        // Sides that differ only in width both keep their whole dot.
        let thin = line(4.0, "dotted", RED);
        let groups = drawn((120.0, 60.0), [0.0; 4], [red, thin, red, red], 1.0);
        assert!(groups.iter().flat_map(|g| &g.shapes).any(
            |shape| matches!(shape, Shape::Dot(square, _) if square.origin == point(px(116.0), px(0.0)))
        ));
    }

    #[test]
    fn a_rounded_line_carries_one_pattern_around() {
        // Regression: each side started again on the corner, which doubled its dash.
        let box_of = |corners, style, color| {
            let side = line(4.0, style, BLACK);
            drawn(
                (120.0, 80.0),
                corners,
                [side, side, line(4.0, style, color), side],
                1.0,
            )
        };
        let round = box_of([20.0; 4], "dashed", BLACK);
        // 29 dashes; the first starts where the top left corner ends.
        let right = [(21.3, 29.25), (33.4, 41.4), (45.5, 53.5)];
        let column = spans(&round, 118.0, 80.0, true);
        assert_spans(column.get(1..4).unwrap_or_default().to_vec(), &right, 0.4);
        let top = spans(&round, 2.0, 120.0, false);
        assert!(
            top.iter().any(|span| (span.0 - 20.0).abs() < 0.2),
            "{top:?}"
        );
        // Another color on one side changes nothing about the pattern.
        let mixed = box_of([20.0; 4], "dashed", RED);
        let place = |groups: &[Group]| -> Vec<(f32, f32)> {
            spans(groups, 78.0, 120.0, false)
                .into_iter()
                .map(|(from, to, _)| (from, to))
                .collect()
        };
        assert_spans(spans(&round, 78.0, 120.0, false), &place(&mixed), 0.05);
        // The dots of a rounded line are whole and evenly spaced: 44 of them.
        let dotted = box_of([20.0; 4], "dotted", BLACK);
        assert_eq!(dotted.len(), 1);
        assert_eq!(dotted[0].shapes.len(), 44);
    }

    #[test]
    fn only_sides_that_end_in_a_curve_follow_it() {
        let dashed = [line(4.0, "dashed", BLACK); 4];
        let one = drawn((120.0, 80.0), [0.0, 0.0, 0.0, 20.0], dashed, 1.0);
        // The top starts and ends on a whole dash, with gaps of 4.44.
        let top = spans(&one, 0.5, 120.0, false);
        assert_eq!(top.len(), 10);
        assert_spans(top[..2].to_vec(), &[(0.0, 8.0), (12.44, 20.44)], 0.05);
        assert_eq!(top[9].1, 120.0);
        // The bottom follows the pattern around: Chrome ends its last dash at 115.94.
        let bottom = spans(&one, 78.0, 116.0, false);
        let last = bottom.last().map(|span| (span.0, span.1));
        assert!(
            last.is_some_and(|(from, to)| (from - 107.94).abs() < 0.3 && (to - 115.94).abs() < 0.3),
            "{last:?}"
        );
        // A corner rounded only on the outside cuts the straight pattern.
        let thick = [line(12.0, "dashed", BLACK); 4];
        let cut = drawn((120.0, 80.0), [6.0; 4], thick, 1.0);
        let row = spans(&cut, 6.5, 120.0, false);
        let expected = [(0.0, 24.0), (32.0, 56.0), (64.0, 88.0), (96.0, 120.0)];
        assert_spans(row, &expected, 0.05);
        let first = spans(&cut, 0.5, 120.0, false).first().map(|span| span.0);
        assert!(first.is_some_and(|x| (x - 3.6).abs() < 0.2), "{first:?}");
    }
}
