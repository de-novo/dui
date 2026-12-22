//! Filter Effects 1 functions applied to one bounded CPU group raster.
//!
//! GPUI has no offscreen group, so only content the CPU raster draws itself can be a group:
//! a box's own background, fill layers and mask. Each function runs in list order on the
//! premultiplied sRGB pixels and clamps its result, as each filter primitive does.
use crate::color_filter::Step;
use crate::raster::{Pixel, Raster, over, premultiply};

/// How far the steps move paint beyond the box: left, top, right, bottom, in CSS pixels.
pub(crate) fn extent(steps: &[Step]) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    for step in steps {
        match *step {
            Step::Blur(deviation) => {
                for side in &mut out {
                    *side += 3.0 * deviation;
                }
            }
            Step::DropShadow {
                x, y, deviation, ..
            } => {
                let reach = 3.0 * deviation;
                // The shadow sits under the input, so it only ever adds reach.
                out[0] = out[0].max(reach - x);
                out[1] = out[1].max(reach - y);
                out[2] = out[2].max(reach + x);
                out[3] = out[3].max(reach + y);
            }
            Step::Color(_) | Step::Opacity(_) => {}
        }
    }
    out
}

fn straight([red, green, blue, alpha]: Pixel) -> [f32; 3] {
    if alpha <= 0.0 {
        [0.0; 3]
    } else {
        [red / alpha, green / alpha, blue / alpha]
    }
}

/// A separable Gaussian with clamped transparent edges.
fn blur(raster: &mut Raster, deviation: f32) {
    if deviation < 0.05 {
        return;
    }
    let radius = (3.0 * deviation).ceil() as i32;
    let mut kernel: Vec<f32> = (-radius..=radius)
        .map(|offset| (-(offset * offset) as f32 / (2.0 * deviation * deviation)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    for weight in &mut kernel {
        *weight /= total;
    }
    let (width, height) = (raster.width, raster.height);
    let pass = |source: &[Pixel], horizontal: bool| -> Vec<Pixel> {
        let mut out = vec![[0.0; 4]; source.len()];
        for row in 0..height {
            for column in 0..width {
                let mut sum = [0.0; 4];
                for (index, weight) in kernel.iter().enumerate() {
                    let offset = index as i32 - radius;
                    let (x, y) = if horizontal {
                        (column + offset, row)
                    } else {
                        (column, row + offset)
                    };
                    if x < 0 || y < 0 || x >= width || y >= height {
                        continue;
                    }
                    let pixel = source[(y * width + x) as usize];
                    for (sum, value) in sum.iter_mut().zip(pixel) {
                        *sum += weight * value;
                    }
                }
                out[(row * width + column) as usize] = sum;
            }
        }
        out
    };
    let across = pass(&raster.pixels, true);
    raster.pixels = pass(&across, false);
}

/// Applies `steps` in order. `scale` turns CSS pixels into device pixels; `current` is the
/// element's `color`, the default shadow colour.
pub(crate) fn apply(raster: &mut Raster, steps: &[Step], scale: f32, current: u32) {
    for step in steps {
        match *step {
            Step::Color(matrix) => {
                for pixel in &mut raster.pixels {
                    let alpha = pixel[3];
                    let [red, green, blue] = matrix.map(straight(*pixel));
                    *pixel = premultiply([red, green, blue, alpha].map(|v| v.clamp(0.0, 1.0)));
                }
            }
            Step::Opacity(amount) => {
                for pixel in &mut raster.pixels {
                    *pixel = pixel.map(|value| value * amount);
                }
            }
            Step::Blur(deviation) => blur(raster, deviation * scale),
            Step::DropShadow {
                x,
                y,
                deviation,
                color,
            } => {
                let tint = crate::raster::color_pixel(color.unwrap_or(current));
                let mut shadow = raster.empty_like();
                let (dx, dy) = ((x * scale).round() as i32, (y * scale).round() as i32);
                for row in 0..raster.height {
                    for column in 0..raster.width {
                        let (from_x, from_y) = (column - dx, row - dy);
                        if from_x < 0
                            || from_y < 0
                            || from_x >= raster.width
                            || from_y >= raster.height
                        {
                            continue;
                        }
                        let alpha = raster.pixels[(from_y * raster.width + from_x) as usize][3];
                        shadow.pixels[(row * raster.width + column) as usize] =
                            tint.map(|value| value * alpha);
                    }
                }
                blur(&mut shadow, deviation * scale);
                for (under, input) in shadow.pixels.iter_mut().zip(&raster.pixels) {
                    over(under, *input);
                }
                raster.pixels = shadow.pixels;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, px, size};

    fn square(width: f32) -> Raster {
        let mut raster = Raster::new(
            Bounds {
                origin: point(px(0.0), px(0.0)),
                size: size(px(width), px(width)),
            },
            1.0,
        )
        .expect("raster");
        let centre = (raster.width / 2 * raster.width + raster.width / 2) as usize;
        raster.pixels[centre] = [1.0, 0.0, 0.0, 1.0];
        raster
    }

    #[test]
    fn blur_spreads_paint_and_keeps_its_total() {
        let mut raster = square(21.0);
        apply(&mut raster, &[Step::Blur(2.0)], 1.0, 0x000000ff);
        let total: f32 = raster.pixels.iter().map(|pixel| pixel[3]).sum();
        assert!((total - 1.0).abs() < 1.0e-4, "{total}");
        let centre = raster.pixels[(10 * 21 + 10) as usize];
        assert!(centre[3] < 0.1 && centre[0] == centre[3]);
    }

    #[test]
    fn drop_shadow_sits_under_the_input_at_its_offset() {
        let mut raster = square(21.0);
        apply(
            &mut raster,
            &[Step::DropShadow {
                x: 3.0,
                y: -2.0,
                deviation: 0.0,
                color: Some(0x0000ff80),
            }],
            1.0,
            0x000000ff,
        );
        assert_eq!(raster.pixels[(10 * 21 + 10) as usize], [1.0, 0.0, 0.0, 1.0]);
        let shadow = raster.pixels[(8 * 21 + 13) as usize];
        assert!((shadow[2] - 128.0 / 255.0).abs() < 1.0e-6 && shadow[0] == 0.0);
        assert_eq!(
            extent(&[Step::DropShadow {
                x: 3.0,
                y: -2.0,
                deviation: 1.0,
                color: None
            }]),
            [0.0, 5.0, 6.0, 1.0]
        );
    }

    #[test]
    fn colour_steps_clamp_between_functions() {
        let mut raster = square(3.0);
        let brighter = crate::color_filter::Matrix([
            [2.0, 0.0, 0.0, 0.0],
            [0.0, 2.0, 0.0, 0.0],
            [0.0, 0.0, 2.0, 0.0],
        ]);
        let half = crate::color_filter::Matrix([
            [0.5, 0.0, 0.0, 0.0],
            [0.0, 0.5, 0.0, 0.0],
            [0.0, 0.0, 0.5, 0.0],
        ]);
        apply(
            &mut raster,
            &[Step::Color(brighter), Step::Color(half), Step::Opacity(0.5)],
            1.0,
            0,
        );
        // Red clamps to 1 after doubling, so halving gives 0.5, not 1.
        assert_eq!(raster.pixels[4], [0.25, 0.0, 0.0, 0.5]);
    }
}
