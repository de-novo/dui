mod choices;
use crate::{
    app::App,
    expanded::{expanded_text_by_id, report_json},
};
use serde_json::json;
use std::{
    fs,
    sync::{Mutex, MutexGuard},
};

fn exclusive_search() -> MutexGuard<'static, ()> {
    static RUN: Mutex<()> = Mutex::new(());
    RUN.lock().unwrap_or_else(|err| err.into_inner())
}

#[test]
fn discover_actions_without_a_plan_and_keep_an_unchanged_click() {
    let _guard = exclusive_search();
    let app = App::build();
    let mut inputs = app.inputs.clone();
    inputs["states"]["default"]["execution"]
        .as_object_mut()
        .expect("state")
        .remove("replay");
    let graph = app.explore(&inputs, 7, 4);
    assert_eq!(graph["schemaVersion"], 1);
    assert_eq!(
        graph["configurations"][0]["availableActions"],
        json!(["focus query"])
    );
    assert!(graph["replays"][0]["trace"]["replay"].is_null());
    assert!(
        graph["transitions"]
            .as_array()
            .expect("edges")
            .iter()
            .any(|edge| edge["sampleOrigin"] == "generated" && edge["sampleRef"] == "synthetic")
    );
    let initial = &graph["configurations"][0]["regions"];
    assert_eq!(
        initial[0]["activePath"],
        json!(["text", "enabled", "editable"])
    );
    assert_eq!(initial[1]["activePath"], json!(["button", "disabled"]));
    assert_eq!(initial[1]["origin"], "pages/0/controls/1");
    assert_eq!(initial[3]["region"], "focus");
    assert!(initial[3]["activePath"].is_null());
    assert_eq!(
        graph["configurations"][2]["regions"][3]["activePath"],
        json!(["query"])
    );
    let path = &graph["replays"][6];
    assert_eq!(path["forkedAt"], json!({"replay":"r3","visit":3}));
    assert_eq!(path["trace"]["pages"][4]["requests"][0]["httpStatus"], 503);
    let edges: Vec<_> = graph["transitions"]
        .as_array()
        .expect("edges")
        .iter()
        .filter(|e| e["from"]["replay"] == "r6")
        .collect();
    assert_eq!(edges.len(), 4);
    assert_eq!(edges[2]["action"], "click submit");
    assert_eq!(edges[2]["markupChanged"], false);
    assert_ne!(edges[2]["from"], edges[2]["to"]);
    assert_eq!(edges[3]["action"], "click submit");
    assert_eq!(edges[3]["markupChanged"], true);
    let unvisited = graph["unvisited"].as_array().expect("unvisited");
    for reason in ["disabled", "depth-limit", "run-limit"] {
        assert!(unvisited.iter().any(|item| item["reason"] == reason));
    }
    let result = app.replay("r6", "390", &[]);
    assert_eq!(result["replay"]["matched"], true, "{result}");
    let restored = app.root.path().join("screen.json");
    assert_eq!(
        report_json(&restored)["executedDocument"]["replay"],
        path["trace"]["replay"]
    );
    assert_eq!(
        expanded_text_by_id(
            &fs::read_to_string(restored).expect("screen"),
            "index.html#document",
            "result"
        )
        .as_deref(),
        Some("Failed")
    );
}
