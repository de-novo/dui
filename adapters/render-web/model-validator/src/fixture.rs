//! The model of a scene, as the extractor would write it.
use crate::{
    css::{Values, word},
    markup::{node_values, reference_tag},
    scene::{Decl, SceneNode, keyword},
};
use serde_json::{Map, Value, json};

pub fn location() -> Value {
    json!({ "file": "src/Fixture.tsx", "line": 1, "column": 1, "start": 0, "end": 1 })
}

pub fn inline_source(text: &str) -> Value {
    json!({ "syntax": "inline", "text": text, "location": location() })
}

fn style_entry(entry: &Decl) -> Value {
    let mut out = json!({ "property": entry.property, "value": entry.value });
    if let Some(when) = &entry.when {
        out["when"] = when.clone();
    }
    let source = entry
        .source
        .clone()
        .unwrap_or_else(|| format!("{}: fixture", entry.property));
    out["from"] = inline_source(&source);
    out
}

/// The list style an element has or inherits: a value, or why it has none. `None` is the
/// initial value.
type ListStyle = Option<Result<Value, String>>;

#[derive(Clone, Default)]
struct ListStyles {
    kind: ListStyle,
    position: ListStyle,
    image: ListStyle,
}

fn list_style(property: &str, value: &Value, inherited: &ListStyle) -> ListStyle {
    if value["kind"] == "unresolved" {
        let reason = value["reason"].as_str().map(str::to_owned);
        return Some(Err(
            reason.unwrap_or_else(|| format!("{property} is unresolved"))
        ));
    }
    if value["kind"] == "token" {
        return match value.get("resolved") {
            Some(resolved) => list_style(property, resolved, inherited),
            None => Some(Err(format!("{property} token is not proven"))),
        };
    }
    if word(Some(value)) == Some("inherit") {
        return inherited.clone();
    }
    Some(Ok(value.clone()))
}

impl ListStyles {
    fn of(node: &SceneNode, parent: &Self) -> Self {
        let mut own = parent.clone();
        for entry in &node.style {
            let (state, inherited) = match entry.property.as_str() {
                "listStyleType" => (&mut own.kind, &parent.kind),
                "listStylePosition" => (&mut own.position, &parent.position),
                "listStyleImage" => (&mut own.image, &parent.image),
                _ => continue,
            };
            *state = list_style(&entry.property, &entry.value, inherited);
        }
        own
    }
}

fn unresolved(reason: &str) -> Value {
    json!({ "kind": "unresolved", "reason": reason })
}

fn alphabetic(ordinal: usize) -> String {
    let mut out = String::new();
    let mut rest = ordinal;
    while rest > 0 {
        rest -= 1;
        out.insert(0, char::from(b"abcdefghijklmnopqrstuvwxyz"[rest % 26]));
        rest /= 26;
    }
    out
}

/// The text of a predefined counter style.
fn marker_text(style: &str, ordinal: usize) -> Option<String> {
    Some(match style {
        "disc" => "\u{2022} ".to_owned(),
        "circle" => "\u{25e6} ".to_owned(),
        "square" => "\u{25aa} ".to_owned(),
        "decimal" => format!("{ordinal}. "),
        "lower-alpha" | "lower-latin" => format!("{}. ", alphabetic(ordinal)),
        _ => return None,
    })
}

fn marker_content(styles: &ListStyles, ordinal: usize) -> Value {
    match &styles.image {
        Some(Err(reason)) => return unresolved(reason),
        Some(Ok(image)) if image["kind"] == "image" => {
            return json!({ "kind": "image", "image": image });
        }
        Some(Ok(image)) if word(Some(image)) != Some("none") => {
            return unresolved("list marker image is not a proven image");
        }
        Some(Ok(_)) | None => {}
    }
    let style = match &styles.kind {
        Some(Err(reason)) => return unresolved(reason),
        Some(Ok(value)) => word(Some(value)),
        None => Some("disc"),
    };
    if style == Some("none") {
        return json!({ "kind": "none" });
    }
    let style = style.unwrap_or("unknown");
    match marker_text(style, ordinal) {
        Some(text) => json!({ "kind": "text", "text": text, "counterStyle": style }),
        None => unresolved(&format!(
            "list counter style {style} is not a supported predefined counter style"
        )),
    }
}

