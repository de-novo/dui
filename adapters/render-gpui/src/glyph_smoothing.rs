//! `glyphSmoothing` through GPUI's one application-wide text rendering mode.
//!
//! gpui 0.3 has no per-run anti-aliasing control, only `App::set_text_rendering_mode`
//! (platform default, subpixel or grayscale). A document whose elements all use one
//! value draws with it; a document that mixes values, or asks for `none` (aliased glyph
//! edges, which GPUI cannot draw), keeps the platform default and reports why.

use gpui::TextRenderingMode;
use serde_json::Value;
use std::cell::Cell;

pub const MIXED: &str = "gpui 0.3 has one application-wide text rendering mode, and this document uses more than one glyphSmoothing value";
pub const ALIASED: &str = "gpui 0.3 has no aliased text rendering mode for glyphSmoothing: none";

/// The rendering mode for a keyword, or why GPUI cannot draw it.
fn mode(keyword: &str) -> Result<TextRenderingMode, &'static str> {
    match keyword {
        "auto" => Ok(TextRenderingMode::PlatformDefault),
        "grayscale" => Ok(TextRenderingMode::Grayscale),
        "subpixel" => Ok(TextRenderingMode::Subpixel),
        _ => Err(ALIASED),
    }
}

fn winning_keyword(node: &Value) -> Option<String> {
    node.get("style")
        .and_then(Value::as_array)?
        .iter()
        .rev()
        .find(|declaration| {
            declaration.get("property").and_then(Value::as_str) == Some("glyphSmoothing")
                && declaration.get("when").is_none()
        })
        .and_then(|declaration| declaration.get("value"))
        .and_then(|value| match value.get("kind").and_then(Value::as_str) {
            Some("keyword") => value
                .get("value")
                .and_then(Value::as_str)
                .map(str::to_owned),
            _ => Some(String::new()),
        })
}

fn collect(node: &Value, inherited: &str, used: &mut Vec<String>) {
    let own = winning_keyword(node);
    let value = match own.as_deref() {
        Some("inherit") | None => inherited.to_owned(),
        Some("initial" | "unset") => "auto".to_owned(),
        Some(other) => other.to_owned(),
    };
    if !used.contains(&value) {
        used.push(value.clone());
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        collect(child, &value, used);
    }
}

/// The one rendering mode for the document's root, or why it cannot be applied.
pub fn document_mode(root: &Value) -> Result<TextRenderingMode, &'static str> {
    let mut used = Vec::new();
    collect(root, "auto", &mut used);
    match used.as_slice() {
        [only] => mode(only),
        _ => Err(MIXED),
    }
}

/// The one rendering mode for a model's root component, or why it cannot be applied.
pub fn model_mode(model: &Value) -> Result<TextRenderingMode, &'static str> {
    crate::model_root(model).map_or(Ok(TextRenderingMode::PlatformDefault), document_mode)
}

pub const SHARED_WINDOW: &str = "the map viewer draws every card in one GPUI application, whose single text rendering mode stays the platform default";

/// The map viewer shows many documents in one application and cannot switch its
/// rendering mode per card: a document value other than `auto` is reported there.
pub(crate) fn report_in_shared_window(model: &Value, report: &mut crate::RenderReport) {
    if matches!(model_mode(model), Ok(mode) if mode != TextRenderingMode::PlatformDefault) {
        report.unrenderable.push(crate::RenderIssue {
            property: "glyphSmoothing".to_owned(),
            text: "glyphSmoothing".to_owned(),
            reason: SHARED_WINDOW.to_owned(),
            unrenderable: true,
        });
    }
}

thread_local! {
    static DOCUMENT: Cell<Option<Result<TextRenderingMode, &'static str>>> =
        const { Cell::new(None) };
}

/// Remember the document's mode while its report is collected.
pub(crate) fn enter_document(root: Option<&Value>) {
    DOCUMENT.with(|slot| slot.set(root.map(document_mode)));
}

pub(crate) fn leave_document() {
    DOCUMENT.with(|slot| slot.set(None));
}

/// Whether the shared painter draws this element's `glyphSmoothing`, and why not.
pub(crate) fn support() -> Option<Result<(), &'static str>> {
    DOCUMENT
        .with(|slot| slot.get())
        .map(|state| state.map(drop))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(value: Option<&str>, children: Vec<Value>) -> Value {
        let style = value.map_or_else(Vec::new, |value| {
            vec![
                json!({"property": "glyphSmoothing", "value": {"kind": "keyword", "value": value}}),
            ]
        });
        json!({"kind": "element", "style": style, "children": children})
    }

    #[test]
    fn one_document_value_becomes_the_application_mode() {
        let uniform = node(Some("grayscale"), vec![node(None, vec![])]);
        assert_eq!(document_mode(&uniform), Ok(TextRenderingMode::Grayscale));
        let restated = node(Some("subpixel"), vec![node(Some("subpixel"), vec![])]);
        assert_eq!(document_mode(&restated), Ok(TextRenderingMode::Subpixel));
        assert_eq!(
            document_mode(&node(None, vec![])),
            Ok(TextRenderingMode::PlatformDefault)
        );
        let mixed = node(Some("grayscale"), vec![node(Some("auto"), vec![])]);
        assert_eq!(document_mode(&mixed), Err(MIXED));
        assert_eq!(document_mode(&node(Some("none"), vec![])), Err(ALIASED));
    }
}
