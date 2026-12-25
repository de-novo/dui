//! The width of a query container beside a scroll bar.

use crate::document_fixture::{
    run_document_app_static_expand_viewport, write_document_app_fixture,
};
use crate::expanded::{expanded_model, expanded_width_by_id, expanded_width_state_by_id};

#[test]
fn container_query_width_stays_unproven_beside_a_scrollbar_of_unknown_thickness() {
    for (overflow, proven) in [("scroll", false), ("hidden", true)] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}.content{{container-type:inline-size;width:100%;display:block;overflow-y:{overflow}}}
.card{{height:20px}}
@container (min-width:500px){{.card{{width:100px}}}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, "", &[]);
        let inputs = root.join("inputs.json");
        let states = r#"{"defaultState":"default","states":{"default":{"environment":{"scrollbar":{"type":"classic"}}}}}"#;
        std::fs::write(&inputs, states).expect("inputs");
        let inputs = inputs.to_str().expect("utf-8 inputs path");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_static_expand_viewport(
            root,
            "index.html#document",
            1440.0,
            &out,
            &["--inputs", inputs],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let model = expanded_model(&out);
        if proven {
            assert_eq!(expanded_width_by_id(&model, "card-target"), Some(100.0));
            continue;
        }
        let state = expanded_width_state_by_id(&model, "card-target").expect("width state");
        assert_eq!(state["kind"], "unresolved", "{state}");
        let reason = state["reason"].as_str().expect("reason");
        assert!(reason.contains("content-box inline size"), "{reason}");
    }
}

#[test]
fn container_query_width_leaves_out_a_classic_scrollbar_and_no_other() {
    // The page is 1440 px wide and a classic bar takes 15 px of a box that scrolls.
    for (bars, overflow, minimum, applies) in [
        ("classic", "scroll", 1425, true),
        ("classic", "scroll", 1426, false),
        ("classic", "hidden", 1440, true),
        ("overlay", "scroll", 1440, true),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}.content{{container-type:inline-size;width:100%;display:block;overflow-y:{overflow}}}
.card{{height:20px}}
@container (min-width:{minimum}px){{.card{{width:100px}}}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, "", &[]);
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_static_expand_viewport(
            root,
            "index.html#document",
            1440.0,
            &out,
            &["--scrollbar", bars],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let model = expanded_model(&out);
        let case = format!("{bars} {overflow} {minimum}");
        let state = expanded_width_state_by_id(&model, "card-target");
        assert!(
            state.is_none_or(|state| state["kind"] != "unresolved"),
            "{case}: {state:?}"
        );
        assert_eq!(
            expanded_width_by_id(&model, "card-target") == Some(100.0),
            applies,
            "{case}: {state:?}"
        );
    }
}
