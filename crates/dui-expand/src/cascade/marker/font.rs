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

/// The cascaded value of an inherited property. Without an own winner, and for `inherit`, it
/// is the value of the originating element; `initial` is also what that value defaults to.
fn effective_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
    winner: Option<&sm::StyleValue>,
    initial: Option<sm::StyleValue>,
) -> Result<sm::StyleValue, String> {
    let inherited = concrete_base_value(snapshot, property, initial.clone());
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
        Some("revert") | Some("revert-layer") => Err(format!(
            "{}: revert is not proven for the marker",
            css_property_name(property)
        )),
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

/// There is no source-model property for font-variant-numeric on the originating element, so
/// `inherit` cannot be proven locally yet.
fn variant_numeric(winner: Option<&sm::StyleValue>) -> Result<sm::StyleValue, String> {
    match winner {
        None => Ok(keyword("tabular-nums")),
        Some(sm::StyleValue::Keyword { value }) => match value.as_str() {
            "inherit" | "unset" => {
                Err("marker font-variant-numeric inheritance is not modeled".to_owned())
            }
            "initial" => Ok(keyword("normal")),
            "revert" | "revert-layer" => Ok(keyword("tabular-nums")),
            value => keyword_in(
                keyword(value),
                &["normal", "tabular-nums"],
                "font-variant-numeric",
            ),
        },
        Some(sm::StyleValue::Unresolved { reason, .. }) => Err(reason.clone()),
        Some(_) => Err("marker font-variant-numeric is not proven".to_owned()),
    }
}

/// Reads the font values of one marker and keeps the first reason that leaves one unproven.
struct FontReader<'a> {
    snapshot: &'a ElementSnapshot,
    overrides: &'a MarkerOverrides,
    error: Option<String>,
}

impl FontReader<'_> {
    fn winner(&self, css_property: &str) -> Option<&sm::StyleValue> {
        let winner = self.overrides.values.get(css_property)?;
        Some(&winner.value)
    }

    fn proven_or(
        &mut self,
        fallback: sm::StyleValue,
        result: Result<sm::StyleValue, String>,
    ) -> sm::StyleValue {
        result.unwrap_or_else(|reason| {
            self.error.get_or_insert(reason);
            fallback
        })
    }

    fn effective(
        &self,
        property: sm::StyleProperty,
        initial: Option<sm::StyleValue>,
    ) -> Result<sm::StyleValue, String> {
        let winner = self.winner(css_property_name(property));
        effective_value(self.snapshot, property, winner, initial)
    }

    fn size(&mut self) -> sm::StyleValue {
        let parent_px = final_value(self.snapshot, sm::StyleProperty::FontSize)
            .ok()
            .flatten()
            .and_then(|value| style_px(&value));
        let written = self.effective(sm::StyleProperty::FontSize, None);
        let written = self.proven_or(length_px(16.0), written);
        self.proven_or(length_px(16.0), resolve_font_size(written, parent_px))
    }

    fn family(&mut self) -> sm::StyleValue {
        let family = self
            .effective(sm::StyleProperty::FontFamily, None)
            .and_then(|value| match value {
                value @ sm::StyleValue::Keyword { .. } => Ok(value),
                _ => Err("marker font-family is not a proven family list".to_owned()),
            });
        self.proven_or(keyword("sans-serif"), family)
    }

    /// An inherited property that falls back to its initial value.
    fn inherited(
        &mut self,
        property: sm::StyleProperty,
        initial: sm::StyleValue,
        resolve: impl FnOnce(sm::StyleValue) -> Result<sm::StyleValue, String>,
    ) -> sm::StyleValue {
        let value = self.effective(property, Some(initial.clone()));
        self.proven_or(initial, value.and_then(resolve))
    }

    /// CSS Lists 3 §3.1.1's required UA rule gives markers pre, none and tabular-nums rather
    /// than inheriting these values from the list item.
    fn ua_ruled(
        &mut self,
        property: sm::StyleProperty,
        ua_default: &str,
        initial: &str,
        accepted: &[&str],
    ) -> sm::StyleValue {
        let name = css_property_name(property);
        let value = pseudo_default_value(
            self.snapshot,
            property,
            self.winner(name),
            keyword(ua_default),
            keyword(initial),
        );
        self.proven_or(
            keyword(ua_default),
            value.and_then(|value| keyword_in(value, accepted, name)),
        )
    }
}

pub(super) fn marker_font(
    snapshot: &ElementSnapshot,
    overrides: &MarkerOverrides,
) -> (ListMarkerFontParts, Option<String>) {
    use sm::StyleProperty as P;
    let mut reader = FontReader {
        snapshot,
        overrides,
        error: None,
    };
    let size = reader.size();
    let font_px = style_px(&size);
    let parts = ListMarkerFontParts {
        size,
        family: reader.family(),
        weight: reader.inherited(
            P::FontWeight,
            sm::StyleValue::Number { value: 400.0 },
            resolve_font_weight,
        ),
        style: reader.inherited(P::FontStyle, keyword("normal"), |value| {
            keyword_in(value, &["normal", "italic"], "font-style")
        }),
        letter_spacing: reader.inherited(P::LetterSpacing, keyword("normal"), |value| {
            resolve_letter_spacing(value, font_px)
        }),
        line_height: reader.inherited(P::LineHeight, keyword("normal"), |value| {
            resolve_line_height(value, font_px)
        }),
        white_space: reader.ua_ruled(
            P::WhiteSpace,
            "pre",
            "normal",
            &[
                "normal",
                "pre",
                "nowrap",
                "pre-wrap",
                "pre-line",
                "break-spaces",
            ],
        ),
        text_transform: reader.ua_ruled(
            P::TextTransform,
            "none",
            "none",
            &["none", "uppercase", "lowercase", "capitalize"],
        ),
        variant_numeric: {
            let value = variant_numeric(reader.winner("font-variant-numeric"));
            reader.proven_or(keyword("tabular-nums"), value)
        },
    };
    (parts, reader.error)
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
