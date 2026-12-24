//! The device row a line of upright text sits on.
//!
//! A baseline exactly halfway between two device rows is drawn on the lower one: Chrome 161
//! draws a 20px Arial line under `scale(2.5)` (baseline 19 × 2.5 = 47.5) on the same rows as at
//! 47.75, 48 and 48.25 (measured, picture `transform--scale-half-row`). GPUI 0.3 rounds the
//! half toward zero, one row higher, so the painter places the baseline on its row before
//! handing the line over. A baseline on a whole row, as in every unscaled line, does not move.

use super::style_values::HAIR;
use dui_layout::PixelSnapping;

/// How far over a device row, in its height, a baseline still lies on it.
const NOISE: f64 = 0.01;

/// The baseline `y`, in points, moved onto the device row Chrome draws it on.
pub(crate) fn on_device_row(y: f32, device: f32) -> f32 {
    if device <= 0.0 || !y.is_finite() {
        return y;
    }
    row(f64::from(y) * f64::from(device)) as f32 / device
}

/// The baseline `y`, in points, of the text of a box with this `pixelSnapping`. With
/// `half-down` a baseline halfway between two rows lies a hair higher, whatever the noise of
/// sums: GPUI then draws it on the upper one, as AppKit does.
pub(super) fn snapped(y: f32, device: f32, snapping: PixelSnapping) -> f32 {
    match snapping {
        PixelSnapping::HalfDown => y - HAIR as f32,
        PixelSnapping::Auto
        | PixelSnapping::Round
        | PixelSnapping::RoundHalfDown
        | PixelSnapping::TextPoint
        | PixelSnapping::TextNearestPoint
        | PixelSnapping::TextPixel
        | PixelSnapping::None => on_device_row(y, device),
    }
}

/// The baseline `y`, in points, on the first device row that is not over it (`glyphPlacement:
/// row-under`), as an iPhone draws a line. What sums leave over a row does not count.
pub(super) fn under(y: f32, device: f32) -> f32 {
    if device <= 0.0 || !y.is_finite() {
        return y;
    }
    ((f64::from(y) * f64::from(device) - NOISE).ceil() / f64::from(device)) as f32
}

/// The device row of a baseline at `y` device pixels.
pub(super) fn row(y: f64) -> i32 {
    (y + 0.5).floor() as i32
}

#[cfg(test)]
mod tests {
    use super::{on_device_row, snapped, under};
    use dui_layout::PixelSnapping;

    #[test]
    fn a_half_row_goes_down_and_whole_rows_stay() {
        assert_eq!(on_device_row(47.5, 1.0), 48.0);
        assert_eq!(on_device_row(47.25, 1.0), 47.0);
        assert_eq!(on_device_row(47.75, 1.0), 48.0);
        assert_eq!(on_device_row(19.0, 1.0), 19.0);
        assert_eq!(on_device_row(19.25, 2.0), 19.5);
    }

    #[test]
    fn a_line_of_an_iphone_goes_down_to_the_next_row() {
        assert_eq!(under(24.19, 2.0), 24.5);
        assert_eq!(under(24.5, 2.0), 24.5);
        assert_eq!(under(24.501, 2.0), 24.5);
        assert_eq!(under(44.52, 2.0), 45.0);
    }

    #[test]
    fn a_half_row_goes_up_for_a_box_that_rounds_halves_down() {
        assert!(snapped(14.5, 1.0, PixelSnapping::HalfDown) < 14.5);
        assert_eq!(snapped(14.5, 1.0, PixelSnapping::Auto), 15.0);
    }
}
