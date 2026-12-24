//! Layers of a drawing under a 3x3 matrix. The layer is drawn flat, over the part of its
//! plane that the matrix brings into the drawing, with as many pixels as the matrix
//! stretches it to, and read back at sixteen points of each pixel of the drawing. Edges
//! come out as if the shapes were drawn through the matrix, to within a sixteenth.

use crate::{
    raster::Raster,
    warp_raster::{bounds_of, corners, seen, stretch},
};
use dui_layout::transform::{Homography, map_point};

/// The most a layer is drawn above the density of the drawing.
const MOST: f64 = 8.0;
/// How far the plane of a layer reaches, in sizes of the drawing on each side of it: what a
/// projection brings into view from farther away is smaller than a pixel in practice.
const PLANE: f64 = 16.0;

fn rows(m: &[f64; 9]) -> Homography {
    [[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]]
}

/// The part `x y width height` of the layer's plane that shows in a drawing of `size`, and
/// the pixels per unit to draw it with. A layer that does not show keeps one pixel.
pub(super) fn source_area(
    matrix: &[f64; 9],
    (width, height): (f64, f64),
    density: f64,
) -> Option<([f64; 4], f64)> {
    let plane = (
        -PLANE * width,
        -PLANE * height,
        (2.0 * PLANE + 1.0) * width,
        (2.0 * PLANE + 1.0) * height,
    );
    let matrix = rows(matrix);
    let screen = (0.0, 0.0, width, height);
    let shown = seen(&matrix, &corners(plane), screen);
    let Some((left, top, right, bottom)) = bounds_of(&shown) else {
        return Some(([0.0, 0.0, 1.0 / density, 1.0 / density], density));
    };
    // The affine case is not cut to the drawing: its plane is mapped back instead.
    let area = [left, top, right - left, bottom - top];
    let area = match dui_layout::transform::affine(&matrix) {
        Some(_) => back(&matrix, screen).unwrap_or(area),
        None => area,
    };
    let rect = (area[0], area[1], area[2], area[3]);
    let grows = stretch(&matrix, rect, screen).clamp(1.0, MOST);
    // As sharp as the matrix needs, as far as the pixels of a raster allow.
    let mut density = density * grows;
    let most = (crate::raster::MAX_PIXELS as f64 * 0.9 / (area[2] * area[3])).sqrt();
    density = density.min(most).min(4000.0 / area[2].max(area[3]));
    (density > 0.0).then_some((area, density))
}

/// The bounds of the rectangle that an affine matrix brings onto `screen`.
fn back(matrix: &Homography, screen: (f64, f64, f64, f64)) -> Option<[f64; 4]> {
    let inverse = crate::warp_raster::invert(matrix)?;
    let points: Vec<_> = corners(screen)
        .into_iter()
        .filter_map(|(x, y)| map_point(&inverse, x, y))
        .collect();
    let (left, top, right, bottom) = bounds_of(&points)?;
    Some([left, top, right - left, bottom - top])
}

/// `layer`, with its pixels per unit, seen through the matrix on the pixels of `onto`.
pub(super) fn projected(
    (layer, from): (&Raster, f64),
    matrix: &[f64; 9],
    (mut onto, to): (Raster, f64),
) -> Option<Raster> {
    const STEPS: i32 = 4;
    let inverse = crate::warp_raster::invert(&rows(matrix))?;
    let forward = rows(matrix);
    let share = 1.0 / (STEPS * STEPS) as f32;
    for index in 0..onto.pixels.len() {
        let column = f64::from(onto.left + index as i32 % onto.width);
        let row = f64::from(onto.top + index as i32 / onto.width);
        let mut sum = [0.0f32; 4];
        for step in 0..STEPS * STEPS {
            let inside = |step: i32| (f64::from(step) + 0.5) / f64::from(STEPS);
            let (x, y) = (
                (column + inside(step % STEPS)) / to,
                (row + inside(step / STEPS)) / to,
            );
            let Some((u, v)) = map_point(&inverse, x, y) else {
                continue;
            };
            // A point behind the viewer maps back to the screen but is not seen there.
            if forward[2][0] * u + forward[2][1] * v + forward[2][2] <= 0.0 {
                continue;
            }
            let at = (
                (u * from).floor() - f64::from(layer.left),
                (v * from).floor() - f64::from(layer.top),
            );
            let (width, height) = (f64::from(layer.width), f64::from(layer.height));
            if at.0 < 0.0 || at.1 < 0.0 || at.0 >= width || at.1 >= height {
                continue;
            }
            let pixel = layer.pixels[at.1 as usize * layer.width as usize + at.0 as usize];
            for (sum, value) in sum.iter_mut().zip(pixel) {
                *sum += value * share;
            }
        }
        onto.pixels[index] = sum;
    }
    Some(onto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, px, size};

    fn raster([x, y, width, height]: [f64; 4], density: f64) -> Raster {
        let bounds = Bounds::new(
            point(px(x as f32), px(y as f32)),
            size(px(width as f32), px(height as f32)),
        );
        Raster::new(bounds, density as f32).expect("raster")
    }

    #[test]
    fn a_projected_square_narrows_with_distance() {
        // x and y shrink by 1 + y / 100, so the row at y = 100 is half as wide.
        let matrix = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.01, 1.0];
        let (area, density) = source_area(&matrix, (100.0, 60.0), 1.0).expect("area");
        assert!(density >= 1.0 && area[3] > 60.0, "{area:?}");
        let mut layer = raster(area, density);
        let (left, top, width) = (layer.left, layer.top, layer.width);
        for (index, pixel) in layer.pixels.iter_mut().enumerate() {
            let x = (f64::from(left + index as i32 % width) + 0.5) / density;
            let y = (f64::from(top + index as i32 / width) + 0.5) / density;
            if (0.0..100.0).contains(&x) && (0.0..100.0).contains(&y) {
                *pixel = [1.0; 4];
            }
        }
        let onto = raster([0.0, 0.0, 100.0, 60.0], 1.0);
        let out = projected((&layer, density), &matrix, (onto, 1.0)).expect("projected");
        let covered = |row: usize| -> f32 {
            out.pixels[row * 100..][..100]
                .iter()
                .map(|pixel| pixel[3])
                .sum()
        };
        // The point (100, y) lands at (100, y) / (1 + y / 100).
        assert!((covered(0) - 99.5).abs() < 1.0, "{}", covered(0));
        assert!((covered(33) - 66.5).abs() < 1.0, "{}", covered(33));
        assert_eq!(covered(52), 0.0);
    }
}
