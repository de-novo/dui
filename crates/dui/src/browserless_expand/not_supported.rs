//! What a page used and dui does not have: the words for its card, and who used it for the
//! developer. A page that only asks whether an API exists is not listed.

use dui_core::source_model::{Diagnostic, NOT_SUPPORTED};
use serde_json::Value;
use std::collections::BTreeMap;

/// The first part of an API's name, and what a person gets from it.
const FEATURES: &[(&str, &str)] = &[
    ("Audio", "sound effects"),
    ("Bluetooth", "Bluetooth devices"),
    ("Gamepad", "game controllers"),
    ("Media", "recording and streaming"),
    ("Notification", "browser notifications"),
    ("OffscreenCanvas", "drawing in the background"),
    ("PaymentRequest", "payment by the browser"),
    ("PushManager", "browser notifications"),
    ("RTC", "video calls"),
    ("SharedWorker", "work shared by several tabs"),
    ("Speech", "speech"),
    ("WebTransport", "a live connection"),
    ("bitmaprenderer", "drawing"),
    ("webgl", "3D drawing"),
    ("webgpu", "3D drawing"),
];

fn words(name: &str) -> String {
    let feature = FEATURES.iter().find(|(start, _)| name.starts_with(start));
    match feature {
        Some((_, feature)) => format!("{feature} ({name})"),
        None => format!("a browser feature ({name})"),
    }
}

pub(super) fn diagnostics(execution: &Value) -> Vec<Diagnostic> {
    let mut used = BTreeMap::new();
    for api in execution["usedMissingApis"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let (Some(name), Some(by)) = (api["name"].as_str(), api["by"].as_str()) {
            used.insert(words(name), format!("{name} by {by}"));
        }
    }
    let canvases = execution["canvases"].as_array().into_iter().flatten();
    for canvas in canvases.filter(|canvas| canvas["connected"] == true) {
        let kinds = canvas["unsupportedContextRequests"].as_array();
        for kind in kinds.into_iter().flatten().filter_map(Value::as_str) {
            let by = canvas["xpath"].as_str().unwrap_or("a canvas");
            used.entry(words(kind))
                .or_insert_with(|| format!("{kind} by {by}"));
        }
    }
    if used.is_empty() {
        return Vec::new();
    }
    let page = execution["settledUrl"].as_str().unwrap_or("the page");
    let note = |code: &str, message| Diagnostic {
        code: code.to_owned(),
        message,
        location: None,
    };
    let list = |items: Vec<&String>| items.into_iter().cloned().collect::<Vec<_>>().join(", ");
    vec![
        note(
            NOT_SUPPORTED,
            format!("Not supported here: {}", list(used.keys().collect())),
        ),
        note(
            "missing-api-used",
            format!("On {page}: {}", list(used.values().collect())),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::{NOT_SUPPORTED, diagnostics};
    use serde_json::json;

    #[test]
    fn what_a_page_used_and_dui_does_not_have_is_said_once() {
        let canvas = |connected| {
            json!({"connected": connected, "xpath": "/html[1]/canvas[1]",
                "unsupportedContextRequests": ["webgl"]})
        };
        let execution = json!({
            "settledUrl": "https://app.test/map",
            "missingBrowserApis": ["RTCPeerConnection"],
            "usedMissingApis": [{"name": "Notification", "by": "assets/app.js:1:20"}],
            "canvases": [canvas(true), canvas(true), canvas(false)],
        });
        let said = diagnostics(&execution);
        let said: Vec<_> = said.iter().map(|d| (&*d.code, &*d.message)).collect();
        assert_eq!(
            said,
            [
                (
                    NOT_SUPPORTED,
                    "Not supported here: 3D drawing (webgl), browser notifications (Notification)"
                ),
                (
                    "missing-api-used",
                    "On https://app.test/map: webgl by /html[1]/canvas[1], \
                     Notification by assets/app.js:1:20"
                ),
            ]
        );
        // Asking for an API, and a canvas that is not on the page, need no words.
        let asked =
            json!({"missingBrowserApis": ["RTCPeerConnection"], "canvases": [canvas(false)]});
        assert!(diagnostics(&asked).is_empty());
    }
}
