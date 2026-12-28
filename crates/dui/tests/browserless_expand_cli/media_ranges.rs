//! The model must distinguish an empty timeline from absent playback evidence.
use super::{
    document_fixture::{run_document_app_expand_size, write_document_app_fixture},
    expanded::{expanded_text_by_id, report_json},
};
use serde_json::json;
use std::fs;

#[test]
fn media_snapshots_reach_the_model_without_inventing_a_start_time() {
    const HTML: &str = r#"<!doctype html><main id="output"></main>
<script src="./assets/index.js"></script>"#;
    const APP: &str = r#"
const player = document.createElement("video");
const initial = player.buffered;
const observe = read => {
  try { return read(); } catch (e) { return e.name; }
};
const source = document.createElement("source");
source.src = "/unobserved.mp4";
player.append(source);
const pending = player.buffered;
const node = document.createElement("span");
node.textContent = [
  initial.length, observe(() => initial.start(0)), observe(() => initial.end(0)),
  observe(() => pending.length), observe(() => pending.start(0)),
].join("/");
document.getElementById("output").append(node);
"#;
    for (width, height) in [(390., 844.), (1440., 920.)] {
        let dir = tempfile::tempdir().expect("project");
        let root = dir.path();
        write_document_app_fixture(root, HTML, HTML, APP, &[]);
        let report = root.join("execution.json");
        let out = root.join("expanded.json");
        let component = "index.html#document";
        let (response, stderr) = run_document_app_expand_size(
            root,
            component,
            width,
            height,
            &out,
            &[
                "--execute-html",
                root.join("doc-app/dist/index.html")
                    .to_str()
                    .expect("HTML path"),
                "--execute-route",
                "/",
                "--execute-base-url",
                "https://dui.invalid/",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{response} {stderr}"
        );
        let model = fs::read_to_string(out).expect("expanded model");
        assert_eq!(
            expanded_text_by_id(&model, component, "output").as_deref(),
            Some("0/IndexSizeError/IndexSizeError/NotSupportedError/NotSupportedError")
        );
        let facts = report_json(&report);
        assert_eq!(
            facts["missingBrowserApis"],
            json!(["HTMLMediaElement.buffered"])
        );
        assert_eq!(facts["network"]["pending"], json!([]));
        assert_eq!(facts["network"]["failed"], json!([]));
        assert_eq!(facts["errors"], json!([]));
        assert_eq!(
            facts["secondRun"]["same"], true,
            "{}",
            facts["documentScripts"]
        );
    }
}
