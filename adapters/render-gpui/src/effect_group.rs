//! Filter Effects 1 functions applied to one bounded CPU group raster.
//!
//! GPUI has no offscreen group, so only content the CPU raster draws itself can be a group:
//! a box's own background, fill layers and mask. Each function runs in list order on the
//! premultiplied sRGB pixels and clamps its result, as each filter primitive does.
use crate::color_filter::Step;
use crate::raster::{Pixel, Raster, over, premultiply};
use gpui::{Bounds, Pixels};

mod near_blur;
pub(crate) use near_blur::blur_near;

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
                // The shadow is cast from everything drawn so far, so its reach adds to
                // the reach before it; the input stays, so no side shrinks.
                out[0] += (reach - x).max(0.0);
                out[1] += (reach - y).max(0.0);
                out[2] += (reach + x).max(0.0);
                out[3] += (reach + y).max(0.0);
            }
            Step::EdgeExtend(sides) => {
                for (out, side) in out.iter_mut().zip(sides) {
                    *out += side;
                }
            }
            Step::Color(_)
            | Step::Opacity(_)
            | Step::AlphaThreshold { .. }
            | Step::BlurInside(_)
            | Step::EdgeStretch(_)
            | Step::Tinted(_)
            | Step::Toned(_) => {}
        }
    }
    out
}

pub(crate) fn straight([red, green, blue, alpha]: Pixel) -> [f32; 3] {
    if alpha <= 0.0 {
        [0.0; 3]
    } else {
        [red / alpha, green / alpha, blue / alpha]
    }
}

/// One box blur of `size` samples along rows or columns, transparent outside. `shift`
/// moves an even box half a sample left (-1) or right (+1) of the output pixel.
fn box_pass(raster: &mut Raster, size: i32, shift: i32, horizontal: bool) {
    let (width, height) = (raster.width, raster.height);
    let (lines, length) = if horizontal {
        (height, width)
    } else {
        (width, height)
    };
    // Samples `start..start + size` around each output pixel.
    let start = -(size / 2) + if size % 2 == 0 && shift > 0 { 1 } else { 0 };
    let weight = 1.0 / size as f32;
    let index = |line: i32, at: i32| {
        if horizontal {
            (line * width + at) as usize
        } else {
            (at * width + line) as usize
        }
    };
    let mut line_out = vec![[0.0f32; 4]; length as usize];
    for line in 0..lines {
        let mut sum = [0.0f32; 4];
        for at in start..start + size {
            if (0..length).contains(&at) {
                for (sum, value) in sum.iter_mut().zip(raster.pixels[index(line, at)]) {
                    *sum += value;
                }
            }
        }
        for at in 0..length {
            line_out[at as usize] = sum.map(|value| value * weight);
            let (leave, enter) = (at + start, at + start + size);
            if (0..length).contains(&leave) {
                for (sum, value) in sum.iter_mut().zip(raster.pixels[index(line, leave)]) {
                    *sum -= value;
                }
            }
            if (0..length).contains(&enter) {
                for (sum, value) in sum.iter_mut().zip(raster.pixels[index(line, enter)]) {
                    *sum += value;
                }
            }
        }
        for (at, value) in line_out.iter().enumerate() {
            raster.pixels[index(line, at as i32)] = *value;
        }
    }
}

/// A Gaussian with transparent edges. From a deviation of 2 on, the three box blurs that
/// Filter Effects 1 §feGaussianBlur allows keep the cost per pixel constant.
pub(crate) fn blur(raster: &mut Raster, [across, down]: [f32; 2]) {
    blur_along(raster, across, true);
    blur_along(raster, down, false);
}

