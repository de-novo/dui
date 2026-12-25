//! `glyphSmoothing: subpixel` through GPUI's one application-wide text rendering mode.
//!
//! The painter draws `grayscale` and `none` itself, from the plain coverage of the glyphs.
//! gpui 0.3 has no per-run control over subpixel smoothing, only
//! `App::set_text_rendering_mode`. A document whose elements all ask for `subpixel` draws
//! with it. On macOS that is what the platform does by default, so there it may stand beside
//! other values; elsewhere such a document keeps the default and reports why.

use gpui::TextRenderingMode;
use serde_json::Value;
use std::cell::Cell;

pub const MIXED: &str = "gpui 0.3 has one application-wide text rendering mode, and this document uses glyphSmoothing: subpixel beside another value";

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

fn is_none(node: &Value, property: &str) -> bool {
    node.get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .find(|declaration| declaration.get("property").and_then(Value::as_str) == Some(property))
        .is_some_and(|declaration| {
            declaration
                .pointer("/value/value")
                .and_then(Value::as_str)
                .is_some_and(|value| value == "none")
        })
}

/// Text that has glyphs; text dui cannot read may have some.
fn has_glyphs(text: Result<String, String>) -> bool {
    text.map_or(true, |text| !text.trim().is_empty())
}

/// The values of the elements that draw text themselves. An element without text of its
/// own, such as the `html` around a `body` that sets the property, draws nothing with it.
fn collect(node: &Value, inherited: &str, used: &mut Vec<String>) {
    let mut record = |value: &str| {
        if !used.iter().any(|known| known == value) {
            used.push(value.to_owned());
        }
    };
    if node.get("kind").and_then(Value::as_str) == Some("text") {
        if has_glyphs(crate::text_content(node)) {
            record(inherited);
        }
        return;
    }
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    if matches!(tag, "head" | "style" | "script" | "title" | "template") || is_none(node, "display")
    {
        return;
    }
    let own = winning_keyword(node);
    let value = match own.as_deref() {
        Some("inherit" | "unset") | None => inherited.to_owned(),
        Some("initial") => "auto".to_owned(),
        Some(other) => other.to_owned(),
    };
    let marker = node
        .pointer("/marker/content/text")
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty());
    if marker || crate::shared::control_text::shows_text(node) {
        record(&value);
    }
    for child in crate::drawn_children(node) {
        collect(child, &value, used);
    }
}

/// The one rendering mode for the document's root, or why it cannot be applied.
pub fn document_mode(root: &Value) -> Result<TextRenderingMode, &'static str> {
    let mut used = Vec::new();
    collect(root, "auto", &mut used);
    if !used.iter().any(|value| value == "subpixel") {
        Ok(TextRenderingMode::PlatformDefault)
    } else if used.len() == 1 {
        Ok(TextRenderingMode::Subpixel)
    } else if cfg!(target_os = "macos") {
        Ok(TextRenderingMode::PlatformDefault)
    } else {
        Err(MIXED)
    }
}

/// The one rendering mode for a model's root component, or why it cannot be applied.
pub fn model_mode(model: &Value) -> Result<TextRenderingMode, &'static str> {
    crate::model_root(model).map_or(Ok(TextRenderingMode::PlatformDefault), document_mode)
}

pub const SHARED_WINDOW: &str = "the map viewer draws every card in one GPUI application, whose single text rendering mode stays the platform default";

/// The map viewer shows many documents in one application and cannot switch its
/// rendering mode per card, so `subpixel` is reported there.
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

/// The mode of the document that is reported.
pub(crate) type Mode = Option<Result<TextRenderingMode, &'static str>>;

thread_local! {
    static DOCUMENT: Cell<Mode> = const { Cell::new(None) };
}

/// Remember the document's mode while its report is collected.
pub(crate) fn enter_document(root: Option<&Value>) {
    DOCUMENT.with(|slot| slot.set(root.map(document_mode)));
}

/// Leaves the document and gives its mode, to [`return_to`] it.
pub(crate) fn leave_document() -> Mode {
    DOCUMENT.take()
}

pub(crate) fn return_to(document: Mode) {
    DOCUMENT.set(document);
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

    /// `subpixel` beside another value.
    fn beside() -> Result<TextRenderingMode, &'static str> {
        if cfg!(target_os = "macos") {
            Ok(TextRenderingMode::PlatformDefault)
        } else {
            Err(MIXED)
        }
    }

    fn text(value: &str) -> Value {
        json!({"kind": "text", "parts": [{"kind": "literal", "value": value}]})
    }

    #[test]
    fn only_elements_that_draw_text_count() {
        // Chrome draws the same picture with the rule on `body` as on `html`.
        let body = node(Some("subpixel"), vec![node(None, vec![text("Text")])]);
        let html = node(None, vec![text(" \n"), body]);
        assert_eq!(document_mode(&html), Ok(TextRenderingMode::Subpixel));
        let mut hidden = node(Some("grayscale"), vec![text("Hidden")]);
        hidden["style"]
            .as_array_mut()
            .expect("style")
            .push(json!({"property": "display", "value": {"kind": "keyword", "value": "none"}}));
        let page = node(Some("subpixel"), vec![text("Text"), hidden]);
        assert_eq!(document_mode(&page), Ok(TextRenderingMode::Subpixel));
        let mut field = node(Some("subpixel"), vec![]);
        field["tag"] = json!("input");
        field["props"] = json!({"value": {"kind": "literal", "value": "Ag"}});
        let page = node(Some("grayscale"), vec![text("Text"), field]);
        assert_eq!(document_mode(&page), beside());
        let mut item = node(Some("subpixel"), vec![]);
        item["marker"] = json!({"content": {"kind": "text", "text": "1. "}});
        let page = node(Some("grayscale"), vec![text("Text"), item]);
        assert_eq!(document_mode(&page), beside());
        assert_eq!(
            document_mode(&node(Some("none"), vec![])),
            Ok(TextRenderingMode::PlatformDefault)
        );
    }

    #[test]
    fn one_document_value_becomes_the_application_mode() {
        let uniform = node(Some("grayscale"), vec![node(None, vec![text("Ag")])]);
        assert_eq!(
            document_mode(&uniform),
            Ok(TextRenderingMode::PlatformDefault)
        );
        let restated = node(
            Some("subpixel"),
            vec![node(Some("subpixel"), vec![text("Ag")])],
        );
        assert_eq!(document_mode(&restated), Ok(TextRenderingMode::Subpixel));
        assert_eq!(
            document_mode(&node(None, vec![])),
            Ok(TextRenderingMode::PlatformDefault)
        );
        let mixed = node(
            Some("subpixel"),
            vec![text("Ag"), node(Some("auto"), vec![text("Ag")])],
        );
        assert_eq!(document_mode(&mixed), beside());
    }
}
