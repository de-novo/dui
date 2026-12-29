//! Early returns of a component, readable or not, leave a model that is whole (#2897).

use dui_core::source_model as m;
use dui_lang_typescript::extract;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn model_of(early: &str) -> m::SourceModel {
    let temp = tempfile::tempdir().expect("project");
    fs::write(
        temp.path().join("App.tsx"),
        format!(
            r#"import {{ Link, Navigate }} from "react-router-dom";
export default function App({{ id, share }}: {{ id: string; share: boolean }}) {{
  {early}
  return <section><Link to="/up">Up</Link></section>;
}}
"#
        ),
    )
    .expect("entry");
    let model = extract(temp.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid source model");
    model
}

fn root(model: &m::SourceModel) -> Value {
    serde_json::to_value(&model.components[0].root).expect("json")
}

/// The condition of each branch down the `otherwise` arms, and the text of what it shows.
fn exits(model: &m::SourceModel) -> Vec<(Value, String)> {
    let mut node = root(model);
    let mut found = Vec::new();
    while node["kind"] == "branch" {
        let shown = node["arms"][0]["children"][0].to_string();
        found.push((node["on"].clone(), shown));
        node = node["arms"][1]["children"][0].take();
    }
    assert_eq!(node["tag"], "section", "{node}");
    found
}

#[test]
fn returns_in_a_block_that_can_end_without_one_keep_what_follows() {
    let model = model_of(
        r#"if (share) {
    const gone = id === "5";
    if (gone) { return <p>Gone</p>; }
    if (id === "6") return <b>Moved</b>;
  }
  if (id === "0") { return <i>None</i>; }"#,
    );
    let exits = exits(&model);
    let shown: Vec<_> = exits.iter().map(|(_, shown)| shown).collect();
    assert_eq!(shown.len(), 3);
    for (shown, text) in shown.into_iter().zip(["Gone", "Moved", "None"]) {
        assert!(shown.contains(text), "{shown}");
    }
    for ((on, _), value) in exits.iter().zip(["5", "6"]) {
        assert_eq!(on["operator"], "&&", "{on}");
        assert!(on["left"].to_string().contains("share"), "{on}");
        assert_eq!(on["right"]["operator"], "===", "{on}");
        assert_eq!(
            on["right"]["right"],
            json!({"kind": "literal", "value": value})
        );
    }
    assert_eq!(model.edges.len(), 1, "{:?}", model.edges);
    assert!(root(&model).to_string().contains(&model.edges[0].from));
}

#[test]
fn a_body_that_cannot_be_read_leaves_nothing_behind() {
    for early in [
        "if (share) { for (const x of id) { if (x) return <p>Gone</p>; } }",
        "if (share) { return <Link to=\"/a\">A</Link>; } else { return <p>Gone</p>; }",
        "switch (id) { case \"1\": return <Link to=\"/a\">A</Link>; case \"2\": for (;;) { return null; } }",
    ] {
        let model = model_of(early);
        assert_eq!(root(&model)["kind"], "placeholder", "{early}");
        assert_eq!(root(&model)["reason"], "Unsupported component body");
        assert!(model.edges.is_empty(), "{early}: {:?}", model.edges);
        let of_the_body: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code != "compiler-fallback-import")
            .collect();
        assert!(of_the_body.is_empty(), "{early}: {of_the_body:?}");
    }
}
