//! Box shadows (CSS Backgrounds 3 §7).
//!
//! An outer shadow is the border box moved by its offset and grown by its spread, painted
//! only outside the border box. An inset shadow is painted only inside the padding box,
//! above the background, around a hole that is the padding box moved by the offset and
//! shrunk by the spread. Layers are painted back to front.
//!
//! The corner radii of a shadow shape follow §7.2: growing by a spread `s` adds `s` to a
//! radius `r`, scaled by `1 + (r/s - 1)³` while `r < s`, so a square corner stays square;
//! shrinking subtracts and stops at zero. A shadow without blur is the exact shape. A
//! blurred shadow is drawn by GPUI's rounded-rectangle shadow, which has one radius per
//! corner, so an elliptical corner uses its smaller radius.

use super::{
    EllipticalRadii, EllipticalRadius, Rect, Values, corner_inset, keyword, rounded_rectangle_path,
    scale_radii,
};
use gpui::{Bounds, ContentMask, Corners, Pixels, Window, point, px};

/// Whether every layer of the box's shadow list is one the painter draws.
pub(super) fn paints(values: &Values) -> bool {
    keyword(values, "boxShadow")
        .is_some_and(|list| crate::parse_box_shadow(list, 1., 1.).1.is_empty())
}

/// The radius of a shadow corner after the shape moved its edges outward by `spread`.
fn spread_radius(radius: f32, spread: f32) -> f32 {
    if spread >= 0.0 {
        if radius <= 0.0 {
            return 0.0;
        }
        let ratio = radius / spread;
        let factor = if ratio < 1.0 {
            1.0 + (ratio - 1.0).powi(3)
        } else {
            1.0
        };
        radius + spread * factor
    } else {
        (radius + spread).max(0.0)
    }
}

pub(super) fn spread_radii(radii: EllipticalRadii, spread: f32, shape: Rect) -> EllipticalRadii {
    let corner = |r: EllipticalRadius| {
        // A notch's straight edges keep their radius when the shape grows or shrinks.
        if super::corner_shape::notch(r.curve) {
            return r;
        }
        EllipticalRadius {
            horizontal: spread_radius(r.horizontal, spread),
            vertical: spread_radius(r.vertical, spread),
            ..r
        }
    };
    scale_radii(
        EllipticalRadii {
            top_left: corner(radii.top_left),
            top_right: corner(radii.top_right),
            bottom_right: corner(radii.bottom_right),
            bottom_left: corner(radii.bottom_left),
        },
        shape.size.width.into(),
        shape.size.height.into(),
    )
}

/// Per-corner `(horizontal, vertical)` radii, top-left first, for the transform path.
fn pairs(radii: EllipticalRadii) -> [(f32, f32); 4] {
    let pair = |r: EllipticalRadius| (r.horizontal, r.vertical);
    [
        pair(radii.top_left),
        pair(radii.top_right),
        pair(radii.bottom_right),
        pair(radii.bottom_left),
    ]
}

fn circular(radii: EllipticalRadii) -> Corners<Pixels> {
    let radius = |r: EllipticalRadius| px(r.horizontal.min(r.vertical));
    Corners {
        top_left: radius(radii.top_left),
        top_right: radius(radii.top_right),
        bottom_right: radius(radii.bottom_right),
        bottom_left: radius(radii.bottom_left),
    }
}

/// The horizontal extent of a rounded box on each device row, as `(top, bottom, left,
/// right)` bands of equal extent, in logical pixels.
fn row_bands(area: Rect, radii: EllipticalRadii, scale: f32) -> Vec<(f32, f32, f32, f32)> {
    let snap = |p: f32| (p * scale).round() as i32;
    let (top, bottom) = (snap(area.top().into()), snap(area.bottom().into()));
    let mut bands: Vec<(f32, f32, f32, f32)> = Vec::new();
    for row in top..bottom {
        let y = (row as f32 + 0.5) / scale;
        let from_top = y - f32::from(area.top());
        let from_bottom = f32::from(area.bottom()) - y;
        let left = corner_inset(radii.top_left, from_top)
            .max(corner_inset(radii.bottom_left, from_bottom));
        let right = corner_inset(radii.top_right, from_top)
            .max(corner_inset(radii.bottom_right, from_bottom));
        let span = (
            snap(f32::from(area.left()) + left) as f32 / scale,
            snap(f32::from(area.right()) - right) as f32 / scale,
        );
        let (y0, y1) = (row as f32 / scale, (row + 1) as f32 / scale);
        match bands.last_mut() {
            Some(last) if (last.2, last.3) == span => last.1 = y1,
            _ => bands.push((y0, y1, span.0, span.1)),
        }
    }
    bands
}

