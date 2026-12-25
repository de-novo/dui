//! Clips to the padding box of a scroll container and to clip rectangles.

use super::{
    continuous_corner,
    decorated_box::decorated_box,
    radii::{
        EllipticalRadii, EllipticalRadius, contour_point, corner_inset, elliptical_radii, inset,
        scale_radii, warp_contour,
    },
    style_values::{HAIR, Rect, Values, edges, frame, keyword, length_px_value},
};
use dui_layout::{BoxNode, PixelSnapping};
use gpui::{Bounds, Edges, Pixels, Window, point, px};

/// The clip edge of a box with `clip` overflow.
fn clip_edge(node: &BoxNode, values: &Values) -> (Rect, EllipticalRadii) {
    // The padding box moves with the borders of a box that is painted on another rectangle.
    let area = values
        .contains_key("decorationArea")
        .then(|| decorated_box(node));
    let rect = frame(area.as_deref().unwrap_or(node));
    let radii = elliptical_radii(values, rect);
    let (border, padding) = (edges(node.border), edges(node.padding));
    let widths = match keyword(values, "overflowClipBox") {
        Some("border-box") => Edges::default(),
        Some("content-box") => Edges {
            top: border.top + padding.top,
            right: border.right + padding.right,
            bottom: border.bottom + padding.bottom,
            left: border.left + padding.left,
        },
        _ => border,
    };
    let (mut area, mut radii) = inset(rect, radii, widths);
    let margin = px(length_px_value(values, "overflowClipMargin").unwrap_or(0.0));
    if margin != px(0.0) {
        area.origin.x -= margin;
        area.origin.y -= margin;
        area.size.width = (area.size.width + margin * 2.0).max(px(0.0));
        area.size.height = (area.size.height + margin * 2.0).max(px(0.0));
        // A square corner stays square. A round one follows the moved edge.
        for corner in [
            &mut radii.top_left,
            &mut radii.top_right,
            &mut radii.bottom_right,
            &mut radii.bottom_left,
        ] {
            *corner = continuous_corner::plain(*corner);
            for radius in [&mut corner.horizontal, &mut corner.vertical] {
                if *radius > 0.0 {
                    *radius = (*radius + f32::from(margin)).max(0.0);
                }
            }
        }
        radii = continuous_corner::fit(
            radii,
            f32::from(area.size.width),
            f32::from(area.size.height),
        );
    }
    (area, radii)
}

pub(super) fn overflow_clip(
    node: &BoxNode,
    values: &Values,
    parent: Rect,
) -> Option<(Rect, EllipticalRadii)> {
    // CSS Containment 2 §containment-paint clips both axes as `overflow: clip` does.
    let contained = keyword(values, "containment")
        .is_some_and(|kinds| kinds.split(' ').any(|kind| kind == "paint"))
        || matches!(
            keyword(values, "contentVisibility"),
            Some("auto" | "hidden")
        );
    let mode = |axis| keyword(values, axis).or_else(|| keyword(values, "overflow"));
    // A box that scrolls along one axis cannot show what overflows the other: `visible` and
    // `clip` compute to `auto` and `hidden` there (CSS Overflow 3 §3.1).
    let scrolls = ["overflowX", "overflowY"]
        .iter()
        .any(|axis| matches!(mode(axis), Some("hidden" | "scroll" | "auto")));
    let clips = |axis| contained || scrolls || mode(axis) == Some("clip");
    let (x, y) = (clips("overflowX"), clips("overflowY"));
    if !x && !y {
        return None;
    }
    let rect = frame(node);
    let foreground = keyword(values, "foregroundLayers") == Some("border")
        && !contained
        && !values.contains_key("overflowClipBox")
        && !values.contains_key("overflowClipMargin");
    // `overflowClipBox` and `overflowClipMargin` move the edge only for `clip`
    // (CSS Overflow 4 §overflow-clip-margin), never for a scrollable box.
    let (mut area, radii) = if foreground {
        let hidden = |axis| mode(axis).is_some_and(|value| value != "visible");
        foreground_clip(node, values, hidden("overflowX"), hidden("overflowY"))
    } else if scrolls {
        inset(rect, elliptical_radii(values, rect), edges(node.border))
    } else {
        clip_edge(node, values)
    };
    let radii = match length_px_value(values, "overflowClipRadius") {
        Some(radius) => round(area, radius),
        None => radii,
    };
    let (x, y) = (x || foreground, y || foreground);
    if !x {
        area.origin.x = parent.origin.x;
        area.size.width = parent.size.width;
    }
    if !y {
        area.origin.y = parent.origin.y;
        area.size.height = parent.size.height;
    }
    if node.pixel_snapping == PixelSnapping::HalfDown {
        area = before_halves(area);
    }
    Some((
        area,
        if x && y {
            radii
        } else {
            EllipticalRadii::default()
        },
    ))
}

