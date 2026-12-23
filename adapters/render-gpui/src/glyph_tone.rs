//! How strongly a partly covered pixel of a glyph takes the text's color.
//!
//! Chrome on macOS does not blend a glyph by its bare coverage: light text comes out stronger
//! and dark text a little weaker. Measured on 2026-12-23 with Chrome 161 and a line of 20px
//! Arial under `scale(0.7)` in 16 greys and 8 colors, against the coverage Core Text gives
//! for the same glyphs: there are exactly four curves, one for each quarter of the text
//! color's luminance (Rec. 709 weights on the sRGB values), and the background does not
//! matter. Each table is the least squares fit of 16,000 pixels, 2.3 to 2.6 of 255 levels off.
//!
//! Only glyphs the CPU draws take these curves; GPUI's own glyph shader has its own.

/// The strength at every sixteenth of coverage, from the darkest quarter to the lightest.
const CURVES: [[f32; 17]; 4] = [
    [
        0.0, 0.058, 0.113, 0.169, 0.227, 0.283, 0.345, 0.402, 0.467, 0.524, 0.590, 0.658, 0.721,
        0.795, 0.866, 0.961, 1.0,
    ],
    [
        0.0, 0.069, 0.132, 0.197, 0.265, 0.332, 0.402, 0.467, 0.540, 0.606, 0.679, 0.748, 0.816,
        0.881, 0.942, 0.991, 1.0,
    ],
    [
        0.0, 0.083, 0.163, 0.241, 0.320, 0.399, 0.477, 0.550, 0.629, 0.695, 0.766, 0.830, 0.882,
        0.932, 0.967, 0.991, 1.0,
    ],
    [
        0.0, 0.108, 0.207, 0.300, 0.396, 0.479, 0.567, 0.640, 0.715, 0.775, 0.834, 0.884, 0.923,
        0.957, 0.980, 0.997, 1.0,
    ],
];

/// The curve of one text color.
#[derive(Clone, Copy)]
pub(crate) struct Tone(&'static [f32; 17]);

impl Tone {
    /// The curve of an opaque sRGB color with channels in `[0, 1]`.
    pub(crate) fn of([red, green, blue]: [f32; 3]) -> Self {
        let luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
        let quarter = (luminance * 255.0 / 64.0).clamp(0.0, 3.0) as usize;
        Self(&CURVES[quarter])
    }

    /// The curve of a color as `0xRRGGBBAA`.
    pub(crate) fn of_color(color: u32) -> Self {
        let [red, green, blue, _] = color.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
        Self::of([red, green, blue])
    }

    /// The share of the color in a pixel whose coverage is `coverage` of 255.
    pub(crate) fn share(self, coverage: u8) -> f32 {
        self.at(f32::from(coverage) / 255.0)
    }

    /// The share of the color at a coverage of `0.0` to `1.0`.
    pub(crate) fn at(self, coverage: f32) -> f32 {
        let at = coverage.clamp(0.0, 1.0) * 16.0;
        let below = (at as usize).min(15);
        let (low, high) = (self.0[below], self.0[below + 1]);
        low + (high - low) * (at - below as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::Tone;

    #[test]
    fn light_text_is_stronger_than_its_coverage_and_dark_text_weaker() {
        // The shares Chrome draws half covered pixels with.
        for (color, expected) in [
            ([0.0, 0.0, 0.0], 0.467),
            ([0.4, 0.4, 0.4], 0.540),
            ([0.6, 0.6, 0.6], 0.629),
            ([1.0, 1.0, 1.0], 0.715),
            // A pure red is as dark as a dark grey, a pure green as light as a light one.
            ([1.0, 0.0, 0.0], 0.467),
            ([0.0, 1.0, 0.0], 0.629),
        ] {
            let share = Tone::of(color).share(128);
            assert!((share - expected).abs() < 0.005, "{color:?}: {share}");
        }
        for color in [[0.0; 3], [1.0; 3]] {
            assert_eq!(Tone::of(color).share(0), 0.0);
            assert_eq!(Tone::of(color).share(255), 1.0);
        }
    }
}
