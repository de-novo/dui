//! `@namespace` rules and the default namespace of type selectors.

use super::selector::css_unescape;
use super::table::{Context, WalkState};
use crate::syntax::strip_css_comments;
use dui_core::source_model as m;

pub(super) fn apply_default_namespace(ast: &mut m::CssSelectorAst, namespace: &str) {
    for compound in &mut ast.compounds {
        compound.namespace = Some(namespace.to_owned());
        for pseudo in &mut compound.pseudo_classes {
            for selector in &mut pseudo.selectors {
                apply_default_namespace(selector, namespace);
            }
        }
    }
}

/// Records a default namespace declaration. CSS Namespaces 3 §2: `@namespace` rules must
/// follow any `@charset`/`@import` rules and precede all other non-ignored rules; one placed
/// after a style rule is invalid. A prefixed declaration only binds a prefix and sets no default.
pub(super) fn namespace_statement(text: &str, context: &Context, state: &mut WalkState<'_>) {
    let top_level = context.layer.is_none()
        && context.parent_selector.is_none()
        && context.when.is_empty()
        && context.limits.is_empty();
    if !top_level || state.namespace_closed {
        return;
    }
    let body = strip_css_comments(text);
    let body = body
        .trim()
        .get("@namespace".len()..)
        .unwrap_or("")
        .trim()
        .trim_end_matches(';')
        .trim();
    let uri = if let Some(rest) = body
        .get(..4)
        .filter(|head| head.eq_ignore_ascii_case("url("))
        .and_then(|_| body.get(4..))
    {
        rest.strip_suffix(')').map(|inner| unquote(inner.trim()))
    } else if body.starts_with('"') || body.starts_with('\'') {
        Some(unquote(body))
    } else {
        None
    };
    if let Some(uri) = uri {
        state.default_namespace = Some(uri);
    }
}

fn unquote(raw: &str) -> String {
    let raw = raw.trim();
    match (raw.chars().next(), raw.chars().last()) {
        (Some(open @ ('"' | '\'')), Some(close)) if open == close && raw.len() >= 2 => {
            css_unescape(&raw[1..raw.len() - 1])
        }
        _ => css_unescape(raw),
    }
}
