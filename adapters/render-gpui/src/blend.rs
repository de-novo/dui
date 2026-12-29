//! Compositing and Blending 1 blend modes for `background-blend-mode`. Background layers
//! blend only with the layers and colour below them, as an isolated group, so the whole
//! background can be composed on the CPU and painted as one image.
mod operator;

use crate::raster::Pixel;
pub(crate) use operator::Operator;

/// A style can select a layer operator independently of the fill layer modes.
pub(crate) fn known_layer(mode: &str) -> bool {
    Operator::layer(mode).is_some() || known(mode)
}

/// The name of a blend mode as `blendMode` (`color-dodge`) and as a fill layer
/// (`colorDodge`) spell it, in the fill layer spelling.
fn canonical(mode: &str) -> &str {
    match mode {
        "color-dodge" => "colorDodge",
        "color-burn" => "colorBurn",
        "hard-light" => "hardLight",
        "soft-light" => "softLight",
        "plus" | "plus-lighter" => "plusLighter",
        "plus-darker" => "plusDarker",
        other => other,
    }
}

fn separable(mode: &str, backdrop: f32, source: f32) -> Option<f32> {
    let (b, s) = (backdrop, source);
    let multiply = |b: f32, s: f32| b * s;
    let screen = |b: f32, s: f32| b + s - b * s;
    let hard_light = |b: f32, s: f32| {
        if s <= 0.5 {
            multiply(b, 2.0 * s)
        } else {
            screen(b, 2.0 * s - 1.0)
        }
    };
    Some(match mode {
        "multiply" => multiply(b, s),
        "screen" => screen(b, s),
        "overlay" => hard_light(s, b),
        "darken" => b.min(s),
        "lighten" => b.max(s),
        "colorDodge" => {
            if b == 0.0 {
                0.0
            } else if s >= 1.0 {
                1.0
            } else {
                (b / (1.0 - s)).min(1.0)
            }
        }
        "colorBurn" => {
            if b >= 1.0 {
                1.0
            } else if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - b) / s).min(1.0)
            }
        }
        "hardLight" => hard_light(b, s),
        "softLight" => {
            if s <= 0.5 {
                b - (1.0 - 2.0 * s) * b * (1.0 - b)
            } else {
                let d = if b <= 0.25 {
                    ((16.0 * b - 12.0) * b + 4.0) * b
                } else {
                    b.sqrt()
                };
                b + (2.0 * s - 1.0) * (d - b)
            }
        }
        "difference" => (b - s).abs(),
        "exclusion" => b + s - 2.0 * b * s,
        _ => return None,
    })
}

fn lum([r, g, b]: [f32; 3]) -> f32 {
    0.3 * r + 0.59 * g + 0.11 * b
}

fn clip_color(color: [f32; 3]) -> [f32; 3] {
    let l = lum(color);
    let n = color.iter().copied().fold(f32::INFINITY, f32::min);
    let x = color.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    color.map(|c| {
        let mut c = c;
        if n < 0.0 {
            c = l + (c - l) * l / (l - n);
        }
        if x > 1.0 {
            c = l + (c - l) * (1.0 - l) / (x - l);
        }
        c
    })
}

fn set_lum(color: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(color);
    clip_color(color.map(|c| c + d))
}

fn sat(color: [f32; 3]) -> f32 {
    let n = color.iter().copied().fold(f32::INFINITY, f32::min);
    let x = color.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    x - n
}

fn set_sat(color: [f32; 3], s: f32) -> [f32; 3] {
    let n = color.iter().copied().fold(f32::INFINITY, f32::min);
    let x = color.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    if x > n {
        color.map(|c| (c - n) * s / (x - n))
    } else {
        [0.0; 3]
    }
}

/// The blended colour `B(Cb, Cs)` of straight colours, or `None` for an unknown mode.
pub(crate) fn mix(mode: &str, backdrop: [f32; 3], source: [f32; 3]) -> Option<[f32; 3]> {
    let mode = canonical(mode);
    Some(match mode {
        "normal" => source,
        "hue" => set_lum(set_sat(source, sat(backdrop)), lum(backdrop)),
        "saturation" => set_lum(set_sat(backdrop, sat(source)), lum(backdrop)),
        "color" => set_lum(source, lum(backdrop)),
        "luminosity" => set_lum(backdrop, lum(source)),
        _ => [
            separable(mode, backdrop[0], source[0])?,
            separable(mode, backdrop[1], source[1])?,
            separable(mode, backdrop[2], source[2])?,
        ],
    })
}

fn straight([red, green, blue, alpha]: Pixel) -> [f32; 3] {
    if alpha <= 0.0 {
        [0.0; 3]
    } else {
        [red / alpha, green / alpha, blue / alpha]
    }
}

