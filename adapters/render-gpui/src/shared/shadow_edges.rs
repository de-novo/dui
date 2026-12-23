//! Where the straight edges of a blurred outer shadow with square corners lie.
//!
//! CSS Backgrounds 3 §7.2 only says the blur must look like a Gaussian. Chrome puts the
//! edges on whole pixels first. Measured on 342 shadows, with blurs from 1px to 11px:
//! - An axis whose two edges are whole keeps them; else each edge goes to the nearest pixel.
//! - The blur reaches three deviations, 1.5 times its radius, to each side. If both sides
//!   together take an odd number of pixels, the shadow is one pixel narrower: the near edge
//!   moves in by half of what the last two pixels hold of the reach, and the far edge by
//!   the rest. An axis that rounding made longer stays as it is.
//!
//! With a small blur Chrome also draws the inside of a shadow of a fractional size
//! unevenly. That is not drawn here, but named.

use super::style_values::Rect;
use crate::{RenderIssue, issue};
use gpui::{Bounds, point, px};

/// Below this blur the inside of a shadow of a fractional size is uneven in Chrome.
const EVEN_BLUR: f32 = 6.0;
/// Below this blur no shadow between pixels has the measured edges.
const LEAST_BLUR: f32 = 2.0;

/// Whether a device length is a whole number of pixels, but for rounding errors.
fn whole(value: f32) -> bool {
    (value - value.round()).abs() < 1e-3
}

fn axis((near, far): (f32, f32), blur: f32) -> (f32, f32) {
    if whole(near) && whole(far) {
        return (near, far);
    }
    let round = |value: f32| (value + 0.5).floor();
    let (start, end) = (round(near), round(far));
    let reach = 3.0 * blur;
    let pixels = (reach - 1e-3).ceil();
    let longer = end - start > far - near + 1e-3;
    if pixels % 2.0 == 0.0 || longer {
        return (start, end);
    }
    let inward = (reach - (pixels - 1.0)) / 2.0;
    (start + inward, end - (1.0 - inward))
}

/// The edges of `shape` blurred by the CSS radius `blur`, at `scale` device pixels.
pub(super) fn blurred(shape: Rect, blur: f32, scale: f32) -> Rect {
    let axis = |near, far| {
        let device = (f32::from(near) * scale, f32::from(far) * scale);
        let (near, far) = axis(device, blur * scale);
        (px(near / scale), px(far / scale))
    };
    let (left, right) = axis(shape.left(), shape.right());
    let (top, bottom) = axis(shape.top(), shape.bottom());
    Bounds::from_corners(point(left, top), point(right, bottom))
}

/// Whether every edge is on a device pixel.
pub(super) fn on_pixels(shape: Rect, scale: f32) -> bool {
    [shape.left(), shape.right(), shape.top(), shape.bottom()]
        .into_iter()
        .all(|edge| whole(f32::from(edge) * scale))
}

/// The note for a shadow Chrome draws in a way the rules above do not give. Boxes
/// themselves start and end on whole pixels.
pub(super) fn uneven(shadow: &gpui::BoxShadow) -> Option<RenderIssue> {
    let blur = f32::from(shadow.blur_radius);
    if shadow.inset || blur <= 0.0 {
        return None;
    }
    let spread = f32::from(shadow.spread_radius);
    let offsets = [shadow.offset.x, shadow.offset.y].map(f32::from);
    let between = !offsets
        .into_iter()
        .all(|offset| whole(offset - spread) && whole(offset + spread));
    let differs = blur < LEAST_BLUR && between || blur < EVEN_BLUR && !whole(2.0 * spread);
    differs.then(|| {
        let reason = "a small blur of a shadow between pixels is drawn even, and Chrome's is not";
        issue("boxShadow", "boxShadow", reason, true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(actual: (f32, f32), expected: (f32, f32)) {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(
            close(actual.0, expected.0) && close(actual.1, expected.1),
            "{actual:?} is not {expected:?}"
        );
    }

    #[test]
    fn edges_go_to_whole_pixels_and_move_in_for_an_odd_reach() {
        near(axis((0.0, 60.0), 5.0), (0.0, 60.0));
        near(axis((0.25, 60.25), 4.0), (0.0, 60.0));
        near(axis((0.5, 60.5), 4.0), (1.0, 61.0));
        // 15 pixels, of which the last two hold one.
        near(axis((0.25, 60.25), 5.0), (0.5, 59.5));
        near(axis((47.5, 112.5), 5.0), (48.5, 112.5));
        // 6.6 of 7 pixels.
        near(axis((0.25, 60.25), 2.2), (0.3, 59.3));
        // Rounding already made it longer.
        near(axis((-0.75, 60.75), 5.0), (-1.0, 61.0));
    }

    #[test]
    fn a_shadow_between_pixels_is_named_only_with_a_small_blur() {
        let named = |offset: f32, blur: f32, spread: f32| {
            uneven(&gpui::BoxShadow {
                color: gpui::black(),
                offset: point(px(offset), px(0.0)),
                blur_radius: px(blur),
                spread_radius: px(spread),
                inset: false,
            })
            .is_some()
        };
        assert!(named(5.0, 2.5, 1.25));
        assert!(named(0.5, 1.0, 0.0));
        assert!(!named(0.5, 5.0, 2.5));
        assert!(!named(0.0, 1.0, 3.0));
        assert!(!named(0.0, 8.0, 0.25));
        assert!(!named(0.5, 0.0, 0.25));
    }
}
