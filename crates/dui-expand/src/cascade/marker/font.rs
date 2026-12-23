//! The font a marker is drawn with.

use super::snapshot::{ElementSnapshot, css_property_name, final_value};
use super::winners::{MarkerOverrides, css_wide_keyword};
use dui_core::source_model as sm;

fn concrete_base_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
    default: Option<sm::StyleValue>,
) -> Result<sm::StyleValue, String> {
    match final_value(snapshot, property)? {
        Some(value) => match value {
            sm::StyleValue::Unresolved { reason, .. } => Err(reason),
            value => Ok(value),
        },
        None => default.ok_or_else(|| {
            format!(
                "{} evidence for the marker's originating element is missing",
                css_property_name(property)
            )
        }),
    }
}

pub(super) fn keyword(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

fn length_px(value: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Px,
    }
}

fn style_px(value: &sm::StyleValue) -> Option<f64> {
    match value {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        } if value.is_finite() && *value >= 0.0 => Some(*value),
        _ => None,
    }
}

fn effective_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
    winner: Option<&sm::StyleValue>,
    default: Option<sm::StyleValue>,
    initial: Option<sm::StyleValue>,
    ua_marker: Option<sm::StyleValue>,
) -> Result<sm::StyleValue, String> {
    let inherited = concrete_base_value(snapshot, property, default);
    let Some(winner) = winner else {
        return inherited;
    };
    match css_wide_keyword(winner)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("inherit") | Some("unset") => inherited,
        Some("initial") => initial.ok_or_else(|| {
            format!(
                "{}: initial is not proven for the marker",
                css_property_name(property)
            )
        }),
        Some("revert") | Some("revert-layer") => ua_marker.ok_or_else(|| {
            format!(
                "{}: revert is not proven for the marker",
                css_property_name(property)
            )
        }),
        _ => match winner {
            sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
            value => Ok(value.clone()),
        },
    }
}

fn pseudo_default_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
    winner: Option<&sm::StyleValue>,
    ua_default: sm::StyleValue,
    initial: sm::StyleValue,
) -> Result<sm::StyleValue, String> {
    let Some(winner) = winner else {
        return Ok(ua_default);
    };
    match css_wide_keyword(winner)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("inherit") | Some("unset") => concrete_base_value(snapshot, property, None),
        Some("initial") => Ok(initial),
        Some("revert") | Some("revert-layer") => Ok(ua_default),
        _ => match winner {
            sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
            value => Ok(value.clone()),
        },
    }
}

fn resolve_font_size(
    value: sm::StyleValue,
    parent_px: Option<f64>,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Length { value, unit } => {
            let px = match unit {
                sm::LengthUnit::Px | sm::LengthUnit::Dp => Some(value),
                sm::LengthUnit::Pt => Some(value * 96.0 / 72.0),
                sm::LengthUnit::Em | sm::LengthUnit::Percent => parent_px.map(|base| base * value),
                _ => None,
            };
            px.filter(|px| px.is_finite() && *px > 0.0)
                .map(length_px)
                .ok_or_else(|| "marker font-size is not a proven absolute length".to_owned())
        }
        sm::StyleValue::Number { value } if value.is_finite() && value > 0.0 => {
            // Percent values can survive typed extraction as numbers only when the
            // source declared a percentage; do not invent one. They are rejected by
            // the declaration parser, so a bare number is invalid CSS and unsupported.
            Err("marker font-size number values are unsupported".to_owned())
        }
        sm::StyleValue::Keyword { .. } => {
            Err("marker font-size keyword conversion is not proven".to_owned())
        }
        _ => Err("marker font-size is not a proven absolute length".to_owned()),
    }
}