/// Source-over with blending, on premultiplied pixels:
/// `co = cs·(1 − ab) + cb·(1 − as) + as·ab·B(Cb, Cs)`.
pub(crate) fn composite(destination: &mut Pixel, source: Pixel, mode: &str) {
    if canonical(mode) == "plusLighter" {
        // Compositing 1 §9.1.12: `co = min(1, cs + cb)`, `ao = min(1, as + ab)`.
        *destination = Operator::Plus.apply(*destination, source);
        return;
    }
    if canonical(mode) == "plusDarker" {
        // What each of the two lacks to white is added up: `ao = min(1, as + ab)`,
        // `co = max(0, ao − ((as − cs) + (ab − cb)))`.
        let alpha = (source[3] + destination[3]).min(1.0);
        for channel in 0..3 {
            let lacking = (source[3] - source[channel]) + (destination[3] - destination[channel]);
            destination[channel] = (alpha - lacking).max(0.0);
        }
        destination[3] = alpha;
        return;
    }
    let (source_alpha, backdrop_alpha) = (source[3], destination[3]);
    let Some(mixed) = mix(mode, straight(*destination), straight(source)) else {
        crate::raster::over(destination, source);
        return;
    };
    for channel in 0..3 {
        destination[channel] = source[channel] * (1.0 - backdrop_alpha)
            + destination[channel] * (1.0 - source_alpha)
            + source_alpha * backdrop_alpha * mixed[channel].clamp(0.0, 1.0);
    }
    destination[3] = source_alpha + backdrop_alpha * (1.0 - source_alpha);
}

/// Whether the painter knows `mode`.
pub(crate) fn known(mode: &str) -> bool {
    matches!(canonical(mode), "plusLighter" | "plusDarker")
        || mix(mode, [0.5; 3], [0.5; 3]).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separable_modes_follow_the_compositing_formulas() {
        let at = |mode| mix(mode, [0.25, 0.5, 1.0], [0.5, 0.5, 0.5]).expect("mode");
        assert_eq!(at("multiply"), [0.125, 0.25, 0.5]);
        assert_eq!(at("screen"), [0.625, 0.75, 1.0]);
        assert_eq!(at("difference"), [0.25, 0.0, 0.5]);
        assert_eq!(at("darken"), [0.25, 0.5, 0.5]);
        assert_eq!(at("overlay"), [0.25, 0.5, 1.0]);
        assert!(mix("plusLighter", [0.0; 3], [0.0; 3]).is_none());
    }

    #[test]
    fn blend_mode_keywords_name_the_same_modes_as_fill_layers() {
        // `mix-blend-mode: color-dodge` and friends are drawn, not reported unknown.
        for (keyword, layer) in [
            ("color-dodge", "colorDodge"),
            ("color-burn", "colorBurn"),
            ("hard-light", "hardLight"),
            ("soft-light", "softLight"),
        ] {
            let at = |mode| mix(mode, [0.2, 0.5, 0.9], [0.7, 0.3, 0.5]);
            assert_eq!(at(keyword), at(layer));
            assert!(at(keyword).is_some());
        }
        assert!(known("plus-lighter") && known("plusLighter"));
        assert!(known("plus-darker") && known("plusDarker"));
        assert!(!known("dodge"));
    }

    #[test]
    fn plus_lighter_adds_premultiplied_colours() {
        // Chrome: rgb(255 128 0) plus-lighter over rgb(0 128 255) is rgb(255 255 255).
        let mut pixel = [0.0, 0.5, 1.0, 1.0];
        composite(&mut pixel, [1.0, 0.5, 0.0, 1.0], "plus-lighter");
        assert_eq!(pixel, [1.0, 1.0, 1.0, 1.0]);
        let mut pixel = [0.25, 0.0, 0.0, 0.5];
        composite(&mut pixel, [0.0, 0.25, 0.0, 0.25], "plus-lighter");
        assert_eq!(pixel, [0.25, 0.25, 0.0, 0.75]);
    }

    #[test]
    fn plus_darker_adds_what_each_color_lacks() {
        // The cross of AppKit's color wheel: a gray of 124 takes 131 from each channel.
        let mut pixel = [0.75, 0.5, 0.25, 1.0];
        composite(&mut pixel, [0.5, 0.5, 0.5, 1.0], "plus-darker");
        assert_eq!(pixel, [0.25, 0.0, 0.0, 1.0]);
        // Half of the ink takes half as much, and what shows nothing changes nothing.
        let mut pixel = [0.75, 0.5, 0.25, 1.0];
        composite(&mut pixel, [0.25, 0.25, 0.25, 0.5], "plus-darker");
        assert_eq!(pixel, [0.5, 0.25, 0.0, 1.0]);
        composite(&mut pixel, [0.0; 4], "plus-darker");
        assert_eq!(pixel, [0.5, 0.25, 0.0, 1.0]);
    }

    #[test]
    fn non_separable_modes_keep_the_backdrop_luminosity() {
        let color = mix("color", [0.5, 0.5, 0.5], [1.0, 0.0, 0.0]).expect("mode");
        assert!((lum(color) - 0.5).abs() < 1.0e-5);
        assert!(color[0] > color[1] && color[1] == color[2]);
        let luminosity = mix("luminosity", [1.0, 0.0, 0.0], [0.0, 0.0, 0.0]).expect("mode");
        assert!(
            luminosity.iter().all(|c| c.abs() < 1.0e-6),
            "{luminosity:?}"
        );
    }

    #[test]
    fn blending_over_transparent_is_plain_source_over() {
        let mut pixel = [0.0; 4];
        composite(&mut pixel, [0.25, 0.0, 0.0, 0.5], "multiply");
        assert_eq!(pixel, [0.25, 0.0, 0.0, 0.5]);
        let mut pixel = [0.5, 0.5, 0.5, 1.0];
        composite(&mut pixel, [1.0, 0.0, 0.0, 1.0], "multiply");
        assert_eq!(pixel, [0.5, 0.0, 0.0, 1.0]);
    }
}
