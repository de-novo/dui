//! What keeps the width of a query container unproven.

use crate::document_fixture::{
    run_document_app_expand_viewport, run_document_app_static_expand_size,
    run_document_app_static_expand_viewport, write_document_app_fixture,
};
use crate::expanded::{
    expanded_model, expanded_width_by_id, expanded_width_state_by_id, find_element_by_class,
    report_json,
};
use serde_json::Value;

#[test]
fn container_query_compile_width_stays_unproven_when_inline_style_can_override_it() {
    let source_html = r##"<!doctype html><html><head><style>
body{margin:0}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content" style="width:100px"><div id="card-target" class="card"></div></div></main></body></html>"##;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the inline width overrides the stylesheet width, so the stylesheet alone is not proof: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_an_animation_can_change_it() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}@keyframes narrow{from{width:100px}to{width:100px}}
.content{container-type:inline-size;width:500px;display:block;animation:narrow 1s}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the cascade winner is not the used width while a keyframe can override it: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_an_animation_has_opaque_layout_effects() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}@keyframes shift{from{content-visibility:visible}to{content-visibility:auto}}
.content{container-type:inline-size;width:500px;display:block;animation:shift 1s}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "content-visibility is outside the model and can affect layout, so its keyframe effect invalidates compile-time width proof: {model}"
    );
}

#[test]
fn container_query_compile_width_ignores_an_animation_of_a_paint_only_property() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}@keyframes fade{from{opacity:0}to{opacity:1}}
.content{container-type:inline-size;width:500px;display:block;animation:fade 1s}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    assert_eq!(
        expanded_width_by_id(&model, "card-target"),
        Some(42.0),
        "opacity cannot change the container's inline size, so its animation must not erase width proof: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_parent_layout_can_be_overridden() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.parent{display:block;width:100px}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="parent" style="display:flex"><div class="content"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the raw stylesheet display of the parent is not proof that the child cannot be a flex item: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_writing_mode_can_be_overridden() {
    let source_html = r#"<!doctype html><html style="writing-mode:vertical-rl"><head><style>
body{margin:0}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the raw horizontal writing-mode cascade is not proof when inline evidence can make the inline axis vertical: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_for_a_prefixed_writing_mode() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0;-webkit-writing-mode:vertical-rl}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "a prefixed writing-mode declaration is unresolved axis evidence, not proof of horizontal-tb: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_root_font_size_can_be_animated() {
    let source_html = r#"<!doctype html><html><head><style>
@keyframes small{from{font-size:10px}to{font-size:10px}}
html{font-size:20px;animation:small 1s}body{margin:0}.content{container-type:inline-size;width:500px;display:block}.card{width:17px;height:20px}
@container (min-width:30rem){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "an animated root font size makes the rem query threshold unresolved: {model}"
    );
}