/// A Gaussian over an opaque picture that divides by the part of it that lies in the picture.
fn blur_inside(raster: &mut Raster, deviation: f32) {
    // The box blurs of a Gaussian need the room around the picture between one and the next.
    let room = (3.0 * deviation).ceil() as i32;
    let (width, height) = (raster.width as usize, raster.height as usize);
    let mut around = Raster {
        left: raster.left - room,
        top: raster.top - room,
        width: raster.width + 2 * room,
        height: raster.height + 2 * room,
        scale: raster.scale,
        place: raster.place,
        pixels: Vec::new(),
    };
    let (room, wide) = (room as usize, around.width as usize);
    around.pixels = vec![Pixel::default(); wide * around.height as usize];
    let inner = |row: usize| (row + room) * wide + room;
    for row in 0..height {
        let own = &raster.pixels[row * width..][..width];
        around.pixels[inner(row)..][..width].copy_from_slice(own);
    }
    blur(&mut around, [deviation; 2]);
    for (at, pixel) in raster.pixels.iter_mut().enumerate() {
        let [red, green, blue] = straight(around.pixels[inner(at / width) + at % width]);
        *pixel = [red, green, blue, 1.0];
    }
}

fn blur_along(raster: &mut Raster, deviation: f32, horizontal: bool) {
    if deviation < 0.05 {
        return;
    }
    if deviation >= 2.0 {
        let d = (deviation * 3.0 * (2.0 * std::f32::consts::PI).sqrt() / 4.0 + 0.5).floor() as i32;
        if d % 2 == 1 {
            for _ in 0..3 {
                box_pass(raster, d, 0, horizontal);
            }
        } else {
            box_pass(raster, d, -1, horizontal);
            box_pass(raster, d, 1, horizontal);
            box_pass(raster, d + 1, 0, horizontal);
        }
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
    let mut out = vec![[0.0; 4]; raster.pixels.len()];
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
                let pixel = raster.pixels[(y * width + x) as usize];
                for (sum, value) in sum.iter_mut().zip(pixel) {
                    *sum += weight * value;
                }
            }
            out[(row * width + column) as usize] = sum;
        }
    }
    raster.pixels = out;
}

