use super::{fill, layer, length, option, read};
use crate::{
    FactUnit, FactValue,
    foundation::{number::six_decimals as short, register::KindContext},
};
use dui_core::source_model as sm;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

const EPS: f64 = 1e-9;

fn share(value: f64) -> sm::LengthSum {
    length(short(value * 100.), sm::LengthUnit::Percent)
}

/// Normalize the origin once, then use the same four edges for crop and slice.
pub(super) fn rectangle(value: Option<&FactValue>, c: &KindContext<'_>) -> Option<sm::StyleValue> {
    if *c.unit != FactUnit::None {
        return None;
    }
    let Rect {
        x,
        y,
        width,
        height,
    } = read(value?)?;
    let y = if option(c, "yAxis") == Some("down") {
        y
    } else {
        1. - y - height
    };
    let (right, bottom) = (1. - x - width, 1. - y - height);
    if [x, y, width, height, right, bottom]
        .iter()
        .any(|n| *n < -EPS)
    {
        return None;
    }
    if [x, y, width - 1., height - 1.]
        .iter()
        .all(|n| n.abs() <= EPS)
    {
        return Some(sm::StyleValue::Keyword {
            value: "none".into(),
        });
    }
    match option(c, "aspect")? {
        "crop" if width > EPS && height > EPS => {
            let xywh = sm::ClipShapeXywhRect {
                x: share(x),
                y: share(y),
                width: share(width),
                height: share(height),
                round: None,
            };
            let shape = sm::ClipShape::Xywh(sm::ClipShapeXywh { xywh });
            Some(sm::StyleValue::ClipShape {
                clips: vec![sm::ClipShapeClip {
                    shape,
                    reference_box: None,
                }],
            })
        }
        "slice" => {
            let side = |n| sm::NineSliceAmount::Length(share(n));
            let slice = Box::new(sm::NineSliceEdges {
                top: side(y),
                right: side(right),
                bottom: side(bottom),
                left: side(x),
            });
            let stretch = sm::ImageSliceRepeat::Stretch;
            Some(sm::StyleValue::ImageSlice {
                slice,
                repeat: sm::ImageSliceRepeatAxes {
                    x: stretch,
                    y: stretch,
                },
            })
        }
        _ => None,
    }
}

/// A replicator can express a translation, a turn and uniform scale only.
pub(super) fn step(value: Option<&FactValue>, c: &KindContext<'_>) -> Option<sm::StyleValue> {
    if *c.unit != FactUnit::None {
        return None;
    }
    let m: [f64; 16] = read(value?)?;
    let [a, b, _, _, d, e, _, _, _, _, _, _, x, y, _, _] = m;
    let tolerance = 1e-6;
    if [2, 3, 6, 7, 8, 9, 11, 14]
        .iter()
        .any(|&i| m[i].abs() > tolerance)
        || [m[10] - 1., m[15] - 1., d + b, e - a]
            .iter()
            .any(|n| n.abs() > tolerance)
    {
        return None;
    }
    let scale = a.hypot(b);
    if scale <= tolerance {
        return None;
    }
    let sign = if option(c, "yAxis") == Some("down") {
        1.
    } else {
        -1.
    };
    let dp = |n| sm::StyleValue::Length {
        value: short(n),
        unit: sm::LengthUnit::Dp,
    };
    match option(c, "aspect")? {
        "x" => Some(dp(x)),
        "y" => Some(dp(sign * y)),
        "turn" => Some(sm::StyleValue::Number {
            value: short(sign * b.atan2(a) * 180. / std::f64::consts::PI),
        }),
        "scale" => Some(sm::StyleValue::Number {
            value: short(scale),
        }),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Image {
    path: String,
    width: f64,
    height: f64,
    #[serde(default = "one")]
    scale: f64,
}

fn one() -> f64 {
    1.
}

#[derive(Deserialize)]
struct Paint {
    image: Image,
    part: Rect,
    scale: f64,
}

const WHOLE: [f64; 4] = [0., 0., 1., 1.];

/// The source rectangle's origin is a fraction of the distance between
/// the first and last pixel centres. Its extent uses the full pixel count.
pub fn image_paint(value: &FactValue) -> Option<sm::StyleValue> {
    let Paint { image, part, scale } = read(value)?;
    if [
        image.width,
        image.height,
        image.scale,
        part.width,
        part.height,
        scale,
    ]
    .iter()
    .any(|n| *n <= 0.)
    {
        return None;
    }
    let factor = scale / image.scale;
    let dp = |n| length(short(n), sm::LengthUnit::Dp);
    let axis = |pos: f64, count: f64| {
        let n = short(pos * (count - 1.) * factor);
        sm::FillAxisPosition {
            alignment: 0.,
            offset: (n != 0.).then(|| dp(n)),
        }
    };
    let shares = [part.x, part.y, part.width, part.height];
    let mut tile = layer(sm::FillPaint::Image {
        reference: sm::FillImageReference::Project { path: image.path },
        part: (shares != WHOLE).then_some(shares),
    });
    tile.size = Some(sm::FillSize::Explicit {
        width: Some(dp(part.width * image.width * factor)),
        height: Some(dp(part.height * image.height * factor)),
    });
    tile.position = Some(sm::FillPosition {
        x: axis(part.x, image.width),
        y: axis(part.y, image.height),
    });
    tile.repeat = Some(sm::FillRepeat {
        x: sm::FillRepeatMode::Repeat,
        y: sm::FillRepeatMode::Repeat,
    });
    tile.origin = Some(sm::FillBox::BorderBox);
    Some(fill(tile))
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Filter {
    Nearest,
    #[default]
    Linear,
    Trilinear,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sampling {
    #[serde(default = "whole")]
    contents_rect: [f64; 4],
    #[serde(default)]
    magnification_filter: Filter,
    #[serde(default)]
    minification_filter: Filter,
    pixels: Option<[f64; 2]>,
}

fn whole() -> [f64; 4] {
    WHOLE
}

/// Only a reduced image reads the smaller levels of a mipmap.
pub fn particle_image(value: &FactValue) -> Option<sm::ParticlePicture> {
    use sm::DrawInterpolation as Mode;
    let FactValue::List(pair) = value else {
        return None;
    };
    let [picture, given] = pair.as_slice() else {
        return None;
    };
    let asset = picture.field("asset")?.text()?.to_owned();
    let sampling: Sampling = read(given)?;
    let part = sampling.contents_rect;
    if part[2] <= 0. || part[3] <= 0. {
        return None;
    }
    let enlarged = match sampling.magnification_filter {
        Filter::Nearest => Mode::None,
        Filter::Linear | Filter::Trilinear => Mode::Low,
    };
    let reduced = match sampling.minification_filter {
        Filter::Nearest => Mode::None,
        Filter::Linear => Mode::Low,
        Filter::Trilinear => Mode::Medium,
    };
    let pixels = sampling.pixels.filter(|_| enlarged != reduced);
    let image = sm::DrawImageSource::Asset {
        asset,
        execution: None,
    };
    Some(sm::ParticlePicture {
        image,
        part,
        pixels,
        enlarged,
        reduced,
    })
}
