//! Paints borders and outlines.

use super::{
    background::quad,
    border_sides::{Stroke, border_sides, side_points},
    dash_lengths, line_pattern, line_style,
    pixel_snapping::paint_split,
    radii::{EllipticalRadii, circular_radii, elliptical_radii, inset, rounded_border_path, snap},
    style_values::{Rect, Values, edges, frame, with_opacity},
};
use crate::hsla;
use dui_layout::BoxNode;
use gpui::{Corners, Edges, Hsla, Pixels, Point, Window, px};

pub(super) fn paint_ring(
    rect: Rect,
    radii: EllipticalRadii,
    sides: [Stroke<'_>; 4],
    opacity: f32,
    window: &mut Window,
) {
    let [top, right, bottom, left] = sides.map(|s| s.width);
    let widths = Edges {
        top,
        right,
        bottom,
        left,
    };
    let Some(first) = sides.iter().find(|s| s.width > px(0.)) else {
        return;
    };
    if one_solid_line(first, &sides) {
        let ink = with_opacity(hsla(first.color), opacity);
        if let Some(circular) = circular_radii(rect, radii) {
            let mut quad = quad(rect, circular, Hsla::transparent_black());
            quad.border_widths = widths;
            quad.border_color = ink;
            crate::transform::paint_quad(window, quad, None);
        } else if let Some(path) = rounded_border_path(rect, radii, widths) {
            crate::pen::path(window, path, ink);
        }
        return;
    }
    let device = window.scale_factor();
    let rect = snap(rect, device);
    let bands: [Vec<line_style::Band>; 4] = std::array::from_fn(|index| {
        let side = sides[index];
        if side.width <= px(0.) || line_style::patterned(side.style) {
            Vec::new()
        } else {
            line_style::bands(
                side.style,
                side.color,
                index,
                f32::from(side.width) * device,
            )
        }
    });
    paint_bands(rect, radii, widths, &bands, opacity, window);
    let opaque = opacity >= 1.0 && sides.iter().all(|side| side.color & 0xff == 0xff);
    for group in line_pattern::shapes(rect, radii, sides, (device, opaque)) {
        let ink = with_opacity(hsla(group.color), opacity);
        let mut polygons = Vec::new();
        for shape in group.shapes {
            match shape {
                line_pattern::Shape::Dot(bounds, radius) => {
                    crate::transform::fill_rect(window, bounds, Corners::all(px(radius)), ink);
                }
                line_pattern::Shape::Polygon(points) => polygons.push(points),
            }
        }
        if !polygons.is_empty() {
            fill_polygons(&polygons, ink, window);
        }
    }
}

/// Whether every side with a width is a solid line of the color of `first`.
fn one_solid_line(first: &Stroke<'_>, sides: &[Stroke<'_>; 4]) -> bool {
    first.style == "solid"
        && sides
            .iter()
            .all(|s| s.width == px(0.) || (s.style == first.style && s.color == first.color))
}

/// Fills closed contours by the even-odd rule, through the current transform.
pub(crate) fn fill_polygons(contours: &[Vec<Point<Pixels>>], ink: Hsla, window: &mut Window) {
    if crate::transform::active() {
        let local: Vec<_> = contours
            .iter()
            .map(|points| crate::transform::points(points))
            .collect();
        if let Some(Some(path)) = crate::transform::polygons(&local) {
            crate::pen::path(window, path, ink);
        }
        return;
    }
    let mut path = crate::pen::PathBuilder::fill();
    for points in contours {
        path.add_polygon(points);
    }
    if let Some(path) = path.build() {
        crate::pen::path(window, path, ink);
    }
}

/// The banded sides of a line. Neighbouring sides with the same bands are one path, so no
/// seam shows between them.
fn paint_bands(
    rect: Rect,
    radii: EllipticalRadii,
    widths: Edges<Pixels>,
    bands: &[Vec<line_style::Band>; 4],
    opacity: f32,
    window: &mut Window,
) {
    let joins = |index: usize| !bands[index].is_empty() && bands[index] == bands[(index + 1) % 4];
    let mut chains: Vec<Vec<usize>> = Vec::new();
    let ring = (0..4).all(joins);
    if ring {
        chains.push(vec![0, 1, 2, 3]);
    } else if let Some(start) = (0..4).find(|&index| !joins((index + 3) % 4)) {
        for step in 0..4 {
            let index = (start + step) % 4;
            if bands[index].is_empty() {
                continue;
            }
            match chains.last_mut() {
                Some(chain)
                    if chain
                        .last()
                        .is_some_and(|&last| (last + 1) % 4 == index && joins(last)) =>
                {
                    chain.push(index)
                }
                Some(_) | None => chains.push(vec![index]),
            }
        }
    }
    for chain in chains {
        let Some(&first) = chain.first() else {
            continue;
        };
        for &(from, to, color) in &bands[first] {
            let (outer, outer_radii) = inset(rect, radii, widths.map(|w| *w * from));
            let (inner, inner_radii) = inset(rect, radii, widths.map(|w| *w * to));
            let edge = |area: Rect, area_radii: EllipticalRadii| {
                let mut points: Vec<Point<Pixels>> = Vec::new();
                for &index in &chain {
                    for p in side_points(area, area_radii, index) {
                        if points.last() != Some(&p) {
                            points.push(p);
                        }
                    }
                }
                points
            };
            let mut contours = vec![edge(outer, outer_radii)];
            if ring {
                contours.push(edge(inner, inner_radii));
            } else {
                contours[0].extend(edge(inner, inner_radii).into_iter().rev());
            }
            fill_polygons(&contours, with_opacity(hsla(color), opacity), window);
        }
    }
}

pub(super) fn paint_border(node: &BoxNode, values: &Values, opacity: f32, window: &mut Window) {
    let rect = frame(node);
    let radii = elliptical_radii(values, rect);
    let widths = edges(node.border);
    let mut sides = border_sides(values, widths);
    dash_lengths::paint(values, (rect, radii), &mut sides, opacity, window);
    let first = sides.iter().find(|side| side.width > px(0.));
    if let Some(first) = first.filter(|first| one_solid_line(first, &sides)) {
        let inner = inset(rect, radii, widths);
        let ink = with_opacity(hsla(first.color), opacity);
        if paint_split(node, (rect, radii), Some(inner), ink, window) {
            return;
        }
    }
    paint_ring(rect, radii, sides, opacity, window);
}
