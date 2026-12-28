//! Inspect the bundled worker's DOM before any conversion or fallback by the CLI.

use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

fn execute(body: &str, script: &str) -> Value {
    let site = tempfile::tempdir().expect("site");
    let html = site.path().join("index.html");
    fs::write(
        &html,
        format!(r#"<!doctype html><body>{body}<script src="./app.js"></script></body>"#),
    )
    .expect("document");
    fs::write(site.path().join("app.js"), script).expect("application");
    let result = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: site.path().to_owned(),
            html,
            width: 390,
            height: 844,
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute document")
        .output;
    assert_eq!(result["errors"], json!([]));
    assert_eq!(result["completedWithoutFatalError"], true);
    result
}

#[test]
fn shadow_serialization_preserves_element_paths_and_assigned_node_kinds() {
    let result = execute(
        "<section><i>Item</i><!--gap--> details</section>",
        r#"
const host = document.querySelector("section");
const shadow = host.attachShadow({ mode: "open" });
shadow.innerHTML = "<span><slot></slot></span><span>Total</span>";
Object.defineProperty(host.firstChild, "nodeType", { value: 3 });
Object.defineProperty(host.lastChild, "nodeType", { value: 1 });
Object.defineProperty(shadow.firstChild, "nodeType", { value: 3 });
Object.defineProperty(shadow.firstChild.firstChild, "nodeType", {
  get() { throw new Error("slot getter"); }
});
Object.defineProperty(shadow.lastChild.firstChild, "nodeType", { value: 8 });
"#,
    );
    let section = &result["tree"]["children"][1]["children"][0];
    assert_eq!(section["tag"], "section");
    assert_eq!(section["children"][1]["childIndex"], 2);
    let boundary = &section["shadowBoundary"];
    assert_eq!(boundary["projection"], "represented");
    assert_eq!(boundary["lightChildCount"], 2);
    assert_eq!(boundary["children"][1]["shadowPath"], "/span[2]");
    assert_eq!(boundary["children"][1]["children"][0]["value"], "Total");
    assert_eq!(
        boundary["slotAssignments"],
        json!([{"path":"/span[1]/slot[1]", "name":"", "assigned":[
            {"kind":"element", "lightIndex":0}, {"kind":"text", "lightIndex":2}
        ]}])
    );
}

#[test]
fn a_late_clone_has_its_own_path_and_mount_evidence_without_calling_its_getter() {
    let result = execute(
        "<main><x-row>Item</x-row></main>",
        r#"
customElements.define("x-row", class extends HTMLElement {
  get nodeType() { throw new Error("row getter"); }
  connectedCallback() { this.setAttribute("data-connected", "yes"); }
});
const row = document.querySelector("x-row");
setTimeout(() => {
  const extra = row.cloneNode(true);
  row.after(extra);
  extra.append(" added");
}, 10);
"#,
    );
    let rows = &result["tree"]["children"][1]["children"][0]["children"];
    assert_eq!(rows[0]["shippedXpath"], "/html[1]/body[1]/main[1]/x-row[1]");
    assert_eq!(rows[1]["xpath"], "/html[1]/body[1]/main[1]/x-row[2]");
    assert!(rows[1].get("shippedXpath").is_none());
    assert_eq!(rows[1]["provenance"]["mechanism"], "cloneNode");
    assert_eq!(rows[1]["attributes"]["data-connected"], "yes");
    assert_eq!(rows[1]["children"][1]["value"], " added");
    assert_eq!(result["documentScripts"]["addedElementCount"], 1);
    assert_eq!(
        result["mount"]["addedElements"][0]["xpath"],
        rows[1]["xpath"]
    );
}

#[test]
fn internal_geometry_and_effects_never_evaluate_a_pages_node_type() {
    let result = execute(
        r#"<section><p>Invoice</p><canvas></canvas><div popover="manual">Details</div></section>"#,
        r#"
const section = document.querySelector("section");
const paragraph = section.firstElementChild;
const canvas = section.querySelector("canvas");
const box = section.lastElementChild;
let reads = 0;
for (const node of [section, paragraph, canvas, box]) {
  Object.defineProperty(node, "nodeType", {
    get() { ++reads; throw new Error("unexpected page getter"); }
  });
}
const range = document.createRange();
range.selectNodeContents(paragraph);
range.getBoundingClientRect();
range.getClientRects();
const context = canvas.getContext("2d");
context.measureText("Invoice");
const animation = paragraph.animate([{opacity:.25}, {opacity:.75}], {duration:1000});
const included = section.getAnimations({subtree:true}).includes(animation);
animation.cancel();
box.showPopover();
const selected = section.querySelector(":popover-open") === box;
box.hidePopover();
section.dataset.result = [reads, range.toString(), context.canvas === canvas,
  included, selected, box.matches(":popover-open")].join("|");
"#,
    );
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["attributes"]["data-result"],
        "0|Invoice|true|true|true|false",
        "{result}"
    );
}

#[test]
fn serialized_canvas_connection_requires_a_real_dom_node() {
    let result = execute(
        "<canvas></canvas>",
        r#"
const canvas = document.querySelector("canvas");
Object.defineProperty(canvas, "nodeType", { get() { throw new Error("canvas getter"); } });
const offscreen = new OffscreenCanvas(5, 7);
offscreen.getContext("2d");
Object.defineProperties(offscreen, { nodeType: { value: 1 }, isConnected: { value: true } });
"#,
    );
    let canvases = &result["canvases"];
    assert_eq!(canvases[0]["xpath"], "/html[1]/body[1]/canvas[1]");
    assert_eq!(canvases[0]["connected"], true);
    assert_eq!(canvases[1]["kind"], "offscreen-canvas");
    assert_eq!(canvases[1]["connected"], false);
}
