//! Filters of layers: render effects, image filters, color filters and mask filters of
//! Compose, Flutter and Android, and the filters of a SwiftUI `GraphicsContext`. The
//! platforms apply them in the space where the layer begins, the model in the drawing's.
use super::bounded::black;
use super::read::*;
use super::space::*;
use super::{paint::tile, project};
use crate::FactValue as V;
use dui_core::source_model::{DrawBlend, DrawColorSpace, DrawFilter as F, DrawPaint, DrawTile};

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}
pub fn hypot(x: f64, y: f64) -> f64 {
    crate::drawing::geometry::Point { x, y }.length()
}

/// The standard deviation of a blur radius of Compose and Android. Neither documents it;
/// measured with Compose Multiplatform 1.13 for radii from 1 to 24
/// (rules/controls/measured/compose-drawing.v1.json).
pub fn blur_sigma(radius: f64) -> f64 {
    if radius > 0. {
        0.57735 * radius + 0.5
    } else {
        0.
    }
}
pub fn blur(x: f64, y: f64) -> F {
    F::Blur {
        std_deviation_x: x,
        std_deviation_y: y,
        past: DrawTile::Decal,
    }
}

/// The filters of an effect in its own space, the inner one of a chain first.
pub fn effect(v: &V, area: Option<Size>) -> Read<Vec<Local>> {
    let kind = v.field("kind");
    match kind.and_then(V::text).unwrap_or_default() {
        "offset" => Ok(vec![
            F::Offset {
                dx: number_or(v, "x", 0.),
                dy: number_or(v, "y", 0.),
            }
            .into(),
        ]),
        "blur" => {
            // Compose documents clamp as the default of a radius; Flutter leaves the
            // mode of a deviation to its engine.
            let mode = given(v, "tileMode").map_or_else(
                || {
                    if v.field("sigmaX").is_none() {
                        "clamp".into()
                    } else {
                        "default".into()
                    }
                },
                |v| said(Some(v)),
            );
            let Some(past) = tile::<DrawTile>(&mode) else {
                return unmodeled(format!("a blur with the {mode} edge mode is not modeled"));
            };
            let deviation = |sigma, radius| {
                given(v, sigma).map_or_else(
                    || blur_sigma(number_or(v, radius, 0.)),
                    |s| s.number().unwrap_or(f64::NAN),
                )
            };
            Ok(vec![Local {
                filter: F::Blur {
                    std_deviation_x: deviation("sigmaX", "radiusX"),
                    std_deviation_y: deviation("sigmaY", "radiusY"),
                    past,
                },
                area: area.filter(|_| past != DrawTile::Decal),
            }])
        }
        "chain" => {
            let mut out = effect(part(v, "inner"), area)?;
            out.extend(effect(part(v, "outer"), area)?);
            Ok(out)
        }
        _ => unmodeled(format!("the effect {} is not modeled", said(kind))),
    }
}

/// Both platforms document the offsets of a color matrix in 0..255.
pub fn color_filter(v: &V) -> Read<F> {
    let kind = v.field("kind");
    if kind.and_then(V::text) != Some("matrix") {
        return unmodeled(format!("the color filter {} is not modeled", said(kind)));
    }
    let values = list(v, "values").unwrap_or_default();
    if values.len() != 20 {
        return unmodeled("a color matrix has 20 values");
    }
    Ok(F::ColorMatrix {
        values: values
            .iter()
            .enumerate()
            .map(|(at, n)| {
                let n = n.number().unwrap_or(f64::NAN);
                if at % 5 == 4 { n / 255. } else { n }
            })
            .collect(),
    })
}

/// The filters of a layer from its render effect and its color filter, in that order.
pub fn layer(given_effect: &V, color: &V, area: Option<Size>) -> Read<Vec<Local>> {
    let mut out = if truth(given_effect) {
        effect(given_effect, area)?
    } else {
        vec![]
    };
    if truth(color) {
        out.push(color_filter(color)?.into())
    }
    Ok(out)
}