/// GPUI takes a shadow's blur as the Gaussian standard deviation, which CSS defines as half
/// the blur radius (CSS Backgrounds 3 §7.1).
fn gaussian(shadow: &gpui::BoxShadow) -> gpui::BoxShadow {
    gpui::BoxShadow {
        blur_radius: shadow.blur_radius * 0.5,
        ..shadow.clone()
    }
}

/// The top and bottom of `area` on whole device rows, as `row_bands` cuts them, so the
/// regions around a box never share a row.
fn snapped_rows(area: Rect, scale: f32) -> (f32, f32) {
    let snap = |p: f32| (p * scale).round() / scale;
    (snap(area.top().into()), snap(area.bottom().into()))
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Option<Rect> {
    (right > left && bottom > top)
        .then(|| Bounds::from_corners(point(px(left), px(top)), point(px(right), px(bottom))))
}

/// Paint `paint` everywhere inside the current mask except inside the rounded `area`.
fn outside(
    window: &mut Window,
    area: Rect,
    radii: EllipticalRadii,
    mut paint: impl FnMut(&mut Window),
) {
    let mask = window.content_mask().bounds;
    let (left, right) = (f32::from(mask.left()), f32::from(mask.right()));
    let (top, bottom) = (f32::from(mask.top()), f32::from(mask.bottom()));
    let (area_top, area_bottom) = snapped_rows(area, window.scale_factor());
    let mut regions = vec![
        rect(left, top, right, area_top),
        rect(left, area_bottom, right, bottom),
    ];
    for (y0, y1, x0, x1) in row_bands(area, radii, window.scale_factor()) {
        regions.push(rect(left, y0, x0.max(left), y1));
        regions.push(rect(x1.min(right), y0, right, y1));
    }
    for region in regions.into_iter().flatten() {
        if region.intersects(&mask) {
            window.with_content_mask(Some(ContentMask { bounds: region }), &mut paint);
        }
    }
}

/// Paint `paint` only inside the rounded `area`.
fn inside(
    window: &mut Window,
    area: Rect,
    radii: EllipticalRadii,
    mut paint: impl FnMut(&mut Window),
) {
    for (y0, y1, x0, x1) in row_bands(area, radii, window.scale_factor()) {
        if let Some(region) = rect(x0, y0, x1, y1)
            && region.intersects(&window.content_mask().bounds)
        {
            window.with_content_mask(Some(ContentMask { bounds: region }), &mut paint);
        }
    }
}

/// Paint the outer shadows of a border box, below its background.
pub(super) fn paint_outer(
    window: &mut Window,
    border_box: Rect,
    radii: EllipticalRadii,
    shadows: &[gpui::BoxShadow],
) {
    for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
        let shape = (border_box + shadow.offset).dilate(shadow.spread_radius);
        if shape.is_empty() {
            continue;
        }
        let shape_radii = spread_radii(radii, shadow.spread_radius.into(), shape);
        if crate::transform::shadow(
            window,
            shape,
            pairs(shape_radii),
            border_box,
            pairs(radii),
            false,
            shadow.blur_radius,
            shadow.color,
        ) {
            continue;
        }
        outside(window, border_box, radii, |window| {
            if shadow.blur_radius <= px(0.0) {
                if let Some(path) = rounded_rectangle_path(shape, shape_radii) {
                    window.paint_path(path, shadow.color);
                }
            } else {
                window.paint_drop_shadows(
                    border_box,
                    circular(shape_radii),
                    std::slice::from_ref(&gaussian(shadow)),
                );
            }
        });
    }
}

