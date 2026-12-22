//! Fonts a page brings itself (`@font-face`). GPUI draws installed fonts only, so text that
//! asks for such a font is drawn in the next family of its list, and the report says so.

use crate::RenderIssue;
use serde_json::Value;
use std::collections::BTreeSet;

const REASON: &str =
    "the page's own font is not loaded; its text is drawn in the next family of the list";

/// One issue for every font of the page that an element asks for.
pub(crate) fn unloaded(model: &Value, root: &Value) -> Vec<RenderIssue> {
    let faces = model["documentStyle"]["fontFaces"].as_array();
    let own: BTreeSet<String> = faces
        .into_iter()
        .flatten()
        // A face behind a media query that does not match is no font of this screen.
        .filter(|face| face["screenEvidence"]["status"] != "does-not-apply")
        .filter_map(|face| face["family"].as_str())
        .map(str::to_owned)
        .collect();
    if own.is_empty() {
        return Vec::new();
    }
    let mut asked = BTreeSet::new();
    families(&model["documentStyle"], &mut asked);
    families(root, &mut asked);
    own.into_iter()
        .filter(|family| asked.contains(&family.to_ascii_lowercase()))
        .map(|family| RenderIssue {
            property: "fontFamily".to_owned(),
            text: family,
            reason: REASON.to_owned(),
            unrenderable: true,
        })
        .collect()
}

/// The names in every `fontFamily` declaration below `value`, in lower case. An icon glyph
/// is drawn from its own font file.
fn families(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            if fields.contains_key("symbol") {
                return;
            }
            if fields.get("property").and_then(Value::as_str) == Some("fontFamily") {
                stacks(&value["value"], names);
                return;
            }
            fields.values().for_each(|value| families(value, names));
        }
        Value::Array(items) => items.iter().for_each(|item| families(item, names)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// A family list is a keyword, on its own or as the value of a token.
fn stacks(value: &Value, names: &mut BTreeSet<String>) {
    if let Some(stack) = value["value"].as_str() {
        names.extend(stack.split(',').map(|name| {
            let name = name.trim().trim_matches(['"', '\'']);
            name.to_ascii_lowercase()
        }));
    }
    if value["resolved"].is_object() {
        stacks(&value["resolved"], names);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(family: &str, status: &str) -> Value {
        json!({
            "documentStyle": {"fontFaces": [
                {"family": "Brand Sans", "screenEvidence": {"status": status}},
                {"family": "Unused"},
            ]},
            "tree": {"kind": "element", "style": [
                {"property": "fontFamily", "value": {"kind": "keyword", "value": family}}
            ]},
        })
    }

    fn reported(model: &Value) -> Vec<String> {
        let issues = unloaded(model, &model["tree"]);
        assert!(issues.iter().all(|issue| issue.property == "fontFamily"));
        issues.into_iter().map(|issue| issue.text).collect()
    }

    #[test]
    fn text_in_a_font_of_the_page_is_reported() {
        let stack = "\"brand sans\", Arial, sans-serif";
        assert_eq!(reported(&model(stack, "applies")), ["Brand Sans"]);
        assert!(reported(&model("Arial", "applies")).is_empty());
        assert!(reported(&model(stack, "does-not-apply")).is_empty());
    }

    #[test]
    fn an_icon_drawn_from_its_font_file_is_not_reported() {
        let mut model = model("Brand Sans", "applies");
        model["tree"]["symbol"] = json!({"glyph": {}});
        assert!(reported(&model).is_empty());
    }
}
