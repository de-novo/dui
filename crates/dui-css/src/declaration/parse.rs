//! Parses one declaration of a style block into its model value.

use super::display::display_value;
use super::font_shaping::{
    feature_map, font_feature_settings_value, font_variant_alternates_value,
    font_variant_east_asian_value, font_variant_ligatures_value, font_variant_numeric_value,
    font_variation_settings_value, font_width_value, simple_font_keyword_value,
};
use super::grid::{grid_template_value, grid_tracks, numeric_or_calc_length};
use super::keyword::{css_wide_keyword, keyword_value};
use super::list_style_image::list_style_image_value;
use super::object_position::object_position_value;
use super::outline::{
    outline_color_value, outline_offset_value, outline_style_value, outline_width_value,
};
use super::scrollbar::{scrollbar_color_value, scrollbar_gutter_value};
use super::text_decoration::{
    decoration_unresolved, text_decoration_color_value, text_decoration_line_value,
    text_decoration_thickness_value, text_underline_offset_value, text_underline_position_value,
};
use super::text_indent::text_indent_value;
use super::zoom::zoom_value;
use crate::value::{color, length, spacing, spacing_value};
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub fn declaration(name: &str, raw: &str) -> Option<(Vec<P>, V)> {
    if let Some((property, value)) = crate::simple::declaration(name, raw) {
        return Some((vec![property], value));
    }
    if let Some(mapped) = crate::value::flex_keyword(name, Some(raw), raw) {
        return Some(mapped);
    }
    let (props, value) = if let Some(prop) = crate::value::size_property(name) {
        (vec![prop], crate::value::size_value(prop, raw))
    } else if let Some(props) = spacing(name) {
        (props.to_vec(), spacing_value(name, raw))
    } else {
        match name {
            "grid-auto-flow" => {
                let value = raw.trim().to_ascii_lowercase();
                (
                    vec![P::GridAutoFlow],
                    matches!(value.as_str(), "row" | "column").then_some(V::Keyword { value }),
                )
            }
            "grid-auto-columns" | "grid-auto-rows" => {
                // Implicit tracks cycle as written. They do not accept repeat() or line names.
                let axis = if name == "grid-auto-columns" {
                    P::GridAutoColumns
                } else {
                    P::GridAutoRows
                };
                (
                    vec![axis],
                    crate::value::grid_tracks(&raw.to_ascii_lowercase()),
                )
            }
            "grid-template-columns" => return grid_template_value(raw),
            "grid-template-rows" => {
                return grid_tracks(raw).map(|value| (vec![P::GridTemplateRows], value));
            }
            "grid-template-areas" => {
                return Some((
                    vec![P::GridTemplateAreas],
                    crate::value::grid_template_areas(raw),
                ));
            }
            "font-feature-settings" => {
                return Some((vec![P::FontFeatures], font_feature_settings_value(raw)));
            }
            "font-variation-settings" => {
                return Some((
                    vec![P::FontVariationAxes],
                    font_variation_settings_value(raw),
                ));
            }
            "font-variant-ligatures" => {
                return Some((vec![P::FontFeatures], font_variant_ligatures_value(raw)));
            }
            "font-variant-numeric" => {
                return Some((vec![P::FontFeatures], font_variant_numeric_value(raw)));
            }
            "font-variant-east-asian" => {
                return Some((vec![P::FontFeatures], font_variant_east_asian_value(raw)));
            }
            "font-variant-alternates" => {
                return Some((vec![P::FontFeatures], font_variant_alternates_value(raw)));
            }
            "font-width" | "font-stretch" => {
                return Some((vec![P::FontVariationAxes], font_width_value(raw)));
            }
            "font-variant-caps" => {
                return Some((
                    vec![P::FontFeatures],
                    match simple_font_keyword_value(
                        raw,
                        "font-variant-caps",
                        &[
                            "normal",
                            "small-caps",
                            "all-small-caps",
                            "petite-caps",
                            "all-petite-caps",
                            "unicase",
                            "titling-caps",
                        ],
                    ) {
                        V::Keyword { ref value } => match value.as_str() {
                            "small-caps" => feature_map(&[("smcp", 1)]),
                            "all-small-caps" => feature_map(&[("c2sc", 1), ("smcp", 1)]),
                            "petite-caps" => feature_map(&[("pcap", 1)]),
                            "all-petite-caps" => feature_map(&[("c2pc", 1), ("pcap", 1)]),
                            "unicase" => feature_map(&[("unic", 1)]),
                            "titling-caps" => feature_map(&[("titl", 1)]),
                            value => V::Keyword {
                                value: value.into(),
                            },
                        },
                        value => value,
                    },
                ));
            }
            "font-variant-position" => {
                return Some((
                    vec![P::FontFeatures],
                    match simple_font_keyword_value(
                        raw,
                        "font-variant-position",
                        &["normal", "sub", "super"],
                    ) {
                        V::Keyword { ref value } => match value.as_str() {
                            "sub" => feature_map(&[("subs", 1)]),
                            "super" => feature_map(&[("sups", 1)]),
                            value => V::Keyword {
                                value: value.into(),
                            },
                        },
                        value => value,
                    },
                ));
            }
            "font-variant-emoji" => {
                return Some((
                    vec![P::FontFeatures],
                    simple_font_keyword_value(
                        raw,
                        "font-variant-emoji",
                        &["normal", "text", "emoji", "unicode"],
                    ),
                ));
            }
            "font-kerning" => {
                return Some((
                    vec![P::FontFeatures],
                    simple_font_keyword_value(raw, "font-kerning", &["auto", "normal", "none"]),
                ));
            }
            "font-optical-sizing" => {
                return Some((
                    vec![P::FontVariationAxes],
                    simple_font_keyword_value(raw, "font-optical-sizing", &["auto", "none"]),
                ));
            }
            "font-weight" => (
                vec![P::FontWeight],
                raw.parse::<f64>()
                    .ok()
                    .filter(|v| (1.0..=1000.0).contains(v))
                    .map(|value| V::Number { value }),
            ),
            "order" => (
                vec![P::Order],
                raw.trim().parse::<i32>().ok().map(|n| V::Number {
                    value: f64::from(n),
                }),
            ),
            // A plain `0` is an integer here, not a length.
            "z-index" if raw.trim().parse::<i32>().is_ok() => (
                vec![P::ZIndex],
                raw.trim().parse::<i32>().ok().map(|n| V::Number {
                    value: f64::from(n),
                }),
            ),
            "isolation" => (
                vec![P::Isolation],
                keyword_value(raw, &[("auto", "auto"), ("isolate", "isolate")]),
            ),
            "clip-path" => (vec![P::ClipShape], crate::clip::clip_path_value(raw)),
            "clip" => (vec![P::ClipShape], crate::clip::legacy_clip_value(raw)),
            "shape-outside" => (vec![P::WrapShape], crate::wrap_shape::value(raw)),
            "object-view-box" => (vec![P::ImageCrop], crate::image_crop::value(raw)),
            "border-shape" => (vec![P::BoxShape], crate::box_shape::value(raw)),
            "fill" => (vec![P::FillPaint], Some(crate::paint::paint_value(raw))),
            "stroke" => (vec![P::StrokePaint], Some(crate::paint::paint_value(raw))),
            "fill-opacity" => (
                vec![P::FillOpacity],
                Some(crate::paint::paint_opacity_value(raw)),
            ),
            "stroke-opacity" => (
                vec![P::StrokeOpacity],
                Some(crate::paint::paint_opacity_value(raw)),
            ),
            "stroke-width" => (
                vec![P::StrokeWidth],
                Some(crate::paint::stroke_width_or_offset_value(raw, true)),
            ),
            "stroke-dashoffset" => (
                vec![P::StrokeDashOffset],
                Some(crate::paint::stroke_width_or_offset_value(raw, false)),
            ),
            "stroke-linecap" => (
                vec![P::StrokeLineCap],
                Some(crate::paint::stroke_linecap_value(raw)),
            ),
            "stroke-linejoin" => (
                vec![P::StrokeLineJoin],
                Some(crate::paint::stroke_linejoin_value(raw)),
            ),
            "stroke-miterlimit" => (
                vec![P::StrokeMiterlimit],
                Some(crate::paint::stroke_miterlimit_value(raw)),
            ),
            "stroke-dasharray" => (
                vec![P::StrokeDashArray],
                Some(crate::paint::stroke_dasharray_value(raw)),
            ),
            "text-shadow" => (
                vec![P::TextShadow],
                css_wide_keyword(raw)
                    .map(|value| V::Keyword { value })
                    .or_else(|| crate::evaluation::text_shadow(raw)),
            ),
            "word-spacing" => (vec![P::WordSpacing], crate::value::word_spacing(raw)),
            "letter-spacing" => (vec![P::LetterSpacing], crate::value::letter_spacing(raw)),
            "line-height" => (vec![P::LineHeight], crate::value::line_height(raw)),
            "gap" => (vec![P::Gap], crate::value::uniform_gap(raw)),
            "column-count" => (
                vec![P::ColumnCount],
                if raw.trim().eq_ignore_ascii_case("auto") {
                    Some(V::Keyword {
                        value: "auto".into(),
                    })
                } else {
                    raw.trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|value| value.is_finite() && *value >= 1.0 && value.fract() == 0.0)
                        .map(|value| V::Number { value })
                },
            ),
            "column-width" => (
                vec![P::ColumnWidth],
                if raw.trim().eq_ignore_ascii_case("auto") {
                    Some(V::Keyword {
                        value: "auto".into(),
                    })
                } else {
                    length(raw).filter(|value| {
                    crate::value::nonnegative_length(value)
                        && !matches!(value, V::Length { unit, .. } if *unit == m::LengthUnit::Percent)
                })
                },
            ),
            "column-fill" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::ColumnFill],
                    matches!(lower.as_str(), "auto" | "balance" | "balance-all")
                        .then(|| V::Keyword { value: lower }),
                )
            }
            "column-span" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::ColumnSpan],
                    matches!(lower.as_str(), "none" | "all").then(|| V::Keyword { value: lower }),
                )
            }
            "break-inside" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::BreakInside],
                    matches!(
                        lower.as_str(),
                        "auto" | "avoid" | "avoid-page" | "avoid-column" | "avoid-region"
                    )
                    .then(|| V::Keyword { value: lower }),
                )
            }
            // CSS Fragmentation 3 §3.4: the legacy shorthands accept only `auto | avoid`.
            "page-break-inside" | "-webkit-column-break-inside" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::BreakInside],
                    matches!(lower.as_str(), "auto" | "avoid").then(|| V::Keyword { value: lower }),
                )
            }
            "grid-column-start" => (
                vec![P::GridColumnStart],
                crate::value::grid_line_value(raw, false),
            ),
            "grid-column-end" => (
                vec![P::GridColumnEnd],
                crate::value::grid_line_value(raw, true),
            ),
            "grid-row-start" => (
                vec![P::GridRowStart],
                crate::value::grid_line_value(raw, false),
            ),
            "grid-row-end" => (
                vec![P::GridRowEnd],
                crate::value::grid_line_value(raw, true),
            ),
            "text-decoration-line" => (
                vec![P::TextDecorationLine],
                Some(text_decoration_line_value(raw)),
            ),
            "text-decoration-color" => (
                vec![P::TextDecorationColor],
                Some(text_decoration_color_value(raw)),
            ),
            "text-decoration-style" => (
                vec![P::TextDecorationStyle],
                Some(
                    keyword_value(
                        raw,
                        &[
                            ("solid", "solid"),
                            ("double", "double"),
                            ("dotted", "dotted"),
                            ("dashed", "dashed"),
                            ("wavy", "wavy"),
                        ],
                    )
                    .unwrap_or_else(|| {
                        decoration_unresolved(raw, "Unsupported text-decoration-style value")
                    }),
                ),
            ),
            "text-decoration-thickness" => (
                vec![P::TextDecorationThickness],
                Some(text_decoration_thickness_value(raw)),
            ),
            "text-underline-offset" => (
                vec![P::TextUnderlineOffset],
                Some(text_underline_offset_value(raw)),
            ),
            "text-underline-position" => (
                vec![P::TextUnderlinePosition],
                Some(text_underline_position_value(raw)),
            ),
            "text-decoration-skip-ink" => (
                vec![P::TextDecorationSkipInk],
                Some(
                    keyword_value(raw, &[("auto", "auto"), ("none", "none"), ("all", "all")])
                        .unwrap_or_else(|| {
                            decoration_unresolved(raw, "Unsupported text-decoration-skip-ink value")
                        }),
                ),
            ),
            "color" => (vec![P::Color], color(raw)),
            "background-image" => (
                vec![P::FillLayers],
                crate::fill::parse_layers(raw).map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "background" => (
                vec![P::FillLayers],
                crate::fill::parse_shorthand(raw)
                    .map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "mask-image" => (
                vec![P::MaskLayers],
                crate::mask::parse_images(raw).map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "mask" => (
                vec![P::MaskLayers],
                crate::mask::parse_shorthand(raw)
                    .map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "filter" => (
                vec![P::Filter],
                crate::filter::parse(raw).map(|operations| m::StyleValue::Filters { operations }),
            ),
            "background-color" => (vec![P::Background], color(raw)),
            "border-image" => (
                vec![P::BorderImage],
                crate::border_image::shorthand_value(raw),
            ),
            "border-image-source" => (vec![P::BorderImage], {
                let [_, slice, width, outset, repeat] =
                    crate::border_image::LONGHANDS.map(|(_, initial)| initial);
                crate::border_image::compose([raw, slice, width, outset, repeat])
            }),
            // The other parts take effect only together with the winning source, which the
            // cascade decides separately.
            "border-image-slice"
            | "border-image-width"
            | "border-image-outset"
            | "border-image-repeat" => {
                return Some((
                    vec![P::BorderImage],
                    V::Unresolved {
                        text: raw.into(),
                        reason: "a border-image part applies only to the cascade's winning source"
                            .into(),
                        refinement: None,
                    },
                ));
            }
            "-webkit-mask-box-image" => (
                vec![P::MaskBorder],
                crate::mask_border::shorthand_value(raw),
            ),
            "-webkit-mask-box-image-source" => (vec![P::MaskBorder], {
                let [_, slice, width, outset, repeat] =
                    crate::mask_border::LONGHANDS.map(|(_, initial)| initial);
                crate::mask_border::compose([raw, slice, width, outset, repeat])
            }),
            // As for border images, the other parts apply to the cascade's winning source.
            "-webkit-mask-box-image-slice"
            | "-webkit-mask-box-image-width"
            | "-webkit-mask-box-image-outset"
            | "-webkit-mask-box-image-repeat" => {
                return Some((
                    vec![P::MaskBorder],
                    V::Unresolved {
                        text: raw.into(),
                        reason:
                            "a mask-box-image part applies only to the cascade's winning source"
                                .into(),
                        refinement: None,
                    },
                ));
            }
            "-webkit-box-reflect" => (vec![P::Reflection], crate::reflection::parse(raw)),
            "border-color" => (vec![P::BorderColor], color(raw)),
            "outline-width" => (vec![P::OutlineWidth], Some(outline_width_value(raw))),
            "outline-style" => (vec![P::OutlineStyle], Some(outline_style_value(raw))),
            "outline-color" => (vec![P::OutlineColor], Some(outline_color_value(raw))),
            "outline-offset" => (vec![P::OutlineOffset], Some(outline_offset_value(raw))),
            "flex-grow" => (vec![P::Grow], crate::value::grow_factor(raw)),
            "flex-shrink" => (vec![P::Shrink], crate::value::grow_factor(raw)),
            "translate" => (
                vec![P::Transform],
                crate::value::translate_value(raw, numeric_or_calc_length),
            ),
            "rotate" => (vec![P::Transform], crate::value::rotate_value(raw)),
            "scale" => (vec![P::Transform], crate::value::scale_value(raw)),
            "transform" => (
                vec![P::Transform],
                crate::value::transform_value(raw, numeric_or_calc_length),
            ),
            "aspect-ratio" => (vec![P::AspectRatio], crate::value::aspect_ratio(raw)),
            "text-indent" => (vec![P::TextIndent], Some(text_indent_value(raw))),
            "text-wrap-style" => (
                vec![P::LineBreakStrategy],
                keyword_value(
                    raw,
                    &[
                        ("auto", "greedy"),
                        // CSS Text 4 §6.2: `stable` differs from `auto` only while text is
                        // edited, so a static line layout is the greedy one.
                        ("stable", "greedy"),
                        ("balance", "balance"),
                        ("pretty", "pretty"),
                    ],
                ),
            ),
            "field-sizing" => (
                vec![P::FieldSizing],
                keyword_value(raw, &[("fixed", "fixed"), ("content", "content")]),
            ),
            "scrollbar-width" => (
                vec![P::ScrollbarWidth],
                keyword_value(raw, &[("auto", "auto"), ("thin", "thin"), ("none", "none")]),
            ),
            "scrollbar-color" => (vec![P::ScrollbarColor], scrollbar_color_value(raw)),
            "scrollbar-gutter" => (vec![P::ScrollbarGutter], scrollbar_gutter_value(raw)),
            "zoom" => (vec![P::Zoom], Some(zoom_value(raw))),
            "object-fit" => (
                vec![P::ReplacedContentFit],
                keyword_value(
                    raw,
                    &[
                        ("fill", "fill"),
                        ("contain", "contain"),
                        ("cover", "cover"),
                        ("none", "none"),
                        ("scale-down", "scale-down"),
                    ],
                ),
            ),
            "object-position" => (
                vec![P::ReplacedContentPosition],
                Some(object_position_value(raw)),
            ),
            "appearance" | "-webkit-appearance" => (
                vec![P::Appearance],
                matches!(raw, "none" | "auto" | "textfield" | "menulist" | "button")
                    .then(|| V::Keyword { value: raw.into() }),
            ),
            "display" => (vec![P::Display], Some(display_value(raw))),
            "list-style-image" => (vec![P::ListStyleImage], Some(list_style_image_value(raw))),
            "list-style-position" => (
                vec![P::ListStylePosition],
                keyword_value(raw, &[("inside", "inside"), ("outside", "outside")]),
            ),
            "visibility" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::Visibility],
                    matches!(lower.as_str(), "visible" | "hidden" | "collapse")
                        .then(|| V::Keyword { value: lower }),
                )
            }
            "tab-size" => {
                let trimmed = raw.trim();
                let parsed = if let Ok(value) = trimmed.parse::<f64>()
                    && value.is_finite()
                    && value >= 0.0
                {
                    Some(V::Number { value })
                } else {
                    length(trimmed).filter(|v| match v {
                        V::Length { value, unit } => {
                            value.is_finite() && *value >= 0.0 && *unit != m::LengthUnit::Percent
                        }
                        V::Clamp {
                            min,
                            preferred,
                            max,
                        } => {
                            min.value >= 0.0
                                && preferred.value >= 0.0
                                && max.value >= 0.0
                                && min.unit != m::LengthUnit::Percent
                                && preferred.unit != m::LengthUnit::Percent
                                && max.unit != m::LengthUnit::Percent
                        }
                        _ => false,
                    })
                };
                (vec![P::TabSize], parsed)
            }
            "table-layout" => (
                vec![P::TableLayout],
                keyword_value(raw, &[("auto", "auto"), ("fixed", "fixed")]),
            ),
            "border-spacing" => (vec![P::BorderSpacing], crate::value::border_spacing(raw)),
            "opacity" => (
                vec![P::Opacity],
                raw.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(|value| V::Number { value }),
            ),
            _ => {
                let props = match name {
                    "font-size" => vec![P::FontSize],
                    "border-radius" => vec![P::BorderRadius],
                    _ => return None,
                };
                let value = if raw == "0" {
                    Some(V::Length {
                        value: 0.,
                        unit: m::LengthUnit::Px,
                    })
                } else {
                    length(raw)
                };
                (props, value)
            }
        }
    };
    Some((
        props,
        value.unwrap_or_else(|| V::Unresolved {
            text: raw.into(),
            reason: "Unsupported CSS value".into(),
            refinement: None,
        }),
    ))
}
