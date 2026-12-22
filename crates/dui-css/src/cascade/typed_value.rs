//! The model value of one longhand.

use super::container::names::container_name_idents;
use super::ident::css_wide_keyword;
use super::unresolved::raw_unresolved;
use crate::declaration::declaration;
use dui_core::source_model as m;

/// How a property's grammar consumes dimensionless numbers in math functions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MathNumberKind {
    /// `<integer>` only: number-typed calculations are valid and round to the
    /// nearest integer at the end of the conversion (CSS Values 4 §10.9).
    Integer,
    /// `<number>` only: number-typed calculations are valid as written.
    Number,
    /// The grammar accepts both a dimensionless number and a length or
    /// percentage, so either math result type is valid.
    NumberOrLength,
}

fn math_number_kind(css_property: &str) -> Option<MathNumberKind> {
    Some(match css_property {
        "z-index" | "order" | "orphans" | "widows" | "column-count" => MathNumberKind::Integer,
        "opacity" | "flex-grow" | "flex-shrink" | "font-weight" | "font-size-adjust" => {
            MathNumberKind::Number
        }
        "line-height" | "tab-size" => MathNumberKind::NumberOrLength,
        _ => return None,
    })
}

/// CSS Values and Units 4 §5.2: rounding to the nearest integer rounds in the
/// direction of +∞ when the fractional portion is exactly 0.5.
fn round_math_integer(value: f64) -> f64 {
    let rounded = (value + 0.5).floor();
    if rounded == 0.0 { 0.0 } else { rounded }
}

