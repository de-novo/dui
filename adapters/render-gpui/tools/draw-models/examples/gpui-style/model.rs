//! Feed each element to the existing SDK-fact converter. Only it can write declarations.
use super::{
    Result,
    scene::{Field, Node},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::Write,
    process::{Command, Stdio},
};

fn length(n: i32) -> Value {
    json!({"value":n,"unit":"px"})
}
fn pair(x: i32, y: i32) -> Value {
    json!({"width":length(x),"height":length(y)})
}
fn edges([t, r, b, l]: [i32; 4]) -> Value {
    json!({"top":length(t),"right":length(r),"bottom":length(b),"left":length(l)})
}

impl Field {
    pub fn source(self) -> (&'static str, Value) {
        use Field::*;
        match self {
            Size(w, h) => ("size", pair(w, h)),
            Min(w, h) => ("min_size", pair(w, h)),
            Max(w, h) => ("max_size", pair(w, h)),
            Position(p) => ("position", json!(format!("{p:?}"))),
            Inset(v) => {
                let [top, right, bottom, left] =
                    v.map(|edge| edge.map_or_else(|| json!({"value":"auto"}), length));
                (
                    "inset",
                    json!({ "top":top,"right":right,"bottom":bottom,"left":left }),
                )
            }
            Overflow(x, y) => (
                "overflow",
                json!({"x":{"value":format!("{x:?}")},"y":{"value":format!("{y:?}")}}),
            ),
            Shrink(f) => ("flex_shrink", json!(f)),
            Basis(w) => ("flex_basis", length(w)),
            Flex => ("display", json!("Flex")),
            Direction(d) => ("flex_direction", json!(format!("{d:?}"))),
            ItemsCenter => ("align_items", json!("Center")),
            SelfCenter => ("align_self", json!("Center")),
            JustifyCenter => ("justify_content", json!("Center")),
            Grow(f) => ("flex_grow", json!(f)),
            Gap(x, y) => ("gap", pair(x, y)),
            Padding(v) => ("padding", edges(v)),
            Margin(v) => ("margin", edges(v)),
            Border(v) => ("border_widths", edges(v)),
            BorderColor(c) => ("border_color", json!(c.to_be_bytes())),
            Corners([tl, tr, br, bl]) => (
                "corner_radii",
                json!({"top_left":length(tl),"top_right":length(tr),"bottom_right":length(br),"bottom_left":length(bl)}),
            ),
            Background(c) => ("background", json!({"color":{"value":c.to_be_bytes()}})),
            Opacity(o) => ("opacity", json!(o)),
        }
    }
}

fn location(start: usize, end: usize) -> Value {
    json!({"file":"style.json","line":1,"column":start+1,"start":start,"end":end})
}

fn source(node: &Node, text: &mut String, facts: &mut Value) {
    let mut declarations = vec![];
    // A removed absolute position falls back to the toolkit's relative position.
    // Record that resolved fact separately so its provenance never points at Absolute.
    let default_position = gpui::Style::default().position;
    let fallback = node
        .fields
        .iter()
        .any(|field| matches!(field, Field::Position(p) if *p != default_position))
        .then_some(Field::Position(default_position));
    for field in node.fields.iter().chain(&fallback) {
        let (name, value) = field.source();
        let path = format!("Style.{name}");
        let mut clause = json!({"node":node.id,"platform":"GPUI","path":path,"value":value});
        if declarations.len() == node.fields.len() {
            clause["default"] = json!(true);
        }
        let clause = clause.to_string();
        if text.len() > 1 {
            text.push(',');
        }
        let start = text.len();
        text.push_str(&clause);
        let from = json!({"syntax":"inline","text":clause,"location":location(start,text.len())});
        declarations.push(json!({"platform":"GPUI","path":path,"value":value,"from":from}));
    }
    facts[node.id] = Value::Array(declarations);
    for child in &node.children {
        source(child, text, facts);
    }
}

