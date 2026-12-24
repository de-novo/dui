//! The part of an outer shadow under the antialiased corner pixels of a box.
//!
//! Chrome keeps a shadow whole under the edge pixels of a box with an opaque background
//! color, so nothing behind both shows between them. Below any other box it cuts the shadow
//! by the antialiased outline, because a whole one would show through the edge.

use super::{Blurred, Caster, Masked, corners, inside, rounded, shadow_edges};
use crate::shared::style_values::Rect;
use gpui::{Bounds, ContentMask, Window, point, px, size};

/// Whether the corners of the box have edge pixels to share. The straight sides have none
/// when they lie on device pixels.
pub(super) fn apply(caster: &Caster, scale: f32) -> bool {
    rounded(caster.radii) && shadow_edges::on_pixels(caster.rect, scale)
}

/// The rectangle of each round corner of `cut`, on whole device pixels.
fn patches(cut: &Blurred, scale: f32) -> impl Iterator<Item = Rect> {
    let area = cut.area;
    let whole = move |length: f32| px((length * scale).ceil() / scale);
    corners(cut.radii)
        .into_iter()
        .enumerate()
        .filter(|(_, radius)| radius.horizontal > 0.0 && radius.vertical > 0.0)
        .map(move |(index, radius)| {
            let (width, height) = (whole(radius.horizontal), whole(radius.vertical));
            let left = matches!(index, 0 | 3);
            let top = index < 2;
            let x = if left {
                area.left()
            } else {
                area.right() - width
            };
            let y = if top {
                area.top()
            } else {
                area.bottom() - height
            };
            Bounds::new(point(x, y), size(width, height))
        })
}

/// Paint the shadow in the corner pixels the box covers partly, by the share it leaves.
pub(super) fn paint(window: &mut Window, shadow: &Masked) {
    let scale = window.scale_factor();
    let origin = shadow.cut.area.origin;
    // Measured from the box, so a box that moves keeps its images.
    let local = Masked {
        shape: Blurred {
            area: shadow.shape.area - origin,
            ..shadow.shape
        },
        cut: Blurred {
            area: shadow.cut.area - origin,
            ..shadow.cut
        },
        ..*shadow
    };
    for (index, patch) in patches(&local.cut, scale).enumerate() {
        let key = format!("shadow-corner {index} {:?}", local.key(scale));
        let bounds = (patch + origin).intersect(&window.content_mask().bounds);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            inside(window, shadow.cut.area, shadow.cut.radii, |window| {
                let draw = || local.raster(patch, scale, true);
                crate::color_filter::settled(|| {
                    crate::raster::paint_cached(key.clone(), origin, window, draw)
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::radii::{EllipticalRadii, EllipticalRadius};

    #[test]
    fn a_patch_covers_each_round_corner_on_whole_pixels() {
        let round = |radius: f32| EllipticalRadius {
            horizontal: radius,
            vertical: radius,
            ..EllipticalRadius::default()
        };
        let cut = Blurred {
            area: Bounds::new(point(px(10.0), px(20.0)), size(px(40.0), px(30.0))),
            radii: EllipticalRadii {
                top_left: round(3.2),
                bottom_right: round(8.0),
                ..EllipticalRadii::default()
            },
            deviation: 0.0,
        };
        let patches: Vec<Rect> = patches(&cut, 2.0).collect();
        assert_eq!(
            patches,
            [
                Bounds::new(point(px(10.0), px(20.0)), size(px(3.5), px(3.5))),
                Bounds::new(point(px(42.0), px(42.0)), size(px(8.0), px(8.0))),
            ]
        );
    }
}
