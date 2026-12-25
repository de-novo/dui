//! How strongly a partly covered pixel of a glyph takes the text's color.
//!
//! Chrome on macOS does not blend a glyph by its bare coverage: light text comes out stronger
//! and dark text a little weaker. Measured on 2026-12-23 with Chrome 161 and a line of 20px
//! Arial under `scale(0.7)` in 16 greys and 8 colors, against the coverage Core Text gives
//! for the same glyphs: there are exactly four curves, one for each quarter of the text
//! color's luminance (Rec. 709 weights on the sRGB values), and the background does not
//! matter. Each table is the least squares fit of 16,000 pixels, 2.3 to 2.6 of 255 levels off.
//!
//! A line along the outline of a glyph ([`crate::glyph_outline`]) comes out much weaker where it
//! covers a pixel in part, again by four curves. Fitted on the same day to 89,000 pixels for
//! each color, of 88 letters at 40 to 65 pixels with lines of half a pixel to 4 pixels: 7 of
//! 255 levels off. Letters of straight lines are 3 to 6 levels off, letters of curves about 10,
//! because Chrome bends the edges of the line a little otherwise.
//!
//! `-webkit-font-smoothing: antialiased` turns the curves off: Chrome then blends the bare
//! coverage of the true outline, the same for every color (measured 2026-12-25). Without it the
//! text also gets heavier by the font smoothing of Core Graphics, 6 to 13 % more ink.
//!
//! GPUI blends the glyphs it draws by the coverage Core Graphics gives, which on macOS is
//! thickened even where no smoothing is asked for ([`thickened_by_gpui`]). Such text is drawn
//! here.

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

/// [`CURVES`] for lines along the outlines.
const LINES: [[f32; 17]; 4] = [
    [
        0.0, 0.029, 0.055, 0.085, 0.124, 0.161, 0.197, 0.235, 0.285, 0.332, 0.384, 0.441, 0.513,
        0.591, 0.688, 0.808, 1.0,
    ],
    [
        0.0, 0.035, 0.066, 0.102, 0.146, 0.191, 0.232, 0.276, 0.335, 0.389, 0.448, 0.514, 0.596,
        0.682, 0.781, 0.900, 1.0,
    ],
    [
        0.0, 0.041, 0.079, 0.124, 0.179, 0.231, 0.282, 0.336, 0.402, 0.466, 0.532, 0.603, 0.689,
        0.773, 0.861, 0.949, 1.0,
    ],
    [
        0.0, 0.054, 0.103, 0.158, 0.227, 0.290, 0.349, 0.409, 0.482, 0.550, 0.619, 0.687, 0.764,
        0.835, 0.903, 0.965, 1.0,
    ],
];

/// The curve of one text color.
#[derive(Clone, Copy)]
pub(crate) struct Tone(&'static [f32; 17]);

fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// The quarter of the luminance range a color is in.
fn quarter(color: [f32; 3]) -> usize {
    (luminance(color) * 255.0 / 64.0).clamp(0.0, 3.0) as usize
}

/// The channels of a color `0xRRGGBBAA` in `[0, 1]`, without its alpha.
fn channels(color: u32) -> [f32; 3] {
    let [red, green, blue, _] = color.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
    [red, green, blue]
}

/// Whether GPUI thickens the glyphs of text in the color `0xRRGGBBAA`. On macOS it has Core
/// Graphics smooth all but the darkest text, by one of four strengths that grow with the
/// luminance. Chrome draws the coverage with its curves instead.
pub(crate) fn thickened_by_gpui(color: u32) -> bool {
    cfg!(target_os = "macos") && 4.0 * luminance(channels(color)) + 0.5 >= 1.0
}

impl Tone {
    /// The curve of an opaque sRGB color with channels in `[0, 1]`.
    pub(crate) fn of(color: [f32; 3]) -> Self {
        Self(&CURVES[quarter(color)])
    }

    /// The curve of a line along the outline in a color as `0xRRGGBBAA`.
    pub(crate) fn of_line(color: u32) -> Self {
        Self(&LINES[quarter(channels(color))])
    }

    /// The curve of a color as `0xRRGGBBAA`.
    pub(crate) fn of_color(color: u32) -> Self {
        Self::of(channels(color))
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
    use super::{Tone, thickened_by_gpui};

    #[test]
    fn gpui_thickens_all_but_the_darkest_text_on_macos() {
        for (color, thick) in [
            (0x000000ff, false),
            (0x1d1b20ff, false),
            (0x2b2b2bff, true),
            (0xcac4d0ff, true),
            (0xffffff80, true),
        ] {
            let expected = thick && cfg!(target_os = "macos");
            assert_eq!(thickened_by_gpui(color), expected, "{color:08x}");
        }
    }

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
