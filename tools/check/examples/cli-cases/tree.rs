//! Read the expanded model of a screen and the shared layout of it.
use super::{Case, Result, Value, array, fs, json, path, read, string};

/// This node and its descendants, optionally only those with a tag.
pub(super) fn nodes<'a>(root: &'a Value, tag: Option<&str>) -> Vec<&'a Value> {
    let mut found = Vec::new();
    if tag.is_none_or(|tag| root["tag"] == tag) {
        found.push(root);
    }
    for child in root["children"].as_array().into_iter().flatten() {
        found.extend(nodes(child, tag));
    }
    found
}
pub(super) fn tagged<'a>(root: &'a Value, tag: &str) -> Vec<&'a Value> {
    nodes(root, Some(tag))
}
/// The first descendant with a tag. A missing one has no text and no attributes.
pub(super) fn first<'a>(root: &'a Value, tag: &str) -> &'a Value {
    tagged(root, tag).first().copied().unwrap_or(&Value::Null)
}
/// The literal value of an attribute as markup would show it.
pub(super) fn attribute(node: &Value, name: &str) -> Option<String> {
    let prop = &node["props"][name];
    (prop["kind"] == "literal").then(|| shown(&prop["value"]))
}
fn shown(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}
pub(super) fn text(node: &Value) -> String {
    if node["kind"] == "text" {
        let parts = node["parts"].as_array().into_iter().flatten();
        return parts
            .map(|part| {
                assert_eq!(part["kind"], "literal", "{node}");
                shown(&part["value"])
            })
            .collect();
    }
    let children = node["children"].as_array().into_iter().flatten();
    children.map(text).collect()
}
pub(super) fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Each `section` of a status fixture, in the form that `CARD` reads from its native page.
pub(super) fn card(root: &Value) -> Value {
    let sections: Vec<_> = tagged(root, "section")
        .into_iter()
        .map(|section| {
            let unknown: Vec<_> = nodes(section, None)
                .into_iter()
                .filter(|node| node["kind"] == "placeholder")
                .map(|node| node["subject"].clone())
                .collect();
            let buttons: Vec<_> = tagged(section, "button")
                .into_iter()
                .map(|button| json!({"type":attribute(button, "type"),"text":text(button)}))
                .collect();
            json!({
                "caseId": attribute(section, "data-case"),
                "title": text(first(section, "h1")),
                "detail": text(first(section, "p")),
                "buttons": buttons,
                "unresolved": unknown,
            })
        })
        .collect();
    json!({"sections":sections,"text":text(root)})
}
pub(super) const CARD: &str = r#"(() => {
  const text = (el) => (el ? (el.textContent || "").replace(/\s+/g, " ").trim() : "");
  const sections = [...document.querySelectorAll("section")].map((section) => ({
    caseId: section.getAttribute("data-case"),
    title: text(section.querySelector("h1")),
    detail: text(section.querySelector("p")),
    buttons: [...section.querySelectorAll("button")].map((button) => ({
      type: button.getAttribute("type"),
      text: text(button),
    })),
    unresolved: [],
  }));
  return { sections, text: text(document.documentElement) };
})()"#;

/// The boxes that `dui layout-boxes` computes for an expanded model.
pub(super) fn layout(c: &Case, model: &Value, width: u32, height: u32) -> Result<Vec<Value>> {
    let components = array(&model["components"]);
    ensure!(components.len() == 1, "expected one expanded component");
    let [input, boxes, tree] =
        ["expanded.json", "boxes.json", "tree.json"].map(|name| c.dir.path().join(name));
    fs::write(&input, model.to_string())?;
    let (width, height) = (width.to_string(), height.to_string());
    let args = [
        "layout-boxes",
        path(&input),
        "--component",
        string(&components[0]["id"]),
        "--width",
        &width,
        "--height",
        &height,
        "--out",
        path(&boxes),
        "--tree-out",
        path(&tree),
    ];
    c.expect(&[], &args, 0)?;
    Ok(array(&read(boxes)?).to_vec())
}
/// The text lines that the layout shows.
pub(super) fn visible(boxes: &[Value]) -> String {
    let lines: Vec<_> = boxes
        .iter()
        .filter(|item| item["visible"] == true)
        .flat_map(|item| array(&item["textLines"]))
        .map(|line| string(&line["text"]))
        .collect();
    lines.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_shows_literal_text_and_names_what_is_unknown() {
        let said = |value: &str| json!({"kind":"text","parts":[{"kind":"literal","value":value}]});
        let root = json!({"tag":"main","children":[{
            "tag":"section",
            "props":{"data-case":{"kind":"literal","value":"a"},"id":{"kind":"opaque"}},
            "children":[
                {"tag":"h1","children":[said("Not "), said("done")]},
                {"tag":"button","props":{"tabindex":{"kind":"literal","value":0}},
                 "children":[{"kind":"placeholder","subject":"action"}]},
            ],
        }]});
        let found = card(&root);
        assert_eq!(found["text"], "Not done");
        let section = &found["sections"][0];
        assert_eq!(section["caseId"], "a");
        assert_eq!(section["title"], "Not done");
        assert_eq!(section["detail"], "");
        assert_eq!(section["unresolved"], json!(["action"]));
        assert_eq!(section["buttons"], json!([{"type":null,"text":""}]));
        assert_eq!(attribute(first(&root, "section"), "id"), None);
        assert_eq!(
            attribute(first(&root, "button"), "tabindex").as_deref(),
            Some("0")
        );
    }
}
