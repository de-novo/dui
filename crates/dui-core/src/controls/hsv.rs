//! A color as hue, saturation and brightness, the coordinates of the plane in which a color
//! chooser lets one pick it (Smith, "Color gamut transform pairs", SIGGRAPH 1978).

use super::value::channels;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hsv {
    /// A share of the turn that starts and ends at red. A gray has none, which counts as red.
    pub hue: f64,
    pub saturation: f64,
    pub brightness: f64,
}

impl Hsv {
    /// The coordinates of `#rrggbb` or `#rrggbbaa`, without its opacity.
    pub fn of(hex: &str) -> Self {
        let [red, green, blue, _] = channels(hex).map(|channel| channel / 255.0);
        let most = red.max(green).max(blue);
        let spread = most - red.min(green).min(blue);
        let sixth = if spread == 0.0 {
            0.0
        } else if most == red {
            ((green - blue) / spread).rem_euclid(6.0)
        } else if most == green {
            (blue - red) / spread + 2.0
        } else {
            (red - green) / spread + 4.0
        };
        Self {
            hue: sixth / 6.0,
            saturation: if most == 0.0 { 0.0 } else { spread / most },
            brightness: most,
        }
    }

    /// The fully saturated, brightest color of this hue, as `#rrggbb`.
    pub fn pure(self) -> String {
        let channel = |from: f64| {
            let at = (from + self.hue * 6.0).rem_euclid(6.0);
            ((1.0 - at.min(4.0 - at).clamp(0.0, 1.0)) * 255.0).round() as u8
        };
        format!(
            "#{:02x}{:02x}{:02x}",
            channel(5.0),
            channel(3.0),
            channel(1.0)
        )
    }

    /// How far from the left and from the top the color lies on a wheel with red at the right and
    /// green after it against the clock, as shares of the wheel. What is not whole is cut to a
    /// millionth, so that every machine gives the same.
    pub fn on_wheel(self) -> (f64, f64) {
        let (up, across) = (self.hue * TAU).sin_cos();
        let share = |way: f64| ((0.5 + way * self.saturation / 2.0) * 1e6).round() / 1e6;
        (share(across), share(-up))
    }

    /// One of the coordinates of the color, by its name in a look.
    pub fn coordinate(self, name: &str) -> Option<f64> {
        let (left, top) = self.on_wheel();
        Some(match name {
            "hue" => self.hue,
            "saturation" => self.saturation,
            "brightness" => self.brightness,
            "wheel-left" => left,
            "wheel-right" => 1.0 - left,
            "wheel-top" => top,
            "wheel-bottom" => 1.0 - top,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Hsv;

    #[test]
    fn a_color_has_its_place_on_the_plane() {
        let blue = Hsv::of("#123456");
        assert_eq!(
            (blue.hue, blue.pure()),
            (210.0 / 360.0, "#0080ff".to_owned())
        );
        assert!((blue.saturation - 68.0 / 86.0).abs() < 1e-9);
        assert!((blue.brightness - 86.0 / 255.0).abs() < 1e-9);
        assert_eq!(Hsv::of("#ff00ff80").pure(), "#ff00ff");
        assert_eq!(Hsv::of("#00ff80").pure(), "#00ff80");
    }

    #[test]
    fn a_gray_counts_as_a_red_without_saturation() {
        let gray = Hsv::of("#c0c0c0");
        assert_eq!((gray.hue, gray.saturation), (0.0, 0.0));
        assert_eq!(gray.pure(), "#ff0000");
        assert_eq!(Hsv::of("#000000").saturation, 0.0);
    }

    #[test]
    fn a_color_has_its_place_on_the_wheel() {
        assert_eq!(Hsv::of("#ffffff").on_wheel(), (0.5, 0.5));
        assert_eq!(Hsv::of("#ff0000").on_wheel(), (1.0, 0.5));
        assert_eq!(Hsv::of("#80ff00").on_wheel(), (0.501_027, 0.000_001));
        assert_eq!(Hsv::of("#cc3366").on_wheel(), (0.852_385, 0.628_258));
    }
}