fn marker_font(values: &Values) -> Value {
    let Some((family, size)) = values.get("fontFamily").zip(values.get("fontSize")) else {
        return unresolved("marker font evidence is missing");
    };
    let own = |property: &str| {
        values
            .get(property)
            .cloned()
            .unwrap_or_else(|| keyword("normal"))
    };
    json!({
        "kind": "resolved",
        "family": family,
        "size": size,
        "weight": own("fontWeight"),
        "style": own("fontStyle"),
        "letterSpacing": own("letterSpacing"),
        "lineHeight": own("lineHeight"),
        "whiteSpace": keyword("pre"),
        "textTransform": keyword("none"),
        "variantNumeric": keyword("tabular-nums"),
    })
}

/// The marker of a list item, which the model carries for the renderer.
fn marker(values: &Values, styles: &ListStyles, ordinal: usize) -> Value {
    let position = match &styles.position {
        Some(Err(reason)) => unresolved(reason),
        Some(Ok(value)) if word(Some(value)) == Some("inside") => json!({ "kind": "inside" }),
        Some(Ok(_)) | None => json!({ "kind": "outside" }),
    };
    json!({
        "position": position,
        "content": marker_content(styles, ordinal),
        "font": marker_font(values),
        "location": location(),
    })
}

fn model_node(node: &SceneNode, parent: &Values, lists: &ListStyles, ordinal: usize) -> Value {
    let literal = |value: &Value| json!({ "kind": "literal", "value": value });
    let mut out = json!({
        "kind": "element", "id": node.id, "tag": node.tag, "location": location(),
    });
    if let Some(role) = &node.role {
        out["role"] = json!(role);
    }
    if !node.props.is_empty() {
        let props = node.props.iter();
        out["props"] = props
            .map(|(name, value)| (name.clone(), literal(value)))
            .collect::<Map<_, _>>()
            .into();
    }
    if !node.style.is_empty() {
        out["style"] = node.style.iter().map(style_entry).collect();
    }
    let values = node_values(node, parent);
    let lists = ListStyles::of(node, lists);
    let mut children = Vec::new();
    if let Some(text) = &node.text {
        children.push(json!({
            "kind": "text",
            "id": format!("{}/text", node.id),
            "parts": [literal(&json!(text))],
            "location": location(),
        }));
    }
    let mut items = 0;
    for child in &node.children {
        items += usize::from(reference_tag(child) == "li");
        children.push(model_node(child, &values, &lists, items));
    }
    if !children.is_empty() {
        out["children"] = children.into();
    }
    if !node.generated_boxes.is_empty() {
        let boxes = node.generated_boxes.iter();
        out["generatedBoxes"] = boxes
            .map(|(side, own)| ((*side).to_owned(), model_node(own, &values, &lists, 0)))
            .collect::<Map<_, _>>()
            .into();
    }
    if reference_tag(node) == "li" {
        out["marker"] = marker(&values, &lists, ordinal);
    }
    out
}

/// The model of a scene. `token` is the value of the token its declarations name.
pub fn model(scene: &SceneNode, token: Option<Value>) -> Value {
    let mut model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "dui-render-web-fixture", "version": "0.2.0" },
        "files": [{
            "path": "src/Fixture.tsx",
            "language": "typescript",
            "sha256": "0".repeat(64),
        }],
        "components": [{
            "id": "src/Fixture.tsx#Fixture",
            "name": "Fixture",
            "location": location(),
            "root": model_node(scene, &Map::new(), &ListStyles::default(), 0),
        }],
    });
    if let Some(value) = token {
        model["tokens"] = json!([{
            "id": "src/Fixture.tsx#cellToken",
            "name": "cellToken",
            "group": "other",
            "value": value,
            "syntax": "theme",
            "location": location(),
        }]);
    }
    if !scene.fonts.is_empty() {
        let faces: Vec<Value> = scene
            .fonts
            .iter()
            .map(|font| {
                json!({
                    "id": format!("face-{}", font.family),
                    "family": font.family,
                    "screenEvidence": { "status": "applies", "media": "" },
                    "sources": [{
                        "kind": "asset",
                        "path": font.path,
                        "asset": format!("asset-{}.ttf", font.sha256),
                        "sha256": font.sha256,
                        "bytes": font.bytes,
                        "format": "truetype",
                    }],
                    "origin": "syntax",
                    "location": location(),
                })
            })
            .collect();
        model["documentStyle"] = json!({ "fontFaces": faces });
    }
    model
}
