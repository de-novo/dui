//! Shell wiring for source-model-derived screen assertions.
//!
//! Extraction is best-effort at this boundary: a capture still runs when the model cannot be
//! extracted, and the shared verifier reports the missing assertion instead of guessing one.

use serde_json::{Value, json};
use std::path::Path;

fn extract_model(project: &Path) -> Result<Option<dui_core::source_model::SourceModel>, String> {
    if crate::vue::is_vue_project(project) {
        return crate::vue::extract_source_model(project)
            .map(Some)
            .map_err(|(_, error)| {
                error["reason"]
                    .as_str()
                    .unwrap_or("Vue source extraction failed")
                    .to_owned()
            });
    }
    let entry = match crate::tsx_map::entry(project) {
        Ok(Some(entry)) => entry,
        Ok(None) => return Ok(None),
        Err((_, error)) => {
            return Err(error["reason"]
                .as_str()
                .unwrap_or("no statically provable TSX entry")
                .to_owned());
        }
    };
    let mut semantic_service = crate::tsx_map::start_semantic_service(project);
    dui_lang_typescript::extract_with_oracle(project, &entry, semantic_service.as_deref_mut())
        .map(Some)
}

/// Derive route assertions once when router discovery writes a capture profile. The pure
/// derivation is in `dui-core`; this shell only performs extraction and JSON conversion.
pub(crate) fn attach_derived(project: &Path, profile: &mut Value) {
    if profile.get("screenDiscovery").is_none() {
        return;
    }
    let mut status = json!({"status":"unavailable"});
    match extract_model(project) {
        Ok(Some(model)) => {
            if let Ok(dump) = std::env::var("DUI_DUMP_MODEL")
                && !dump.is_empty()
                && let Ok(text) = serde_json::to_string(&model)
            {
                let _ = std::fs::write(dump, text);
            }
            let assertions = dui_core::screen_assertion::derive_assertions(&model);
            status = json!({
                "status": if assertions.is_empty() { "no-derivable-assertions" } else { "derived" },
                "routes": assertions.len(),
                "screens": model.screens.len(),
                "components": model.components.len(),
            });
            if !assertions.is_empty()
                && let Ok(encoded) = serde_json::to_value(&assertions)
            {
                profile["derivedScreenAssertions"] = encoded;
            }
        }
        Ok(None) => {
            status = json!({"status":"unavailable","reason":"no source-model entry"});
        }
        Err(reason) => {
            status = json!({"status":"unavailable","reason":reason});
        }
    }
    profile["screenAssertionDerivation"] = status;
}
