// Shared by both readers. A missing model or failed layout is never a clean control.
pub fn cases(mut check: impl FnMut(&str, &str, u32, u32, bool)) {
    let dir = std::path::PathBuf::from(
        std::env::var_os("DUI_MARKER_MODELS").expect("run built_marker_notices first"),
    );
    for (width, height) in [(390, 844), (1440, 920)] {
        for name in ["short", "bend", "override"] {
            let text = std::fs::read_to_string(dir.join(format!("{name}-{width}.json")))
                .expect("CLI output");
            let model: serde_json::Value = serde_json::from_str(&text).expect("model");
            assert!(model["executedDocument"].is_object());
            let view = format!("{width}x{height}");
            let mut witnesses = Vec::new();
            marker_witnesses(&model["components"][0]["root"], &mut witnesses);
            assert_eq!(witnesses.len(), 1, "{name} at {view}");
            let props = &witnesses[0]["props"];
            assert_eq!(
                props["data-marker-case"]["value"], name,
                "another marker case"
            );
            assert_eq!(
                props["data-marker-viewport"]["value"], view,
                "another viewport"
            );
            let id = model["screens"][0]["id"].as_str().expect("screen id");
            check(&text, id, width, height, name == "bend");
        }
    }
}

/// Check the client's own observations independently of the filename.
fn marker_witnesses<'a>(node: &'a serde_json::Value, out: &mut Vec<&'a serde_json::Value>) {
    if node["props"]["class"]["value"] == "runtime-order-target" {
        out.push(node);
    }
    if let Some(children) = node["children"].as_array() {
        for child in children {
            marker_witnesses(child, out);
        }
    }
}

pub fn check_report(rows: &serde_json::Value, screen: &str, missing: bool) {
    assert_eq!(rows.as_array().expect("live reports").len(), 1);
    let row = &rows[0];
    assert_eq!(row["screen"], screen);
    assert_eq!(row["number"], 1, "{rows}");
    if missing {
        assert_eq!(row["condition"], "incomplete", "{rows}");
        let reason = row["reason"].as_str().expect("notice reason");
        assert_eq!(reason.lines().count(), 1, "{reason}");
        for part in [
            "<svg>: a part of it is missing",
            "another drawing",
            "xlink:title",
        ] {
            assert!(reason.contains(part), "{reason}");
        }
    } else {
        assert_eq!(row["condition"], "current", "{rows}");
        assert!(row["reason"].is_null(), "{rows}");
    }
}
