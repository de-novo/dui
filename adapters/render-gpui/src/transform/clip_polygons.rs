//! Clip polygons under a warp: convex clipping, the contours that show on the screen, rounded
//! rectangles as polygons and the local mask.

use super::{Clip, Warp, current, local_rect, with_warp};
use crate::warp_raster;
use dui_layout::transform::Homography;
use gpui::{Bounds, ContentMask, Corners, Hsla, Pixels, Point, Window, point, px};

/// A clip polygon in the coordinates of another plane, given that plane's inverse. `None`
/// when nothing on that plane is inside it.
pub(super) fn onto_plane(
    clip: &Clip,
    inverse: &Homography,
    screen: warp_raster::Rect,
) -> Option<Vec<(f64, f64)>> {
    let across = warp_raster::compose(inverse, &clip.plane);
    let shown = warp_raster::seen(&clip.plane, &clip.polygon, screen);
    // The other plane covers only a part of the screen when it recedes to a horizon.
    let shown = warp_raster::in_front(&across, &shown);
    (shown.len() >= 3).then(|| warp_raster::map_all(&across, &shown))
}

/// The content mask in local coordinates, for culling: the bounds of the screen mask
/// mapped back through the warp.
pub(crate) fn local_mask(window: &Window) -> Bounds<Pixels> {
    let mask = window.content_mask().bounds;
    let Some(warp) = current() else {
        return mask;
    };
    visible_bounds(&warp, local_rect(mask))
}

pub(super) fn visible_bounds(warp: &Warp, mask: warp_raster::Rect) -> Bounds<Pixels> {
    // A plane can reach a horizon inside the mask; `f32` cannot hold what is beyond this.
    const FAR: f64 = 1.0e7;
    warp_raster::invert(&warp.plane)
        .filter(|_| warp.visible)
        .and_then(|inverse| {
            let shown = warp_raster::in_front(&inverse, &warp_raster::corners(mask));
            warp_raster::bounds_of(&warp_raster::map_all(&inverse, &shown))
        })
        .map_or_else(Bounds::default, |(left, top, right, bottom)| {
            let at = |x: f64, y: f64| {
                point(px(x.clamp(-FAR, FAR) as f32), px(y.clamp(-FAR, FAR) as f32))
            };
            Bounds::from_corners(at(left, top), at(right, bottom))
        })
}

/// Paint with a rectangular local mask: natively without a warp, as a clip polygon under
/// one.
pub(crate) fn with_mask(
    window: &mut Window,
    rect: Bounds<Pixels>,
    paint: &mut dyn FnMut(&mut Window),
) {
    if !clip(window, warp_raster::corners(local_rect(rect)), paint) {
        window.with_content_mask(Some(ContentMask { bounds: rect }), |window| paint(window));
    }
}

pub(super) fn area(polygon: &[(f64, f64)]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
        .sum::<f64>()
        / 2.0
}

/// Clip a polygon by a convex polygon (Sutherland–Hodgman). Each contour of a filled shape
/// is clipped on its own; inside the clip the winding numbers are unchanged, so the fill
/// rule still holds. A clip without an area leaves nothing.
pub(super) fn clip_polygon(subject: &[(f64, f64)], clip: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if clip.len() < 3 {
        return Vec::new();
    }
    let sign = if area(clip) < 0.0 { -1.0 } else { 1.0 };
    let mut output = subject.to_vec();
    for (a, b) in clip.iter().zip(clip.iter().cycle().skip(1)) {
        let (dx, dy) = (sign * (b.0 - a.0), sign * (b.1 - a.1));
        output = warp_raster::cut(&output, [-dy, dx, dy * a.0 - dx * a.1]);
    }
    output
}

/// The parts of closed contours that show, on the screen.
pub(super) fn mapped(warp: &Warp, contours: &[Vec<(f64, f64)>]) -> Vec<Vec<(f64, f64)>> {
    if !warp.visible {
        return Vec::new();
    }
    contours
        .iter()
        .map(|contour| {
            let clipped = warp
                .local_clips
                .iter()
                .fold(contour.clone(), |points, clip| clip_polygon(&points, clip));
            let shown = warp_raster::seen(&warp.plane, &clipped, warp.screen);
            warp_raster::map_all(&warp.plane, &shown)
        })
        .filter(|contour| contour.len() >= 3)
        .collect()
}

/// Contours are filled by the even-odd rule, GPUI's default, so an outer and an inner
/// contour make a ring.
fn polygon_path(warp: &Warp, contours: &[Vec<(f64, f64)>]) -> Option<gpui::Path> {
    let mapped = mapped(warp, contours);
    if mapped.is_empty() {
        return None;
    }
    let mut builder = gpui::PathBuilder::fill();
    for contour in mapped {
        let points = contour
            .iter()
            .map(|&(x, y)| point(px(x as f32), px(y as f32)))
            .collect::<Vec<_>>();
        builder.add_polygon(&points, true);
    }
    builder.build().ok()
}

