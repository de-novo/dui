//! `initial`, `inherit`, `unset`, `revert` and `revert-layer` before a value is mapped to the
//! model.

use super::cache::uniform_shorthand_parts;
use super::evidence::Decision;
use super::property_names::style_css_property;
use super::value_text::css_wide_keyword_name;
use crate::options::Viewport;
use dui_core::source_model as sm;

pub(super) fn initial_model_value(
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    if property == sm::StyleProperty::FontSize {
        return Some(sm::StyleValue::Length {
            value: viewport
                .map(|viewport| viewport.initial_font_size)
                .unwrap_or(16.0),
            unit: sm::LengthUnit::Px,
        });
    }
    let css_property = style_css_property(property)?;
    spec_initial_css_value(css_property, "initial").ok()
}

pub(super) fn unresolved_css_wide_decision(reason: String, from: sm::StyleSource) -> Decision {
    Decision::Unresolved {
        reason: reason.clone(),
        reasons: vec![reason],
        winner_from: Some(from),
    }
}

pub(crate) fn css_initial_value(
    css_property: &str,
    keyword: &str,
) -> Result<sm::StyleValue, String> {
    // The standards table records the pair, not Blink's component setters.
    let initial = match css_property {
        "-webkit-perspective-origin-x" | "-webkit-perspective-origin-y" => Some("50%"),
        "-webkit-mask-position-x" | "-webkit-mask-position-y" => Some("0%"),
        _ => dui_css::property_values::initial_value_text(css_property),
    };
    let Some(initial) = initial else {
        return Err(format!(
            "CSS-wide keyword {keyword} requires the spec initial value for `{css_property}`, but the property-values table does not record one"
        ));
    };
    if initial.eq_ignore_ascii_case("see individual properties")
        || initial.eq_ignore_ascii_case("not defined for shorthand properties")
    {
        return Err(format!(
            "CSS-wide keyword {keyword} requires the exact longhand of `{css_property}` because the shorthand initial value is `{initial}`"
        ));
    }
    let lower = initial.to_ascii_lowercase();
    if lower.contains("depends on user agent") || lower.contains("implementation-dependent") {
        return Err(format!(
            "CSS-wide keyword {keyword} resolves to `{initial}` for `{css_property}`, which is user-agent-dependent and not locally proven"
        ));
    }
    let value = dui_css::cascade::typed_value(css_property, initial);
    if css_wide_keyword_name(&value).is_some() {
        return Err(format!(
            "CSS-wide keyword {keyword} has a recursive CSS-wide initial value `{initial}` for `{css_property}`"
        ));
    }
    Ok(match value {
        sm::StyleValue::Unresolved {
            text,
            reason,
            refinement,
        } => {
            // A bare identifier in a property grammar is always that property's keyword.
            // When the extraction-time parser only accepts a narrower keyword subset, the
            // spec initial is still the keyword itself; the union-model vocabulary gate
            // downstream decides whether the model can express it and names the value
            // class precisely when it cannot. A parser that already proved a partial
            // refinement keeps that evidence instead of degrading it to either form.
            if css_ident(initial) && refinement.is_none() {
                sm::StyleValue::Keyword { value: lower }
            } else if refinement.is_some() {
                sm::StyleValue::Unresolved {
                    text,
                    reason,
                    refinement,
                }
            } else {
                sm::StyleValue::Unresolved {
                    text,
                    reason: format!(
                        "CSS-wide keyword {keyword} resolves to the spec initial value `{initial}` for `{css_property}`; that initial value requires property-specific decomposition"
                    ),
                    refinement: None,
                }
            }
        }
        value => value,
    })
}

/// CSS Values 4 §4.1 identifier shape, restricted to the ASCII subset used by
/// property-grammar keywords in the spec property-values table.
fn css_ident(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_' || first == '-')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn spec_initial_css_value(css_property: &str, keyword: &str) -> Result<sm::StyleValue, String> {
    if let Some(parts) = uniform_shorthand_parts(css_property) {
        let mut values = Vec::new();
        for part in parts.iter() {
            values.push(css_initial_value(part, keyword)?);
        }
        let Some(first) = values.first().cloned() else {
            return Err(format!(
                "CSS-wide keyword {keyword} requires at least one longhand for `{css_property}`"
            ));
        };
        if values.iter().any(|value| *value != first) {
            return Err(format!(
                "CSS-wide keyword {keyword} requires one uniform initial value for `{css_property}`, but its longhand initial values differ"
            ));
        }
        return Ok(first);
    }
    css_initial_value(css_property, keyword)
}

/// Where a decided value was declared.
#[derive(Clone, Copy)]
pub(super) struct Declared<'a> {
    pub(super) from: &'a sm::StyleSource,
    pub(super) rule_id: &'a str,
    pub(super) css_property: &'a str,
}

impl Declared<'_> {
    fn decides(self, value: sm::StyleValue) -> Decision {
        Decision::Winner {
            value,
            from: self.from.clone(),
            rule_id: self.rule_id.to_owned(),
            declaration_css_property: self.css_property.to_owned(),
        }
    }
}

pub(super) fn css_initial_decision(
    css_property: &str,
    keyword: &str,
    declared: Declared<'_>,
) -> Decision {
    match css_initial_value(css_property, keyword) {
        Ok(value) => declared.decides(value),
        Err(reason) => unresolved_css_wide_decision(reason, declared.from.clone()),
    }
}

pub(super) fn css_property_inherited(css_property: &str) -> Result<bool, String> {
    let source = match css_property {
        "-webkit-perspective-origin-x" | "-webkit-perspective-origin-y" => "perspective-origin",
        "-webkit-mask-position-x" | "-webkit-mask-position-y" => "mask-position",
        _ => css_property,
    };
    dui_css::property_values::inherited(source).ok_or_else(|| {
        format!(
            "CSS-wide keyword resolution requires the spec inheritance fact for `{css_property}`, but the property-values table does not prove one"
        )
    })
}

pub(super) fn explicit_inherit_decision(declared: Declared<'_>) -> Decision {
    declared.decides(sm::StyleValue::Keyword {
        value: "inherit".into(),
    })
}
