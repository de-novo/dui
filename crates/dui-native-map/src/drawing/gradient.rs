use super::{fill, layer, length, option, read};
use crate::{FactValue, foundation::register::KindContext};
use dui_core::source_model as sm;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Gradient {
    begin: Point,
    end: Point,
    colors: Vec<[u8; 4]>,
    stops: Option<Vec<f64>>,
    #[serde(default = "clamp")]
    tile_mode: String,
}

fn clamp() -> String {
    "clamp".into()
}

impl Gradient {
    /// A line off either centre axis needs box geometry we do not have.
    fn line(&self, alignment: bool) -> Option<(f64, f64, f64)> {
        let center = if alignment { 0. } else { 0.5 };
        let adjust = |n: f64| if alignment { (n + 1.) / 2. } else { n };
        let oriented = |a: f64, b: f64, forward, reverse| {
            if a < b {
                Some((forward, adjust(a), adjust(b)))
            } else if a > b {
                Some((reverse, 1. - adjust(a), 1. - adjust(b)))
            } else {
                None
            }
        };
        if self.begin.x == center && self.end.x == center {
            oriented(self.begin.y, self.end.y, 180., 0.)
        } else if self.begin.y == center && self.end.y == center {
            oriented(self.begin.x, self.end.x, 90., 270.)
        } else {
            None
        }
    }
}

/// Opacity masks ignore RGB. A normal fill needs opaque stops, because the
/// platforms disagree on interpolation of translucent colours.
pub(super) fn axis(
    value: Option<&FactValue>,
    context: &KindContext<'_>,
    mask: bool,
) -> Option<sm::StyleValue> {
    convert(
        read(value?)?,
        option(context, "coordinates") == Some("alignment"),
        mask,
    )
}

pub(crate) fn unit_mask(value: &FactValue) -> Option<FactValue> {
    let fill = convert(read(value)?, false, true)?;
    serde_json::from_slice(&serde_json::to_vec(&fill).ok()?).ok()
}

pub(crate) fn unit_gradient(v: serde_json::Value) -> Option<serde_json::Value> {
    serde_json::to_value(convert(serde_json::from_value(v).ok()?, false, false)?).ok()
}

pub(super) fn aligned(v: &serde_json::Value) -> Option<serde_json::Value> {
    let gradient = serde_json::from_value(v.clone()).ok()?;
    serde_json::to_value(convert(gradient, true, false)?).ok()
}

fn convert(g: Gradient, alignment: bool, mask: bool) -> Option<sm::StyleValue> {
    let count = g.colors.len();
    if count < 2 || g.tile_mode != "clamp" {
        return None;
    }
    if let Some(stops) = &g.stops
        && (stops.len() != count
            || stops.iter().any(|v| !(0.0..=1.).contains(v))
            || stops.windows(2).any(|w| w[0] > w[1]))
    {
        return None;
    }
    let (angle, from, to) = g.line(alignment)?;
    let even = g.stops.is_none() && from == 0. && to == 1.;
    let mut stops = Vec::with_capacity(count);
    for (k, mut rgba) in g.colors.into_iter().enumerate() {
        if mask {
            rgba[..3].fill(0)
        } else if rgba[3] != 255 {
            return None;
        }
        let t = g
            .stops
            .as_ref()
            .map_or_else(|| k as f64 / (count - 1) as f64, |list| list[k]);
        let start =
            (!even).then(|| length((from + t * (to - from)) * 100., sm::LengthUnit::Percent));
        stops.push(sm::FillColorStop {
            color: format!("#{:08x}", u32::from_be_bytes(rgba)),
            start,
            end: None,
            hint: None,
        });
    }
    Some(fill(layer(sm::FillPaint::LinearGradient {
        angle,
        stops,
        corner: None,
        repeating: false,
        interpolation: None,
    })))
}
