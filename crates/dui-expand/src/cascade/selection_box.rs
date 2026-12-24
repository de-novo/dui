//! `::selection` and `::placeholder` rules of the built style sheets (CSS Pseudo-Elements 4 §3
//! and §4.2).
//!
//! While the cascade runs, `X::selection` is the child box `X > dui:selection`, like
//! `::first-line` ([`super::generated`]), so specificity, order, layers, conditions,
//! `var()` and `currentColor` resolve as for any element. The box never reaches the model:
//! its winners move to the originating element as declarations whose condition is
//! `highlight: selection`, the form a reader draws on the selected text alone. Only the
//! properties that apply to a highlight (§3.2) move; any other winner does not apply.
//!
//! `X::placeholder` does the same for the fields that can show a placeholder, with the condition
//! `highlight: placeholder`. It never changes the size of the field in Chrome 161, so the
//! properties of its box are dropped. So are the values it only has from its field, which a
//! reader finds there. Its color is never one of those: without a rule Chrome draws #757575.

use dui_core::source_model as sm;

/// The tag of the `::selection` box while the cascade runs.
pub(super) const TAG: &str = "dui:selection";

/// The tag of the `::placeholder` box while the cascade runs.
pub(super) const PLACEHOLDER_TAG: &str = "dui:placeholder";

/// The part of the host's text a box styles, or `None` for a box of its own.
pub(super) fn part(tag: &str) -> Option<sm::Highlight> {
    match tag {
        TAG => Some(sm::Highlight::Selection),
        PLACEHOLDER_TAG => Some(sm::Highlight::Placeholder),
        _ => None,
    }
}

/// Whether an element can show a placeholder (HTML §4.10.5.3.10 and §4.10.11). A type that
/// cannot shows none, so its rules do no harm.
pub(super) fn holds_placeholder(tag: &str) -> bool {
    matches!(tag, "input" | "textarea")
}

/// Whether a CSS property name applies to a part of the text, as [`sm::Highlight::styles`] and
/// [`sm::Highlight::styles_placeholder`] say for the properties of the model.
fn applies_css(part: sm::Highlight, property: &str) -> bool {
    let placeholder = matches!(
        property,
        "opacity"
            | "font"
            | "font-family"
            | "font-size"
            | "font-style"
            | "font-weight"
            | "letter-spacing"
            | "word-spacing"
            | "line-height"
            | "text-transform"
    );
    placeholder && part == sm::Highlight::Placeholder
        || matches!(
            property.trim_start_matches("-webkit-"),
            "color"
                | "background"
                | "background-color"
                | "text-decoration"
                | "text-decoration-line"
                | "text-decoration-color"
                | "text-decoration-style"
                | "text-decoration-thickness"
                | "text-shadow"
                | "text-emphasis-color"
                | "text-fill-color"
                | "text-stroke"
                | "text-stroke-color"
                | "text-stroke-width"
        )
}

/// Whether the field itself has the value of `declaration`, other than a color.
fn repeats(host: &sm::Element, declaration: &sm::StyleDeclaration) -> bool {
    declaration.property != sm::StyleProperty::Color
        && host.style.iter().any(|own| {
            own.property == declaration.property
                && own.when == declaration.when
                && own.value == declaration.value
        })
}

/// Moves the winners of the box `highlight` for a `part` onto `host`. What the box could not
/// resolve or model is reported on the host without a property, which it does not concern.
pub(super) fn fold(host: &mut sm::Element, part: sm::Highlight, highlight: sm::Element) {
    let (applies, name): (fn(sm::StyleProperty) -> bool, _) = match part {
        sm::Highlight::Selection => (sm::Highlight::styles, "::selection"),
        sm::Highlight::Placeholder => (sm::Highlight::styles_placeholder, "::placeholder"),
    };
    for mut declaration in highlight.style {
        if !applies(declaration.property)
            || part == sm::Highlight::Placeholder && repeats(host, &declaration)
        {
            continue;
        }
        declaration
            .when
            .get_or_insert_with(sm::Condition::default)
            .highlight = Some(part);
        host.style.push(declaration);
    }
    let unproven = highlight
        .unresolved_style
        .into_iter()
        .filter(|style| {
            style
                .css_property
                .as_deref()
                .is_none_or(|name| applies_css(part, name))
        })
        .map(|style| sm::UnresolvedStyle {
            css_property: None,
            reason: format!("{name}: {}", style.reason),
            ..style
        });
    let unmodeled = highlight
        .unmodeled_style
        .into_iter()
        .filter(|style| applies_css(part, &style.css_property))
        .map(|style| sm::UnresolvedStyle {
            css_property: None,
            syntax: style.syntax,
            reason: format!("{name}: {} is not modeled", style.css_property),
            text: style.text,
            location: style.location,
        });
    host.unresolved_style.extend(unproven.chain(unmodeled));
}