/// A foreground stroke covers a rectangular content mask. Clipping along one
/// axis spans the outer box on that axis and excludes the two perpendicular
/// edges with ink. Clipping both axes excludes all four painted edges.
fn foreground_clip(node: &BoxNode, values: &Values, x: bool, y: bool) -> (Rect, EllipticalRadii) {
    let [top, right, bottom, left] = super::border_sides::border_sides(values, edges(node.border));
    let width = |side: super::border_sides::Stroke<'_>, exclude: bool| {
        if exclude && side.color & 0xff != 0 {
            side.width
        } else {
            px(0.)
        }
    };
    inset(
        frame(node),
        EllipticalRadii::default(),
        Edges {
            left: width(left, y),
            right: width(right, y),
            top: width(top, x),
            bottom: width(bottom, x),
        },
    )
}

/// Corners of one radius, as far as they fit into the area.
fn round(area: Rect, radius: f32) -> EllipticalRadii {
    let corner = EllipticalRadius {
        horizontal: radius,
        vertical: radius,
        ..EllipticalRadius::default()
    };
    let radii = EllipticalRadii {
        top_left: corner,
        top_right: corner,
        bottom_right: corner,
        bottom_left: corner,
    };
    scale_radii(
        radii,
        f32::from(area.size.width),
        f32::from(area.size.height),
    )
}

/// `area` a hair before its place, so that [`on_pixels`] puts an edge halfway between two
/// pixels on the nearer one.
fn before_halves(area: Rect) -> Rect {
    area - point(px(HAIR as f32), px(HAIR as f32))
}

/// `area` with its edges on the nearest device pixels, as Chrome clips; GPUI's own mask keeps
/// every pixel it touches.
fn on_pixels(area: Rect, scale: f32) -> Rect {
    let edge = |at: Pixels| px((f32::from(at) * scale + 0.5).floor() / scale);
    Bounds::from_corners(
        point(edge(area.left()), edge(area.top())),
        point(edge(area.right()), edge(area.bottom())),
    )
}

// ContentMask is rectangular. Intersect first, then coalesce identical rows of
// the rounded padding box into disjoint device-pixel bands. Nested clips only
// visit rows still visible through the ancestor's mask.
pub(crate) fn with_clip(
    window: &mut Window,
    area: Rect,
    radii: EllipticalRadii,
    mut paint: impl FnMut(&mut Window),
) {
    let area = on_pixels(area, window.scale_factor());
    if crate::transform::clip(window, warp_contour(area, radii), &mut paint) {
        return;
    }
    let visible = area.intersect(&crate::pen::mask(window));
    if visible.is_empty() {
        return;
    }
    if radii == EllipticalRadii::default() {
        return crate::pen::masked(window, area, paint);
    }
    let scale = window.scale_factor();
    let snap = |p: Pixels| (f32::from(p) * scale).round() as i32;
    let first = snap(visible.top());
    let last = snap(visible.bottom());
    let mut start = first;
    let mut previous = (0, 0);
    for row in first..=last {
        let y = px((row as f32 + 0.5) / scale);
        let top = f32::from(y - area.top());
        let bottom = f32::from(area.bottom() - y);
        let left = corner_inset(radii.top_left, top).max(corner_inset(radii.bottom_left, bottom));
        let right =
            corner_inset(radii.top_right, top).max(corner_inset(radii.bottom_right, bottom));
        let span = (snap(area.left() + px(left)), snap(area.right() - px(right)));
        if row > first && (span != previous || row == last) {
            let bounds = Bounds::from_corners(
                contour_point(previous.0 as f32 / scale, start as f32 / scale),
                contour_point(previous.1 as f32 / scale, row as f32 / scale),
            );
            if !bounds.is_empty() {
                crate::pen::masked(window, bounds, &mut paint);
            }
            start = row;
        }
        previous = span;
    }
}

#[cfg(test)]
mod tests {
    use super::overflow_clip;
    use crate::{
        LengthValue::Px,
        RValue::{self, Keyword},
        hsla,
        shared::{
            radii::{EllipticalRadii, EllipticalRadius, contour_point, corner_inset},
            tests::{rect, values_with_radius},
        },
    };
    use dui_layout::BoxNode;
    use gpui::{px, size};
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn shadows_keep_valid_siblings_and_inset_layers_in_paint_order() {
        let (shadows, issues) = crate::parse_box_shadow(
            "1px -2px 3px -4px #12345680, inset 0 0 2px 1px #ffffff, #aabbcc 0 4px, 1px #000000",
            2.,
            0.5,
        );
        assert_eq!(issues.len(), 1);
        assert_eq!(shadows.len(), 3);
        assert_eq!(shadows[0].offset, contour_point(0., 8.));
        assert_eq!(shadows[0].blur_radius, px(0.));
        assert!(!shadows[0].inset);
        assert!(shadows[1].inset);
        assert_eq!(shadows[1].blur_radius, px(4.));
        assert_eq!(shadows[1].spread_radius, px(2.));
        assert_eq!(shadows[2].offset, contour_point(2., -4.));
        assert_eq!(shadows[2].blur_radius, px(6.));
        assert_eq!(shadows[2].spread_radius, px(-8.));
        assert_eq!(shadows[2].color, hsla(0x12345680).opacity(0.5));
        // `inset` comes first in the canonical list and only once.
        for misplaced in ["0 inset 0 #ffffff", "inset inset 0 0 #ffffff"] {
            assert_eq!(
                crate::parse_box_shadow(misplaced, 1., 1.).1.len(),
                1,
                "{misplaced}"
            );
        }
        assert_eq!(crate::parse_box_shadow("none", 1., 1.).1.len(), 0);
        for invalid in [
            "1px #ffffff",
            "0 0 -1px #ffffff",
            "0 0 0 0 0 #ffffff",
            "0 0 #invalid",
            "NaNpx 0 #ffffff",
        ] {
            let (shadows, issues) = crate::parse_box_shadow(invalid, 1., 1.);
            assert!(shadows.is_empty() && issues.len() == 1, "{invalid}");
        }
    }

