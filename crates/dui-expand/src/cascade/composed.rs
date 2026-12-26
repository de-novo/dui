//! CSS winners whose on-screen effect another model property already expresses.
//!
//! These properties have no model property of their own. A proven winner either adds the
//! effect to an existing property or turns out to change nothing, in which case the
//! declaration stays on the element as evidence without a paint or layout effect.

use super::page_initial::PageInitials;
use dui_core::source_model as sm;
use sm::{StyleProperty as P, StyleValue as V};

pub(super) fn apply(node: &mut sm::Node, initials: &PageInitials) {
    if let sm::Node::Element(element) = node {
        map_element(element, initials);
    }
    for child in node.children_mut() {
        apply(child, initials);
    }
}

/// The value a declaration gives one property, also when the declaration is a shorthand of
/// it. `None` when the shorthand does not split.
pub(super) fn longhand_value(css_property: &str, text: &str) -> Option<String> {
    let value = super::line_clamp::declaration_text(text);
    let name = text
        .split_once(':')
        .map(|(name, _)| name.trim().to_ascii_lowercase())
        .filter(|name| {
            name != css_property
                && (name == "font" || dui_css::simple_shorthand::targets(name).is_some())
        });
    match name {
        // CSS Fonts 4 §3.1: the shorthand cannot set `font-size-adjust` and resets it. A lone
        // `var()` may still be a CSS-wide keyword, which would say something else.
        Some(name) if name == "font" => {
            if value.split_whitespace().nth(1).is_some() {
                Some("none".to_owned())
            } else {
                Some(value.to_owned()).filter(|value| !value.contains("var("))
            }
        }
        Some(name) => dui_css::simple_shorthand::longhand_text(&name, value, css_property),
        None => Some(value.to_owned()),
    }
}

/// Whether the inline style puts the element on a motion path. `None` when it does not set
/// `offset-path`. A value the model cannot read still counts as a path: its offset transform
/// has a place in the list even while the path itself is only reported.
pub(super) fn inline_motion_path(element: &sm::Element) -> Option<bool> {
    let entry = element.unmodeled_style.iter().find(|entry| {
        entry.syntax == sm::StyleSyntax::Inline && entry.css_property == "offset-path"
    })?;
    let value = longhand_value("offset-path", &entry.text);
    Some(!value.is_some_and(|value| {
        ["none", "initial", "unset", "revert"]
            .iter()
            .any(|none| value.eq_ignore_ascii_case(none))
    }))
}

/// One CSS winner that states several simple styles becomes those styles.
fn split_winners(element: &mut sm::Element, initials: &PageInitials) {
    for index in (0..element.unmodeled_style.len()).rev() {
        let Some(entry) = element.unmodeled_style.get(index) else {
            continue;
        };
        let css_property = entry.css_property.as_str();
        if !(dui_css::simple::SPLIT_CSS
            .iter()
            .any(|(split, _)| *split == css_property)
            || dui_css::motion::CSS_PROPERTIES.contains(&css_property))
            || !matches!(
                entry.syntax,
                sm::StyleSyntax::Stylesheet | sm::StyleSyntax::Inline
            )
            || element
                .unmodeled_style
                .iter()
                .filter(|other| other.css_property == css_property)
                .count()
                > 1
        {
            continue;
        }
        // Path data is case-sensitive: `L` and `l` are different commands.
        let Some(value) = longhand_value(css_property, &entry.text) else {
            continue;
        };
        let value = if dui_css::motion::CSS_PROPERTIES.contains(&css_property) {
            value
        } else {
            value.to_ascii_lowercase()
        };
        // `font: inherit` on a control says nothing that the element would not take from its
        // parent anyway, so no style is left to state.
        let parts = if dui_css::simple::keeps_the_parents_value(css_property, &value) {
            Vec::new()
        } else {
            let value = initials.value(css_property, &value);
            let Some(parts) = dui_css::simple::split(css_property, value)
                .or_else(|| dui_css::motion::split(css_property, value))
            else {
                continue;
            };
            parts
        };
        let entry = element.unmodeled_style.remove(index);
        let reason = format!("unmodeled property {}", entry.css_property);
        element.unresolved_style.retain(|issue| {
            issue.css_property.as_deref() != Some(entry.css_property.as_str())
                || issue.reason != reason
        });
        for (property, value) in parts {
            element.style.push(sm::StyleDeclaration {
                property,
                value,
                important: None,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: entry.syntax,
                    text: entry.text.clone(),
                    location: entry.location.clone(),
                },
            });
        }
    }
}

