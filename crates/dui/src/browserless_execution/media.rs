//! The discrete queries a page can answer before its first style or script runs.

use dui_core::source_model::ColorScheme;
use dui_expand::MediaEnvironment;
use serde_json::{Map, Value, json};

/// Keep the six original keywords for bootstraps. The worker takes the answers out
/// of the state before exposing it to a bootstrap. No layout or query text crosses
/// this boundary: the DOM engine still owns parsing, ranges and compound queries.
pub(crate) fn bind_media(state: &mut Value, media: MediaEnvironment, color_scheme: ColorScheme) {
    let mut keywords = Map::new();
    let mut answers = Map::new();
    for (name, keyword) in [
        ("prefers-color-scheme", json!(color_scheme)),
        ("hover", json!(media.hover)),
        ("pointer", json!(media.pointer)),
        (
            "prefers-reduced-motion",
            json!(media.prefers_reduced_motion),
        ),
        ("prefers-contrast", json!(media.prefers_contrast)),
        ("forced-colors", json!(media.forced_colors)),
    ] {
        if let Some(bare) = media.matches_bare_feature(name) {
            let answer = json!({ "keyword": keyword, "bare": bare });
            // This execution has one pointing device. Do not generalize this to
            // static documents, where the set of other devices is unknown.
            if matches!(name, "hover" | "pointer") {
                answers.insert(format!("any-{name}"), answer.clone());
            }
            answers.insert(name.into(), answer);
        }
        keywords.insert(name.into(), keyword);
    }
    state["media"] = Value::Object(keywords);
    state["_duiMediaAnswers"] = Value::Object(answers);
}