fn resolve_font_weight(value: sm::StyleValue) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Number { value }
            if value.is_finite() && (1.0..=1000.0).contains(&value) =>
        {
            Ok(sm::StyleValue::Number { value })
        }
        sm::StyleValue::Keyword { value } if value == "normal" => {
            Ok(sm::StyleValue::Number { value: 400.0 })
        }
        sm::StyleValue::Keyword { value } if value == "bold" => {
            Ok(sm::StyleValue::Number { value: 700.0 })
        }
        _ => Err("marker font-weight is not a proven numeric weight".to_owned()),
    }
}

fn resolve_relative_text_length(
    value: sm::StyleValue,
    font_px: Option<f64>,
    property: &str,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Length { value, unit } => {
            let px = match unit {
                sm::LengthUnit::Px | sm::LengthUnit::Dp => Some(value),
                sm::LengthUnit::Pt => Some(value * 96.0 / 72.0),
                sm::LengthUnit::Em | sm::LengthUnit::Percent => font_px.map(|base| base * value),
                _ => None,
            };
            px.filter(|px| px.is_finite())
                .map(length_px)
                .ok_or_else(|| format!("marker {property} is not a proven absolute length"))
        }
        value => Err(format!(
            "marker {property} is not a proven absolute length: {value:?}"
        )),
    }
}

fn resolve_line_height(
    value: sm::StyleValue,
    font_px: Option<f64>,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Keyword { value } if value == "normal" => Ok(keyword("normal")),
        sm::StyleValue::Number { value } if value.is_finite() && value >= 0.0 => {
            Ok(sm::StyleValue::Number { value })
        }
        value @ sm::StyleValue::Length { .. } => {
            resolve_relative_text_length(value, font_px, "line-height")
        }
        _ => Err("marker line-height is not proven".to_owned()),
    }
}

fn resolve_letter_spacing(
    value: sm::StyleValue,
    font_px: Option<f64>,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Keyword { value } if value == "normal" => Ok(keyword("normal")),
        value @ sm::StyleValue::Length { .. } => {
            resolve_relative_text_length(value, font_px, "letter-spacing")
        }
        _ => Err("marker letter-spacing is not proven".to_owned()),
    }
}

fn keyword_in(
    value: sm::StyleValue,
    accepted: &[&str],
    property: &str,
) -> Result<sm::StyleValue, String> {
    match value {
        sm::StyleValue::Keyword { value } if accepted.contains(&value.as_str()) => {
            Ok(sm::StyleValue::Keyword { value })
        }
        _ => Err(format!("marker {property} keyword is unsupported")),
    }
}

