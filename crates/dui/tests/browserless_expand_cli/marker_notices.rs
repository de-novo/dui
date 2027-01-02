//! Publish the CLI output unchanged for both native reader tests.
use crate::document_fixture::{run_document_app_expand_size, write_document_app_fixture};
use crate::expanded::{collect_elements_by_tag, expanded_model};
use std::{fs, path::PathBuf};

#[test]
fn built_marker_notices() {
    let scratch = tempfile::tempdir().expect("fixture");
    let out = std::env::var_os("DUI_MARKER_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| scratch.path().join("models"));
    fs::create_dir(&out).expect("fresh output directory");
    for (case, d, local) in [
        ("short", "M4 4 L44 20", false),
        ("bend", "M4 4 L24 20 L44 4", false),
        ("override", "M4 4 L24 20 L44 4", true),
    ] {
        let root = scratch.path().join(case);
        let marker = if local { r#"marker-mid="none""# } else { "" };
        let html = format!(
            r##"<!doctype html><html><head><title>Marker test</title><script id="marker-data" type="application/json">{{"case":"{case}"}}</script><script type="module" src="/assets/index.js"></script></head><body>
<svg width="64" height="32" xmlns:xlink="http://www.w3.org/1999/xlink">
<marker id="tip" markerWidth="4" markerHeight="4" xlink:title="refused"><rect width="3" height="3" fill="red"/></marker>
<rect width="12" height="12" fill="green"/></svg>
<svg width="64" height="32"><defs><path id="line" d="{d}" stroke="blue" fill="none" {marker}/></defs>
<use href="#line" marker-mid="url(#tip)"/></svg></body></html>"##
        );
        write_document_app_fixture(
            &root,
            &html,
            &html,
            &crate::runtime_fixture::runtime_target_script(
                "const boot = JSON.parse(document.getElementById('marker-data').textContent);\n\
                 target.setAttribute('data-marker-case', boot.case);\n\
                 target.setAttribute('data-marker-viewport', innerWidth + 'x' + innerHeight);",
            ),
            &[],
        );
        for (width, height) in [(390, 844), (1440, 920)] {
            let file = out.join(format!("{case}-{width}.json"));
            let (report, stderr) = run_document_app_expand_size(
                &root,
                "index.html#document",
                width.into(),
                height.into(),
                &file,
                &[],
            );
            assert_eq!(
                report["execution"]["status"], "executed",
                "{case} {stderr} {report}"
            );
            assert_eq!(report["status"], "ok", "{report}");
            let model = expanded_model(&file);
            assert!(model["executedDocument"].is_object());
            assert_eq!(
                model["screens"]
                    .as_array()
                    .expect("published screens")
                    .len(),
                1
            );
            assert_eq!(model["screens"][0]["component"], "index.html#document");
            assert_eq!(
                model["components"][0]["id"],
                model["screens"][0]["component"]
            );
            let tree = &model["components"][0]["root"];
            let witness = crate::expanded::find_element_by_class(tree, "runtime-order-target")
                .expect("the client did not publish its execution witness");
            assert_eq!(witness["props"]["data-marker-case"]["value"], case);
            assert_eq!(
                witness["props"]["data-marker-viewport"]["value"],
                format!("{width}x{height}"),
                "the client saw another viewport"
            );
            let drawings = collect_elements_by_tag(tree, "svg");
            assert_eq!(drawings.len(), 2);
            assert_eq!(collect_elements_by_tag(drawings[0], "marker").len(), 1);
            assert_eq!(collect_elements_by_tag(drawings[1], "use").len(), 1);
            assert_eq!(collect_elements_by_tag(drawings[1], "path").len(), 1);
            assert!(
                collect_elements_by_tag(drawings[0], "rect")
                    .iter()
                    .any(|n| n["props"]["fill"]["value"] == "green")
            );
            let one = |tag: &str| {
                let elements = collect_elements_by_tag(tree, tag);
                assert_eq!(elements.len(), 1, "{tag} in {case}");
                elements[0]
            };
            let tip = one("marker");
            assert_eq!(tip["props"]["id"]["value"], "tip");
            assert_eq!(
                tip["props"]["xlink:title"]["value"], "refused",
                "missing refusal evidence"
            );
            let path = one("path");
            assert_eq!(path["props"]["id"]["value"], "line");
            assert_eq!(path["props"]["d"]["value"], d);
            let link = one("use");
            assert_eq!(link["props"]["href"]["value"], "#line");
            assert_eq!(link["props"]["marker-mid"]["value"], "url(#tip)");
            if local {
                assert_eq!(path["props"]["marker-mid"]["value"], "none");
            } else {
                assert!(path["props"].get("marker-mid").is_none());
            }
        }
    }
}
