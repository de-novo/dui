//! System colours in the element's used colour scheme.

use super::cache::USED_COLOR_SCHEMES;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::{Decision, InheritedKeyword};
use super::inherited_keyword::inherited_keyword;
use super::rule_lookup::exact_rule_ids;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// The scheme a system color resolves against: the document-proven scheme when the
/// pipeline proves one, otherwise the user-agent preference the viewport carries
/// (the production paths default that preference to light). Both inputs missing means
/// the value is unproven and stays unresolved.
fn effective_system_color_scheme(
    document_scheme: Option<sm::ColorScheme>,
    viewport: Option<Viewport>,
) -> Option<sm::ColorScheme> {
    document_scheme.or_else(|| viewport.and_then(|viewport| viewport.media.prefers_color_scheme))
}

/// The color scheme an element uses (CSS Color Adjustment 1 §2.2): its own or inherited
/// `color-scheme`, and the light one of the browser where nothing names a scheme. The
/// proven scheme of the document and the preference answer for a tree without its root.
pub(super) fn used_color_scheme(ctx: ElementCascadeCtx<'_>) -> Option<sm::ColorScheme> {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let key = (tree.evaluation_scope, tree.table_identity, element);
    if let Some(cached) = USED_COLOR_SCHEMES.with(|cache| cache.borrow().get(&key).copied()) {
        return cached;
    }
    let fallback = effective_system_color_scheme(color_scheme, viewport);
    let rules = exact_rule_ids(table, tree.table_identity, "color-scheme")
        .iter()
        .cloned()
        .collect();
    let used = match inherited_keyword(
        table,
        rules,
        tree,
        element,
        "color-scheme",
        viewport,
        color_scheme,
    ) {
        InheritedKeyword::Value(value) => {
            let named = |name: &str| value.split_ascii_whitespace().any(|part| part == name);
            match (named("light"), named("dark")) {
                (true, true) => fallback.or(Some(sm::ColorScheme::Light)),
                (false, true) => Some(sm::ColorScheme::Dark),
                (true, false) | (false, false) => Some(sm::ColorScheme::Light),
            }
        }
        // `normal` is the light scheme whatever the user prefers, once the root is known.
        InheritedKeyword::Initial
            if tree
                .by_id
                .values()
                .any(|index| tree.element(*index).tag == "html") =>
        {
            color_scheme.or(Some(sm::ColorScheme::Light))
        }
        InheritedKeyword::Initial => fallback.or(Some(sm::ColorScheme::Light)),
        InheritedKeyword::Unknown => fallback,
    };
    USED_COLOR_SCHEMES.with(|cache| {
        cache.borrow_mut().insert(key, used);
    });
    used
}

/// CSS Color 4 §6.2 system colors compute against the element's used color scheme.
/// The values are user-agent-defined, so they come from the measured Chromium profile
/// in dui-css, never from guessed constants.
pub(super) fn system_color_value(
    keyword: &str,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<sm::StyleValue> {
    let dark = color_scheme == Some(sm::ColorScheme::Dark);
    let own = dui_css::value::light_dark(keyword);
    let keyword = match &own {
        Some((light, dark_color)) => {
            let side = if dark { dark_color } else { light };
            if side.starts_with('#') {
                return Some(sm::StyleValue::Color {
                    value: side.clone(),
                    css: None,
                });
            }
            if side == "currentcolor" {
                return Some(sm::StyleValue::Keyword {
                    value: side.clone(),
                });
            }
            side.as_str()
        }
        None => keyword,
    };
    dui_css::system_colors::chromium_system_color(keyword, dark).map(|hex| sm::StyleValue::Color {
        value: hex.into(),
        css: None,
    })
}

pub(super) fn resolve_system_color(
    decision: Decision,
    property: sm::StyleProperty,
    ctx: ElementCascadeCtx<'_>,
) -> Decision {
    let system = matches!(
        &decision,
        Decision::Winner {
            value: sm::StyleValue::Keyword { .. },
            ..
        }
    );
    if !system {
        return decision;
    }
    let Some(color_scheme) = used_color_scheme(ctx) else {
        return decision;
    };
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::Color
            | P::Background
            | P::BorderColor
            | P::BorderTopColor
            | P::BorderRightColor
            | P::BorderBottomColor
            | P::BorderLeftColor
            | P::OutlineColor
            | P::DotColor
            | P::ShadowColor
            | P::TextDecorationColor
            | P::AccentColor
            | P::ControlThumbColor
            | P::ControlTrackColor
    ) {
        return decision;
    }
    match decision {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } => {
            if let sm::StyleValue::Keyword { value: keyword } = &value
                && let Some(color) = system_color_value(keyword, Some(color_scheme))
            {
                Decision::Winner {
                    value: color,
                    from,
                    rule_id,
                    declaration_css_property,
                }
            } else {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                }
            }
        }
        decision => decision,
    }
}
