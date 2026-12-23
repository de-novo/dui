//! Colours, backgrounds, masks, border images and filters.

use crate::value::color;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "color" => (P::Color, color(raw)),
        "background-image" => (
            P::FillLayers,
            crate::fill::parse_layers(raw).map(|layers| V::FillLayers { layers }),
        ),
        "background" => (
            P::FillLayers,
            crate::fill::parse_shorthand(raw).map(|layers| V::FillLayers { layers }),
        ),
        "mask-image" => (
            P::MaskLayers,
            crate::mask::parse_images(raw).map(|layers| V::FillLayers { layers }),
        ),
        "mask" => (
            P::MaskLayers,
            crate::mask::parse_shorthand(raw).map(|layers| V::FillLayers { layers }),
        ),
        "filter" => (
            P::Filter,
            crate::filter::parse(raw).map(|operations| V::Filters { operations }),
        ),
        "background-color" => (P::Background, color(raw)),
        "border-image" => (P::BorderImage, crate::border_image::shorthand_value(raw)),
        "border-image-source" => (P::BorderImage, {
            let [_, slice, width, outset, repeat] =
                crate::border_image::LONGHANDS.map(|(_, initial)| initial);
            crate::border_image::compose([raw, slice, width, outset, repeat])
        }),
        // The other parts take effect only together with the winning source, which the
        // cascade decides separately.
        "border-image-slice"
        | "border-image-width"
        | "border-image-outset"
        | "border-image-repeat" => (
            P::BorderImage,
            Some(V::Unresolved {
                text: raw.into(),
                reason: "a border-image part applies only to the cascade's winning source".into(),
                refinement: None,
            }),
        ),
        "-webkit-mask-box-image" => (P::MaskBorder, crate::mask_border::shorthand_value(raw)),
        "-webkit-mask-box-image-source" => (P::MaskBorder, {
            let [_, slice, width, outset, repeat] =
                crate::mask_border::LONGHANDS.map(|(_, initial)| initial);
            crate::mask_border::compose([raw, slice, width, outset, repeat])
        }),
        // As for border images, the other parts apply to the cascade's winning source.
        "-webkit-mask-box-image-slice"
        | "-webkit-mask-box-image-width"
        | "-webkit-mask-box-image-outset"
        | "-webkit-mask-box-image-repeat" => (
            P::MaskBorder,
            Some(V::Unresolved {
                text: raw.into(),
                reason: "a mask-box-image part applies only to the cascade's winning source".into(),
                refinement: None,
            }),
        ),
        "-webkit-box-reflect" => (P::Reflection, crate::reflection::parse(raw)),
        "border-color" => (P::BorderColor, color(raw)),
        _ => return None,
    })
}
