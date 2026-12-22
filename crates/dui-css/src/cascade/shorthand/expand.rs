//! Expands any declaration to the longhands it sets.

use super::background::parse_background;
use super::border::{color_like, parse_border_parts, parse_outline_parts};
use super::flex::parse_flex;
use super::font::{parse_font, parse_font_variant};
use super::list_style::parse_list_style;
use super::targets::shorthand_targets;
use super::text_decoration::parse_text_decoration;
use super::words::{css_words, fixed_shape_var_shorthand, four_sides, longhand};
use crate::cascade::container::names::container_shorthand_parts;
use crate::cascade::ident::css_wide_keyword;
use crate::cascade::property_name::css_property;
use crate::cascade::typed_value::typed_value;
use crate::cascade::unresolved::{raw_unresolved, unresolved_declaration};
use crate::legacy::LegacyValue;
use dui_core::source_model as m;
use std::collections::BTreeSet;

pub fn expand_declaration(
    name: &str,
    value: &str,
    important: bool,
    from: m::StyleSource,
) -> m::BuiltCssDeclaration {
    let (name, legacy) = crate::legacy::standard_declaration(name, value);
    let value = match &legacy {
        LegacyValue::Standard(value) => value.as_ref(),
        LegacyValue::Unsupported(reason) => {
            return unresolved_declaration(name, value, reason, important, from);
        }
        LegacyValue::Invalid => {
            return unresolved_declaration(
                name,
                value,
                "Invalid value for a legacy CSS property",
                important,
                from,
            );
        }
    };
    // An empty value never matches a standard property's grammar, so the declaration is
    // invalid at parse time (CSS Syntax 3 §5.4.6, CSS Cascade 4 §3). Keep the evidence
    // as unresolved with the declaration text, never as an empty value.
    if !name.starts_with("--") && value.trim().is_empty() {
        let text = if from.text.trim().is_empty() {
            format!("{name}:")
        } else {
            from.text.clone()
        };
        return unresolved_declaration(
            name,
            &text,
            "Empty CSS declaration value is invalid",
            important,
            from,
        );
    }
    let mut longhands = Vec::new();
    let mut resets = Vec::new();
    let sides = ["top", "right", "bottom", "left"];
    let push_shorthand_failure = |longhands: &mut Vec<_>, properties: &[String]| {
        for property in properties {
            longhands.push(m::BuiltCssLonghand {
                css_property: property.clone(),
                value: raw_unresolved(value, "Cannot decompose CSS shorthand locally"),
            });
        }
    };
    if let Some(targets) = shorthand_targets(name) {
        // `font` resets `font-language-override` per CSS Fonts 4 §3.1, but no part of the
        // pipeline can consume that property at any value: emitting its undecomposed entry
        // only falsely degraded every element whose font shorthand cannot be expanded
        // locally. A direct author declaration still surfaces through the ordinary
        // unmodeled-evidence path.
        let consumable = |property: &str| name != "font" || property != "font-language-override";
        let opaque = css_wide_keyword(value).is_none() && value.contains("var(");
        if let Some(keyword) = css_wide_keyword(value) {
            for property in targets.iter().copied().filter(|p| consumable(p)) {
                longhands.push(longhand(property, keyword));
            }
            return m::BuiltCssDeclaration {
                css_property: name.into(),
                important,
                longhands,
                omitted_longhand_resets: resets,
                from,
            };
        }
        if opaque && !fixed_shape_var_shorthand(name, value) {
            let reason =
                "CSS custom property substitution is required before shorthand decomposition";
            // CSS Backgrounds 3 §4.4: whatever the variable holds, `border` resets the border
            // image. A lone `var()` can still become a CSS-wide keyword, which would not.
            let resets_border_image = name == "border" && css_words(value).len() > 1;
            // `font` resets `font-size-adjust` in the same way.
            let resets_size_adjust = name == "font" && css_words(value).len() > 1;
            for property in targets.iter().copied().filter(|p| consumable(p)) {
                if resets_border_image
                    && let Some((_, initial)) = crate::border_image::LONGHANDS
                        .iter()
                        .find(|(longhand, _)| *longhand == property)
                {
                    resets.push(longhand(property, initial));
                    continue;
                }
                if resets_size_adjust && property == "font-size-adjust" {
                    resets.push(longhand(property, "none"));
                    continue;
                }
                longhands.push(m::BuiltCssLonghand {
                    css_property: property.into(),
                    value: raw_unresolved(value, reason),
                });
            }
            return m::BuiltCssDeclaration {
                css_property: name.into(),
                important,
                longhands,
                omitted_longhand_resets: resets,
                from,
            };
        }
    }
    match name {
        "padding" | "margin" | "inset" => {
            if let Some(values) = four_sides(value) {
                for (index, side) in sides.iter().enumerate() {
                    let property = match name {
                        "inset" => side.to_string(),
                        _ => format!("{name}-{side}"),
                    };
                    longhands.push(longhand(&property, values[index]));
                }
            } else {
                let properties: Vec<String> = sides
                    .iter()
                    .map(|side| {
                        if name == "inset" {
                            side.to_string()
                        } else {
                            format!("{name}-{side}")
                        }
                    })
                    .collect();
                push_shorthand_failure(&mut longhands, &properties);
            }
        }
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block" | "inset-inline"
        | "inset-block" => {
            let words = css_words(value);
            let logical = if name.contains("inline") {
                ["inline-start", "inline-end"]
            } else if name.starts_with("inset") {
                ["block-start", "block-end"]
            } else {
                ["top", "bottom"]
            };
            let base = if name.starts_with("padding") {
                "padding"
            } else if name.starts_with("margin") {
                "margin"
            } else {
                "inset"
            };
            for (index, part) in logical.iter().enumerate() {
                let property = format!("{base}-{part}");
                let token = words
                    .get(index)
                    .copied()
                    .or_else(|| words.first().copied())
                    .unwrap_or(value);
                longhands.push(longhand(&property, token));
            }
        }
        "grid-template" => match crate::value::grid_template_shorthand(value) {
            Ok(parts) => {
                longhands.push(m::BuiltCssLonghand {
                    css_property: "grid-template-columns".into(),
                    value: parts.columns,
                });
                longhands.push(m::BuiltCssLonghand {
                    css_property: "grid-template-rows".into(),
                    value: parts.rows,
                });
                longhands.push(m::BuiltCssLonghand {
                    css_property: "grid-template-areas".into(),
                    value: parts.areas,
                });
            }
            Err(reason) => {
                for property in [
                    "grid-template-columns",
                    "grid-template-rows",
                    "grid-template-areas",
                ] {
                    longhands.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: raw_unresolved(value, reason),
                    });
                }
            }
        },
        "grid" => match crate::value::grid_shorthand(value) {
            Ok(parts) => {
                for (property, typed) in [
                    ("grid-template-columns", parts.columns),
                    ("grid-template-rows", parts.rows),
                    ("grid-template-areas", parts.areas),
                    ("grid-auto-flow", parts.auto_flow),
                    ("grid-auto-columns", parts.auto_columns),
                    ("grid-auto-rows", parts.auto_rows),
                ] {
                    longhands.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: typed,
                    });
                }
            }
            Err(reason) => {
                for property in [
                    "grid-template-columns",
                    "grid-template-rows",
                    "grid-template-areas",
                    "grid-auto-flow",
                    "grid-auto-columns",
                    "grid-auto-rows",
                ] {
                    longhands.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: raw_unresolved(value, reason),
                    });
                }
            }
        },
        "grid-column" | "grid-row" => {
            let (start_property, end_property) = if matches!(name, "grid-column") {
                ("grid-column-start", "grid-column-end")
            } else {
                ("grid-row-start", "grid-row-end")
            };
            if let Some([start, end]) = crate::value::grid_line_pair(value) {
                longhands.push(longhand(start_property, start));
                longhands.push(longhand(end_property, end));
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[start_property.into(), end_property.into()],
                );
            }
        }
        "grid-area" => {
            if let Some(lines) = crate::value::grid_area_lines(value) {
                for (property, token) in [
                    ("grid-row-start", lines[0]),
                    ("grid-column-start", lines[1]),
                    ("grid-row-end", lines[2]),
                    ("grid-column-end", lines[3]),
                ] {
                    longhands.push(longhand(property, token));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "grid-row-start".into(),
                        "grid-column-start".into(),
                        "grid-row-end".into(),
                        "grid-column-end".into(),
                    ],
                );
            }
        }
        "columns" => {
            if let Some(parts) = crate::value::columns_shorthand(name, value) {
                for (property, typed) in parts {
                    let css = css_property(property).unwrap_or("column-width");
                    longhands.push(m::BuiltCssLonghand {
                        css_property: css.into(),
                        value: typed,
                    });
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &["column-width".into(), "column-count".into()],
                );
            }
        }
        // CSS Fragmentation 3 §3.4: `page-break-inside` is a legacy shorthand of
        // `break-inside` that accepts only `auto | avoid`; engines parse
        // `-webkit-column-break-inside` with the same grammar. Any other value is not a
        // `break-inside` value of this declaration, so it never becomes one.
        "page-break-inside" | "-webkit-column-break-inside" => {
            let keyword = value.trim().to_ascii_lowercase();
            if matches!(keyword.as_str(), "auto" | "avoid") {
                longhands.push(longhand("break-inside", &keyword));
            } else {
                longhands.push(m::BuiltCssLonghand {
                    css_property: "break-inside".into(),
                    value: raw_unresolved(
                        value,
                        "A legacy break-inside shorthand accepts only auto | avoid",
                    ),
                });
            }
        }
        "gap" | "grid-gap" => {
            let words = css_words(value);
            if (1..=2).contains(&words.len()) {
                let row = words[0];
                let column = words.get(1).copied().unwrap_or(row);
                longhands.push(longhand("row-gap", row));
                longhands.push(longhand("column-gap", column));
            } else {
                push_shorthand_failure(&mut longhands, &["row-gap".into(), "column-gap".into()]);
            }
        }
        "marker" => {
            for property in ["marker-start", "marker-mid", "marker-end"] {
                longhands.push(longhand(property, value.trim()));
            }
        }
        "overflow" => {
            let words = css_words(value);
            if (1..=2).contains(&words.len()) {
                let x = words[0];
                let y = words.get(1).copied().unwrap_or(x);
                longhands.push(longhand("overflow-x", x));
                longhands.push(longhand("overflow-y", y));
            } else {
                push_shorthand_failure(&mut longhands, &["overflow-x".into(), "overflow-y".into()]);
            }
        }
        "border-radius" => {
            if let Some(values) = four_sides(value.split('/').next().unwrap_or(value).trim()) {
                for (index, corner) in ["top-left", "top-right", "bottom-right", "bottom-left"]
                    .iter()
                    .enumerate()
                {
                    longhands.push(longhand(&format!("border-{corner}-radius"), values[index]));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "border-top-left-radius".into(),
                        "border-top-right-radius".into(),
                        "border-bottom-right-radius".into(),
                        "border-bottom-left-radius".into(),
                    ],
                );
            }
        }
        "border-width" | "border-style" | "border-color" => {
            if let Some(values) = four_sides(value) {
                let part = name.strip_prefix("border-").unwrap_or(name);
                longhands.push(longhand(name, value));
                for (index, side) in sides.iter().enumerate() {
                    longhands.push(longhand(&format!("border-{side}-{part}"), values[index]));
                }
            } else {
                longhands.push(longhand(name, value));
            }
        }
        name if name == "border"
            || matches!(
                name,
                "border-top" | "border-right" | "border-bottom" | "border-left"
            ) =>
        {
            let parts = parse_border_parts(value);
            let Some(parts) = parts else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
                return m::BuiltCssDeclaration {
                    css_property: name.into(),
                    important,
                    longhands,
                    omitted_longhand_resets: resets,
                    from,
                };
            };
            let (width, style, color) = (parts.width, parts.style, parts.color);
            let side = if name == "border" {
                None
            } else {
                name.strip_prefix("border-").map(str::to_owned)
            };
            let target_sides: Vec<String> = side.map_or_else(
                || sides.iter().map(|s| s.to_string()).collect(),
                |s| vec![s],
            );
            let explicit = [
                ("width", width, "medium"),
                ("style", style, "none"),
                ("color", color, "currentcolor"),
            ];
            for side in target_sides {
                for (part, found, initial) in explicit {
                    let property = format!("border-{side}-{part}");
                    if let Some(token) = found {
                        longhands.push(longhand(&property, token));
                    } else {
                        resets.push(m::BuiltCssLonghand {
                            css_property: property,
                            value: typed_value(part, initial),
                        });
                    }
                }
            }
            if name == "border" {
                for (property, initial) in crate::border_image::LONGHANDS {
                    resets.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: typed_value(property, initial),
                    });
                }
            }
        }
        name if matches!(
            name,
            "border-inline-width"
                | "border-block-width"
                | "border-inline-style"
                | "border-block-style"
                | "border-inline-color"
                | "border-block-color"
        ) =>
        {
            let axis = if name.contains("-inline-") {
                "inline"
            } else {
                "block"
            };
            let part = name.rsplit('-').next().unwrap_or(name);
            let valid = |word: &str| {
                let lower = word.to_ascii_lowercase();
                match part {
                    "width" => {
                        crate::value::border_width_keyword_px(&lower).is_some()
                            || crate::value::length(word).is_some()
                    }
                    "style" => matches!(
                        lower.as_str(),
                        "none"
                            | "hidden"
                            | "dotted"
                            | "dashed"
                            | "solid"
                            | "double"
                            | "groove"
                            | "ridge"
                            | "inset"
                            | "outset"
                    ),
                    _ => color_like(word),
                }
            };
            let words = css_words(value);
            if (1..=2).contains(&words.len()) && words.iter().all(|word| valid(word)) {
                let start = words[0];
                let end = words.get(1).copied().unwrap_or(start);
                longhands.push(longhand(&format!("border-{axis}-start-{part}"), start));
                longhands.push(longhand(&format!("border-{axis}-end-{part}"), end));
            } else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
            }
        }
        name if matches!(
            name,
            "border-inline-start"
                | "border-inline-end"
                | "border-block-start"
                | "border-block-end"
                | "border-inline"
                | "border-block"
        ) =>
        {
            let parts = parse_border_parts(value);
            let Some(parts) = parts else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
                return m::BuiltCssDeclaration {
                    css_property: name.into(),
                    important,
                    longhands,
                    omitted_longhand_resets: resets,
                    from,
                };
            };
            let target_sides: Vec<&str> = match name {
                "border-inline-start" => vec!["inline-start"],
                "border-inline-end" => vec!["inline-end"],
                "border-block-start" => vec!["block-start"],
                "border-block-end" => vec!["block-end"],
                "border-inline" => vec!["inline-start", "inline-end"],
                _ => vec!["block-start", "block-end"],
            };
            let explicit = [
                ("width", parts.width, "medium"),
                ("style", parts.style, "none"),
                ("color", parts.color, "currentcolor"),
            ];
            for side in target_sides {
                for (part, found, initial) in explicit {
                    let property = format!("border-{side}-{part}");
                    if let Some(token) = found {
                        longhands.push(longhand(&property, token));
                    } else {
                        resets.push(m::BuiltCssLonghand {
                            css_property: property,
                            value: typed_value(part, initial),
                        });
                    }
                }
            }
        }
        "outline" => {
            let targets = ["outline-width", "outline-style", "outline-color"];
            let Some(parts) = parse_outline_parts(value) else {
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
                return m::BuiltCssDeclaration {
                    css_property: name.into(),
                    important,
                    longhands,
                    omitted_longhand_resets: resets,
                    from,
                };
            };
            let explicit = [
                ("outline-width", parts.width, "medium"),
                ("outline-style", parts.style, "none"),
                ("outline-color", parts.color, "auto"),
            ];
            for (property, found, initial) in explicit {
                if let Some(token) = found {
                    longhands.push(longhand(property, token));
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: typed_value(property, initial),
                    });
                }
            }
        }
        "flex" => {
            if let Some([grow, shrink, basis]) = parse_flex(value) {
                longhands.push(longhand("flex-grow", grow));
                longhands.push(longhand("flex-shrink", shrink));
                longhands.push(longhand("flex-basis", basis));
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "flex-grow".into(),
                        "flex-shrink".into(),
                        "flex-basis".into(),
                    ],
                );
            }
        }
        "flex-flow" => {
            if let Some((direction, wrap)) = crate::value::flex_flow(value) {
                if let Some(v) = direction {
                    longhands.push(longhand("flex-direction", v));
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: "flex-direction".into(),
                        value: typed_value("flex-direction", "row"),
                    });
                }
                if let Some(v) = wrap {
                    longhands.push(longhand("flex-wrap", v));
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: "flex-wrap".into(),
                        value: typed_value("flex-wrap", "nowrap"),
                    });
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &["flex-direction".into(), "flex-wrap".into()],
                );
            }
        }
        "place-items" | "place-self" | "place-content" => {
            let (first, second) = match name {
                "place-items" => ("align-items", "justify-items"),
                "place-self" => ("align-self", "justify-self"),
                _ => ("align-content", "justify-content"),
            };
            let words = css_words(value);
            let parsed: Option<(&str, &str)> = match words.as_slice() {
                [one] => Some((*one, *one)),
                [first_value, second_value] => Some((*first_value, *second_value)),
                _ => None,
            }
            .filter(|(first_value, second_value)| {
                crate::value::alignment_keyword(first, first_value).is_some()
                    && crate::value::alignment_keyword(second, second_value).is_some()
            });
            if let Some((first_value, second_value)) = parsed {
                longhands.push(longhand(first, first_value));
                longhands.push(longhand(second, second_value));
            } else {
                push_shorthand_failure(&mut longhands, &[first.into(), second.into()]);
            }
        }
        "font-variant" => {
            if let Some(parts) = parse_font_variant(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(),
                );
            }
        }
        "font" => {
            if let Some(parts) = parse_font(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
                // CSS Fonts 4 §3.1 resets every font sub-property not written by the
                // shorthand. The reset evidence stays for the properties this model
                // consumes; the font-language-override reset is not emitted because no
                // part of the pipeline can consume that property at any value: at its
                // initial value the entry only falsely degraded every font-shorthand
                // element as unmodeled, while a direct author declaration still surfaces
                // through the ordinary unmodeled-evidence path.
                for (property, initial) in [
                    ("font-size-adjust", "none"),
                    ("font-feature-settings", "normal"),
                    ("font-kerning", "auto"),
                    ("font-optical-sizing", "auto"),
                    ("font-variant-alternates", "normal"),
                    ("font-variant-east-asian", "normal"),
                    ("font-variant-emoji", "normal"),
                    ("font-variant-ligatures", "normal"),
                    ("font-variant-numeric", "normal"),
                    ("font-variant-position", "normal"),
                    ("font-variation-settings", "normal"),
                ] {
                    resets.push(m::BuiltCssLonghand {
                        css_property: property.into(),
                        value: typed_value(property, initial),
                    });
                }
            } else {
                let targets = shorthand_targets(name).unwrap_or_default();
                push_shorthand_failure(
                    &mut longhands,
                    &targets
                        .iter()
                        .filter(|property| **property != "font-language-override")
                        .map(|v| (*v).to_owned())
                        .collect::<Vec<_>>(),
                );
            }
        }
        // CSS Containment 3 §4.3: `<'container-name'> [ / <'container-type'> ]?` where the
        // omitted longhand resets to its initial value like every shorthand expansion.
        "container" => {
            if let Some(keyword) = css_wide_keyword(value) {
                longhands.push(longhand("container-name", keyword));
                longhands.push(longhand("container-type", keyword));
            } else if let Some((names, type_)) = container_shorthand_parts(value) {
                let names = if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(" ")
                };
                longhands.push(longhand("container-name", &names));
                longhands.push(longhand("container-type", &type_));
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &["container-name".into(), "container-type".into()],
                );
            }
        }
        "list-style" => {
            if let Some(parts) = parse_list_style(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "list-style-type".into(),
                        "list-style-position".into(),
                        "list-style-image".into(),
                    ],
                );
            }
        }
        "text-decoration" => {
            if let Some(parts) = parse_text_decoration(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "text-decoration-line".into(),
                        "text-decoration-style".into(),
                        "text-decoration-color".into(),
                        "text-decoration-thickness".into(),
                    ],
                );
            }
        }
        "border-image" => {
            if let Some(parts) = crate::border_image::split_shorthand(value) {
                for ((property, initial), part) in crate::border_image::LONGHANDS.iter().zip(parts)
                {
                    match part {
                        Some(token) => longhands.push(longhand(property, &token)),
                        None => resets.push(m::BuiltCssLonghand {
                            css_property: (*property).into(),
                            value: typed_value(property, initial),
                        }),
                    }
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &crate::border_image::LONGHANDS.map(|(name, _)| name.to_owned()),
                );
            }
        }
        "-webkit-mask-box-image" => {
            if let Some(parts) = crate::border_image::split_shorthand(value) {
                for (index, ((property, initial), part)) in
                    crate::mask_border::LONGHANDS.iter().zip(parts).enumerate()
                {
                    match part {
                        // The shorthand keeps the middle slice.
                        Some(token)
                            if index == 1 && !token.to_ascii_lowercase().contains("fill") =>
                        {
                            longhands.push(longhand(property, &format!("{token} fill")))
                        }
                        Some(token) => longhands.push(longhand(property, &token)),
                        None => resets.push(m::BuiltCssLonghand {
                            css_property: (*property).into(),
                            value: typed_value(property, initial),
                        }),
                    }
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &crate::mask_border::LONGHANDS.map(|(name, _)| name.to_owned()),
                );
            }
        }
        "background" => {
            if let Some(parts) = parse_background(value) {
                let explicit: BTreeSet<String> = parts
                    .iter()
                    .map(|(property, _)| (*property).to_owned())
                    .collect();
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
                for (property, initial) in [
                    ("background-color", "transparent"),
                    ("background-image", "none"),
                    ("background-size", "auto"),
                    ("background-position", "0% 0%"),
                    ("background-repeat", "repeat"),
                    ("background-origin", "padding-box"),
                    ("background-clip", "border-box"),
                ] {
                    if !explicit.contains(property) {
                        resets.push(m::BuiltCssLonghand {
                            css_property: property.into(),
                            value: typed_value(property, initial),
                        });
                    }
                }
            } else {
                push_shorthand_failure(
                    &mut longhands,
                    &[
                        "background-color".into(),
                        "background-image".into(),
                        "background-position".into(),
                        "background-size".into(),
                        "background-repeat".into(),
                        "background-origin".into(),
                        "background-clip".into(),
                    ],
                );
            }
        }
        "mask" => {
            if let Some(parts) = crate::mask::shorthand_longhands(value) {
                for (property, token) in parts {
                    longhands.push(longhand(property, &token));
                }
            } else {
                push_shorthand_failure(&mut longhands, &crate::mask::LONGHANDS.map(str::to_owned));
            }
        }
        "text-wrap" => {
            let mut mode: Option<String> = None;
            let mut wrap_style: Option<String> = None;
            let mut valid = true;
            for word in css_words(value) {
                let keyword = word.to_ascii_lowercase();
                match keyword.as_str() {
                    "wrap" | "nowrap" => {
                        if mode.replace(keyword).is_some() {
                            valid = false;
                            break;
                        }
                    }
                    "auto" | "balance" | "stable" | "pretty" | "avoid-short-last-line" => {
                        if wrap_style.replace(keyword).is_some() {
                            valid = false;
                            break;
                        }
                    }
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if !valid || (mode.is_none() && wrap_style.is_none()) {
                push_shorthand_failure(
                    &mut longhands,
                    &["text-wrap-mode".into(), "text-wrap-style".into()],
                );
            } else {
                if let Some(mode) = mode {
                    longhands.push(longhand("text-wrap-mode", &mode));
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: "text-wrap-mode".into(),
                        value: m::StyleValue::Keyword {
                            value: "wrap".into(),
                        },
                    });
                }
                if let Some(wrap_style) = wrap_style {
                    let value = if wrap_style == "avoid-short-last-line" {
                        m::StyleValue::Unresolved {
                            text: wrap_style.clone(),
                            reason: "text-wrap-style line selection is not representable".into(),
                            refinement: None,
                        }
                    } else {
                        typed_value("text-wrap-style", &wrap_style)
                    };
                    longhands.push(m::BuiltCssLonghand {
                        css_property: "text-wrap-style".into(),
                        value,
                    });
                } else {
                    resets.push(m::BuiltCssLonghand {
                        css_property: "text-wrap-style".into(),
                        value: m::StyleValue::Keyword {
                            value: "greedy".into(),
                        },
                    });
                }
            }
        }
        "transform-origin" => {
            // Two model longhands share this one CSS declaration. Keep the declaration
            // atomically as cascade evidence; expansion projects it into each axis only
            // after the winning declaration and custom properties are known.
            let reason = if value.contains("var(") && css_wide_keyword(value).is_none() {
                "CSS custom property substitution is required before shorthand decomposition"
            } else {
                "CSS multi-model property requires cascade-time axis projection"
            };
            longhands.push(m::BuiltCssLonghand {
                css_property: "transform-origin".into(),
                value: raw_unresolved(value, reason),
            });
        }
        "-webkit-appearance" => longhands.push(longhand("appearance", value)),
        _ if crate::simple_shorthand::targets(name).is_some() => {
            match crate::simple_shorthand::expand(name, value) {
                Some(parts) => {
                    for (property, part) in parts {
                        if let Some(part) = part {
                            longhands.push(longhand(property, &part));
                        } else if let Some(facts) = crate::property_values::facts(property) {
                            resets.push(longhand(property, &facts.initial));
                        }
                    }
                }
                None => {
                    let properties: Vec<String> = crate::simple_shorthand::targets(name)
                        .unwrap_or_default()
                        .iter()
                        .map(|target| (*target).to_owned())
                        .collect();
                    push_shorthand_failure(&mut longhands, &properties);
                }
            }
        }
        _ => longhands.push(longhand(name, value)),
    }
    if longhands.is_empty() {
        longhands.push(m::BuiltCssLonghand {
            css_property: name.into(),
            value: raw_unresolved(value, "Cannot decompose CSS shorthand locally"),
        });
    }
    m::BuiltCssDeclaration {
        css_property: name.into(),
        important,
        longhands,
        omitted_longhand_resets: resets,
        from,
    }
}