/// Resolve a standalone name, retaining the authored spelling as the source.
/// A fragment of an identifier or an undecided variable cannot prove isolation.
pub(super) fn substituted_transition_name(
    text: &str,
    ctx: super::element_ctx::ElementCascadeCtx<'_>,
) -> Option<String> {
    use super::custom_properties::{Substitution, substitute_vars};
    let raw = super::line_clamp::declaration_text(text);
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
    let name = text.trim();
    dui_css::syntax::is_css_ident_with_escapes(name).then(|| name.to_owned())
}

fn map_element(element: &mut sm::Element, initials: &PageInitials) {
    split_winners(element, initials);
    let mut settled = Vec::new();
    for entry in &element.unmodeled_style {
        if !matches!(
            entry.syntax,
            sm::StyleSyntax::Stylesheet | sm::StyleSyntax::Inline
        ) || element
            .unmodeled_style
            .iter()
            .filter(|other| other.css_property == entry.css_property)
            .count()
            > 1
        {
            continue;
        }
        let value = if entry.css_property == "view-transition-name" {
            let raw = entry
                .substituted_value
                .as_deref()
                .unwrap_or_else(|| super::line_clamp::declaration_text(&entry.text));
            if !dui_css::syntax::is_css_ident_with_escapes(raw) {
                continue;
            }
            dui_css::syntax::unescape_css(raw).to_ascii_lowercase()
        } else {
            super::line_clamp::declaration_value(&entry.text)
        };
        match (entry.css_property.as_str(), value.as_str()) {
            // SVG 2 §13.11 leaves this a hint. Chromium 161 lays out and paints these values
            // the same; only optimizeSpeed drops ligatures.
            ("text-rendering", "auto" | "optimizelegibility" | "geometricprecision") => {
                settled.push((entry.css_property.clone(), None));
            }
            ("view-transition-name", "none" | "initial" | "unset") => {
                settled.push((entry.css_property.clone(), None));
            }
            // CSS View Transitions 1 §2.1.1: any other name forms a stacking context, also
            // while no transition runs. Inheritance and rollback need other winners.
            ("view-transition-name", "inherit" | "default" | "revert" | "revert-layer") => {}
            ("view-transition-name", _) => {
                settled.push((
                    entry.css_property.clone(),
                    Some(sm::StyleSource {
                        syntax: entry.syntax,
                        text: entry.text.clone(),
                        location: entry.location.clone(),
                    }),
                ));
            }
            _ => {}
        }
    }
    for (css_property, isolates) in settled {
        for entry in &mut element.unmodeled_style {
            if entry.css_property == css_property {
                entry.affects_paint = false;
                entry.affects_layout = false;
            }
        }
        element.unresolved_style.retain(|issue| {
            issue.css_property.as_deref() != Some(css_property.as_str())
                || issue.reason != format!("unmodeled property {css_property}")
        });
        let Some(from) = isolates else {
            continue;
        };
        // The name isolates whatever `isolation` itself says.
        element.style.retain(|d| d.property != P::Isolation);
        element.style.push(sm::StyleDeclaration {
            property: P::Isolation,
            value: V::Keyword {
                value: "isolate".into(),
            },
            important: None,
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from,
        });
    }
}
