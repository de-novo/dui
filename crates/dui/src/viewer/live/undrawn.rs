//! What a picture does not show of its page, so that no page counts as complete without it.

use dui_core::source_model::SourceModel;
use serde_json::Value;

const CODE: &str = "shadow-root-unresolved";

/// The elements whose content is missing in the picture of an executed `model`, a line for each
/// kind, or nothing when it shows all.
pub(in crate::viewer) fn undrawn(model: &Value) -> Option<String> {
    let said = model["diagnostics"].as_array()?;
    if !said.iter().any(|said| said["code"] == CODE) {
        return None;
    }
    lines(&SourceModel::from_document(model).ok()?)
}

/// The same for a model as the viewers get it.
pub(super) fn undrawn_in(model: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(model).ok()?;
    if !text.contains(CODE) {
        return None;
    }
    lines(&SourceModel::from_json(text).ok()?)
}

fn lines(model: &SourceModel) -> Option<String> {
    let lines = model.undrawn_content();
    (!lines.is_empty()).then(|| lines.join("\n"))
}
