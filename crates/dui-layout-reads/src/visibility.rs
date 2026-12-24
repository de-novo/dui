//! Reads the visibility values that hide a box or its contents.

use super::unmodeled_values::{declaration_value_text, simple_css_keyword};
use dui_core::source_model as sm;
use serde_json::{Value, json};

pub(super) fn content_visibility_keyword(element: &sm::Element) -> Option<String> {
    let mut entries = element
        .unmodeled_style
        .iter()
        .filter(|s| s.css_property == "content-visibility");
    let declaration = entries.next()?;
    if entries.next().is_some() || declaration.syntax != sm::StyleSyntax::Stylesheet {
        return None;
    }
    simple_css_keyword(&declaration.text)
}

pub(super) fn visibility_evidence(element: &sm::Element) -> Option<Value> {
    if content_visibility_keyword(element).as_deref() != Some("auto") {
        return None;
    }
    let mut visibility = json!({"declared":"auto", "skipped":"unverified"});
    // The model keeps the given length. Only the source says that a remembered size wins.
    let remembers = |text: &str| {
        declaration_value_text(text)
            .split_ascii_whitespace()
            .any(|part| part.eq_ignore_ascii_case("auto"))
    };
    let typed = |style: &sm::StyleDeclaration| {
        matches!(
            style.property,
            sm::StyleProperty::ContainedIntrinsicWidth
                | sm::StyleProperty::ContainedIntrinsicHeight
        )
    };
    if element
        .unmodeled_style
        .iter()
        .any(|s| s.css_property.starts_with("contain-intrinsic-") && remembers(&s.text))
        || element
            .style
            .iter()
            .any(|style| typed(style) && remembers(&style.from.text))
    {
        visibility["rememberedSize"] = json!("unverified");
    }
    Some(visibility)
}
