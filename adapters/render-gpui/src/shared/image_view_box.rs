//! The view box of a cropped image (`imageCrop`, CSS Images 5 object-view-box), which
//! dui-layout gives as fractions of the image's natural size.

use super::{context::SharedPaintContext, images::Image, style_values::Rect};
use dui_layout::BoxArea;
use gpui::{Bounds, Pixels, point, px, size};
use std::{collections::BTreeMap, sync::Arc};

/// The visible texels of each cropped image, by the image and the texel rectangle.
pub(super) type Parts = BTreeMap<(usize, [u32; 4]), Option<Image>>;

/// The natural size of the part that is shown.
pub(super) fn natural((width, height): (f32, f32), view_box: Option<&BoxArea>) -> (f32, f32) {
    match view_box {
        Some(view) => (width * view.width as f32, height * view.height as f32),
        None => (width, height),
    }
}

/// Where the whole image goes when its view box is drawn at `shown`.
pub(super) fn whole(shown: Bounds<Pixels>, view_box: Option<&BoxArea>) -> Bounds<Pixels> {
    let Some(view) = view_box else {
        return shown;
    };
    let width = f32::from(shown.size.width) / view.width as f32;
    let height = f32::from(shown.size.height) / view.height as f32;
    Bounds {
        origin: point(
            shown.origin.x - px(width * view.x as f32),
            shown.origin.y - px(height * view.y as f32),
        ),
        size: size(px(width), px(height)),
    }
}

/// The texel rectangle `[left, top, right, bottom]` of an image of `columns` by `rows`
/// texels drawn at `whole` that falls in `visible`, to the nearest texel.
fn texels(columns: u32, rows: u32, whole: Rect, visible: Rect) -> Option<[u32; 4]> {
    let along = |at: Pixels, start: Pixels, length: Pixels, count: u32| {
        let fraction = f32::from(at - start) / f32::from(length);
        (fraction * count as f32).round().clamp(0.0, count as f32) as u32
    };
    let edges = [
        along(visible.left(), whole.left(), whole.size.width, columns),
        along(visible.top(), whole.top(), whole.size.height, rows),
        along(visible.right(), whole.left(), whole.size.width, columns),
        along(visible.bottom(), whole.top(), whole.size.height, rows),
    ];
    (edges[2] > edges[0] && edges[3] > edges[1]).then_some(edges)
}

impl SharedPaintContext {
    /// The texels of `image` drawn at `whole` that fall in `visible`, and where they go.
    /// Chrome 159 draws a cropped image from the part of it inside the content box, so its
    /// filtering never reaches the texels beyond that edge; drawing the whole image and
    /// clipping it would blend them in.
    pub(super) fn visible_part(
        &self,
        image: Image,
        whole: Rect,
        visible: Rect,
    ) -> Option<(Image, Rect)> {
        let frame = image.size(0);
        let (columns, rows) = (frame.width.0 as u32, frame.height.0 as u32);
        let edges = texels(columns, rows, whole, visible)?;
        if edges == [0, 0, columns, rows] {
            return Some((image, whole));
        }
        let [left, top, right, bottom] = edges;
        let place = Bounds {
            origin: point(
                whole.left() + whole.size.width * (left as f32 / columns as f32),
                whole.top() + whole.size.height * (top as f32 / rows as f32),
            ),
            size: size(
                whole.size.width * ((right - left) as f32 / columns as f32),
                whole.size.height * ((bottom - top) as f32 / rows as f32),
            ),
        };
        let key = (Arc::as_ptr(&image) as usize, edges);
        let mut images = self.images.borrow_mut();
        let part = images
            .parts
            .entry(key)
            .or_insert_with(|| {
                let bytes = image.as_bytes(0)?;
                let mut out = Vec::with_capacity(((right - left) * (bottom - top) * 4) as usize);
                for row in top..bottom {
                    let start = ((row * columns + left) * 4) as usize;
                    let end = ((row * columns + right) * 4) as usize;
                    out.extend_from_slice(bytes.get(start..end)?);
                }
                image::RgbaImage::from_raw(right - left, bottom - top, out).map(crate::render_image)
            })
            .clone()?;
        Some((part, place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_image_is_placed_around_the_shown_part() {
        // `xywh(5px 2px 10px 6px)` of a 20x10 image drawn at 40x24.
        let view = BoxArea {
            x: 0.25,
            y: 0.2,
            width: 0.5,
            height: 0.6,
        };
        assert_eq!(natural((20.0, 10.0), Some(&view)), (10.0, 6.0));
        let shown = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(40.0), px(24.0)),
        };
        let image = whole(shown, Some(&view));
        assert_eq!(image.origin, point(px(-20.0), px(-8.0)));
        assert_eq!(image.size, size(px(80.0), px(40.0)));
        // Only the view box falls in a content box of its size: texels 5..15 by 2..8.
        assert_eq!(texels(20, 10, image, shown), Some([5, 2, 15, 8]));
    }
}
