//! The light colour of SVG lighting filters.
//!
//! Filter Effects 1 §15.11: `lighting-color` is converted into the colour space of the
//! primitive, `linearRGB` unless `color-interpolation-filters` says otherwise, before it
//! lights the surface. Chrome does so (measured: `feDiffuseLighting` with a distant light at
//! elevation 50 and `lighting-color: #ff8000` gives rgb(227 113 0)). The SVG rasterizer uses
//! the colour's sRGB values as linear ones, so the colour is handed to it already in linear
//! light.

use super::style_values::Values;
use crate::RValue;
use serde_json::{Value, json};

/// The value the rasterizer gets for `property` of the element `tag`.
pub(super) fn in_filter_space(tag: &str, property: &str, value: Value, computed: &Values) -> Value {
    let lit = matches!(tag, "feDiffuseLighting" | "feSpecularLighting");
    if !lit || property != "filterLightingColor" || !linear(computed) {
        return value;
    }
    match value["value"].as_str().and_then(crate::parse_color) {
        Some(color) => json!({"kind": "color", "value": format!("#{:08x}", to_linear(color))}),
        None => value,
    }
}

fn linear(computed: &Values) -> bool {
    match computed.get("filterColorSpace") {
        Some(RValue::Keyword(space)) => dui_layout::filters_in_linear_light(space),
        // The initial value is `linear-srgb`.
        _ => true,
    }
}

/// An `0xRRGGBBAA` colour with its sRGB channels replaced by their linear values.
fn to_linear(color: u32) -> u32 {
    let [red, green, blue, alpha] = color.to_be_bytes();
    let channel = |byte: u8| {
        let c = f32::from(byte) / 255.0;
        let linear = if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        };
        (linear * 255.0).round() as u8
    };
    u32::from_be_bytes([channel(red), channel(green), channel(blue), alpha])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lighting_colour_is_handed_over_in_linear_light() {
        // Chrome: #ff8000 lights a grey surface rgb(227 113 0); as linear light 0x80 is 55.
        assert_eq!(to_linear(0xff8000ff), 0xff3700ff);
        let color = json!({"kind": "color", "value": "#ff8000ff"});
        let linear = Values::new();
        let out = in_filter_space(
            "feDiffuseLighting",
            "filterLightingColor",
            color.clone(),
            &linear,
        );
        assert_eq!(out["value"], "#ff3700ff");
        // In sRGB, and on other elements or properties, the colour is unchanged.
        let srgb = Values::from([("filterColorSpace".into(), RValue::Keyword("srgb".into()))]);
        let kept = in_filter_space(
            "feDiffuseLighting",
            "filterLightingColor",
            color.clone(),
            &srgb,
        );
        assert_eq!(kept, color);
        assert_eq!(
            in_filter_space("feFlood", "filterFloodColor", color.clone(), &linear),
            color
        );
    }
}