pub fn typed_value(css_property: &str, raw: &str) -> m::StyleValue {
    let raw = raw.trim();
    if raw.to_ascii_lowercase().contains("var(") {
        return raw_unresolved(
            raw,
            "CSS custom property depends on the element cascade environment",
        );
    }
    if css_property == "display"
        && let Some((_, value)) = crate::declaration::declaration(css_property, raw)
        && !matches!(value, m::StyleValue::Unresolved { .. })
    {
        return value;
    }
    if css_property == "vertical-align" && raw.eq_ignore_ascii_case("-webkit-baseline-middle") {
        return m::StyleValue::Keyword {
            value: "baseline-middle".into(),
        };
    }
    if css_property == "list-style-type"
        && let Some(text) = crate::syntax::decode_string_token(raw)
    {
        // A marker of its own text (CSS Lists 3 §3.4), in quotes as any text in a keyword.
        return m::StyleValue::Keyword {
            value: format!("\"{text}\""),
        };
    }
    // A logical corner shape has the grammar of the physical corner it competes with.
    let simple_property = crate::simple::logical_corner_shape(css_property).unwrap_or(css_property);
    if let Some((_, value)) = crate::simple::declaration(simple_property, raw) {
        return value;
    }
    if matches!(
        css_property,
        "grid-template-areas"
            | "text-indent"
            | "text-wrap-style"
            | "field-sizing"
            | "zoom"
            | "clip-path"
            | "clip"
            | "font-feature-settings"
            | "font-kerning"
            | "font-optical-sizing"
            | "font-stretch"
            | "font-variant-alternates"
            | "font-variant-caps"
            | "font-variant-east-asian"
            | "font-variant-emoji"
            | "font-variant-ligatures"
            | "font-variant-numeric"
            | "font-variant-position"
            | "font-variation-settings"
            | "font-width"
            | "text-decoration-line"
            | "text-decoration-color"
            | "text-decoration-style"
            | "text-decoration-thickness"
            | "text-underline-offset"
            | "text-underline-position"
            | "text-decoration-skip-ink"
            | "outline-width"
            | "outline-style"
            | "outline-color"
            | "outline-offset"
            | "fill"
            | "fill-opacity"
            | "stroke"
            | "stroke-width"
            | "stroke-linecap"
            | "stroke-linejoin"
            | "stroke-miterlimit"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "stroke-opacity"
            | "text-shadow"
            | "border-spacing"
            | "object-fit"
            | "object-position"
            | "mask-image"
            | "filter"
    ) && let Some((_, value)) = declaration(css_property, raw)
    {
        return value;
    }
    if css_property == "word-break" {
        let value = raw.to_ascii_lowercase();
        return if matches!(
            value.as_str(),
            "normal" | "break-all" | "keep-all" | "break-word"
        ) || css_wide_keyword(raw).is_some()
        {
            m::StyleValue::Keyword { value }
        } else {
            raw_unresolved(raw, "Unsupported word-break value")
        };
    }
    if css_property == "text-overflow" {
        if let Some(keyword) = css_wide_keyword(raw) {
            return m::StyleValue::Keyword {
                value: keyword.into(),
            };
        }
        let lower = raw.to_ascii_lowercase();
        if matches!(lower.as_str(), "clip" | "ellipsis") {
            return m::StyleValue::Keyword { value: lower };
        }
        let parts = crate::value::css_components(raw).unwrap_or_default();
        if parts.len() > 1 {
            return raw_unresolved(
                raw,
                "text-overflow two-edge values are not representable in the model",
            );
        }
        if raw.starts_with('\'') || raw.starts_with('"') {
            return raw_unresolved(
                raw,
                "text-overflow string requires proof that the fonts cover its glyphs",
            );
        }
        if lower == "fade" || lower.starts_with("fade(") {
            return raw_unresolved(raw, "text-overflow fade is not representable in the model");
        }
        return raw_unresolved(raw, "Unsupported text-overflow value");
    }
    if css_property == "container-type" {
        let value = raw.to_ascii_lowercase();
        return if matches!(value.as_str(), "normal" | "size" | "inline-size")
            || css_wide_keyword(raw).is_some()
        {
            m::StyleValue::Keyword { value }
        } else {
            raw_unresolved(raw, "Unsupported container-type value")
        };
    }
    if css_property == "container-name" {
        let lower = raw.to_ascii_lowercase();
        if lower == "none" || css_wide_keyword(raw).is_some() {
            return m::StyleValue::Keyword { value: lower };
        }
        return if let Some(names) = container_name_idents(raw) {
            m::StyleValue::Keyword {
                value: names.join(" "),
            }
        } else {
            raw_unresolved(raw, "Unsupported container-name value")
        };
    }
    if css_property == "box-shadow" {
        return box_shadow_typed_value(raw);
    }
    // The cascade composes these parts with the winning source; keep their checked text.
    if matches!(
        css_property,
        "border-image-slice" | "border-image-width" | "border-image-outset" | "border-image-repeat"
    ) {
        use crate::border_image as b;
        let valid = css_wide_keyword(raw).is_some()
            || match css_property {
                "border-image-slice" => b::parse_slice(raw).is_some(),
                "border-image-width" => b::parse_width(raw).is_some(),
                "border-image-outset" => b::parse_outset(raw).is_some(),
                _ => b::parse_repeat(raw).is_some(),
            };
        return if valid {
            m::StyleValue::Keyword {
                value: raw.trim().to_ascii_lowercase(),
            }
        } else {
            raw_unresolved(raw, &format!("Unsupported {css_property} value"))
        };
    }
    if matches!(
        css_property,
        "-webkit-mask-box-image-slice"
            | "-webkit-mask-box-image-width"
            | "-webkit-mask-box-image-outset"
            | "-webkit-mask-box-image-repeat"
    ) {
        use crate::border_image as b;
        let valid = css_wide_keyword(raw).is_some()
            || match css_property {
                "-webkit-mask-box-image-slice" => b::parse_slice(raw).is_some(),
                "-webkit-mask-box-image-width" => b::parse_width(raw).is_some(),
                "-webkit-mask-box-image-outset" => b::parse_outset(raw).is_some(),
                _ => b::parse_repeat(raw).is_some(),
            };
        return if valid {
            m::StyleValue::Keyword {
                value: raw.trim().to_ascii_lowercase(),
            }
        } else {
            raw_unresolved(raw, &format!("Unsupported {css_property} value"))
        };
    }
    let implicit_grid = matches!(
        css_property,
        "grid-auto-flow" | "grid-auto-columns" | "grid-auto-rows"
    );
    if implicit_grid && let Some(keyword) = css_wide_keyword(raw) {
        return m::StyleValue::Keyword {
            value: keyword.into(),
        };
    }
    let grid_line_property = matches!(
        css_property,
        "grid-column-start" | "grid-column-end" | "grid-row-start" | "grid-row-end"
    );
    let whole_math_function = crate::math::complete_math_function_value(raw);
    // The value of an individual transform property is an operation, so a lone math function
    // is not the plain length the generic path below makes of it.
    if whole_math_function && matches!(css_property, "translate" | "rotate" | "scale") {
        return declaration(css_property, raw)
            .map(|(_, value)| value)
            .filter(|value| !matches!(value, m::StyleValue::Unresolved { .. }))
            .unwrap_or_else(|| {
                raw_unresolved(
                    raw,
                    &format!("CSS {css_property} math does not reduce to one value and unit"),
                )
            });
    }
    if let Some((_, value)) = declaration(css_property, raw)
        && (!matches!(value, m::StyleValue::Unresolved { .. }) && !whole_math_function
            || grid_line_property
            || implicit_grid)
    {
        return value;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.contains("calc(")
        || lower.contains("clamp(")
        || lower.contains("min(")
        || lower.contains("max(")
    {
        let number_kind = math_number_kind(css_property);
        if (raw.starts_with("calc(")
            || raw.starts_with("min(")
            || raw.starts_with("max(")
            || raw.starts_with("clamp("))
            && let Some(value) =
                crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new())
        {
            match value {
                crate::evaluation::CalcValue::Length(length) => {
                    // A length-typed calculation is only valid where the property's
                    // grammar accepts a length. On `<integer>`/`<number>`-only
                    // properties fall through to the property-appropriate error.
                    if !matches!(
                        number_kind,
                        Some(MathNumberKind::Integer | MathNumberKind::Number)
                    ) {
                        return m::StyleValue::Length {
                            value: length.value,
                            unit: length.unit,
                        };
                    }
                }
                crate::evaluation::CalcValue::Number(value) => match number_kind {
                    Some(MathNumberKind::Integer) => {
                        return m::StyleValue::Number {
                            value: round_math_integer(value),
                        };
                    }
                    Some(MathNumberKind::Number | MathNumberKind::NumberOrLength) => {
                        return m::StyleValue::Number { value };
                    }
                    None => {}
                },
            }
        }
        // `<integer>`/`<number>`-only grammars reject length math outright; parsing
        // the text as a length here would invent a value the property cannot take.
        if !matches!(
            number_kind,
            Some(MathNumberKind::Integer | MathNumberKind::Number)
        ) && let Some(value) = crate::value::length(raw)
        {
            return value;
        }
        let reason = if whole_math_function {
            let expectation = match number_kind {
                Some(MathNumberKind::Integer | MathNumberKind::Number) => {
                    crate::math::MathTypeExpectation::Number
                }
                Some(MathNumberKind::NumberOrLength) | None => {
                    crate::math::MathTypeExpectation::LengthPercentage
                }
            };
            crate::math::typed_expression(raw, expectation)
                .err()
                .map_or(m::PENDING_CSS_CALCULATION.into(), |error| {
                    error.reason().to_owned()
                })
        } else {
            m::PENDING_CSS_CALCULATION.into()
        };
        return raw_unresolved(raw, &reason);
    }
    if css_property == "backdrop-filter"
        && let Some(inner) = raw.strip_prefix("blur(").and_then(|v| v.strip_suffix(')'))
        && let Some(value) = crate::value::length(inner)
    {
        return value;
    }
    if let Some(value) = crate::value::length(raw) {
        return value;
    }
    // A bare identifier such as "red" can also be a font family, an animation
    // name or an untyped custom property. Interpret it at the consuming property.
    let color_property = matches!(css_property, "color" | "fill" | "stroke")
        || (!css_property.starts_with("--") && css_property.ends_with("-color"));
    if (color_property
        || raw.eq_ignore_ascii_case("transparent")
        || raw.starts_with('#')
        || raw.contains('('))
        && let Some(value) = crate::value::color(raw)
    {
        return value;
    }
    if matches!(css_property, "font-family")
        && let Some(value) = crate::value::font_family_list(raw)
    {
        return m::StyleValue::Keyword { value };
    }
    if let Ok(value) = raw.parse::<f64>()
        && value.is_finite()
    {
        return m::StyleValue::Number { value };
    }
    if !raw.is_empty()
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return m::StyleValue::Keyword { value: raw.into() };
    }
    raw_unresolved(raw, "Cannot determine style value locally from built CSS")
}

