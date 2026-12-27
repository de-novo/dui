//! The model value of one longhand.

use super::container::names::container_name_idents;
use super::unresolved::raw_unresolved;
use crate::css_text::css_wide_keyword;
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

pub(super) fn longhand(css_property: &str, raw: &str) -> m::BuiltCssLonghand {
    m::BuiltCssLonghand {
        css_property: css_property.into(),
        value: typed_value(css_property, raw),
    }
}

pub fn typed_value(css_property: &str, raw: &str) -> m::StyleValue {
    let raw = raw.trim();
    if raw.to_ascii_lowercase().contains("var(") {
        return raw_unresolved(
            raw,
            "CSS custom property depends on the element cascade environment",
        );
    }
    if let Some(value) = specific_value(css_property, raw) {
        return value;
    }
    if let Some(value) = declared_value(css_property, raw) {
        return value;
    }
    if css_property == "backdrop-filter"
        && let Some(operations) = crate::filter::backdrop(raw)
    {
        return m::StyleValue::Filters { operations };
    }
    let lower = raw.to_ascii_lowercase();
    if ["calc(", "clamp(", "min(", "max("]
        .iter()
        .any(|function| lower.contains(function))
    {
        return math_value(css_property, raw);
    }
    if css_property == "backdrop-filter"
        && let Some(inner) = raw.strip_prefix("blur(").and_then(|v| v.strip_suffix(')'))
        && let Some(value) = crate::value::length(inner)
    {
        return value;
    }
    general_value(css_property, raw)
}

/// The value of a property whose grammar decides the whole text on its own.
fn specific_value(css_property: &str, raw: &str) -> Option<m::StyleValue> {
    // Even transparent is a case-sensitive counter name here, never a color.
    if matches!(
        css_property,
        "counter-reset" | "counter-set" | "counter-increment"
    ) && crate::syntax::is_css_ident_with_escapes(raw)
    {
        return Some(m::StyleValue::Keyword { value: raw.into() });
    }
    if css_property == "white-space" && css_wide_keyword(raw).is_none() {
        return Some(match crate::value::white_space::shorthand(raw) {
            Some(keyword) => m::StyleValue::Keyword {
                value: keyword.into(),
            },
            None => raw_unresolved(raw, "White-space combination has no model keyword"),
        });
    }
    if css_property == "display"
        && let Some((_, value)) = declaration(css_property, raw)
        && !matches!(value, m::StyleValue::Unresolved { .. })
    {
        return Some(value);
    }
    if css_property == "vertical-align" && raw.eq_ignore_ascii_case("-webkit-baseline-middle") {
        return Some(m::StyleValue::Keyword {
            value: "baseline-middle".into(),
        });
    }
    if css_property == "list-style-type"
        && let Some(text) = crate::syntax::decode_string_token(raw)
    {
        // A marker of its own text (CSS Lists 3 §3.4), in quotes as any text in a keyword.
        return Some(m::StyleValue::Keyword {
            value: format!("\"{text}\""),
        });
    }
    // A logical corner shape has the grammar of the physical corner it competes with.
    let simple_property = crate::simple::logical_corner_shape(css_property).unwrap_or(css_property);
    if let Some((_, value)) = crate::simple::declaration(simple_property, raw) {
        return Some(value);
    }
    if declaration_is_final(css_property)
        && let Some((_, value)) = declaration(css_property, raw)
    {
        return Some(value);
    }
    let lower = raw.to_ascii_lowercase();
    match css_property {
        "word-break" => {
            let valid = matches!(
                lower.as_str(),
                "normal" | "break-all" | "keep-all" | "break-word" | "auto-phrase"
            );
            Some(checked_keyword(css_property, raw, valid))
        }
        "container-type" => {
            let valid = matches!(lower.as_str(), "normal" | "size" | "inline-size");
            Some(checked_keyword(css_property, raw, valid))
        }
        "container-name" => Some(container_name(raw)),
        "text-overflow" => Some(text_overflow(raw)),
        "box-shadow" => Some(box_shadow_typed_value(raw)),
        _ => border_image_part(css_property, raw),
    }
}

/// The lower-case text when it is `valid` or a css-wide keyword.
fn checked_keyword(css_property: &str, raw: &str, valid: bool) -> m::StyleValue {
    if valid || css_wide_keyword(raw).is_some() {
        m::StyleValue::Keyword {
            value: raw.to_ascii_lowercase(),
        }
    } else {
        raw_unresolved(raw, &format!("Unsupported {css_property} value"))
    }
}

/// Properties whose declaration parser has the last word, an unresolved one included.
fn declaration_is_final(css_property: &str) -> bool {
    matches!(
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
    )
}