/// A shape blurred by the mask filter of its paint, as Flutter names the blur styles:
/// `solid` draws the shape over its blur, `outer` keeps the blur outside the shape and
/// `inner` the blur inside it. The paint's blend composites the result.
pub fn masked(mask: &V, paint: &DrawPaint, shape: &dyn Fn(DrawPaint) -> Steps) -> Read<Steps> {
    let kind = mask.field("kind");
    if kind.and_then(V::text) != Some("blur") {
        return unmodeled(format!("the mask filter {} is not modeled", said(kind)));
    }
    let sigma = number_or(mask, "sigma", 0.);
    let inner = DrawPaint {
        blend: DrawBlend::SourceOver,
        ..paint.clone()
    };
    let cut = |blend| {
        shape(DrawPaint {
            source: black(),
            opacity: 1.,
            blend,
            ..paint.clone()
        })
    };
    let style = text_or(mask, "style", "normal");
    let sharp = match style {
        "normal" => vec![],
        "solid" => shape(inner.clone()),
        "outer" => cut(DrawBlend::DestinationOut),
        "inner" => cut(DrawBlend::DestinationIn),
        _ => return unmodeled(format!("the blur style {style} is not modeled")),
    };
    let blurred = layered(
        Layer::plain().filtered([blur(sigma, sigma).into()]),
        shape(inner),
    );
    Ok(layered(
        Layer::new(1., paint.blend),
        [blurred, sharp].concat(),
    ))
}

/// A filter moved from a space with the linear part `a b c d` into the drawing's.
fn moved(filter: F, [a, b, c, d, _, _]: Matrix) -> Option<F> {
    let turned = |x: f64, y: f64| (a * x + c * y, b * x + d * y);
    let square = near(a * c + b * d, 0.);
    match filter {
        F::Offset { dx, dy } => {
            let (dx, dy) = turned(dx, dy);
            Some(F::Offset { dx, dy })
        }
        F::Blur {
            std_deviation_x: x,
            std_deviation_y: y,
            past,
        } => {
            let [x, y] = if near(b, 0.) && near(c, 0.) {
                [x * a.abs(), y * d.abs()]
            } else if near(a, 0.) && near(d, 0.) {
                [y * c.abs(), x * b.abs()]
            } else if near(a * a + b * b, c * c + d * d) && square && near(x, y) {
                [x, y].map(|n| n * hypot(a, b))
            } else {
                return None;
            };
            Some(F::Blur {
                std_deviation_x: x,
                std_deviation_y: y,
                past,
            })
        }
        F::Shadow {
            color,
            std_deviation,
            dx,
            dy,
            above,
            only,
            inverted,
        } => {
            let scale = hypot(a, b);
            let even = near(scale, hypot(c, d)) && square;
            if !even && !near(std_deviation, 0.) {
                return None;
            }
            let (dx, dy) = turned(dx, dy);
            Some(F::Shadow {
                color,
                std_deviation: std_deviation * scale,
                dx,
                dy,
                above,
                only,
                inverted,
            })
        }
        same @ (F::ColorMatrix { .. } | F::AlphaThreshold { .. }) => Some(same),
    }
}

/// Whether a layer under `matrix` is the whole drawing; one without an area is.
fn covers(area: Option<Size>, [a, b, c, d, e, f]: Matrix, size: Size) -> bool {
    let own = area.unwrap_or(size);
    [b, c, e, f].iter().all(|n| near(*n, 0.))
        && near(a * own.width, size.width)
        && near(d * own.height, size.height)
}

/// Every layer's filters in the drawing's space. A layer whose filters cannot be moved,
/// such as an uneven blur under an odd turn, keeps none and is reported.
pub fn place_filters(steps: Steps, size: Size) -> Steps {
    in_space(steps, |step, matrix| {
        let Step::Layer(mut layer) = step else {
            return vec![step];
        };
        let local = std::mem::take(&mut layer.local);
        let continues = |l: &Local| {
            matches!(&l.filter, F::Blur { past, .. } if *past != DrawTile::Decal)
                && !covers(l.area, matrix, size)
        };
        let reason = if local.iter().any(continues) {
            "a blur that continues the edges of a layer other than the whole drawing is not modeled"
        } else if let Some(filters) = local.into_iter().map(|l| moved(l.filter, matrix)).collect() {
            layer.filters = filters;
            return vec![layer.into()];
        } else {
            "a blur the transform makes uneven along a turned axis is not modeled"
        };
        vec![unsupported("layer filter", reason), layer.into()]
    })
}

const REC709: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// A matrix from the 3x3 part of the colors, an offset for them and the factor of alpha.
fn matrix(cell: impl Fn(usize, usize) -> f64, offset: f64, alpha: f64) -> F {
    let mut values = vec![];
    for row in 0..3 {
        values.extend((0..3).map(|k| cell(row, k)));
        values.extend([0., offset]);
    }
    values.extend([0., 0., 0., alpha, 0.]);
    F::ColorMatrix { values }
}
fn one(row: usize, k: usize) -> f64 {
    if row == k { 1. } else { 0. }
}
fn scaled(factors: [f64; 3], offset: f64, alpha: f64) -> F {
    matrix(|row, k| one(row, k) * factors[row], offset, alpha)
}
/// Every color mixed with its own gray.
fn desaturated(keep: f64) -> F {
    matrix(
        |row, k| keep * one(row, k) + (1. - keep) * REC709[k],
        0.,
        1.,
    )
}
/// The hue rotation of Filter Effects 1, `feColorMatrix` type `hueRotate`.
fn hue_rotation(angle: f64) -> F {
    let (sin, cos) = angle.sin_cos();
    let light = [0.213, 0.715, 0.072];
    let turned = [
        [-0.213, -0.715, 0.928],
        [0.143, 0.14, -0.283],
        [-0.787, 0.715, 0.072],
    ];
    matrix(
        |row, k| light[k] + cos * (one(row, k) - light[k]) + sin * turned[row][k],
        0.,
        1.,
    )
}