fn convert(input: &str) -> Result<Value> {
    let mut child = Command::new("node")
        .arg("adapters/native-map/offline-styles.mts")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("no converter input")?
        .write_all(input.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(format!("conversion failed for {input}").into());
    }
    let node: Value = serde_json::from_slice(&output.stdout)?;
    if node["unresolvedStyle"] != json!([]) || !node["style"].is_array() {
        return Err(format!("incomplete conversion: {node}").into());
    }
    Ok(node["style"].clone())
}

#[derive(Default)]
pub struct Converter(BTreeMap<String, Value>);

impl Converter {
    fn element(&mut self, node: &Node, facts: &Value) -> Result<Value> {
        let mut fields = vec![];
        for field in &node.fields {
            let (key, value) = field.source();
            let name = format!("Style.{key}");
            let source = facts[node.id]
                .as_array()
                .ok_or("no facts")?
                .iter()
                .find(|item| item["path"] == name && item["value"] == value)
                .ok_or("missing field")?;
            fields.push(source);
        }
        let input = serde_json::to_string(&fields)?;
        if !self.0.contains_key(&input) {
            self.0.insert(input.clone(), convert(&input)?);
        }
        let children = node
            .children
            .iter()
            .map(|c| self.element(c, facts))
            .collect::<Result<Vec<_>>>()?;
        Ok(
            json!({"kind":"element","tag":"div","id":node.id,"location":location(0,1),
            "style":self.0[&input],"children":children}),
        )
    }

    pub fn write(&mut self, cases: &[(String, Node)], dir: &std::path::Path) -> Result<()> {
        let mut facts = json!({});
        let mut text = String::from("[");
        source(&cases[0].1, &mut text, &mut facts);
        text.push(']');
        let path = dir.join("style.json");
        std::fs::write(&path, text)?;
        let output = Command::new("shasum")
            .args(["-a", "256"])
            .arg(path)
            .output()?;
        if !output.status.success() {
            return Err("cannot hash source".into());
        }
        let digest = String::from_utf8(output.stdout)?;
        let hash = digest.split_whitespace().next().ok_or("no source digest")?;
        for (name, node) in cases {
            let root = self.element(node, &facts)?;
            let model = json!({"schemaVersion":1,"extractor":{"name":"gpui-style","version":"1"},
                "documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
                "files":[{"path":"style.json","language":"json","sha256":hash}],
                "components":[{"id":"style.json#scene","name":"scene","location":location(0,1),"root":root}]});
            std::fs::write(
                dir.join(format!("{name}.json")),
                serde_json::to_vec(&model)?,
            )?;
        }
        Ok(())
    }
}

/// With the border dimensions, style and colors intact, remove only the frame's
/// foreground order. This is a model control, not another native Style field.
pub fn without_order(dir: &std::path::Path) -> Result<()> {
    let mut model: Value = serde_json::from_slice(&std::fs::read(dir.join("base.json"))?)?;
    let frame = &mut model["components"][0]["root"]["children"][0]["children"][0];
    if frame["id"] != "frame" {
        return Err("missing overlap frame".into());
    }
    let style = frame["style"].as_array_mut().ok_or("missing frame style")?;
    let length = style.len();
    style.retain(|s| s["property"] != "foregroundLayers");
    if style.len() + 1 != length {
        return Err("expected one foreground declaration".into());
    }
    std::fs::write(dir.join("without-order.json"), serde_json::to_vec(&model)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::leaf;

    #[test]
    fn removing_absolute_position_retains_insets_with_the_sdk_default() {
        let mut node = leaf(
            "pin",
            vec![
                Field::Position(gpui::Position::Absolute),
                Field::Inset([None, Some(-18), Some(14), None]),
            ],
        );
        let mut facts = json!({});
        let mut text = String::from("[");
        source(&node, &mut text, &mut facts);
        text.push(']');
        assert_eq!(crate::omit(&mut node, "pin", "position"), 1);
        assert!(matches!(
            node.fields.as_slice(),
            [Field::Inset(_), Field::Position(gpui::Position::Relative)]
        ));
        let clauses: Value = serde_json::from_str(&text).expect("source clauses");
        assert_eq!(clauses[0]["value"], "Absolute");
        assert_eq!(clauses[2]["default"], true);
        assert_eq!(clauses[2]["value"], node.fields[1].source().1);
    }
}
