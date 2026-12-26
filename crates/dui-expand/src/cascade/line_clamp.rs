//! Legacy line clamping (CSS Overflow 4 §webkit-line-clamp, §continue).
//!
//! `-webkit-line-clamp: <integer>` is a shorthand that sets `max-lines` to the integer,
//! `block-ellipsis` to `ellipsis` and `continue` to `-webkit-legacy`. That value behaves
//! like `collapse` only when the specified `display` is `-webkit-box` or
//! `-webkit-inline-box` and `-webkit-box-orient` is `vertical`; the computed display then
//! becomes `flow-root` (respectively `inline-block`) and the box establishes a BFC.
//!
//! The model has no `flow-root`: a box with `maxLines` is a line-clamp container, which
//! already establishes an independent block formatting context (§continue `collapse`).
//! So the legacy box maps to `display: block` (or `inline-block`) plus `maxLines`.
//!
//! The reference engine still paints lines after the clamp point when the block-axis
//! overflow is visible (measured in Chrome 158), while the specification suppresses
//! them. The two agree only when block-axis overflow is `hidden` or `clip`; any other
//! case keeps `maxLines` unresolved with a reason. Every other `-webkit-box` use
//! (horizontal or undecided orientation, no clamp) stays unresolved: the WHATWG
//! Compatibility Standard §3.4.4/§3.4.5 maps it to flex but marks that mapping as not
//! web compatible.

use dui_core::source_model as sm;
use sm::{StyleProperty as P, StyleValue as V};

/// `maxLines` cannot be proven because the reference engine paints content past the
/// clamp point unless the block-axis overflow clips it.
pub(crate) const LEGACY_CLAMP_VISIBLE_OVERFLOW: &str = "legacy -webkit-line-clamp paints content past the clamp point unless block-axis overflow is hidden or clip";
/// `maxLines` cannot be proven because the block axis of the clamp is not proven vertical.
pub(crate) const LEGACY_CLAMP_WRITING_MODE: &str =
    "line clamping needs a proven horizontal writing mode to name its block axis";
/// `maxLines` cannot be proven because the block-axis overflow winner is unknown.
pub(crate) const LEGACY_CLAMP_OVERFLOW_UNKNOWN: &str =
    "line clamping needs a proven block-axis overflow winner";

const CONSUMED: [&str; 2] = ["-webkit-box-orient", "-webkit-line-clamp"];

pub(crate) fn apply(node: &mut sm::Node, writing_mode_unproven: bool) {
    let writing_mode_unproven = writing_mode_unproven
        || matches!(node, sm::Node::Element(element) if element.unmodeled_style.iter().any(|s| {
            matches!(s.css_property.as_str(), "writing-mode" | "-webkit-writing-mode")
        }));
    if let sm::Node::Element(element) = node {
        map_element(element, writing_mode_unproven);
    }
    for child in node.children_mut() {
        apply(child, writing_mode_unproven);
    }
}

/// The value of one declaration text in lower case, without `!important`.
pub(crate) fn declaration_value(text: &str) -> String {
    declaration_text(text).to_ascii_lowercase()
}

/// The value of a declaration's source text without `!important`, in its own case.
pub(crate) fn declaration_text(text: &str) -> &str {
    let value = text
        .split_once(':')
        .map(|(_, value)| value)
        .unwrap_or(text)
        .trim()
        .trim_end_matches(';')
        .trim();
    if value
        .get(value.len().saturating_sub(10)..)
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case("!important"))
    {
        value[..value.len() - 10].trim_end()
    } else {
        value
    }
}

/// Resolve only a single substituted integer. Never join adjacent tokens or
/// treat the original declaration text as a numeric model value.
pub(super) fn substituted_count(
    text: &str,
    ctx: super::element_ctx::ElementCascadeCtx<'_>,
) -> Option<String> {
    use super::custom_properties::{Substitution, substitute_vars};
    let raw = declaration_text(text);
    if !raw.to_ascii_lowercase().contains("var(") {
        return None;
    }
    let Substitution::Value {
        text,
        standalone: true,
        ..
    } = substitute_vars(raw, ctx, &mut std::collections::BTreeSet::new(), 0)
    else {
        return None;
    };
    text.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| *n > 0)
        .map(|n| n.to_string())
}

/// The single stylesheet winner of an unmodeled legacy property, if there is exactly one.
fn single_winner<'a>(
    element: &'a sm::Element,
    css_property: &str,
) -> Option<&'a sm::UnmodeledStyle> {
    let mut entries = element
        .unmodeled_style
        .iter()
        .filter(|entry| entry.css_property == css_property);
    let entry = entries.next()?;
    (entries.next().is_none()
        && entry.syntax == sm::StyleSyntax::Stylesheet
        && (css_property == "-webkit-line-clamp" || entry.substituted_value.is_none()))
    .then_some(entry)
}

