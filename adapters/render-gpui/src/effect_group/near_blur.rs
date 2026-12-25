//! The blur of a shadow for the part of it that is drawn.
//!
//! A corner of a few pixels under a wide shadow needs the shadow far around it, but only its own
//! pixels of the result. The rows of a shadow are mostly alike as well: those that equal the row
//! above are blurred once. The result has the very values of [`super::blur`].

use super::blur_along;
use crate::raster::{Pixel, Raster};

/// Blurs `raster` with a deviation and keeps the pixels that `out` has too. Both rasters are on
/// the same device pixels.
pub(crate) fn blur_near(raster: &mut Raster, deviation: f32, out: &Raster) {
    let left = raster.left.max(out.left);
    let right = (raster.left + raster.width).min(out.left + out.width);
    let top = raster.top.max(out.top);
    let bottom = (raster.top + raster.height).min(out.top + out.height);
    let (width, height) = ((right - left).max(0), (bottom - top).max(0));
    let first = (left - raster.left) as usize;
    let columns = first..first + width as usize;
    let rows = (top - raster.top) as usize;
    if width > 0 && height > 0 {
        across(raster, deviation, columns);
        raster.left = left;
        raster.width = width;
        blur_along(raster, deviation, false);
        let wide = width as usize;
        raster.pixels.drain(..rows * wide);
        raster.pixels.truncate(height as usize * wide);
    } else {
        raster.left = left;
        raster.width = 0;
        raster.pixels.clear();
    }
    raster.top = top;
    raster.height = height;
}

/// Blurs the rows and keeps `columns` of them.
fn across(raster: &mut Raster, deviation: f32, columns: std::ops::Range<usize>) {
    let wide = raster.width as usize;
    let mut distinct: Vec<Pixel> = Vec::new();
    // The distinct row that each row equals.
    let mut like = Vec::with_capacity(raster.height as usize);
    let mut above: &[Pixel] = &[];
    for row in raster.pixels.chunks_exact(wide) {
        if row != above {
            distinct.extend_from_slice(row);
        }
        like.push(distinct.len() / wide - 1);
        above = row;
    }
    let mut rows = Raster {
        left: raster.left,
        top: raster.top,
        width: raster.width,
        height: (distinct.len() / wide) as i32,
        scale: raster.scale,
        place: raster.place,
        pixels: distinct,
    };
    blur_along(&mut rows, deviation, true);
    raster.pixels = like
        .iter()
        .flat_map(|row| &rows.pixels[row * wide..][columns.clone()])
        .copied()
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::EllipticalRadii;
    use gpui::{Bounds, point, px, size};

    fn area(x: f32, y: f32, width: f32, height: f32) -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    /// What `blur` leaves in `out` and what `blur_near` does are the same values.
    fn same(deviation: f32, out: Bounds<gpui::Pixels>) {
        let mut whole = Raster::new(area(0.0, 0.0, 60.0, 50.0), 2.0).expect("raster");
        let radii = EllipticalRadii::default();
        for (at, ink) in [
            (area(5.3, 4.0, 40.0, 30.0), [0.1, 0.2, 0.3, 0.7]),
            (area(20.0, 25.5, 35.0, 9.0), [0.0, 0.4, 0.0, 0.4]),
        ] {
            whole.for_each_in(at, radii, |pixel, _, share| {
                crate::raster::mix(pixel, ink, share);
            });
        }
        let mut near = Raster {
            pixels: whole.pixels.clone(),
            ..whole.empty_like()
        };
        let out = Raster::new(out, 2.0).expect("raster");
        super::super::blur(&mut whole, [deviation; 2]);
        blur_near(&mut near, deviation, &out);
        for row in out.top..out.top + out.height {
            for column in out.left..out.left + out.width {
                let pixel = |raster: &Raster| {
                    let (x, y) = (column - raster.left, row - raster.top);
                    let inside = (0..raster.width).contains(&x) && (0..raster.height).contains(&y);
                    inside.then(|| raster.pixels[(y * raster.width + x) as usize])
                };
                assert_eq!(
                    pixel(&near),
                    pixel(&whole),
                    "{deviation} at {column}, {row}"
                );
            }
        }
    }

    #[test]
    fn the_part_of_a_blur_has_the_values_of_the_whole() {
        for deviation in [0.0, 1.3, 6.0, 7.5, 20.0] {
            same(deviation, area(0.0, 0.0, 60.0, 50.0));
            same(deviation, area(40.0, 30.0, 7.0, 6.0));
            same(deviation, area(-5.0, 45.0, 20.0, 20.0));
        }
    }

    #[test]
    fn nothing_is_left_of_a_blur_apart_from_the_picture() {
        let mut raster = Raster::new(area(0.0, 0.0, 9.0, 9.0), 1.0).expect("raster");
        let out = Raster::new(area(20.0, 0.0, 5.0, 5.0), 1.0).expect("raster");
        blur_near(&mut raster, 3.0, &out);
        assert!(raster.pixels.is_empty());
    }
}