fn text_overflow(raw: &str) -> m::StyleValue {
    if let Some(keyword) = css_wide_keyword(raw) {
        return m::StyleValue::Keyword {
            value: keyword.into(),
        };
    }
    let lower = raw.to_ascii_lowercase();
    if matches!(lower.as_str(), "clip" | "ellipsis") {
        return m::StyleValue::Keyword { value: lower };
    }
    let edges = crate::value::css_components(raw).unwrap_or_default();
    let reason = if edges.len() > 1 {
        "text-overflow two-edge values are not representable in the model"
    } else if raw.starts_with('\'') || raw.starts_with('"') {
        "text-overflow string requires proof that the fonts cover its glyphs"
    } else if lower == "fade" || lower.starts_with("fade(") {
        "text-overflow fade is not representable in the model"
    } else {
        "Unsupported text-overflow value"
    };
    raw_unresolved(raw, reason)
}

fn container_name(raw: &str) -> m::StyleValue {
    if raw.eq_ignore_ascii_case("none") || css_wide_keyword(raw).is_some() {
        return m::StyleValue::Keyword {
            value: raw.to_ascii_lowercase(),
        };
    }
    match container_name_idents(raw) {
        Some(names) => m::StyleValue::Keyword {
            value: names.join(" "),
        },
        None => raw_unresolved(raw, "Unsupported container-name value"),
    }
}

/// The cascade composes these parts with the winning source; keep their checked text.
fn border_image_part(css_property: &str, raw: &str) -> Option<m::StyleValue> {
    use crate::border_image as b;
    let part = css_property
        .strip_prefix("border-image-")
        .or_else(|| css_property.strip_prefix("-webkit-mask-box-image-"))?;
    let valid = match part {
        "slice" => b::parse_slice(raw).is_some(),
        "width" => b::parse_width(raw).is_some(),
        "outset" => b::parse_outset(raw).is_some(),
        "repeat" => b::parse_repeat(raw).is_some(),
        _ => return None,
    };
    Some(checked_keyword(css_property, raw, valid))
}

/// The value the declaration parser gives, where the general path below knows no better.
fn declared_value(css_property: &str, raw: &str) -> Option<m::StyleValue> {
    let implicit_grid = matches!(
        css_property,
        "grid-auto-flow" | "grid-auto-columns" | "grid-auto-rows"
    );
    if implicit_grid && let Some(keyword) = css_wide_keyword(raw) {
        return Some(m::StyleValue::Keyword {
            value: keyword.into(),
        });
    }
    let grid_line_property = matches!(
        css_property,
        "grid-column-start" | "grid-column-end" | "grid-row-start" | "grid-row-end"
    );
    let whole_math_function = crate::math::complete_math_function_value(raw);
    let value = declaration(css_property, raw).map(|(_, value)| value);
    let resolved = value
        .as_ref()
        .is_some_and(|value| !matches!(value, m::StyleValue::Unresolved { .. }));
    // The value of an individual transform property is an operation, so a lone math function
    // is not the plain length the general path makes of it.
    if whole_math_function && matches!(css_property, "translate" | "rotate" | "scale") {
        return Some(value.filter(|_| resolved).unwrap_or_else(|| {
            raw_unresolved(
                raw,
                &format!("CSS {css_property} math does not reduce to one value and unit"),
            )
        }));
    }
    value.filter(|_| resolved && !whole_math_function || grid_line_property || implicit_grid)
}

/// The value of text that contains a CSS math function.
fn math_value(css_property: &str, raw: &str) -> m::StyleValue {
    use crate::evaluation::CalcValue;
    use MathNumberKind as Kind;
    let number_kind = math_number_kind(css_property);
    // `<integer>`/`<number>`-only grammars reject length math outright; reading the text as
    // a length there would invent a value the property cannot take.
    let accepts_length = !matches!(number_kind, Some(Kind::Integer | Kind::Number));
    if ["calc(", "min(", "max(", "clamp("]
        .iter()
        .any(|function| raw.starts_with(function))
    {
        let calculated = crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new());
        match (calculated, number_kind) {
            (Some(CalcValue::Length(length)), _) if accepts_length => {
                return m::StyleValue::Length {
                    value: length.value,
                    unit: length.unit,
                };
            }
            (Some(CalcValue::Number(value)), Some(Kind::Integer)) => {
                return m::StyleValue::Number {
                    value: round_math_integer(value),
                };
            }
            (Some(CalcValue::Number(value)), Some(Kind::Number | Kind::NumberOrLength)) => {
                return m::StyleValue::Number { value };
            }
            (Some(CalcValue::Length(_) | CalcValue::Number(_)) | None, _) => {}
        }
    }
    if accepts_length && let Some(value) = crate::value::length(raw) {
        return value;
    }
    let mut reason = m::PENDING_CSS_CALCULATION.to_owned();
    if crate::math::complete_math_function_value(raw) {
        let expectation = if accepts_length {
            crate::math::MathTypeExpectation::LengthPercentage
        } else {
            crate::math::MathTypeExpectation::Number
        };
        if let Err(error) = crate::math::typed_expression(raw, expectation) {
            reason = error.reason().to_owned();
        }
    }
    raw_unresolved(raw, &reason)
}

/// Lengths, colours, numbers and keywords, for properties with no grammar of their own.
fn general_value(css_property: &str, raw: &str) -> m::StyleValue {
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
    if css_property == "font-family"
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