/// Applies `steps` in order. `scale` turns CSS pixels into device pixels; `current` is the
/// element's `color`, the default shadow colour, and `frame` its border box on the raster.
pub(crate) fn apply(
    raster: &mut Raster,
    steps: &[Step],
    scale: f32,
    current: u32,
    frame: Bounds<Pixels>,
) {
    for step in steps {
        match *step {
            Step::Color(matrix) => {
                for pixel in &mut raster.pixels {
                    let alpha = pixel[3];
                    let [red, green, blue] = matrix.map(straight(*pixel));
                    *pixel = premultiply([red, green, blue, alpha].map(|v| v.clamp(0.0, 1.0)));
                }
            }
            Step::Tinted(tinted) => {
                for pixel in &mut raster.pixels {
                    let ([red, green, blue], alpha) = tinted.over(straight(*pixel), pixel[3]);
                    *pixel = premultiply([red, green, blue, alpha].map(|v| v.clamp(0.0, 1.0)));
                }
            }
            Step::Toned(toned) => {
                for pixel in &mut raster.pixels {
                    let [red, green, blue] = toned.over(straight(*pixel), pixel[3]);
                    *pixel = [red, green, blue, 1.0].map(|v| v.clamp(0.0, 1.0));
                }
            }
            Step::Opacity(amount) => {
                for pixel in &mut raster.pixels {
                    *pixel = pixel.map(|value| value * amount);
                }
            }
            Step::AlphaThreshold { least, most, color } => {
                // The drawing filter of the same name, for the whole box.
                let ink = crate::raster::color_pixel(color);
                for pixel in &mut raster.pixels {
                    let inside = (least..=most).contains(&pixel[3].min(1.0));
                    *pixel = if inside { ink } else { Pixel::default() };
                }
            }
            Step::Blur(deviation) => blur(raster, [deviation * scale; 2]),
            Step::BlurInside(deviation) => blur_inside(raster, deviation * scale),
            Step::EdgeStretch(amounts) => crate::edge_stretch::apply(raster, frame, amounts),
            Step::EdgeExtend(sides) => {
                crate::edge_extend::apply(raster, frame, sides.map(|side| side * scale));
            }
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
                blur(&mut shadow, [deviation * scale; 2]);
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
    use gpui::{point, px, size};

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
    fn shadow_reach_adds_to_the_reach_before_it() {
        let shadow = |x, y, deviation| Step::DropShadow {
            x,
            y,
            deviation,
            color: None,
        };
        assert_eq!(
            extent(&[shadow(10.0, 10.0, 0.0), shadow(10.0, 10.0, 0.0)]),
            [0.0, 0.0, 20.0, 20.0]
        );
        assert_eq!(
            extent(&[Step::Blur(10.0), shadow(40.0, 0.0, 0.0)]),
            [30.0, 30.0, 70.0, 30.0]
        );
    }

    #[test]
    fn a_threshold_colors_what_is_about_as_opaque_as_it_says() {
        let mut raster = square(3.0);
        for (index, alpha) in [0.2f32, 0.5, 0.8, 1.0].into_iter().enumerate() {
            raster.pixels[index] = [alpha; 4];
        }
        let value = serde_json::json!({"operations":[
            {"kind":"alphaThreshold","min":0.5,"max":0.9,"color":"#0000ff"}]});
        let steps = crate::color_filter::steps(&value, |_| None).expect("steps");
        apply(&mut raster, &steps, 1.0, 0x000000ff, Bounds::default());
        let blue = [0.0, 0.0, 1.0, 1.0];
        assert_eq!(raster.pixels[..4], [[0.0; 4], blue, blue, [0.0; 4]]);
    }

    #[test]
    fn large_blurs_use_box_passes_and_keep_their_total() {
        let mut raster = square(81.0);
        apply(
            &mut raster,
            &[Step::Blur(6.0)],
            1.0,
            0x000000ff,
            Bounds::default(),
        );
        let total: f32 = raster.pixels.iter().map(|pixel| pixel[3]).sum();
        assert!((total - 1.0).abs() < 1.0e-3, "{total}");
        // Symmetric around the centre and close to a Gaussian of deviation 6.
        let at = |dx: i32| raster.pixels[(40 * 81 + 40 + dx) as usize][3];
        assert!((at(-5) - at(5)).abs() < 1.0e-6);
        let gauss = |x: f32| (-(x * x) / 72.0).exp() / (72.0 * std::f32::consts::PI);
        assert!(
            (at(0) - gauss(0.0)).abs() / gauss(0.0) < 0.1,
            "{} {}",
            at(0),
            gauss(0.0)
        );
    }

    #[test]
    fn a_blur_inside_counts_no_pixel_beside_the_picture() {
        let mut raster = square(9.0);
        let half = |at: usize| if at % 9 < 4 { 1.0 } else { 0.0 };
        for (at, pixel) in raster.pixels.iter_mut().enumerate() {
            *pixel = [half(at), 0.5, 0.0, 1.0];
        }
        blur_inside(&mut raster, 1.5);
        let row = &raster.pixels[36..45];
        // The weights of 0 to 3 pixels away, and of all that are in the row.
        let weight = |from: i32| {
            let part = |at: i32| (-(at - from).pow(2) as f32 / 4.5).exp();
            (0..4).map(part).sum::<f32>() / (0..9).map(part).sum::<f32>()
        };
        for at in [0, 1, 4, 8] {
            let [red, green, _, alpha] = row[at];
            assert!((red - weight(at as i32)).abs() < 1e-3, "{at}: {red}");
            assert_eq!(((green * 1e4).round(), alpha), (5000.0, 1.0));
        }
    }

    #[test]
    fn blur_spreads_paint_and_keeps_its_total() {
        let mut raster = square(21.0);
        apply(
            &mut raster,
            &[Step::Blur(2.0)],
            1.0,
            0x000000ff,
            Bounds::default(),
        );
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
            Bounds::default(),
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
            Bounds::default(),
        );
        // Red clamps to 1 after doubling, so halving gives 0.5, not 1.
        assert_eq!(raster.pixels[4], [0.25, 0.0, 0.0, 0.5]);
    }
}
