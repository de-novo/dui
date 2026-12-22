//! The line styles of borders, outlines and gap dividers (CSS Backgrounds 3 §4.2).
//!
//! `solid`, `double`, `groove`, `ridge`, `inset` and `outset` are drawn as bands across the
//! line's width. Each band covers a fraction of the width measured from the outer edge, so a
//! band follows the same corner seams and the same inset radii as the whole line.
//! `dashed` and `dotted` are stroked patterns and have no bands.
//!
//! The specification leaves the two shades of the three-dimensional styles to the user
//! agent ("slightly lighter and darker than the border color"). The painter uses the shades
//! browsers draw: the largest sRGB channel 0.33 lower for the shadow and 0.33 higher for the
//! light, the other channels in proportion. A color that is almost black has no darker
//! shade, so its shadow is one step lighter and its light two; a color that is almost white
//! is its own light. Top and left sides are the sides away from the light for `inset`,
//! `groove` (outer half) and their opposites.
//!
//! `groove` and `ridge` split into two halves of whole device pixels, the outer one taking
//! an odd pixel. One device pixel has no room for two, so it is a plain line.
//!
//! A `double` line narrower than three device pixels has no room for two lines and a gap,
//! so it is drawn solid. A wider one gives each line `⌊(w + 1) / 3⌋` whole device pixels.

/// Whether a line of this style takes its width.
pub(super) fn draws(style: &str) -> bool {
    matches!(
        style,
        "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge" | "inset" | "outset"
    )
}

/// Whether a style is a stroked pattern rather than bands.
pub(super) fn patterned(style: &str) -> bool {
    matches!(style, "dashed" | "dotted")
}

/// How far a shade moves the largest channel.
const STEP: f64 = 0.33;
/// The relative luminance up to which a color is too dark for a darker shade (`#202020`).
const DARK: f64 = 0.014_444;
/// The relative luminance up to which a color has a lighter shade (`#ebebeb`).
const BRIGHT: f64 = 0.830_77;

/// A color with its largest channel moved by `step`, the others in proportion.
fn shade(color: u32, step: f64) -> u32 {
    let [r, g, b, a] = color.to_be_bytes();
    let largest = f64::from(r.max(g).max(b)) / 255.0;
    let moved = (largest + step).clamp(0.0, 1.0);
    let channel = |byte: u8| {
        let value = if largest > 0.0 {
            f64::from(byte) / 255.0 * moved / largest
        } else {
            moved
        };
        // One byte per 1/256 of the range.
        (value * 255.99) as u8
    };
    u32::from_be_bytes([channel(r), channel(g), channel(b), a])
}