    #[test]
    fn zero_sized_wrapper_keeps_descendants_subject_to_overflow() {
        let node: BoxNode = serde_json::from_value(json!({
            "id":"wrapper","kind":"element","x":0,"y":0,"width":0,"height":0,
            "children":[{"id":"child","kind":"element","x":0,"y":0,"width":30,"height":20}]
        }))
        .expect("layout");
        let parent = rect(400., 300.);
        let mut values = BTreeMap::new();
        assert!(overflow_clip(&node, &values, parent).is_none());
        values.insert("overflow".into(), Keyword("hidden".into()));
        assert!(
            overflow_clip(&node, &values, parent)
                .expect("clip")
                .0
                .is_empty()
        );
    }

    #[test]
    fn foreground_stroke_masks_are_rectangular_and_only_exclude_ink() {
        let node: BoxNode = serde_json::from_value(json!({
            "id":"panel","kind":"element","x":10,"y":20,"width":100,"height":50,
            "border":{"left":1,"right":2,"top":3,"bottom":4}
        }))
        .expect("box");
        let mut values = values_with_radius(Px(10.));
        values.insert("foregroundLayers".into(), Keyword("border".into()));
        values.insert("borderStyle".into(), Keyword("solid".into()));
        let parent = rect(400., 300.);
        assert!(overflow_clip(&node, &values, parent).is_none());
        for (x, y, alpha, expected) in [
            ("clip", "visible", 128, (10., 23., 100., 43.)),
            ("visible", "hidden", 128, (11., 20., 97., 50.)),
            ("hidden", "hidden", 128, (11., 23., 97., 43.)),
            ("hidden", "hidden", 0, (10., 20., 100., 50.)),
        ] {
            values.insert("overflowX".into(), Keyword(x.into()));
            values.insert("overflowY".into(), Keyword(y.into()));
            values.insert("borderColor".into(), RValue::Color(0x12345600 | alpha));
            let (area, radii) = overflow_clip(&node, &values, parent).expect("mask");
            let (left, top, width, height) = expected;
            assert_eq!(area.origin, contour_point(left, top));
            assert_eq!(area.size, size(px(width), px(height)));
            assert_eq!(radii, EllipticalRadii::default());
        }
    }

    #[test]
    fn overflow_uses_padding_box_and_preserves_the_visible_axis() {
        let node:BoxNode = serde_json::from_value(json!({"id":"a","kind":"element","x":10,"y":20,"width":100,"height":50,
            "border":{"left":1,"right":2,"top":3,"bottom":4},"padding":{"left":5,"right":5,"top":5,"bottom":5}})).expect("box");
        let mut values = values_with_radius(Px(10.));
        let parent = rect(400., 300.);
        assert!(overflow_clip(&node, &values, parent).is_none());
        for mode in ["hidden", "clip", "auto", "scroll"] {
            values.insert("overflow".into(), Keyword(mode.into()));
            let (area, r) = overflow_clip(&node, &values, parent).expect("clip");
            assert_eq!(area.origin, contour_point(11., 23.));
            assert_eq!(area.size, size(px(97.), px(43.)));
            assert_eq!(
                r.top_left,
                EllipticalRadius {
                    horizontal: 9.,
                    vertical: 7.,
                    curve: None,
                    beyond: (0.0, 0.0),
                }
            );
            assert_eq!(corner_inset(r.top_left, 0.), 9.);
            assert_eq!(corner_inset(r.top_left, 7.), 0.);
        }
        // The content can have corners of its own, as far as they fit into the clip.
        for (own, drawn) in [(0., 0.), (12., 12.), (30., 21.5)] {
            values.insert("overflowClipRadius".into(), RValue::Length(Px(own)));
            let (_, r) = overflow_clip(&node, &values, parent).expect("clip");
            assert_eq!(
                (r.top_left.horizontal, r.bottom_right.vertical),
                (drawn, drawn)
            );
        }
        values.insert("overflowX".into(), Keyword("clip".into()));
        values.insert("overflowY".into(), Keyword("visible".into()));
        let (area, r) = overflow_clip(&node, &values, parent).expect("x clip");
        assert_eq!(area.origin, contour_point(11., 0.));
        assert_eq!(area.size, size(px(97.), px(300.)));
        assert_eq!(r, EllipticalRadii::default());
    }
}
