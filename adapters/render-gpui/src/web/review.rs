use serde_json::Value;

pub(super) fn dimensions(viewport: &Value) -> String {
    let pixels = |v: &Value| v.as_f64().map_or_else(|| v.to_string(), |n| n.to_string());
    format!("{}×{}", pixels(&viewport[0]), pixels(&viewport[1]))
}

pub(super) fn signature(value: &Value) -> String {
    let runs = value
        .as_array()
        .or_else(|| value["runs"].as_array())
        .or_else(|| value["projects"].as_array());
    runs.into_iter()
        .flatten()
        .map(|r| {
            let key = if r["key"].is_null() {
                &r["id"]
            } else {
                &r["key"]
            };
            [key, &r["version"], &r["archive"]]
                .map(|v| match v {
                    Value::Null => String::new(),
                    Value::String(s) => s.clone(),
                    _ => v.to_string(),
                })
                .join(":")
        })
        .collect::<Vec<_>>()
        .join("|")
}

pub(super) fn message(state: &Value, notice: &str, updated: bool, dimensions: &str) -> String {
    let next = &state["selection"];
    let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut parts = vec![notice.to_owned()];
    if updated && !notice.starts_with("Archive updated") {
        parts.push("Archive updated".into())
    }
    parts.extend([
        word(&next["name"]),
        word(&next["error"]),
        format!("{} of {} screens", state["visible"], state["cards"]),
        format!("{} theme", word(&state["theme"])),
        dimensions.to_owned(),
        word(&state["activeProject"]),
        word(&next["state"]),
        word(&next["overlay"]),
    ]);
    if let Some(set) = state["activeValueSet"].as_str().filter(|s| !s.is_empty()) {
        parts.push(format!("set {set}"))
    }
    parts.push(word(&state["tab"]));
    if state["tab"] == "comments" && !next.is_null() {
        parts.push(format!(
            "{} comments on this screen",
            state["screenComments"]
        ))
    }
    parts.retain(|s| !s.is_empty());
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_label_keeps_fractional_pixels_but_drops_trailing_zeroes() {
        assert_eq!(dimensions(&serde_json::json!([390.0, 844.0])), "390×844");
        assert_eq!(dimensions(&serde_json::json!([390.5, 844])), "390.5×844");
    }
    use serde_json::json;
    #[test]
    fn archive_revision_covers_each_run_and_both_manifest_forms() {
        let runs = json!([{"key":"a","id":"x","version":2,"archive":"app"},{"id":"b"}]);
        for form in [runs.clone(), json!({"runs":runs}), json!({"projects":runs})] {
            assert_eq!(signature(&form), "a:2:app|b::");
        }
        assert_ne!(
            signature(&runs),
            signature(&json!([{"key":"a","version":3,"archive":"app"},{"id":"b"}]))
        );
    }
    #[test]
    fn reload_remains_announced_after_temporary_message() {
        let state = json!({"visible":1,"cards":3,"theme":"dark","activeProject":"a","selection":{"name":"Orders"},"tab":"comments","screenComments":2});
        assert_eq!(
            message(&state, "Saved", true, "390×844"),
            "Saved, Archive updated, Orders, 1 of 3 screens, dark theme, 390×844, a, comments, 2 comments on this screen"
        );
        assert_eq!(
            message(&state, "Archive updated. Reload", true, "")
                .matches("Archive updated")
                .count(),
            1
        );
    }
}
