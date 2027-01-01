//! What `initial`, `inherit`, `unset`, `revert` and `revert-layer` stand for in one declaration
//! (CSS Cascade 5 §7.3), from the property's own definition.

pub use crate::css_text::css_wide_keyword;
use crate::property_values::{facts, inherited};
use dui_core::source_model as m;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Meaning {
    /// The computed value of the parent.
    Inherit,
    /// The initial value, as the property's definition writes it.
    Initial(&'static str),
}

/// What a CSS-wide keyword stands for on `css_property`, or why the declaration alone does not
/// tell. A caller that knows the rest of the cascade can decide more.
pub fn meaning(css_property: &str, keyword: &str) -> Result<Meaning, String> {
    match keyword {
        "inherit" => Ok(Meaning::Inherit),
        "initial" => shared_initial(css_property, keyword).map(Meaning::Initial),
        "unset" => match inherited(css_property) {
            Some(true) => Ok(Meaning::Inherit),
            Some(false) => shared_initial(css_property, keyword).map(Meaning::Initial),
            None => Err(format!(
                "CSS-wide keyword {keyword} requires the spec inheritance fact for `{css_property}`, but the property-values table does not prove one"
            )),
        },
        "revert" => Err(format!(
            "CSS-wide keyword {keyword} restores the user-agent value of `{css_property}`, which this declaration does not state"
        )),
        "revert-layer" => Err(format!(
            "CSS-wide keyword {keyword} restores the value of `{css_property}` from the cascade layers below, which this declaration does not state"
        )),
        _ => Err(format!("`{keyword}` is not a CSS-wide keyword")),
    }
}

/// The spec initial value of a longhand, or why it has no single one.
pub fn initial_text(css_property: &str, keyword: &str) -> Result<&'static str, String> {
    let Some(facts) = facts(css_property) else {
        return Err(format!(
            "CSS-wide keyword {keyword} requires the spec initial value for `{css_property}`, but the property-values table does not record one"
        ));
    };
    let initial = facts.initial.as_str();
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
    Ok(initial)
}

/// The initial value of a longhand, or the one that all longhands of a shorthand share.
fn shared_initial(css_property: &str, keyword: &str) -> Result<&'static str, String> {
    initial_text(css_property, keyword).or_else(|reason| {
        let mut texts = facts(css_property)
            .into_iter()
            .flat_map(|facts| &facts.longhands)
            .map(|longhand| initial_text(longhand, keyword).ok());
        let first = texts.next().flatten();
        first
            .filter(|_| texts.all(|text| text == first))
            .ok_or(reason)
    })
}

/// An initial value as the model writes it for `property`, when the model has it.
pub fn initial_value(
    property: m::StyleProperty,
    css_property: &str,
    text: &str,
) -> Option<m::StyleValue> {
    let value = crate::typed_value(css_property, text);
    let value = named_weight(property, &value).unwrap_or(value);
    let modeled = !matches!(value, m::StyleValue::Unresolved { .. });
    (modeled && m::accepts_style_value(property, &value)).then_some(value)
}

/// The number of the weight names (CSS Fonts 4 §2.2).
pub fn named_weight(property: m::StyleProperty, value: &m::StyleValue) -> Option<m::StyleValue> {
    let m::StyleValue::Keyword { value } = value else {
        return None;
    };
    let value = match value.as_str() {
        "normal" => 400.0,
        "bold" => 700.0,
        _ => return None,
    };
    (property == m::StyleProperty::FontWeight).then_some(m::StyleValue::Number { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_mean_what_the_property_definition_says() {
        assert_eq!(
            meaning("scrollbar-width", "initial"),
            Ok(Meaning::Initial("auto"))
        );
        assert_eq!(
            meaning("scrollbar-width", "unset"),
            Ok(Meaning::Initial("auto"))
        );
        assert_eq!(meaning("scrollbar-color", "unset"), Ok(Meaning::Inherit));
        assert_eq!(meaning("scrollbar-width", "inherit"), Ok(Meaning::Inherit));
        assert_eq!(
            meaning("border-width", "initial"),
            Ok(Meaning::Initial("medium"))
        );
    }

    #[test]
    fn what_the_declaration_does_not_state_has_a_reason() {
        for (property, keyword, part) in [
            ("scrollbar-width", "revert", "user-agent value"),
            ("scrollbar-width", "revert-layer", "cascade layers below"),
            ("font-family", "initial", "user-agent-dependent"),
            ("border-top", "initial", "exact longhand"),
            ("no-such-property", "initial", "does not record one"),
            ("no-such-property", "unset", "inheritance fact"),
        ] {
            let reason = meaning(property, keyword).expect_err(property);
            assert!(reason.contains(part), "{property}: {reason}");
        }
    }
}
