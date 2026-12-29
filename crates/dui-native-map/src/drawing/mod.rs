//! Resolved native drawing values, in source-model units.
mod apple_paths;
pub mod calls;
pub mod decoration;
pub mod foreground;
pub mod geometry;
mod gradient;
pub mod groups;
mod image;
pub mod inside;
pub mod layers;
mod mesh;
pub mod moves;
pub mod notch;
pub mod outlines;
pub mod particles;
pub mod parts;
pub mod path;
pub mod polygon;
pub mod shapes;
pub mod superellipse;
pub mod swift_mesh;

pub(crate) use gradient::{unit_gradient, unit_mask};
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
    selectors: &[],
    name: "drawing",
    controls: &[],
    groups: groups::GROUPS,
    kinds: &[
        ValueKind {
            name: "bezierDash",
            convert: |v, c| style(apple_paths::dash(v, c)),
        },
        ValueKind {
            name: "pathTrim",
            convert: |v, c| style(apple_paths::trim(v, c)),
        },
        ValueKind {
            name: "applePathRect",
            convert: |v, c| style(apple_paths::rectangle(v, c)),
        },
        ValueKind {
            name: "cgPathElements",
            convert: |v, c| style(apple_paths::elements(v, c)),
        },
        ValueKind {
            name: "givenOutline",
            convert: |v, c| {
                style(
                    v.filter(|_| *c.unit == crate::FactUnit::None)
                        .and_then(|v| outlines::given(&v.to_json())),
                )
            },
        },
        ValueKind {
            name: "pathOutline",
            convert: |v, c| {
                style(
                    v.filter(|_| *c.unit == crate::FactUnit::None)
                        .and_then(|v| {
                            outlines::path(
                                &v.to_json(),
                                option(c, "space") == Some("layer"),
                                option(c, "yAxis") == Some("down"),
                            )
                        }),
                )
            },
        },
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

fn only(input: &serde_json::Value, keys: &[&str]) -> bool {
    input
        .as_object()
        .is_some_and(|v| v.keys().all(|k| keys.contains(&k.as_str())))
}
