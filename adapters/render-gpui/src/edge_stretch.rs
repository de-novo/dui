//! The stretch of a scroller that is pulled past its end (source model §6, `edgeStretch`): the
//! picture of the border box is drawn out from the edge that is held, most of all beside it.
use crate::raster::{Pixel, Raster};
use gpui::{Bounds, Pixels};

/// The share of the stretch that is the same everywhere; the rest falls off with the distance
/// from the held edge.
const EVEN: f64 = 0.3;

/// The place that shows at `at`, both as shares of the length of the box.
fn source(at: f64, amount: f64) -> f64 {
    let strength = amount.abs();
    let from_held = |at: f64| {
        let left = 1.0 - at;
        1.0 / (1.0 + strength) - left / (1.0 + strength * (EVEN + (1.0 - EVEN) * left))
    };
    if amount < 0.0 {
        1.0 - from_held(1.0 - at)
    } else {
        from_held(at)
    }
}

/// The two pixels that a pixel of the result is mixed from, and the share of the second.
type Mix = (i32, i32, f32);

/// What each of the `length` pixels from `first` shows, when the box lies from `start` to
/// `end`. A pixel outside the box shows nothing.
fn line(first: i32, length: i32, (start, end): (f64, f64), amount: f64) -> Vec<Option<Mix>> {
    let (low, high) = (start.floor() as i32 - first, end.ceil() as i32 - first - 1);
    let (low, high) = (low.max(0), high.min(length - 1));
    (0..length)
        .map(|at| {
            if at < low || at > high {
                return None;
            }
            if amount == 0.0 {
                return Some((at, at, 0.0));
            }
            let middle = f64::from(first + at) + 0.5;
            let share = ((middle - start) / (end - start)).clamp(0.0, 1.0);
            let from = start + source(share, amount) * (end - start) - 0.5 - f64::from(first);
            let before = from.floor();
            let within = |at: f64| (at as i32).clamp(low, high);
            Some((within(before), within(before + 1.0), (from - before) as f32))
        })
        .collect()
}

fn mixed(a: Pixel, b: Pixel, share: f32) -> Pixel {
    std::array::from_fn(|channel| a[channel] + (b[channel] - a[channel]) * share)
}

/// Stretches what `raster` holds of `frame` by `[x, y]`, each from -1 to 1.
pub(crate) fn apply(raster: &mut Raster, frame: Bounds<Pixels>, [x, y]: [f64; 2]) {
    let (left, top) = raster.device(f32::from(frame.left()), f32::from(frame.top()));
    let (right, bottom) = raster.device(f32::from(frame.right()), f32::from(frame.bottom()));
    let mut out = raster.empty_like();
    if right <= left || bottom <= top {
        raster.pixels = out.pixels;
        return;
    }
    let columns = line(raster.left, raster.width, (left, right), x);
    let rows = line(raster.top, raster.height, (top, bottom), y);
    let pixel = |row: i32, column: i32| raster.pixels[(row * raster.width + column) as usize];
    for (into, row) in out
        .pixels
        .chunks_exact_mut(raster.width as usize)
        .zip(&rows)
    {
        let Some((above, below, down)) = *row else {
            continue;
        };
        for (into, column) in into.iter_mut().zip(&columns) {
            if let Some((before, after, across)) = *column {
                let along = |row| mixed(pixel(row, before), pixel(row, after), across);
                *into = mixed(along(above), along(below), down);
            }
        }
    }
    raster.pixels = out.pixels;
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn ramp(width: i32, height: i32) -> Raster {
        let bounds = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(width as f32), px(height as f32)),
        };
        let mut raster = Raster::new(bounds, 1.0).expect("a raster");
        for (index, pixel) in raster.pixels.iter_mut().enumerate() {
            let row = index as i32 / width;
            *pixel = [(row as f32 + 0.5) / height as f32, 0.0, 0.0, 1.0];
        }
        raster
    }

    #[test]
    fn the_held_edge_stays_and_the_other_leaves_the_box() {
        for amount in [0.2, 0.7, 1.0] {
            assert!(source(0.0, amount).abs() < 1e-12);
            assert!((source(1.0, amount) - 1.0 / (1.0 + amount)).abs() < 1e-12);
            // The other sign is the mirror picture.
            assert!((source(0.8, -amount) - (1.0 - source(0.2, amount))).abs() < 1e-12);
            // Most of the stretch is beside the held edge.
            let slope = |at: f64| (source(at + 1e-6, amount) - source(at, amount)) / 1e-6;
            assert!(slope(0.0) < slope(0.5) && slope(0.5) < slope(0.999));
        }
    }

    /// Every 20th row of a box of 200 rows from black to red, as Flutter's stretch shader draws
    /// it (scripts/platforms/flutter-host/test/stretch_test.dart).
    #[test]
    fn rows_are_those_of_the_shader_of_flutter() {
        for (amount, rows) in [
            (0.5, [0, 12, 28, 43, 58, 73, 92, 109, 126, 147]),
            (-0.3, [58, 80, 104, 124, 145, 165, 186, 204, 221, 240]),
            (1.0, [0, 7, 17, 28, 37, 51, 63, 75, 91, 109]),
        ] {
            let mut raster = ramp(4, 200);
            let bounds = raster.bounds();
            apply(&mut raster, bounds, [0.0, amount]);
            for (index, expected) in rows.into_iter().enumerate() {
                let shown = raster.pixels[index * 20 * 4][0] * 255.0;
                let expected = expected as f32;
                // The gradient of Flutter itself is up to two levels off the straight one.
                assert!(
                    (shown - expected).abs() < 3.0,
                    "{amount}: {shown}, not {expected}"
                );
            }
        }
    }

    #[test]
    fn what_leaves_the_box_is_cut_off() {
        let mut raster = ramp(4, 100);
        let box_bounds = Bounds {
            origin: point(px(1.0), px(20.0)),
            size: size(px(2.0), px(60.0)),
        };
        apply(&mut raster, box_bounds, [0.0, 0.5]);
        let alpha = |row: usize, column: usize| raster.pixels[row * 4 + column][3];
        assert_eq!(
            [alpha(19, 1), alpha(20, 1), alpha(79, 2), alpha(80, 2)],
            [0.0, 1.0, 1.0, 0.0]
        );
        assert_eq!([alpha(50, 0), alpha(50, 3)], [0.0, 0.0]);
    }
}
