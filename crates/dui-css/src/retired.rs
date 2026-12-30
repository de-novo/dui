//! CSS properties whose model style is retired (`dui_core::source_model::RETIRED_STYLES`).
//!
//! A page that sets one keeps everything else. The declaration is recorded like that of any
//! property without a model style, unless it leaves the page as it is: style sheets of real
//! packages often write only the initial value.

use crate::{
    cascade::{expand_declaration, typed_value},
    css_text::css_wide_keyword,
    property_effects::{PropertyEffect, classify},
    property_values::{facts, inherited, initial_value_text},
};
use dui_core::source_model::{self as m, StyleProperty as P};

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
    ("shape-outside", P::WrapShape),
    ("shape-margin", P::WrapShapeMargin),
    ("shape-image-threshold", P::WrapShapeImageThreshold),
    ("math-depth", P::MathDepth),
    ("math-style", P::MathStyle),
    ("math-shift", P::MathShift),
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

/// The value of a declaration without `;` and `!important`.
fn value_text(raw: &str) -> &str {
    let raw = raw.trim().trim_end_matches(';');
    match raw.rsplit_once('!') {
        Some((value, word)) if word.trim().eq_ignore_ascii_case("important") => value,
        _ => raw,
    }
    .trim()
}

/// `None` when the property is not retired. `raw` is the value without the property name.
pub fn asks(css_property: &str, raw: &str) -> Option<Asks> {
    is_retired(css_property).then(|| value_asks(css_property, raw))
}

fn value_asks(css_property: &str, raw: &str) -> Asks {
    let raw = value_text(raw);
    match css_wide_keyword(raw) {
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
    }
}

/// [`asks`] of a whole declaration such as `margin-trim: none;`, or of a shorthand or an older
/// name that writes the property.
pub fn declaration_asks(css_property: &str, text: &str) -> Option<Asks> {
    if !is_retired(css_property) {
        return None;
    }
    let Some((name, raw)) = text.split_once(':') else {
        return Some(Asks::Value);
    };
    let name = name.trim().to_ascii_lowercase();
    if name == css_property {
        asks(css_property, raw)
    } else {
        Some(written_by(&name, raw, css_property))
    }
}

/// What the declaration `name: raw` asks of `css_property`. A shorthand gives the initial value
/// to each property that it does not name.
fn written_by(name: &str, raw: &str, css_property: &str) -> Asks {
    let raw = value_text(raw);
    if css_wide_keyword(raw).is_some() {
        return value_asks(css_property, raw);
    }
    let from = m::StyleSource {
        syntax: m::StyleSyntax::Stylesheet,
        text: format!("{name}: {raw}"),
        location: m::Location {
            file: String::new(),
            line: 0,
            column: 0,
            start: 0,
            end: 0,
        },
    };
    let written = expand_declaration(name, raw, false, from);
    let of = |list: &[m::BuiltCssLonghand]| {
        let mut found = list.iter().filter(|part| part.css_property == css_property);
        found.next_back().map(|part| part.value.clone())
    };
    let initial = initial_value_text(css_property).map(|text| typed_value(css_property, text));
    match of(&written.longhands) {
        Some(value) if Some(&value) == initial.as_ref() => Asks::Nothing,
        // `font` resets `font-size-adjust` and has no place for a value of it. A variable can
        // still hold a CSS-wide keyword, which takes the value of the parent at most.
        Some(_) if only_resets(name, css_property) => Asks::ParentValue,
        Some(_) => Asks::Value,
        None if of(&written.omitted_longhand_resets).is_some() => Asks::Nothing,
        None => Asks::Value,
    }
}

/// Whether the shorthand sets the property to its initial value only: the specifications do not
/// list it among the parts that the shorthand can name, nor among the parts of those.
fn only_resets(shorthand: &str, css_property: &str) -> bool {
    let parts = |name: &str| facts(name).map_or(&[][..], |facts| &facts.longhands);
    let named =
        |part: &String| part == css_property || parts(part).iter().any(|p| p == css_property);
    !parts(shorthand).is_empty() && !parts(shorthand).iter().any(named)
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

    /// What a declaration under another name gives a property, whether it is retired or not.
    #[test]
    fn a_shorthand_asks_only_for_what_it_names() {
        use Asks::{Nothing, ParentValue, Value};
        for (text, property, expected) in [
            // `font` can only reset these.
            ("font: 16px/1.5 serif", "font-size-adjust", Nothing),
            ("font: 16px serif !important;", "font-kerning", Nothing),
            ("font: var(--size) serif", "font-size-adjust", Nothing),
            ("font: var(--text)", "font-size-adjust", ParentValue),
            ("font: inherit", "font-size-adjust", ParentValue),
            ("font: unset", "font-size-adjust", ParentValue),
            ("font: initial", "font-size-adjust", Nothing),
            ("font: revert-layer", "font-size-adjust", Value),
            // Through `font-variant`, `font` can name this one.
            ("font: var(--text)", "font-variant-caps", Value),
            // These have a place in the shorthand.
            ("font-synthesis: none", "font-synthesis-small-caps", Value),
            (
                "font-synthesis: weight style",
                "font-synthesis-small-caps",
                Value,
            ),
            (
                "font-synthesis: weight style small-caps",
                "font-synthesis-small-caps",
                Nothing,
            ),
            ("text-emphasis: red", "text-emphasis-style", Nothing),
            ("text-emphasis: dot", "text-emphasis-color", Nothing),
            ("text-emphasis: dot", "text-emphasis-style", Value),
            ("text-emphasis: none", "text-emphasis-style", Nothing),
            ("columns: 3", "column-count", Value),
            ("columns: 10em", "column-count", Nothing),
            ("columns: var(--x)", "column-count", Value),
            ("columns: unset", "column-count", Nothing),
            ("column-rule: solid", "column-rule-style", Value),
            ("column-rule: solid", "column-rule-width", Nothing),
            // An older name of the property.
            (
                "-webkit-text-combine: none",
                "text-combine-upright",
                Nothing,
            ),
            (
                "-webkit-text-combine: horizontal",
                "text-combine-upright",
                Value,
            ),
            // Expansion does not split it, so nothing is known.
            ("vertical-align: middle", "baseline-source", Value),
        ] {
            let (name, raw) = text.split_once(':').expect("declaration");
            assert_eq!(
                written_by(name, raw, property),
                expected,
                "{text}: {property}"
            );
        }
    }

    #[test]
    fn the_browser_sheets_set_no_retired_property_to_a_value() {
        for rule in &crate::ua::html_user_agent_cascade().model.rules {
            for declaration in &rule.declarations {
                for part in declaration
                    .longhands
                    .iter()
                    .chain(&declaration.omitted_longhand_resets)
                {
                    let asks = declaration_asks(&part.css_property, &declaration.from.text);
                    assert!(
                        matches!(asks, None | Some(Asks::Nothing)),
                        "{}",
                        declaration.from.text
                    );
                }
            }
        }
    }
}
