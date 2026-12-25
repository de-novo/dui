//! Resolved native drawing values, in source-model units.
mod gradient;
mod image;
mod mesh;
pub mod path;
pub mod shapes;
pub mod superellipse;
pub use image::{image_paint, particle_image};
pub use mesh::compose_mesh;

use crate::foundation::{
    fact::FactValue,
    reason::Reason,
    register::{Area, Converted, KindContext, ValueKind},
};
use dui_core::source_model as sm;
use serde::de::DeserializeOwned;

pub static AREA: Area = Area {
    name: "drawing",
    controls: &[],
    groups: &[],
    kinds: &[
        ValueKind {
            name: "unitRect",
            convert: |v, c| style(image::rectangle(v, c)),
        },
        ValueKind {
            name: "replicatorStep",
            convert: |v, c| style(image::step(v, c)),
        },
        ValueKind {
            name: "axisGradient",
            convert: |v, c| style(gradient::axis(v, c, false)),
        },
        ValueKind {
            name: "alphaGradient",
            convert: |v, c| style(gradient::axis(v, c, true)),
        },
    ],
};

fn style(value: Option<sm::StyleValue>) -> Converted {
    value.map_or(
        Converted::Unconverted(Reason::UnresolvedValue),
        Converted::Value,
    )
}

fn option<'a>(context: &'a KindContext<'_>, key: &str) -> Option<&'a str> {
    context.rule.rest.get(key)?.text()
}

fn read<T: DeserializeOwned>(value: &FactValue) -> Option<T> {
    serde_json::from_value(value.to_json()).ok()
}

fn length(value: f64, unit: sm::LengthUnit) -> sm::LengthSum {
    sm::Length { value, unit }.into()
}

fn layer(paint: sm::FillPaint) -> sm::FillLayer {
    sm::FillLayer {
        paint,
        size: None,
        position: None,
        repeat: None,
        clip: None,
        origin: None,
        mode: None,
        composite: None,
        blend_mode: None,
        resolution: None,
        filter: vec![],
    }
}

fn fill(layer: sm::FillLayer) -> sm::StyleValue {
    sm::StyleValue::FillLayers {
        layers: vec![layer],
    }
}
