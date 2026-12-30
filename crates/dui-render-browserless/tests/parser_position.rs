//! What a classic script finds of a document that the parser has not finished.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

const PAGE: &str = r#"<!doctype html>
<html><head><style>p { color: rgb(1, 1, 1) }</style><script>
  const facts = window.facts = {};
  const note = (name) => {
    facts[name] = {
      body: document.body !== null,
      sheets: document.styleSheets.length,
      paragraphs: [...document.querySelectorAll("p")].map((node) => node.id),
      color: document.body ? getComputedStyle(document.querySelector("p")).color : null,
      frames: document.querySelectorAll("iframe").length,
    };
  };
  note("head");
  const inserted = [];
  new MutationObserver((records) => {
    for (const { addedNodes, removedNodes } of records) {
      for (const node of addedNodes) if (node.id) inserted.push(`+${node.id}`);
      for (const node of removedNodes) if (node.id) inserted.push(`-${node.id}`);
    }
  }).observe(document, { childList: true, subtree: true });
  addEventListener("DOMContentLoaded", () => note("ready"));
  addEventListener("load", () => {
    facts.inserted = inserted;
    facts.loads = window.loads;
    facts.order = [...document.querySelector("section").children].map((node) => node.id);
    const out = document.createElement("pre");
    out.textContent = JSON.stringify(facts);
    document.body.append(out);
  });
</script><link rel="preload" href="missing.js" as="script"><link rel="stylesheet" href="page.css" onload="window.loads = (window.loads ?? 0) + 1"></head>
<body><section id="section"><p id="one">One</p><script id="first">
  note("first");
  const added = document.createElement("p");
  added.id = "added";
  document.currentScript.parentNode.append(added);
</script><p id="two">Two</p><style id="late">p { color: rgb(3, 3, 3) }</style></section><p id="three">Three</p>
<iframe id="frame" srcdoc="<p>inside</p>"></iframe><script id="last">note("last");</script><p id="four">Four</p></body></html>"#;

/// The document after the run, and the facts that the page wrote into its `pre`.
fn run(page: &str) -> (Value, Value) {
    let site = tempfile::tempdir().expect("site");
    let html = site.path().join("index.html");
    fs::write(&html, page).expect("page");
    fs::write(site.path().join("page.css"), "p { color: rgb(2, 2, 2) }").expect("style");
    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: site.path().to_owned(),
            html,
            width: 800,
            height: 600,
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("worker")
        .output;
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    let html = output["html"].as_str().expect("document");
    let facts = html.split("<pre>").nth(1).expect("facts");
    let facts = facts.split("</pre>").next().expect("facts");
    let facts = serde_json::from_str(&facts.replace("&gt;", ">")).expect("facts");
    (output, facts)
}

#[test]
fn a_classic_script_finds_only_what_stands_before_it() {
    let (output, facts) = run(PAGE);
    let seen = |body: bool, sheets: u8, paragraphs: &[&str], color: Value, frames: u8| json!({"body":body,"sheets":sheets,"paragraphs":paragraphs,"color":color,"frames":frames});
    assert_eq!(facts["head"], seen(false, 1, &[], Value::Null, 0));
    assert_eq!(
        facts["first"],
        seen(true, 2, &["one"], json!("rgb(2, 2, 2)"), 0)
    );
    let before_last = ["one", "added", "two", "three"];
    assert_eq!(
        facts["last"],
        seen(true, 3, &before_last, json!("rgb(3, 3, 3)"), 1)
    );
    let all = ["one", "added", "two", "three", "four"];
    assert_eq!(
        facts["ready"],
        seen(true, 3, &all, json!("rgb(3, 3, 3)"), 1)
    );
    assert_eq!(facts["loads"], 1, "the link loads once");
    // The parser appends behind what the script added.
    assert_eq!(
        facts["order"],
        json!(["one", "first", "added", "two", "late"])
    );
    // A page sees the parser at work, and nothing goes away.
    let inserted = facts["inserted"].as_array().expect("records");
    assert!(inserted.contains(&json!("+two")) && inserted.contains(&json!("+four")));
    assert!(
        inserted
            .iter()
            .all(|row| !row.as_str().unwrap_or("-").starts_with('-')),
        "{inserted:?}"
    );
    // The nodes of the parser are no work of a script.
    let pending = output["network"]["pending"].as_array();
    assert!(
        pending.is_none_or(|rows| rows.iter().all(|row| row["type"] != "preload")),
        "{output}"
    );
}

/// The first script finds no frame. The next one writes into its document, which then stays.
#[test]
fn a_frame_behind_a_script_keeps_its_document() {
    let (_, facts) = run(
        r#"<!doctype html><html><head><title>Frame</title></head><body><script>
  const facts = { before: document.querySelector("iframe") };
</script><iframe></iframe><script>
  const inside = document.querySelector("iframe").contentDocument;
  inside.body.textContent = "written";
</script><p>Behind</p><script>
  facts.same = inside !== null && document.querySelector("iframe").contentDocument === inside;
  addEventListener("load", () => {
    facts.text = document.querySelector("iframe").contentDocument.body.textContent;
    const out = document.createElement("pre");
    out.textContent = JSON.stringify(facts);
    document.body.append(out);
  });
</script></body></html>"#,
    );
    assert_eq!(facts, json!({"before":null,"same":true,"text":"written"}));
}
