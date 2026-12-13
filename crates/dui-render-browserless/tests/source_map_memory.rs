use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::json;
use std::fs;

#[test]
fn minified_source_map_keeps_provenance_within_the_worker_budget() {
    let root = tempfile::tempdir().expect("fixture");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><html><head><script type="module" src="boot.js"></script></head><body></body></html>"#,
    )
    .expect("entry");
    // Put the first call beyond the last segment in a very long generated line.
    let padding = " ".repeat(800_000);
    fs::write(
        root.path().join("boot.js"),
        format!(
            r#"{padding}document.body.append(document.createElement('div'));

document.body.append(document.createElement('span'));
document.body.append(document.createElement('p'));
document.body.append(document.createElement('aside'));
//# sourceMappingURL=boot.js.map"#
        ),
    )
    .expect("module");
    // Include names, an empty line, an unmapped span and negative source deltas.
    let mappings = format!("AAAA,{}CAAAA;;ACEOA;AAAA,C;ADDD", "CAAA,".repeat(799_999));
    fs::write(
        root.path().join("boot.js.map"),
        json!({
            "version": 3, "file": "boot.js", "names": ["sample"],
            "sources": ["one.ts", "two.ts"], "mappings": mappings
        })
        .to_string(),
    )
    .expect("map");
    let job = BrowserlessExecutionJob {
        artifact_root: root.path().to_owned(),
        html,
        state: json!({"environment": {}}),
        memory_cap_bytes: 192 * 1024 * 1024,
        ..BrowserlessExecutionJob::default()
    };
    let result = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect("worker must stay within the heap limit")
        .output;
    assert_eq!(result["completedWithoutFatalError"], true, "{result}");
    let body = result["tree"]["children"]
        .as_array()
        .expect("document")
        .iter()
        .find(|node| node["tag"] == "body")
        .expect("body");
    let provenance = |tag: &str| {
        &body["children"]
            .as_array()
            .expect("children")
            .iter()
            .find(|node| node["tag"] == tag)
            .expect("rendered element")["provenance"]
    };
    for (tag, file, line, column) in [
        ("div", "one.ts", 1, 1),
        ("span", "two.ts", 3, 8),
        ("aside", "one.ts", 2, 7),
    ] {
        let original = &provenance(tag)["original"];
        assert!(
            original["file"]
                .as_str()
                .is_some_and(|name| name.ends_with(file))
        );
        assert_eq!(original["line"], line);
        assert_eq!(original["column"], column);
    }
    assert_eq!(provenance("p")["label"], "generated-module");
    assert!(provenance("p").get("original").is_none());
}
