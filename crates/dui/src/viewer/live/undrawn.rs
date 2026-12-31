//! What a picture does not show of its page, so that no page counts as complete without it.

use dui_core::source_model::{FONT_MISSING, SourceModel, unshare_styles};
use serde_json::Value;

/// What a model says of itself when its picture can lack something.
const CODES: [&str; 2] = ["shadow-root-unresolved", FONT_MISSING];
/// Of a model that cannot be read. It cannot say which element, and never counts as complete.
const UNREADABLE: &str = "the content of an element is missing";

/// What is missing in the picture of an executed `model`, a line for each kind of element and each
/// font, or nothing when it shows all.
pub(in crate::viewer) fn undrawn(model: &Value) -> Option<String> {
    let said = model["diagnostics"].as_array()?;
    if !said
        .iter()
        .any(|said| CODES.iter().any(|code| said["code"] == *code))
    {
        return None;
    }
    lines(SourceModel::from_document(model))
}

/// The same for a model as the viewers get it, with its styles in tables.
pub(super) fn undrawn_in(model: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(model).ok()?;
    if !CODES.iter().any(|code| text.contains(code)) {
        return None;
    }
    match serde_json::from_str(text).map(unshare_styles) {
        Ok(Ok(model)) => undrawn(&model),
        Ok(Err(_)) | Err(_) => Some(UNREADABLE.to_owned()),
    }
}

fn lines<E>(model: Result<SourceModel, E>) -> Option<String> {
    let Ok(model) = model else {
        return Some(UNREADABLE.to_owned());
    };
    let lines = model.undrawn_content();
    (!lines.is_empty()).then(|| lines.join("\n"))
}
