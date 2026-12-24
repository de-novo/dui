//! `shadowOutline`: the outline that casts a box's outer shadows in place of the border box
//! (Core Animation `CALayer.shadowPath`).
//!
//! Core Animation does not cut such a shadow out where the layer is: through a translucent
//! or an empty layer it shows whole (measured with `CARenderer` on macOS 26).

use super::{
    box_shadow::{self, Caster},
    box_shape::{contours, mitred},
    clip_path, outline_shadow,
    painter::SharedPainter,
    radii::EllipticalRadii,
    style_values::{Rect, Values},
};
use dui_layout::BoxNode;
use gpui::Window;

type Point = (f64, f64);

/// The contours of a path as one. The way from the first contour to each other one and back
/// has no width.
fn joined(contours: Vec<Vec<Point>>) -> Vec<Point> {
    let mut contours = contours.into_iter().filter(|contour| !contour.is_empty());
    let Some(mut whole) = contours.next() else {
        return Vec::new();
    };
    let start = whole[0];
    whole.push(start);
    for contour in contours {
        let first = contour[0];
        whole.extend(contour);
        whole.extend([first, start]);
    }
    whole
}

/// The outline of a box in the coordinates it is painted in.
fn outline(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    values: &Values,
    rect: Rect,
) -> Option<Vec<Point>> {
    let clips = clip_path::shapes(values, "shadowOutline")?;
    let area = clip_path::area_in(
        clips.first()?,
        rect,
        values,
        painter.env,
        painter.css_pixel(&node.id),
    )?;
    Some(joined(contours(&area)))
}

/// Paint the outer shadows of a box, below its background.
pub(super) fn paint(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    values: &Values,
    (rect, radii): (Rect, EllipticalRadii),
    shadows: &[gpui::BoxShadow],
    window: &mut Window,
) {
    let Some(outline) = outline(painter, node, values, rect) else {
        let caster = Caster::of(values, (rect, radii));
        box_shadow::paint_outer(window, &caster, shadows);
        return;
    };
    let cast = |shadow: &gpui::BoxShadow| {
        let spread = f64::from(f32::from(shadow.spread_radius));
        let grown = if spread == 0.0 {
            outline.clone()
        } else {
            mitred(&outline, spread)
        };
        let (dx, dy) = (
            f64::from(f32::from(shadow.offset.x)),
            f64::from(f32::from(shadow.offset.y)),
        );
        let moved = grown.into_iter().map(|(x, y)| (x + dx, y + dy));
        Some(moved.collect::<Vec<_>>())
    };
    // One point covers nothing, so nothing is cut out.
    let nothing = [(
        f64::from(f32::from(rect.left())),
        f64::from(f32::from(rect.top())),
    )];
    outline_shadow::paint_outer(window, &nothing, &cast, shadows);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::Raster;
    use gpui::{Bounds, point, px, size};

    #[test]
    fn a_path_casts_the_shadow_that_core_animation_draws() {
        // A path 24 wide and 16 high from 10,14; the middle row with a shadow radius of 3.
        let path = [(10.0, 14.0), (34.0, 14.0), (34.0, 30.0), (10.0, 30.0)];
        let area = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(46.0), px(46.0)),
        };
        let raster = Raster::new(area, 1.0).expect("raster");
        let cast = outline_shadow::coverage(&joined(vec![path.to_vec()]), 3.0, &raster);
        let row = &cast[22 * raster.width as usize..];
        let drawn = [
            (4, 9),
            (7, 53),
            (9, 109),
            (10, 143),
            (12, 200),
            (15, 245),
            (20, 253),
            (33, 143),
            (36, 53),
        ];
        for (column, alpha) in drawn {
            let ours = row[column] * 255.0;
            assert!(
                (ours - alpha as f32).abs() <= 4.0,
                "{column}: {ours} {alpha}"
            );
        }
    }

    #[test]
    fn a_second_contour_adds_its_own_area() {
        let square = |x: f64| vec![(x, 0.0), (x + 4.0, 0.0), (x + 4.0, 4.0), (x, 4.0)];
        let area = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(16.0), px(4.0)),
        };
        let raster = Raster::new(area, 1.0).expect("raster");
        let cast = outline_shadow::coverage(&joined(vec![square(0.0), square(8.0)]), 0.0, &raster);
        let covered: Vec<bool> = cast[..16].iter().map(|share| *share > 0.5).collect();
        let expected: Vec<bool> = (0..16).map(|x| x % 8 < 4).collect();
        assert_eq!(covered, expected);
    }
}