/// A SwiftUI filter in its own space. Apple documents what each does, not its numbers.
/// Measured on macOS 26 with `ImageRenderer` (docs/en/source-model.md, Drawings): a blur
/// or shadow radius is the standard deviation, the amounts are the matrices of the CSS
/// filter functions with the Rec. 709 luminance, and brightness adds its amount.
fn swift(v: &V) -> Read<F> {
    let kind = v.field("kind");
    let amount = number_or(v, "amount", 1.);
    let color = |v: Option<&V>, reason: &str| {
        v.and_then(crate::foundation::color::color)
            .map_or_else(|| unmodeled(reason), Ok)
    };
    Ok(match kind.and_then(V::text).unwrap_or_default() {
        "blur" if has_option(v, "opaque") => {
            return unmodeled("a blur whose result is opaque is not modeled");
        }
        "blur" => {
            let radius = number(v, "radius");
            blur(radius, radius)
        }
        "shadow" => {
            let color = color(v.field("color"), "a shadow whose color was not recorded")?;
            let blend = text_or(v, "blend", "source-over");
            if blend != "source-over" {
                return unmodeled(format!("a shadow with the blend {blend} is not modeled"));
            }
            // `disablesGroup` made no difference to any measured picture.
            F::Shadow {
                color,
                std_deviation: number_or(v, "radius", 0.),
                dx: number_or(v, "x", 0.),
                dy: number_or(v, "y", 0.),
                above: has_option(v, "shadowAbove"),
                only: has_option(v, "shadowOnly"),
                inverted: has_option(v, "invertsAlpha"),
            }
        }
        "colorMatrix" => {
            let Some(values) = list(v, "values").filter(|l| l.len() == 20) else {
                return unmodeled("a color matrix has 20 values");
            };
            let values = values
                .iter()
                .map(|n| n.number().unwrap_or(f64::NAN))
                .collect();
            F::ColorMatrix { values }
        }
        "colorMultiply" => {
            let by = color(
                v.field("color"),
                "a color multiplication whose color was not recorded",
            )?;
            let [r, g, b, a] = [1, 3, 5, 7].map(|at| f64::from(byte(&by, at)) / 255.);
            scaled([r, g, b], 0., a)
        }
        "brightness" => scaled([1.; 3], amount, 1.),
        "contrast" => scaled([amount; 3], 0.5 - amount / 2., 1.),
        "saturation" => desaturated(amount),
        "grayscale" => desaturated(1. - amount),
        "colorInvert" => scaled([1. - 2. * amount; 3], amount, 1.),
        "hueRotation" => hue_rotation(number(v, "angle")),
        "luminanceToAlpha" => {
            let mut values = vec![0.; 15];
            values.extend(REC709);
            values.extend([0., 0.]);
            F::ColorMatrix { values }
        }
        "alphaThreshold" => {
            let black = word("#000000");
            F::AlphaThreshold {
                min: number(v, "min"),
                max: number_or(v, "max", 1.),
                color: color(
                    Some(given(v, "color").unwrap_or(&black)),
                    "an alpha threshold whose color was not recorded",
                )?,
            }
        }
        _ => return unmodeled(format!("the filter {} is not modeled", said(kind))),
    })
}

/// Two digits of a color of the model.
pub fn byte(color: &str, at: usize) -> u8 {
    color
        .get(at..at + 2)
        .and_then(|s| u8::from_str_radix(s, 16).ok())
        .unwrap_or_default()
}

/// The state that an `addFilter` call leaves for the operations after it.
pub fn added(v: &V) -> Read<Steps> {
    let filter = part(v, "filter");
    let mut layer = Layer::plain();
    if text(filter, "kind") == Some("projectionTransform") {
        let Some(m) = project::flat(part(filter, "matrix")) else {
            return unmodeled("a projection has 9 values");
        };
        layer.projection = Some(m);
    } else {
        layer.local.push(swift(filter)?.into());
        if has_option(v, "linearColor") {
            layer.space = DrawColorSpace::SrgbLinear
        }
    }
    Ok(vec![Step::Filter(layer)])
}