pub(super) fn marker_font(
    snapshot: &ElementSnapshot,
    overrides: &MarkerOverrides,
) -> (ListMarkerFontParts, Option<String>) {
    let parent_size = final_value(snapshot, sm::StyleProperty::FontSize)
        .ok()
        .flatten()
        .and_then(|value| style_px(&value));
    let winner = |name: &str| overrides.values.get(name).map(|winner| &winner.value);
    let mut error = None;
    let mut track = |result: Result<sm::StyleValue, String>, fallback: sm::StyleValue| {
        result.unwrap_or_else(|reason| {
            if error.is_none() {
                error = Some(reason);
            }
            fallback
        })
    };
    let size_input = effective_value(
        snapshot,
        sm::StyleProperty::FontSize,
        winner("font-size"),
        None,
        None,
        None,
    );
    let size_input = track(size_input, length_px(16.0));
    let size = track(resolve_font_size(size_input, parent_size), length_px(16.0));
    let font_px = style_px(&size);
    let family = track(
        effective_value(
            snapshot,
            sm::StyleProperty::FontFamily,
            winner("font-family"),
            None,
            None,
            None,
        )
        .and_then(|value| match value {
            value @ sm::StyleValue::Keyword { .. } => Ok(value),
            _ => Err("marker font-family is not a proven family list".to_owned()),
        }),
        keyword("sans-serif"),
    );
    let weight = track(
        effective_value(
            snapshot,
            sm::StyleProperty::FontWeight,
            winner("font-weight"),
            Some(sm::StyleValue::Number { value: 400.0 }),
            Some(sm::StyleValue::Number { value: 400.0 }),
            None,
        )
        .and_then(resolve_font_weight),
        sm::StyleValue::Number { value: 400.0 },
    );
    let style = track(
        effective_value(
            snapshot,
            sm::StyleProperty::FontStyle,
            winner("font-style"),
            Some(keyword("normal")),
            Some(keyword("normal")),
            None,
        )
        .and_then(|value| keyword_in(value, &["normal", "italic"], "font-style")),
        keyword("normal"),
    );
    let letter_spacing = track(
        effective_value(
            snapshot,
            sm::StyleProperty::LetterSpacing,
            winner("letter-spacing"),
            Some(keyword("normal")),
            Some(keyword("normal")),
            None,
        )
        .and_then(|value| resolve_letter_spacing(value, font_px)),
        keyword("normal"),
    );
    let line_height = track(
        effective_value(
            snapshot,
            sm::StyleProperty::LineHeight,
            winner("line-height"),
            Some(keyword("normal")),
            Some(keyword("normal")),
            None,
        )
        .and_then(|value| resolve_line_height(value, font_px)),
        keyword("normal"),
    );
    // CSS Lists 3 §3.1.1's required UA rule gives markers pre, none and
    // tabular-nums rather than inheriting these values from the list item.
    let white_space = track(
        pseudo_default_value(
            snapshot,
            sm::StyleProperty::WhiteSpace,
            winner("white-space"),
            keyword("pre"),
            keyword("normal"),
        )
        .and_then(|value| {
            keyword_in(
                value,
                &[
                    "normal",
                    "pre",
                    "nowrap",
                    "pre-wrap",
                    "pre-line",
                    "break-spaces",
                ],
                "white-space",
            )
        }),
        keyword("pre"),
    );
    let text_transform = track(
        pseudo_default_value(
            snapshot,
            sm::StyleProperty::TextTransform,
            winner("text-transform"),
            keyword("none"),
            keyword("none"),
        )
        .and_then(|value| {
            keyword_in(
                value,
                &["none", "uppercase", "lowercase", "capitalize"],
                "text-transform",
            )
        }),
        keyword("none"),
    );
    // There is no source-model property for font-variant-numeric on the
    // originating element, so `inherit` cannot be proven locally yet.
    let variant_numeric = track(
        match winner("font-variant-numeric") {
            None => Ok(keyword("tabular-nums")),
            Some(sm::StyleValue::Keyword { value }) if value == "inherit" || value == "unset" => {
                Err("marker font-variant-numeric inheritance is not modeled".to_owned())
            }
            Some(sm::StyleValue::Keyword { value })
                if value == "initial" || value == "revert" || value == "revert-layer" =>
            {
                Ok(keyword(if value == "initial" {
                    "normal"
                } else {
                    "tabular-nums"
                }))
            }
            Some(value @ sm::StyleValue::Keyword { .. }) => keyword_in(
                value.clone(),
                &["normal", "tabular-nums"],
                "font-variant-numeric",
            ),
            Some(sm::StyleValue::Unresolved { reason, .. }) => Err(reason.clone()),
            Some(_) => Err("marker font-variant-numeric is not proven".to_owned()),
        },
        keyword("tabular-nums"),
    );
    (
        ListMarkerFontParts {
            family,
            size,
            weight,
            style,
            letter_spacing,
            line_height,
            white_space,
            text_transform,
            variant_numeric,
        },
        error,
    )
}

pub(super) struct ListMarkerFontParts {
    pub(super) family: sm::StyleValue,
    pub(super) size: sm::StyleValue,
    pub(super) weight: sm::StyleValue,
    pub(super) style: sm::StyleValue,
    pub(super) letter_spacing: sm::StyleValue,
    pub(super) line_height: sm::StyleValue,
    pub(super) white_space: sm::StyleValue,
    pub(super) text_transform: sm::StyleValue,
    pub(super) variant_numeric: sm::StyleValue,
}
