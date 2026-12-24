//! How Core Graphics makes a picture smaller at its default and its high quality, measured on
//! macOS 26.5 with pictures of one lit column (`scripts/platforms/picture-shrink-proof.swift`).
//!
//! Each direction that shrinks is resampled on its own to whole pixels, the drawn length
//! rounded up. The first and the last pixels of the two pictures lie on each other, and a
//! pixel is the sum of those around its place by the kernel of Lanczos with two lobes, as
//! wide as the step between places. The pixel nearest to the place counts as if it lay on it.
//! Past the edges the outermost pixels go on. The lines are made shorter first, then the
//! columns. What still does not fit is mixed as in a picture that grows.
//!
//! A place in the middle between two pixels has two nearest ones, and which of them counts
//! hangs on the last bit of the sums. The order of the sums here picks what Core Graphics
//! draws in all of 80 such cases, so it is not to be simplified.

use super::picture::Picture;
use crate::raster::Pixel;
use std::f64::consts::PI;

const LOBES: f64 = 2.0;

/// What a pixel counts for one that lies `x` steps away.
fn lanczos(x: f64) -> f64 {
    if x.abs() >= LOBES {
        return 0.0;
    }
    let sinc = |x: f64| (PI * x).sin() / (PI * x);
    sinc(x) * sinc(x / LOBES)
}

/// The places of the pixels of the smaller length in the larger one, and how many pixels of
/// the smaller length one of the larger takes.
fn places(from: i32, to: i32) -> (Vec<f64>, f64) {
    let share = f64::from((to - 1).max(1)) / f64::from(from - 1);
    let step = 1.0 / share;
    let mut places = vec![0.0];
    let mut place = 0.0;
    for _ in 1..to {
        place += step;
        places.push(place);
    }
    (places, share)
}

/// The first of the pixels that the pixel at `place` is made of, which may lie before the
/// picture, and what each counts.
fn shares(place: f64, share: f64) -> (i32, Vec<f32>) {
    let first = (place - LOBES / share).ceil();
    let mut away = (first - place) * share;
    let mut weights = Vec::new();
    while away < LOBES {
        weights.push(if away.abs() < 0.5 * share {
            1.0
        } else {
            lanczos(away)
        });
        away += share;
    }
    let sum: f64 = weights.iter().sum();
    let shares = weights.iter().map(|weight| (weight / sum) as f32);
    (first as i32, shares.collect())
}

/// `count` lines of `from` pixels made `to` pixels long. `index` says where the pixel of a line
/// lies in `pixels`; the result has one line after the other.
fn lines(
    pixels: &[Pixel],
    (from, to, count): (i32, i32, i32),
    index: impl Fn(i32, i32) -> i32,
) -> Vec<Pixel> {
    let (places, share) = places(from, to);
    let shares: Vec<_> = places
        .into_iter()
        .map(|place| shares(place, share))
        .collect();
    let mut made = Vec::with_capacity((to * count) as usize);
    for line in 0..count {
        for (first, weights) in &shares {
            let mut sum = [0.0; 4];
            for (at, weight) in (*first..).zip(weights) {
                let pixel = pixels[index(line, at.clamp(0, from - 1)) as usize];
                for (sum, value) in sum.iter_mut().zip(pixel) {
                    *sum += value * weight;
                }
            }
            // The kernel overshoots at edges, and each direction is kept in range on its own.
            made.push(sum.map(|value| value.clamp(0.0, 1.0)));
        }
    }
    made
}

/// The whole pixels that a drawn length takes.
fn whole(length: f64) -> i32 {
    (length - 1.0 / 1024.0).ceil().max(1.0) as i32
}

/// The copy to read when the picture is drawn `across` by `down` device pixels large.
pub(super) fn to_size(picture: Picture, (across, down): (f64, f64)) -> Picture {
    let (width, height) = (
        whole(across).min(picture.width),
        whole(down).min(picture.height),
    );
    if (width, height) == (picture.width, picture.height) {
        return picture;
    }
    let mut pixels = picture.pixels;
    if width < picture.width {
        let wide = picture.width;
        pixels = lines(&pixels, (wide, width, picture.height), |row, column| {
            row * wide + column
        });
    }
    if height < picture.height {
        // The lines made here are columns, so they are turned back.
        let columns = lines(&pixels, (picture.height, height, width), |column, row| {
            row * width + column
        });
        pixels = (0..height)
            .flat_map(|row| (0..width).map(move |column| (row, column)))
            .map(|(row, column)| columns[(column * height + row) as usize])
            .collect();
    }
    for pixel in &mut pixels {
        // A color stronger than its alpha raises it.
        pixel[3] = pixel.iter().copied().fold(0.0, f32::max);
    }
    Picture {
        width,
        height,
        pixels,
        natural: picture.natural,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pixel_is_made_of_those_that_core_graphics_takes() {
        // Of 60 pixels drawn 30 wide, the ones that make up pixel 15.
        let (places, share) = places(60, 30);
        let (first, shares) = shares(places[15], share);
        let own = [-0.01, -0.039, 0.111, 0.403, 0.462, 0.121, -0.038, -0.011];
        for (pixel, own) in (27..).zip(own) {
            assert!((shares[(pixel - first) as usize] - own).abs() < 6e-4);
        }
        assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn between_two_pixels_the_sums_choose_the_nearest() {
        // The pixels beside the middle of 44, and which of them Core Graphics lets count whole.
        for (to, own) in [(29, -1), (31, 1), (33, 0), (35, 1), (37, -1), (39, 1)] {
            let (places, share) = places(44, to);
            let (first, shares) = shares(places[to as usize / 2], share);
            let at = |pixel: i32| shares[(pixel - first) as usize];
            let found = at(22).partial_cmp(&at(21)).expect("numbers") as i32;
            let close = (at(22) - at(21)).abs() < 1e-6;
            assert_eq!(
                if close { 0 } else { found },
                own,
                "44 pixels drawn {to} wide"
            );
        }
    }

    #[test]
    fn only_a_direction_that_shrinks_is_resampled() {
        let picture = Picture {
            width: 4,
            height: 1,
            pixels: vec![[1.0; 4]; 4],
            natural: (4.0, 1.0),
        };
        let small = to_size(picture, (2.5, 9.0));
        assert_eq!(
            (small.width, small.height, small.natural),
            (3, 1, (4.0, 1.0))
        );
        assert!(
            small
                .pixels
                .iter()
                .all(|pixel| (pixel[0] - 1.0).abs() < 1e-6)
        );
    }
}
