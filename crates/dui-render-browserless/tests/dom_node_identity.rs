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
fn comparing_candidate_links_never_counts_as_an_application_address_read() {
    for (links, expected_mode, hash_links) in [
        (r##"<a href="/more">More</a>"##, "path", false),
        (r##"<a href="#/item">Item</a>"##, "hash", true),
        (
            r##"<a href="#/item">Item</a><a href="/more">More</a>"##,
            "path",
            false,
        ),
    ] {
        let result = execute(links, r#"window.addEventListener("popstate", () => {});"#);
        let route = &result["routing"];
        assert_eq!(route["popstateListeners"], 1);
        assert_eq!(route["observedMode"], expected_mode, "{route}");
        assert_eq!(route["hashLinks"] == true, hash_links);
        assert_eq!(
            route["addressReads"],
            json!({"hash":false, "pathname":false}),
            "{route}"
        );
    }
    let result = execute(
        "<main>Page</main>",
        "document.body.append(location.pathname)",
    );
    assert_eq!(result["routing"]["addressReads"]["pathname"], true);
}

#[test]
fn independent_insertions_and_moves_survive_a_shadow_mutation_and_a_later_timer() {
    let result = execute(
        "<main><b>Original</b></main>",
        r#"
const main = document.querySelector("main");
const shipped = main.firstElementChild;
const group = document.createElement("section");
const item = document.createElement("em");
main.append(group);
group.append(shipped, item);
main.append(item, shipped);
const shadow = group.attachShadow({mode:"open"});
shadow.innerHTML = "<b>Separate</b>";
setTimeout(() => {item.remove(); group.append(item);}, 10);
"#,
    );
    let totals = &result["documentScripts"];
    assert_eq!(totals["addedElementCount"], 4, "{totals}");
    assert_eq!(totals["reinsertedElementCount"], 2);
    assert_eq!(totals["shadowHostCount"], 1);
    assert_eq!(totals["connectedGeneratedCount"], 2);
    assert_eq!(totals["detachedGeneratedCount"], 0);
    assert_eq!(totals["detachedShippedElementCount"], 0);
    let children = &result["tree"]["children"][1]["children"][0]["children"];
    assert_eq!(
        children[0]["children"][0]["xpath"],
        "/html[1]/body[1]/main[1]/section[1]/em[1]"
    );
    assert_eq!(children[1]["shippedXpath"], "/html[1]/body[1]/main[1]/b[1]");
    assert_eq!(
        children[0]["shadowBoundary"]["children"][0]["shadowPath"],
        "/b[1]"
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

#[test]
fn an_element_names_the_nearest_source_marker_up_to_eight_levels_above_it() {
    let result = execute(
        &format!(
            r#"<main data-source="">{}<b data-component="Inner"><i>x</i></b>{}</main>"#,
            "<div>".repeat(9),
            "</div>".repeat(9)
        ),
        "",
    );
    let mut element = &result["tree"]["children"][1]["children"][0];
    for distance in 0..=8 {
        assert_eq!(
            element["provenance"]["marker"],
            json!({"attribute": "data-source", "value": "", "distance": distance})
        );
        element = &element["children"][0];
    }
    assert_eq!(element["tag"], "div");
    assert_eq!(element["provenance"].get("marker"), None);
    let inner = &element["children"][0];
    for (element, distance) in [(inner, 0), (&inner["children"][0], 1)] {
        assert_eq!(
            element["provenance"]["marker"],
            json!({"attribute": "data-component", "value": "Inner", "distance": distance})
        );
    }
}

#[test]
fn a_text_comes_back_as_it_was_written() {
    let result = execute(
        "<p></p>",
        r#"
const p = document.querySelector("p");
const long = "가나".repeat(400000);
const texts = {
  empty: "",
  short: "a",
  mark: "\uFEFFa\u0000b",
  border: "x".repeat(8191) + "\u{1F600}" + "y".repeat(8191),
  long: "가나".repeat(9000),
  plain: "a\u007F".repeat(9000),
  "plain but for the end": "ab".repeat(9000) + "é",
  "larger than the memory so far": long + long + long,
};
const text = p.appendChild(document.createTextNode("?"));
const wrong = [];
for (const [name, written] of Object.entries(texts)) {
  text.data = written;
  if (text.data !== written || p.textContent !== written) wrong.push(name);
}
p.title = "wrong: " + wrong;
p.textContent = "";
"#,
    );
    let p = &result["tree"]["children"][1]["children"][0];
    assert_eq!(p["attributes"]["title"], "wrong: ");
}

#[test]
fn a_walk_through_a_list_sees_each_change_of_the_document() {
    let result = execute(
        "<ul><li>0</li><li>1</li><li>2</li><li>3</li></ul><p b=1 a=2 c=3></p>",
        r#"
const ul = document.querySelector("ul"), p = document.querySelector("p");
const seen = [];
const walk = (name, list, step) => {
  const all = [];
  for (const one of list) { all.push(one.name ?? one.textContent); step?.(one); }
  seen.push(name + " " + all);
};
walk("all", ul.childNodes);
walk("again", ul.children);
walk("removed", ul.childNodes, (one) => one.textContent === "1" && one.remove());
walk("added", ul.children, (one) => {
  if (one.textContent === "2") ul.append(document.createElement("li"), "end");
});
const children = ul.childNodes;
for (const one of children) break;
ul.firstChild.remove();
seen.push("left " + children.length + " " + children[0].textContent);
const own = "http://own.example/";
p.setAttributeNS(own, "x:b", "4");
p.setAttributeNS("http://other.example/", "x:b", "5");
walk("attributes", p.attributes, (one) => one.name === "a" && p.removeAttribute("b"));
seen.push([...p.attributes].map((one) => one.name + "=" + one.value).join());
seen.push(p.attributes[Symbol.iterator] === Array.prototype[Symbol.iterator]);
p.title = seen.join("; ");
"#,
    );
    let p = &result["tree"]["children"][1]["children"][1];
    assert_eq!(
        p["attributes"]["title"],
        "all 0,1,2,3; again 0,1,2,3; removed 0,1,3; added 0,2,3,; left 4 2; \
         attributes b,a,x:b,x:b; a=2,c=3,x:b=4,x:b=5; true"
    );
    assert_eq!(p["attributes"]["x:b"], "5");
}

#[test]
fn an_observer_reads_its_options_once_and_in_their_order() {
    let result = execute(
        "<p></p>",
        r#"
const p = document.querySelector("p"), seen = [], heard = [];
const observer = new MutationObserver(() => {});
const observe = (values) => {
  const options = {};
  for (const name of ["subtree", "childList", "characterDataOldValue", "characterData",
    "attributes", "attributeOldValue", "attributeFilter"]) {
    Object.defineProperty(options, name, { get() {
      seen.push(name);
      p.hasAttribute("title");
      if (values[name] === "throw") throw new RangeError(name);
      return values[name];
    } });
  }
  try { observer.observe(p, options); seen.push("done"); } catch (error) { seen.push(error.name); }
};
observe({ attributes: 1, attributeOldValue: "yes", childList: null });
p.className = "a"; p.className = "b"; p.append("text");
heard.push(observer.takeRecords().map((one) => one.type + " " + one.oldValue));
observe({ childList: true, characterData: "throw" });
observe({ attributes: false, attributeOldValue: true });
observe({ attributeOldValue: true });
p.className = "c";
heard.push(observer.takeRecords().map((one) => one.type + " " + one.oldValue));
observer.disconnect();
p.title = seen.join() + "; " + heard.join();
"#,
    );
    let all = "attributeFilter,attributeOldValue,attributes,characterData,characterDataOldValue,\
               childList,subtree";
    assert_eq!(
        result["tree"]["children"][1]["children"][0]["attributes"]["title"],
        format!(
            "{all},done,attributeFilter,attributeOldValue,attributes,characterData,RangeError,\
             {all},TypeError,{all},done; \
             attributes null,attributes a,attributes b"
        )
    );
}

/// The ids of the elements that carry a mark of the time, in the order of the tree.
fn timed(node: &Value) -> Vec<&str> {
    let own = node["timeDependent"] == true;
    let id = node["attributes"]["id"].as_str().unwrap_or("no id");
    let children = node["children"].as_array().into_iter().flatten();
    let own = own.then_some(id).into_iter();
    own.chain(children.flat_map(timed)).collect()
}

#[test]
fn what_changes_in_a_timer_depends_on_the_time_beside_an_observer_of_the_page() {
    let result = execute(
        r#"<p id="parent"><i id="moved"><b id="below"></b></i></p><p id="attribute"></p>
           <p id="text">x</p><p id="before"></p><p id="message"></p><p id="late"></p>
           <pre id="log"></pre>"#,
        r#"
const at = {}, log = [];
for (const node of document.querySelectorAll("[id]")) at[node.id] = node;
const page = new MutationObserver((rows) => log.push(rows.map((row) =>
  (row.target.id || row.target.nodeName) + ":" + (row.attributeName ?? row.type))));
page.observe(document.body,
  { subtree: true, childList: true, attributes: true, characterData: true });
at.before.title = "no timer yet";
const channel = new MessageChannel();
channel.port1.onmessage = () => { at.message.title = "between two timers"; };
setTimeout(() => {
  at.attribute.title = "inside";
  at.text.firstChild.data = "y";
  at.moved.remove();
  at.below.title = "in a removed tree";
  channel.port2.postMessage(1);
}, 600);
setTimeout(() => {
  at.below.lang = "removed before";
  Promise.resolve().then(() => at.late.append(document.createElement("u")));
}, 700);
setTimeout(() => {
  at.parent.append(at.moved);
  page.disconnect();
  at.log.textContent = log.join(" | ");
}, 800);
"#,
    );
    let marked = timed(&result["tree"]);
    assert_eq!(
        marked,
        [
            "moved",
            "below",
            "attribute",
            "text",
            "message",
            "no id",
            "log"
        ]
    );
    let html = result["html"].as_str().expect("html");
    let log = "before:title | attribute:title,#text:characterData,parent:childList,below:title | \
               message:title | late:childList";
    assert!(
        html.contains(&format!(r#"<pre id="log">{log}</pre>"#)),
        "{html}"
    );
}
