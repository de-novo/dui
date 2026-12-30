//! CSS properties whose model style is retired (`dui_core::source_model::RETIRED_STYLES`).
//!
//! A page that sets one keeps everything else. The declaration is recorded like that of any
//! property without a model style, unless it leaves the page as it is: style sheets of real
//! packages often write only the initial value.

use crate::{
    css_text::css_wide_keyword,
    property_effects::{PropertyEffect, classify},
    property_values::{inherited, initial_value_text},
};
use dui_core::source_model::StyleProperty as P;

/// The CSS property of each retired style that CSS has.
pub const RETIRED_CSS: &[(&str, P)] = &[
    ("flex-line-count", P::BalancedLineCount),
    ("frame-sizing", P::EmbeddedContentSizing),
    ("margin-trim", P::MarginTrim),
    ("baseline-source", P::BaselineSource),
    ("text-decoration-inset", P::TextDecorationInsetStart),
    ("text-decoration-inset", P::TextDecorationInsetEnd),
    ("text-emphasis-style", P::TextEmphasisMark),
    ("text-emphasis-position", P::TextEmphasisPosition),
    ("text-emphasis-color", P::TextEmphasisColor),
    ("text-combine-upright", P::CombinedUprightText),
    ("text-orientation", P::VerticalGlyphOrientation),
    ("font-palette", P::FontPalette),
    ("font-size-adjust", P::FontSizeAdjust),
    ("font-size-adjust", P::FontSizeAdjustMetric),
    ("font-synthesis-small-caps", P::FontSynthesisSmallCaps),
];

/// What one declaration of a retired property asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Asks {
    /// The initial value. dui draws the page that way.
    Nothing,
    /// The value of the parent.
    ParentValue,
    /// Something dui does not do, or cannot tell: a `var()`, or `revert-layer`.
    Value,
}

pub fn is_retired(css_property: &str) -> bool {
    RETIRED_CSS.iter().any(|(name, _)| *name == css_property)
}

/// `None` when the property is not retired. `raw` is the value without the property name.
pub fn asks(css_property: &str, raw: &str) -> Option<Asks> {
    if !is_retired(css_property) {
        return None;
    }
    let raw = raw.trim().trim_end_matches(';');
    let raw = match raw.rsplit_once('!') {
        Some((value, word)) if word.trim().eq_ignore_ascii_case("important") => value,
        _ => raw,
    }
    .trim();
    Some(match css_wide_keyword(raw) {
        Some("initial") => Asks::Nothing,
        Some("inherit") => Asks::ParentValue,
        // No user-agent sheet sets a retired property, so `revert` is `unset` here.
        Some("unset" | "revert") => {
            if inherited(css_property) == Some(false) {
                Asks::Nothing
            } else {
                Asks::ParentValue
            }
        }
        Some(_) => Asks::Value,
        None if initial_value_text(css_property)
            .is_some_and(|initial| initial.eq_ignore_ascii_case(raw)) =>
        {
            Asks::Nothing
        }
        None => Asks::Value,
    })
}

/// [`asks`] of a whole declaration such as `margin-trim: none;`. A shorthand does not say here
/// what it gives the property.
pub fn declaration_asks(css_property: &str, text: &str) -> Option<Asks> {
    match text.split_once(':') {
        Some((name, raw)) if name.trim().eq_ignore_ascii_case(css_property) => {
            asks(css_property, raw)
        }
        _ => asks(css_property, "").map(|_| Asks::Value),
    }
}

/// Whether the declaration leaves the page as it is, whatever the parent has: an inherited
/// value is reported on the ancestor that sets it.
pub fn changes_nothing(css_property: &str, text: &str) -> bool {
    match declaration_asks(css_property, text) {
        Some(Asks::Nothing) => true,
        Some(Asks::ParentValue) => inherited(css_property) == Some(true),
        Some(Asks::Value) | None => false,
    }
}

/// The effect of an unmodeled declaration: that of its property, or none when it
/// [changes nothing](changes_nothing).
pub fn declaration_effect(css_property: &str, text: &str) -> PropertyEffect {
    let effect = classify(css_property);
    if changes_nothing(css_property, text) {
        PropertyEffect {
            affects_paint: false,
            affects_layout: false,
            ..effect
        }
    } else {
        effect
    }
}

/// The CSS property of a retired style.
pub fn css_property(property: P) -> Option<&'static str> {
    RETIRED_CSS
        .iter()
        .find(|(_, retired)| *retired == property)
        .map(|(name, _)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::RETIRED_STYLES;

    #[test]
    fn every_retired_property_has_its_facts_and_no_conversion() {
        for (name, property) in RETIRED_CSS {
            assert!(RETIRED_STYLES.contains(property), "{name}");
            assert_eq!(crate::simple::property(name), None, "{name}");
            assert_eq!(
                crate::simple::source_css_property(*property),
                None,
                "{name}"
            );
            assert!(inherited(name).is_some(), "{name}");
            assert!(initial_value_text(name).is_some(), "{name}");
            // Without an entry a real value would also make the element a containing block.
            let effect = classify(name);
            assert!(effect.degrades() && !effect.contains_positioned, "{name}");
            assert_eq!(Some(effect.inherited), inherited(name), "{name}");
        }
        for property in RETIRED_STYLES {
            assert!(css_property(*property).is_some(), "{property:?}");
        }
    }

    #[test]
    fn only_a_value_other_than_the_initial_one_asks_for_something() {
        for (name, _) in RETIRED_CSS {
            let initial = initial_value_text(name).expect("recorded");
            for raw in [initial, "initial", " INITIAL !important"] {
                assert_eq!(asks(name, raw), Some(Asks::Nothing), "{name}: {raw}");
            }
            assert_eq!(asks(name, "inherit"), Some(Asks::ParentValue), "{name}");
            let from_parent = inherited(name) == Some(true);
            for raw in ["unset", "revert"] {
                let nothing = asks(name, raw) == Some(Asks::Nothing);
                assert_ne!(nothing, from_parent, "{name}: {raw}");
            }
            for raw in ["revert-layer", "var(--x)"] {
                assert_eq!(asks(name, raw), Some(Asks::Value), "{name}: {raw}");
            }
        }
        assert_eq!(
            declaration_asks("margin-trim", "margin-trim: none !important;"),
            Some(Asks::Nothing)
        );
        assert_eq!(asks("margin-trim", "block"), Some(Asks::Value));
        assert_eq!(asks("width", "auto"), None);
    }
}