pub(super) fn fill_contours(
    window: &mut Window,
    warp: &Warp,
    contours: &[Vec<(f64, f64)>],
    color: Hsla,
) {
    if let Some(path) = polygon_path(warp, contours) {
        window.paint_path(path, color);
    }
}

/// A rounded rectangle as a closed polygon; `radii` are elliptical `(rx, ry)` per corner
/// in the order top-left, top-right, bottom-right, bottom-left.
pub(crate) fn rounded_polygon(rect: warp_raster::Rect, radii: [(f64, f64); 4]) -> Vec<(f64, f64)> {
    let (left, top, width, height) = rect;
    let (right, bottom) = (left + width, top + height);
    let centers = [
        (left + radii[0].0, top + radii[0].1, 180.0),
        (right - radii[1].0, top + radii[1].1, 270.0),
        (right - radii[2].0, bottom - radii[2].1, 0.0),
        (left + radii[3].0, bottom - radii[3].1, 90.0),
    ];
    let mut points = Vec::new();
    for (index, &(cx, cy, start)) in centers.iter().enumerate() {
        let (rx, ry) = radii[index];
        if rx <= 0.0 || ry <= 0.0 {
            points.push(match index {
                0 => (left, top),
                1 => (right, top),
                2 => (right, bottom),
                _ => (left, bottom),
            });
            continue;
        }
        let steps = 16;
        for step in 0..=steps {
            let angle = (start + 90.0 * f64::from(step) / f64::from(steps)).to_radians();
            points.push((cx + rx * angle.cos(), cy + ry * angle.sin()));
        }
    }
    points
}

pub(super) fn circular(radii: Corners<Pixels>) -> [(f64, f64); 4] {
    let r = |p: Pixels| {
        let v = f64::from(f32::from(p));
        (v, v)
    };
    [
        r(radii.top_left),
        r(radii.top_right),
        r(radii.bottom_right),
        r(radii.bottom_left),
    ]
}

/// Clip `paint` to a convex local polygon (an overflow clip or a rounded box). Returns
/// `false` without painting when no warp is active, so the caller clips natively.
pub(crate) fn clip(
    window: &mut Window,
    polygon: Vec<(f64, f64)>,
    paint: &mut dyn FnMut(&mut Window),
) -> bool {
    let Some(warp) = current() else {
        return false;
    };
    if let Some((warp, bounds)) = clipped(warp, polygon) {
        with_warp(Some(warp), || {
            window.with_content_mask(Some(ContentMask { bounds }), |window| paint(window));
        });
    }
    true
}

/// The warp inside one more clip and the screen bounds of that clip, `None` when nothing
/// inside it shows. A collapsed box has an outline without an area, which hides all of its
/// content.
pub(super) fn clipped(mut warp: Warp, polygon: Vec<(f64, f64)>) -> Option<(Warp, Bounds<Pixels>)> {
    // Clip polygons must be convex. A concave outline (a scooped or notched corner) clips
    // by its convex hull; the analysis reports it.
    let polygon = convex_hull(polygon);
    if !warp.visible || area(&polygon).abs() < 1e-9 {
        return None;
    }
    let shown = warp_raster::seen(&warp.plane, &polygon, warp.screen);
    let (left, top, right, bottom) =
        warp_raster::bounds_of(&warp_raster::map_all(&warp.plane, &shown))?;
    warp.clips.push(Clip {
        plane: warp.plane,
        polygon: polygon.clone(),
    });
    warp.local_clips.push(polygon);
    let bounds = Bounds::from_corners(
        point(px(left as f32), px(top as f32)),
        point(px(right as f32), px(bottom as f32)),
    );
    Some((warp, bounds))
}

/// The convex hull of a polygon's points, counter-clockwise in y-down coordinates
/// (Andrew's monotone chain).
pub(super) fn convex_hull(mut points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull: Vec<(f64, f64)> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &(f64, f64)>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for &p in ordered {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

/// Under a warp, the filled polygons as one mapped and clipped GPUI path (`Some(None)`
/// when nothing remains); `None` without a warp, so the caller paints natively.
pub(crate) fn polygons(contours: &[Vec<(f64, f64)>]) -> Option<Option<gpui::Path>> {
    let warp = current()?;
    Some(polygon_path(&warp, contours))
}

/// Points of a GPUI polygon in local coordinates.
pub(crate) fn points(points: &[Point<Pixels>]) -> Vec<(f64, f64)> {
    points
        .iter()
        .map(|p| (f64::from(f32::from(p.x)), f64::from(f32::from(p.y))))
        .collect()
}
