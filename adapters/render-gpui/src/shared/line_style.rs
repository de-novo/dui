//! The line styles of borders, outlines and gap dividers (CSS Backgrounds 3 §4.2).
//!
//! `solid`, `double`, `groove`, `ridge`, `inset` and `outset` are drawn as bands across the
//! line's width. Each band covers a fraction of the width measured from the outer edge, so a
//! band follows the same corner seams and the same inset radii as the whole line.
//! `dashed` and `dotted` are stroked patterns and have no bands.
//!
//! The specification leaves the two shades of the three-dimensional styles to the user
//! agent ("slightly lighter and darker than the border color"). The painter uses the line
//! color itself as the light shade, and as the shadow the color whose largest sRGB channel
//! is one third lower, keeping the channel ratios. Black has no darker shade, so it stays
//! the shadow and a gray of one third is the light shade. Top and left sides are the sides
//! away from the light for `inset`, `groove` (outer half) and their opposites.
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

/// The darker shade of a color: its largest sRGB channel one third lower, never below black.
pub(super) fn dark(color: u32) -> u32 {
    let [r, g, b, a] = color.to_be_bytes().map(|c| f32::from(c) / 255.0);
    let value = r.max(g).max(b);
    let scale = if value <= 0.0 {
        0.0
    } else {
        ((value - 1.0 / 3.0) / value).max(0.0)
    };
    let [r, g, b] = [r * scale, g * scale, b * scale];
    u32::from_be_bytes([r, g, b, a].map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8))
}

/// The shadow and the light shade of a three-dimensional line.
pub(super) fn shades(color: u32) -> (u32, u32) {
    if color & 0xffff_ff00 == 0 {
        // Black: the shadow stays black, the light shade is a gray of one third.
        return (color, 0x5555_5500 | (color & 0xff));
    }
    (dark(color), color)
}

/// One band of a line: the fractions of its width from the outer edge where it starts and
/// ends, and its color.
pub(super) type Band = (f32, f32, u32);

/// The bands of one side of a line. `side` counts clockwise from the top (0 top, 1 right,
/// 2 bottom, 3 left). Patterned styles and styles that draw nothing have no bands.
/// `device_width` is the line's width in device pixels.
pub(super) fn bands(style: &str, color: u32, side: usize, device_width: f32) -> Vec<Band> {
    let (shadow, light) = shades(color);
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
        "groove" => vec![(0.0, 0.5, near), (0.5, 1.0, far)],
        "ridge" => vec![(0.0, 0.5, far), (0.5, 1.0, near)],
        "inset" => vec![(0.0, 1.0, near)],
        "outset" => vec![(0.0, 1.0, far)],
        _ => Vec::new(),
    }
}

/// The shade of a color with its largest channel a third higher.
fn light(color: u32) -> u32 {
    let [r, g, b, a] = color.to_be_bytes().map(f64::from);
    let largest = r.max(g).max(b);
    if largest == 0.0 {
        return u32::from_be_bytes([0x54, 0x54, 0x54, a as u8]);
    }
    let factor = (largest + 84.0).min(255.0) / largest;
    let [r, g, b] = [r, g, b].map(|channel| (channel * factor).round().min(255.0) as u8);
    u32::from_be_bytes([r, g, b, a as u8])
}

/// The two halves of a three-dimensional line that table cells share, from the top or the
/// left. Such a line has no inside, so `inset` is a ridge and `outset` a groove (CSS 2.2
/// §17.6.2), and every side is shaded alike. `None` for other styles.
///
/// The shades are Chrome's: one third up and down, and for colors near black one and two
/// steps up.
pub(super) fn shared_halves(style: &str, color: u32) -> Option<[u32; 2]> {
    let [r, g, b, _] = color.to_be_bytes().map(u32::from);
    let (dim, bright) = if r * r + g * g + b * b <= 3 * 0x20 * 0x20 {
        (light(color), light(light(color)))
    } else {
        (dark(color), light(color))
    };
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
        assert_eq!(shared_halves("ridge", blue), Some([0x80bfffff, dark(blue)]));
        assert_eq!(
            shared_halves("outset", blue),
            Some([dark(blue), 0x80bfffff])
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
    fn the_dark_shade_lowers_the_largest_channel_by_a_third() {
        assert_eq!(dark(0xff0000ff), 0xaa0000ff);
        assert_eq!(dark(0x808080ff), 0x2b2b2bff);
        // Black has no darker shade.
        assert_eq!(dark(0x00000080), 0x00000080);
        // A dim color cannot go below black.
        assert_eq!(dark(0x202020ff), 0x000000ff);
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
        let shade = dark(red);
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
    fn black_keeps_its_shadow_and_lightens_the_lit_sides() {
        // Regression: an inset black line had its shadow sides lighter than its lit sides.
        assert_eq!(
            bands("inset", 0x000000ff, 0, 8.0),
            vec![(0.0, 1.0, 0x000000ff)]
        );
        assert_eq!(
            bands("inset", 0x000000ff, 2, 8.0),
            vec![(0.0, 1.0, 0x555555ff)]
        );
        assert_eq!(
            bands("outset", 0x000000ff, 0, 8.0),
            vec![(0.0, 1.0, 0x555555ff)]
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