/// The width of a card in a 500px container that is 42px when the container has 30rem, with
/// `inline` as the style attribute of the root.
fn card_width_with_root_style(inline: &str) -> Value {
    let source_html = format!(
        r#"<!doctype html><html style="{inline}"><head><style>
html{{font-size:16px}}body{{margin:0}}.content{{container-type:inline-size;width:500px;display:block}}.card{{width:17px;height:20px}}
@container (min-width:30rem){{.card{{width:42px}}}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &source_html, &source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target");
    width.expect("card width state").clone()
}

/// Pages write their colour scheme there, and that says nothing about the size of a rem.
#[test]
fn a_style_on_the_root_leaves_rem_known_unless_it_can_set_the_font_size() {
    let width = card_width_with_root_style("color-scheme: light");
    assert_eq!(width["value"], 42.0, "{width}");
    for inline in ["font-size: 20px", "font: 20px serif"] {
        let width = card_width_with_root_style(inline);
        assert_ne!(width["value"], 42.0, "{inline}: 30rem are 600px, {width}");
    }
}

#[test]
fn container_query_compile_width_uses_the_unclamped_root_font_size_for_rem() {
    let source_html = r#"<!doctype html><html><head><style>
html{font-size:5px}body{margin:0}.content{container-type:inline-size;width:500px;display:block}.card{width:17px;height:20px}
@container (min-width:90rem){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    for (hard_px, logical_px) in [(0, 12), (12, 0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, source_html, source_html, "", &[]);
        let inputs = root.join("inputs.json");
        std::fs::write(
            &inputs,
            format!(
                r#"{{"defaultState":"default","states":{{"default":{{"environment":{{"fontMinimums":{{"hardPx":{hard_px},"logicalPx":{logical_px}}}}}}}}}}}"#
            ),
        )
        .expect("inputs");
        let inputs = inputs.to_str().expect("utf-8 inputs path");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_static_expand_size(
            root,
            "index.html#document",
            None,
            None,
            &out,
            &["--inputs", inputs],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let model = expanded_model(&out);
        assert_eq!(
            expanded_width_by_id(&model, "card-target"),
            Some(42.0),
            "Chrome fact check with fontMinimums hard={hard_px}/logical={logical_px}: root font-size:5px computes higher under either minimum, but rem lengths and the container query still use the unclamped 5px, so 90rem is 450px and the 500px query matches: {model}"
        );
    }
}

#[test]
fn container_query_resolution_stays_unknown_when_inline_style_can_create_a_nearer_container() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.outer{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="outer"><div class="inner" style="container-type:inline-size"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the nearer inline container must block evaluation instead of skipping to the outer container: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_through_display_contents() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.grand{display:flex;width:100px}.parent{display:contents}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="grand"><div class="parent"><div class="content"><div id="card-target" class="card"></div></div></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "display:contents does not generate a protecting parent box; the flex grandparent can still squeeze the item: {model}"
    );
}

#[test]
fn container_query_layout_fixed_point_does_not_invent_a_missing_viewport_dimension() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{container-type:inline-size;width:100%;display:block}.card{height:20px}
@container (min-width:500px){.card{width:100px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    for (width, height) in [(None, None), (Some(1440.0), None)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, source_html, source_html, "", &[]);
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_static_expand_size(
            root,
            "index.html#document",
            width,
            height,
            &out,
            &[],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let model = expanded_model(&out);
        let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
        assert_eq!(width["kind"], "unresolved", "{model}");
        assert!(
            width["reason"]
                .as_str()
                .expect("reason")
                .contains("content-box inline size"),
            "an absent viewport dimension is unknown, not an arbitrary 1440x920 layout input: {width}"
        );
    }
}

#[test]
fn container_query_layout_width_stays_unproven_when_opaque_layout_evidence_is_undecided() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{container-type:inline-size;width:100%;display:block}.card{height:20px}
@media (unknown){.content{content-visibility:auto}}
@container (min-width:500px){.card{width:100px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "an unresolved content-visibility rule is opaque layout evidence and must taint the layout width proof: {model}"
    );
}

#[test]
fn container_query_layout_width_stays_unproven_when_writing_mode_is_undecided() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{container-type:inline-size;width:100%;display:block}.card{height:20px}
@media (unknown){.content{writing-mode:vertical-rl}}
@container (min-width:500px){.card{width:100px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "an unresolved writing-mode rule cannot leave the layout proof on the horizontal axis: {model}"
    );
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

#[test]
fn container_query_size_stays_unproven_when_an_unresolved_sibling_participates() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:100%;container-type:inline-size}.side{flex:none}
.content{display:grid;flex:1;min-width:0;container-type:inline-size}.card{height:20px}
@container (width > 1em){.side{width:240px}}
@container (min-width:1px){.card{width:100px}}
</style></head><body><main><div class="shell"><div class="side"></div><div class="content"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
    let built_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:100%;container-type:inline-size}.side{flex:none}
.content{display:grid;flex:1;min-width:0;container-type:inline-size}.card{height:20px}
@container (width > 1em){.side{width:240px}}
@container (min-width:1px){.card{width:100px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div class="shell"><div class="side"></div><div class="content"><div id="card-target" class="card"></div></div></div>';
host.dataset.width = String(document.querySelector('.card').getBoundingClientRect().width);
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, built_html, script, &[]);
    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(width["kind"], "unresolved", "{model}");
    assert!(
        width["reason"]
            .as_str()
            .expect("reason")
            .contains("content-box inline size"),
        "{width}"
    );
    let report = report_json(&report_path);
    let content =
        find_element_by_class(&model["components"][0]["root"], "content").expect("content element");
    let content_id = content["id"].as_str().expect("content id");
    assert!(
        report["layoutBridge"]["rounds"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|round| round["containerInlineSizes"].get(content_id).is_none()),
        "the unresolved sibling must prevent the content width proof: {report}"
    );
    let read = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads")
        .iter()
        .find(|read| read["api"] == "getBoundingClientRect")
        .expect("rectangle read");
    assert_eq!(read["status"], "unknown", "{report}");
}
