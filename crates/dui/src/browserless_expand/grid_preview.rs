//! Owns the preview slots drawn when an executed grid has no finite size.

use super::model_queries::literal_string;
use dui_core::source_model::{self as sm};

/// The preview must never enter layout feedback or turn an uncertain read into
/// a measurement. Keep both the original declaration and the unresolved evidence.
pub(super) fn preview_grid_slots(node: &mut sm::Node, diagnostics: &mut Vec<sm::Diagnostic>) {
    if let sm::Node::Element(element) = node
        && element
            .props
            .get("data-dui-layout-read")
            .and_then(literal_string)
            == Some("unknown")
    {
        for declaration in &mut element.style {
            if declaration.property == sm::StyleProperty::GridTemplateColumns
                && let sm::StyleValue::Unresolved {
                    text, refinement, ..
                } = &mut declaration.value
                && refinement.is_none()
                && let Some(preview) = dui_css::grid_preview(&declaration.from.text, text)
            {
                let from = &declaration.from;
                diagnostics.push(sm::Diagnostic {
                    code: "unverified-grid-preview".into(),
                    message: format!("{}: preview uses intrinsic sizing or the declared fallback for an unresolved grid track ({text}).", element.id),
                    location: Some(from.location.clone()),
                });
                *refinement = Some(Box::new(preview));
            }
        }
    }
    for child in node.children_mut() {
        preview_grid_slots(child, diagnostics);
    }
}