fn legacy_display(element: &sm::Element) -> Option<&'static str> {
    let mut displays = element.style.iter().filter(|d| d.property == P::Display);
    let display = displays.next()?;
    if displays.next().is_some()
        || display.when.is_some()
        || display.from.syntax != sm::StyleSyntax::Stylesheet
        || !matches!(&display.value, V::Unresolved { reason, text, refinement: None }
            if reason.contains("display layout keyword") && text == &display.from.text)
    {
        return None;
    }
    match declaration_value(&display.from.text).as_str() {
        "-webkit-box" => Some("block"),
        "-webkit-inline-box" => Some("inline-block"),
        _ => None,
    }
}

fn map_element(element: &mut sm::Element, writing_mode_unproven: bool) {
    if element
        .style
        .iter()
        .any(|d| matches!(d.property, P::MaxLines | P::BlockEllipsis))
        || element.unmodeled_style.iter().any(|entry| {
            matches!(
                entry.css_property.as_str(),
                "line-clamp" | "max-lines" | "block-ellipsis" | "continue"
            )
        })
    {
        return;
    }
    let Some(display) = legacy_display(element) else {
        return;
    };
    let Some(orient) = single_winner(element, "-webkit-box-orient") else {
        return;
    };
    if declaration_value(&orient.text) != "vertical" {
        return;
    }
    let Some(clamp) = single_winner(element, "-webkit-line-clamp") else {
        return;
    };
    // CSS Overflow 4 §webkit-line-clamp: `none | <integer [1,∞]>`. `none` leaves the
    // legacy box a (non-web-compatible) flex container, which stays unresolved.
    let Some(lines) = clamp
        .substituted_value
        .as_deref()
        .unwrap_or_else(|| declaration_text(&clamp.text))
        .parse::<u32>()
        .ok()
        .filter(|lines| *lines >= 1)
    else {
        return;
    };
    // Only the diagnostics of the consumed legacy properties may be present.
    if !element.unresolved_style.iter().all(|issue| {
        let name = issue
            .text
            .split_once(':')
            .map(|(name, _)| name.trim().to_ascii_lowercase());
        match name.as_deref() {
            Some(property @ ("-webkit-box-orient" | "-webkit-line-clamp")) => {
                issue.reason == format!("unmodeled property {property}")
            }
            Some("display" | "line-clamp" | "all") => false,
            Some(_) | None => true,
        }
    }) {
        return;
    }
    let source = sm::StyleSource {
        syntax: clamp.syntax,
        text: clamp.text.clone(),
        location: clamp.location.clone(),
    };
    let max_lines = if writing_mode_unproven {
        unresolved(&clamp.text, LEGACY_CLAMP_WRITING_MODE)
    } else {
        max_lines(&element.style, lines, &clamp.text)
    };
    for declaration in &mut element.style {
        if declaration.property == P::Display {
            declaration.value = V::Keyword {
                value: display.into(),
            };
        }
    }
    for (property, value) in [
        (P::MaxLines, max_lines),
        (
            P::BlockEllipsis,
            V::Keyword {
                value: "ellipsis".into(),
            },
        ),
    ] {
        element.style.push(sm::StyleDeclaration {
            property,
            value,
            important: None,
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: source.clone(),
        });
    }
    element
        .unmodeled_style
        .retain(|entry| !CONSUMED.contains(&entry.css_property.as_str()));
    element.unresolved_style.retain(|issue| {
        issue
            .text
            .split_once(':')
            .is_none_or(|(name, _)| !CONSUMED.contains(&name.trim().to_ascii_lowercase().as_str()))
    });
}

/// The clamp cuts the text only where the block axis hides what is over.
fn max_lines(style: &[sm::StyleDeclaration], lines: u32, clamp: &str) -> sm::StyleValue {
    let mut overflow = style.iter().filter(|d| d.property == P::OverflowY);
    match (overflow.next(), overflow.next()) {
        (None, _) => unresolved(clamp, LEGACY_CLAMP_VISIBLE_OVERFLOW),
        (Some(declaration), None) if declaration.when.is_none() => match &declaration.value {
            V::Keyword { value } if matches!(value.as_str(), "hidden" | "clip") => V::Number {
                value: f64::from(lines),
            },
            V::Keyword { value } if matches!(value.as_str(), "visible" | "auto" | "scroll") => {
                unresolved(clamp, LEGACY_CLAMP_VISIBLE_OVERFLOW)
            }
            _ => unresolved(clamp, LEGACY_CLAMP_OVERFLOW_UNKNOWN),
        },
        _ => unresolved(clamp, LEGACY_CLAMP_OVERFLOW_UNKNOWN),
    }
}

fn unresolved(text: &str, reason: &str) -> V {
    V::Unresolved {
        text: text.to_owned(),
        reason: reason.to_owned(),
        refinement: None,
    }
}
