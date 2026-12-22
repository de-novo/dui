//! Compositing and Blending 1 blend modes for `background-blend-mode`. Background layers
//! blend only with the layers and colour below them, as an isolated group, so the whole
//! background can be composed on the CPU and painted as one image.
use crate::raster::Pixel;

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
    mix(mode, [0.5; 3], [0.5; 3]).is_some()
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