/// The relative luminance of a color (WCAG 2 §relative luminance).
fn luminance(color: u32) -> f64 {
    let [r, g, b, _] = color.to_be_bytes().map(|byte| {
        let value = f64::from(byte) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The shadow and the light shade of a three-dimensional line.
pub(super) fn shades(color: u32) -> (u32, u32) {
    let luminance = luminance(color);
    let lighter = shade(color, STEP);
    if luminance <= DARK {
        return (lighter, shade(lighter, STEP));
    }
    let light = if luminance <= BRIGHT { lighter } else { color };
    (shade(color, -STEP), light)
}

/// One band of a line: the fractions of its width from the outer edge where it starts and
/// ends, and its color.
pub(super) type Band = (f32, f32, u32);

/// The bands of one side of a line. `side` counts clockwise from the top (0 top, 1 right,
/// 2 bottom, 3 left). Patterned styles and styles that draw nothing have no bands.
/// `device_width` is the line's width in device pixels.
pub(super) fn bands(style: &str, color: u32, side: usize, device_width: f32) -> Vec<Band> {
    let (shadow, light) = shades(color);
    let pixels = device_width.round().max(1.0);
    // The outer half of a groove or ridge.
    let half = (pixels / 2.0).ceil() / pixels;
    // Top and left face away from the light.
    let away = side == 0 || side == 3;
    let (near, far) = if away {
        (shadow, light)
    } else {
        (light, shadow)
    };
    match style {
        "solid" => vec![(0.0, 1.0, color)],
        // CSS Backgrounds 3 §4.3: two lines whose widths and the space between them add up
        // to the width.
        "double" if device_width < 3.0 => vec![(0.0, 1.0, color)],
        "double" => {
            let line = ((device_width + 1.0) / 3.0).floor() / device_width;
            vec![(0.0, line, color), (1.0 - line, 1.0, color)]
        }
        "groove" | "ridge" if pixels < 2.0 => vec![(0.0, 1.0, color)],
        "groove" => vec![(0.0, half, near), (half, 1.0, far)],
        "ridge" => vec![(0.0, half, far), (half, 1.0, near)],
        "inset" => vec![(0.0, 1.0, near)],
        "outset" => vec![(0.0, 1.0, far)],
        _ => Vec::new(),
    }
}

/// The two halves of a three-dimensional line that table cells share, from the top or the
/// left. Such a line has no inside, so `inset` is a ridge and `outset` a groove (CSS 2.2
/// §17.6.2), and every side is shaded alike. `None` for other styles.
pub(super) fn shared_halves(style: &str, color: u32) -> Option<[u32; 2]> {
    let (dim, bright) = shades(color);
    match style {
        "ridge" | "inset" => Some([bright, dim]),
        "groove" | "outset" => Some([dim, bright]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_line_is_shaded_alike_on_every_side() {
        let blue = 0x6699ccff;
        assert_eq!(shared_halves("ridge", blue), Some([0x7fbfffff, 0x3c5a78ff]));
        assert_eq!(
            shared_halves("outset", blue),
            Some([0x3c5a78ff, 0x7fbfffff])
        );
        assert_eq!(
            shared_halves("inset", 0x000000ff),
            Some([0xa8a8a8ff, 0x545454ff])
        );
        assert_eq!(
            shared_halves("groove", 0x202020ff),
            Some([0x747474ff, 0xc8c8c8ff])
        );
        assert_eq!(shared_halves("solid", blue), None);
    }

    #[test]
    fn shades_match_the_ones_chrome_draws() {
        // Regression: the light shade was the line color itself, and black had #000 and
        // #555. Measured on `inset` borders: shadow (top), light (bottom).
        for (color, shadow, light) in [
            (0x808080, 0x2c2c2c, 0xd4d4d4),
            (0x000000, 0x545454, 0xa8a8a8),
            (0x202020, 0x747474, 0xc8c8c8),
            (0x212121, 0x000000, 0x757575),
            (0x1e293b, 0x000000, 0x49638f),
            (0xc0c0c0, 0x6c6c6c, 0xffffff),
            (0xebebeb, 0x979797, 0xffffff),
            (0xececec, 0x989898, 0xececec),
            (0x00007b, 0x0000cf, 0x0000ff),
            (0x00007c, 0x000028, 0x0000d0),
            (0x490000, 0x9d0000, 0xf20000),
            (0x4a0000, 0x000000, 0x9e0000),
            (0x002600, 0x007a00, 0x00ce00),
            (0x002700, 0x000000, 0x007b00),
            (0xffff00, 0xabab00, 0xffff00),
            (0xd1fae5, 0x8ba698, 0xd1fae5),
            (0xe5e7eb, 0x939497, 0xf9fbff),
            (0x3b82f6, 0x2655a2, 0x3d87ff),
            (0x7a1212, 0x250505, 0xce1e1e),
            (0x0a0a40, 0x171794, 0x2424e9),
            (0xff0000, 0xab0000, 0xff0000),
        ] {
            assert_eq!(
                shades(color << 8 | 0x80),
                (shadow << 8 | 0x80, light << 8 | 0x80),
                "{color:06x}"
            );
        }
    }

    #[test]
    fn grooves_split_on_whole_device_pixels() {
        // Regression: both halves covered part of the middle pixel of an odd width.
        let red = 0xff0000ff;
        let (shadow, light) = shades(red);
        for (width, outer) in [(3.0, 2.0), (5.0, 3.0), (7.0, 4.0), (6.0, 3.0)] {
            let split = outer / width;
            assert_eq!(
                bands("groove", red, 0, width),
                vec![(0.0, split, shadow), (split, 1.0, light)]
            );
            assert_eq!(
                bands("ridge", red, 0, width),
                vec![(0.0, split, light), (split, 1.0, shadow)]
            );
        }
        // One pixel keeps the line color, while inset and outset shade it.
        for color in [red, 0x000000ff, 0x808080ff] {
            assert_eq!(bands("groove", color, 0, 1.0), vec![(0.0, 1.0, color)]);
            assert_eq!(bands("ridge", color, 2, 1.0), vec![(0.0, 1.0, color)]);
            assert_eq!(
                bands("inset", color, 0, 1.0),
                vec![(0.0, 1.0, shades(color).0)]
            );
        }
    }

    #[test]
    fn double_lines_leave_the_middle_third_empty() {
        assert_eq!(
            bands("double", 0x0000ffff, 1, 12.0),
            vec![
                (0.0, 4.0 / 12.0, 0x0000ffff),
                (1.0 - 4.0 / 12.0, 1.0, 0x0000ffff)
            ]
        );
        // Each line takes whole device pixels.
        assert_eq!(
            bands("double", 0x0000ffff, 1, 4.0),
            vec![(0.0, 0.25, 0x0000ffff), (0.75, 1.0, 0x0000ffff)]
        );
    }

    #[test]
    fn a_double_line_narrower_than_three_device_pixels_is_solid() {
        // Regression: 1px double at scale 1 and 2, and 2px at scale 1, faded to gray.
        for device_width in [1.0, 2.0] {
            assert_eq!(
                bands("double", 0x000000ff, 2, device_width),
                vec![(0.0, 1.0, 0x000000ff)]
            );
        }
    }

    #[test]
    fn three_dimensional_styles_shade_the_sides_away_from_the_light() {
        let red = 0xff0000ff;
        let shade = shades(red).0;
        assert_eq!(bands("inset", red, 0, 8.0), vec![(0.0, 1.0, shade)]);
        assert_eq!(bands("inset", red, 2, 8.0), vec![(0.0, 1.0, red)]);
        assert_eq!(bands("outset", red, 3, 8.0), vec![(0.0, 1.0, red)]);
        assert_eq!(bands("outset", red, 1, 8.0), vec![(0.0, 1.0, shade)]);
        assert_eq!(
            bands("groove", red, 0, 8.0),
            vec![(0.0, 0.5, shade), (0.5, 1.0, red)]
        );
        assert_eq!(
            bands("groove", red, 2, 8.0),
            vec![(0.0, 0.5, red), (0.5, 1.0, shade)]
        );
        assert_eq!(
            bands("ridge", red, 3, 8.0),
            vec![(0.0, 0.5, red), (0.5, 1.0, shade)]
        );
        assert_eq!(
            bands("ridge", red, 1, 8.0),
            vec![(0.0, 0.5, shade), (0.5, 1.0, red)]
        );
    }

    #[test]
    fn patterns_and_absent_lines_have_no_bands() {
        for style in ["dashed", "dotted", "none", "hidden", "auto"] {
            assert!(bands(style, 0x000000ff, 0, 8.0).is_empty(), "{style}");
        }
        assert!(draws("ridge") && !draws("hidden") && !draws("auto"));
    }
}