/// Paint the inset shadows of a padding box, above the background.
pub(super) fn paint_inset(
    window: &mut Window,
    padding_box: Rect,
    radii: EllipticalRadii,
    shadows: &[gpui::BoxShadow],
) {
    if padding_box.is_empty() {
        return;
    }
    for shadow in shadows.iter().filter(|shadow| shadow.inset) {
        let hole = (padding_box + shadow.offset).dilate(-shadow.spread_radius);
        let hole_radii = spread_radii(radii, -f32::from(shadow.spread_radius), hole);
        if crate::transform::shadow(
            window,
            hole,
            pairs(hole_radii),
            padding_box,
            pairs(radii),
            true,
            shadow.blur_radius,
            shadow.color,
        ) {
            continue;
        }
        inside(window, padding_box, radii, |window| {
            if shadow.blur_radius <= px(0.0) {
                // Everything inside the padding box but outside the hole.
                let hole_radii = spread_radii(radii, -f32::from(shadow.spread_radius), hole);
                if hole.is_empty() {
                    window.paint_quad(gpui::fill(padding_box, shadow.color));
                } else {
                    outside(window, hole, hole_radii, |window| {
                        window.paint_quad(gpui::fill(padding_box, shadow.color));
                    });
                }
            } else {
                window.paint_inset_shadows(
                    padding_box,
                    circular(radii),
                    std::slice::from_ref(&gaussian(shadow)),
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spread_grows_round_corners_and_keeps_square_ones() {
        assert_eq!(spread_radius(0.0, 10.0), 0.0);
        // At r ≥ s the radius grows by the whole spread.
        assert_eq!(spread_radius(20.0, 10.0), 30.0);
        // Below it the growth is scaled by 1 + (r/s - 1)³.
        assert!((spread_radius(5.0, 10.0) - (5.0 + 10.0 * 0.875)).abs() < 1e-5);
        // A negative spread shrinks and stops at zero.
        assert_eq!(spread_radius(8.0, -3.0), 5.0);
        assert_eq!(spread_radius(2.0, -3.0), 0.0);
    }

    #[test]
    fn a_css_blur_radius_reaches_gpui_as_half_its_length() {
        let shadow = gpui::BoxShadow {
            color: gpui::black(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(10.),
            spread_radius: px(0.),
            inset: false,
        };
        assert_eq!(gaussian(&shadow).blur_radius, px(5.));
    }

    #[test]
    fn regions_around_a_fractional_box_never_share_a_device_row() {
        let area = Bounds::from_corners(point(px(10.), px(10.3)), point(px(50.), px(50.6)));
        let (top, bottom) = snapped_rows(area, 1.0);
        let bands = row_bands(area, EllipticalRadii::default(), 1.0);
        let first = bands.first().copied().unwrap_or_default();
        let last = bands.last().copied().unwrap_or_default();
        // The top region ends where the first band starts, the bottom one where the last ends.
        assert_eq!((top, bottom), (first.0, last.1));
        assert_eq!(top.fract(), 0.0);
        assert_eq!(bottom.fract(), 0.0);
    }

    #[test]
    fn rows_of_a_square_box_form_one_band() {
        let area = Bounds::from_corners(point(px(10.), px(20.)), point(px(50.), px(30.)));
        assert_eq!(
            row_bands(area, EllipticalRadii::default(), 2.0),
            vec![(20.0, 30.0, 10.0, 50.0)]
        );
    }

    #[test]
    fn rows_of_a_round_box_narrow_toward_the_corners() {
        let area = Bounds::from_corners(point(px(0.), px(0.)), point(px(40.), px(40.)));
        let round = EllipticalRadius {
            horizontal: 20.,
            vertical: 20.,
            ..Default::default()
        };
        let radii = EllipticalRadii {
            top_left: round,
            top_right: round,
            bottom_right: round,
            bottom_left: round,
        };
        let bands = row_bands(area, radii, 1.0);
        let first = bands.first().copied().unwrap_or_default();
        let widest = bands.iter().map(|b| b.3 - b.2).fold(0.0, f32::max);
        assert!(first.3 - first.2 < 20.0, "{first:?}");
        assert_eq!(widest, 40.0);
    }
}
