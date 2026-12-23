//! `::selection` rules of the built style sheets (CSS Pseudo-Elements 4 §3).
//!
//! While the cascade runs, `X::selection` is the child box `X > dui:selection`, like
//! `::first-line` ([`super::generated`]), so specificity, order, layers, conditions,
//! `var()` and `currentColor` resolve as for any element. The box never reaches the model:
//! its winners move to the originating element as declarations whose condition is
//! `highlight: selection`, the form a reader draws on the selected text alone. Only the
//! properties that apply to a highlight (§3.2) move; any other winner does not apply.

use dui_core::source_model as sm;

/// The tag of the `::selection` box while the cascade runs.
pub(super) const TAG: &str = "dui:selection";

/// Whether `property` applies to a highlight (CSS Pseudo-Elements 4 §3.2): the colour, the
/// background colour, text decoration and its longhands, the text shadow, the emphasis colour
/// and the fill and stroke of the glyphs.
fn applies(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::Color
            | P::Background
            | P::TextDecorationLine
            | P::TextDecorationColor
            | P::TextDecorationStyle
            | P::TextDecorationThickness
            | P::TextShadow
            | P::TextEmphasisColor
            | P::TextFillColor
            | P::TextStrokeColor
            | P::TextStrokeWidth
    )
}

/// [`applies`] for a CSS property name.
fn applies_css(property: &str) -> bool {
    matches!(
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

/// Moves the winners of the `::selection` box `highlight` onto `host`. What the box could not
/// resolve or model is reported on the host without a property, which it does not concern.
pub(super) fn fold(host: &mut sm::Element, highlight: sm::Element) {
    for mut declaration in highlight.style {
        if !applies(declaration.property) {
            continue;
        }
        declaration
            .when
            .get_or_insert_with(sm::Condition::default)
            .highlight = Some(sm::Highlight::Selection);
        host.style.push(declaration);
    }
    let unproven = highlight
        .unresolved_style
        .into_iter()
        .filter(|style| style.css_property.as_deref().is_none_or(applies_css))
        .map(|style| sm::UnresolvedStyle {
            css_property: None,
            reason: format!("::selection: {}", style.reason),
            ..style
        });
    let unmodeled = highlight
        .unmodeled_style
        .into_iter()
        .filter(|style| applies_css(&style.css_property))
        .map(|style| sm::UnresolvedStyle {
            css_property: None,
            syntax: style.syntax,
            reason: format!("::selection: {} is not modeled", style.css_property),
            text: style.text,
            location: style.location,
        });
    host.unresolved_style.extend(unproven.chain(unmodeled));
}