/// Type a complete `box-shadow` list (CSS Backgrounds 3 §7.1) written in a built rule.
///
/// The model keeps `boxShadow` as the canonical serialized list documented in the source
/// model: every layer is an optional `inset`, two to four pixel lengths and one explicit
/// hex color, or the whole value is `none`. A layer outside that grammar keeps the whole
/// declaration unresolved, because dropping it would change the painted shadow stack:
/// an omitted color is `currentcolor` and font- or viewport-relative lengths depend on the
/// element, so neither is decided without the element cascade.
fn box_shadow_typed_value(raw: &str) -> m::StyleValue {
    if let Some(keyword) = css_wide_keyword(raw) {
        return m::StyleValue::Keyword {
            value: keyword.into(),
        };
    }
    let canonical = crate::evaluation::parse_box_shadow(raw, &std::collections::BTreeMap::new());
    let Some(canonical) = canonical else {
        return raw_unresolved(raw, "Unsupported box-shadow value");
    };
    if canonical == "none" {
        return m::StyleValue::Keyword { value: canonical };
    }
    let local_layer = |layer: &str| {
        let mut tokens = layer.split_ascii_whitespace().peekable();
        tokens.next_if_eq(&"inset");
        let tokens = tokens.collect::<Vec<_>>();
        let Some((color, lengths)) = tokens.split_last() else {
            return false;
        };
        color.starts_with('#')
            && (2..=4).contains(&lengths.len())
            && lengths.iter().all(|length| length.ends_with("px"))
    };
    if canonical.split(", ").all(local_layer) {
        m::StyleValue::Keyword { value: canonical }
    } else {
        raw_unresolved(
            raw,
            "box-shadow layer needs pixel lengths and an explicit color to resolve locally",
        )
    }
}
