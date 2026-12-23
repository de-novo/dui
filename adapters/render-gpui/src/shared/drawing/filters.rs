//! Filters of a layer of a drawing on its own pixels: the ones SVG cannot write, and the
//! others when the layer is drawn on pixels anyway.

use super::{super::draw_filter, light};
use crate::raster::{Pixel, Raster, over, premultiply};
use dui_core::source_model as sm;

/// `layer` after `filters`, whose lengths are in units of `density` pixels each. They mix
/// colors in the first of `spaces`; the pixels are in the second before and after. The
/// result reaches as far past the layer as the filters spread it.
pub(super) fn applied(
    layer: &Raster,
    filters: &[sm::DrawFilter],
    density: f64,
    (mixed_in, space): (sm::DrawColorSpace, sm::DrawColorSpace),
) -> Raster {
    let reach: f64 = filters.iter().map(draw_filter::reach).sum();
    // What goes on past the edges must still do so where the last pixels read it.
    let goes_on = filters.iter().any(continues);
    let margin = (reach * density).ceil() as i32 * if goes_on { 2 } else { 1 };
    let mut out = grown(layer, margin);
    convert(&mut out, space, mixed_in);
    for filter in filters {
        if let sm::DrawFilter::Blur { past, .. } = filter {
            continue_past(&mut out, margin, *past);
        }
        apply(&mut out, filter, density, mixed_in);
    }
    convert(&mut out, mixed_in, space);
    out
}

fn continues(filter: &sm::DrawFilter) -> bool {
    matches!(filter, sm::DrawFilter::Blur { past, .. } if !past.is_decal())
}

/// Fills the `margin` around the layer with what its edges, copies or mirrored copies say.
fn continue_past(raster: &mut Raster, margin: i32, past: sm::DrawTile) {
    if past.is_decal() {
        return;
    }
    let (width, height) = (raster.width, raster.height);
    let (across, down) = (width - 2 * margin, height - 2 * margin);
    let within = raster.pixels.clone();
    for (index, pixel) in raster.pixels.iter_mut().enumerate() {
        let (column, row) = (index as i32 % width - margin, index as i32 / width - margin);
        if (0..across).contains(&column) && (0..down).contains(&row) {
            continue;
        }
        let from = super::picture::tiled(past, column, across)
            .zip(super::picture::tiled(past, row, down))
            .map(|(column, row)| (row + margin) * width + column + margin);
        *pixel = from.map_or([0.0; 4], |from| within[from as usize]);
    }
}

fn convert(raster: &mut Raster, from: sm::DrawColorSpace, to: sm::DrawColorSpace) {
    if from != to {
        for pixel in &mut raster.pixels {
            *pixel = light::premultiplied(*pixel, from, to);
        }
    }
}

/// The raster with `margin` empty pixels on each side.
fn grown(raster: &Raster, margin: i32) -> Raster {
    let (width, height) = (raster.width + 2 * margin, raster.height + 2 * margin);
    let mut out = Raster {
        left: raster.left - margin,
        top: raster.top - margin,
        width,
        height,
        scale: raster.scale,
        place: raster.place,
        pixels: vec![[0.0; 4]; (width * height) as usize],
    };
    for row in 0..raster.height {
        let from = (row * raster.width) as usize;
        let to = ((row + margin) * width + margin) as usize;
        let length = raster.width as usize;
        out.pixels[to..to + length].copy_from_slice(&raster.pixels[from..from + length]);
    }
    out
}

fn apply(raster: &mut Raster, filter: &sm::DrawFilter, density: f64, space: sm::DrawColorSpace) {
    match filter {
        sm::DrawFilter::Blur {
            std_deviation_x,
            std_deviation_y,
            ..
        } => crate::effect_group::blur(
            raster,
            [
                (std_deviation_x * density) as f32,
                (std_deviation_y * density) as f32,
            ],
        ),
        sm::DrawFilter::Offset { dx, dy } => {
            raster.pixels = moved(raster, (dx * density, dy * density));
        }
        sm::DrawFilter::ColorMatrix { values } => {
            for pixel in &mut raster.pixels {
                *pixel = premultiply(mixed(values, light::unpremultiplied(*pixel)));
            }
        }
        sm::DrawFilter::Shadow { .. } => shadow(raster, filter, density, space),
        sm::DrawFilter::AlphaThreshold { min, max, color } => {
            let ink = premultiply(light::color(color, space));
            let within = (*min as f32)..=(*max as f32);
            for pixel in &mut raster.pixels {
                *pixel = if within.contains(&pixel[3].min(1.0)) {
                    ink
                } else {
                    [0.0; 4]
                };
            }
        }
    }
}

/// A 4x5 matrix in rows applied to a straight color.
fn mixed(values: &[f64], color: Pixel) -> Pixel {
    std::array::from_fn(|row| {
        let weights = values.get(row * 5..row * 5 + 5).unwrap_or_default();
        let sum: f64 = weights
            .iter()
            .zip(color.map(f64::from).into_iter().chain([1.0]))
            .map(|(weight, value)| weight * value)
            .sum();
        sum.clamp(0.0, 1.0) as f32
    })
}

/// The pixels moved by a part of a pixel or more, each read between the four around it.
fn moved(raster: &Raster, (dx, dy): (f64, f64)) -> Vec<Pixel> {
    let (across, down) = (dx.floor(), dy.floor());
    let (right, below) = ((dx - across) as f32, (dy - down) as f32);
    let at = |column: i32, row: i32| {
        let inside = column >= 0 && row >= 0 && column < raster.width && row < raster.height;
        if inside {
            raster.pixels[(row * raster.width + column) as usize]
        } else {
            [0.0; 4]
        }
    };
    (0..raster.pixels.len() as i32)
        .map(|index| {
            let column = index % raster.width - across as i32;
            let row = index / raster.width - down as i32;
            let mut sum = [0.0; 4];
            for (x, y, weight) in [
                (column, row, (1.0 - right) * (1.0 - below)),
                (column - 1, row, right * (1.0 - below)),
                (column, row - 1, (1.0 - right) * below),
                (column - 1, row - 1, right * below),
            ] {
                if weight > 0.0 {
                    for (sum, value) in sum.iter_mut().zip(at(x, y)) {
                        *sum += value * weight;
                    }
                }
            }
            sum
        })
        .collect()
}

fn shadow(raster: &mut Raster, filter: &sm::DrawFilter, density: f64, space: sm::DrawColorSpace) {
    let sm::DrawFilter::Shadow {
        color,
        std_deviation,
        dx,
        dy,
        above,
        only,
        inverted,
    } = filter
    else {
        return;
    };
    let ink = premultiply(light::color(color, space));
    let mut cast = raster.empty_like();
    for (out, pixel) in cast.pixels.iter_mut().zip(&raster.pixels) {
        *out = [pixel[3]; 4];
    }
    let deviation = (std_deviation * density) as f32;
    crate::effect_group::blur(&mut cast, [deviation; 2]);
    cast.pixels = moved(&cast, (dx * density, dy * density));
    for (pixel, alpha) in raster.pixels.iter_mut().zip(cast.pixels) {
        // What lies outside the raster is empty too, so the shadow of what is empty is
        // what the shadow of the layer leaves.
        let alpha = if *inverted { 1.0 - alpha[3] } else { alpha[3] };
        let shade = ink.map(|value| value * alpha);
        *pixel = match (*only, *above) {
            (true, _) => shade,
            (false, true) => {
                let mut out = *pixel;
                over(&mut out, shade);
                out
            }
            (false, false) => {
                let mut out = shade;
                over(&mut out, *pixel);
                out
            }
        };
    }
}
