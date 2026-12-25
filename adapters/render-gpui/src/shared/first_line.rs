//! Which box holds the first formatted line of a `::first-line` host (CSS Pseudo-Elements 4
//! §2.2), so that the painter draws the first-line colour on it.
//!
//! The first line of a block whose content is blocks is the first line of its first in-flow
//! block that has one: a nested paragraph, a list item or the anonymous block around text
//! before a block sibling. Floats and absolutely positioned boxes are skipped, as Chrome 160
//! leaves a leading float uncoloured. A floated first letter of the host takes the colour
//! too, as in Chrome.

use super::context::SharedPaintContext;
use dui_layout::BoxNode;

/// A first-line colour and the host element whose `::first-line` rule gives it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FirstLine {
    pub(super) color: u32,
    pub(super) host: String,
}

/// Keys every first-line colour by the box that holds its host's first line in `root`.
pub(super) fn locate(context: &mut SharedPaintContext, root: &BoxNode) {
    let hosts: Vec<FirstLine> = context.first_line_colors.values().cloned().collect();
    for entry in hosts {
        let Some(host) = find(root, &entry.host) else {
            continue;
        };
        if let Some(line_box) = first_line_box(context, host) {
            context
                .first_line_colors
                .insert(line_box.id.clone(), entry.clone());
        }
        let letter = format!("{}::first-letter", entry.host);
        if context.styles.get(&letter).is_some_and(floats) {
            context.first_line_colors.insert(letter, entry);
        }
    }
}

fn find<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, id))
}

fn floats(values: &super::style_values::Values) -> bool {
    super::style_values::keyword(values, "float").is_some_and(|float| float != "none")
}

/// The box with the first formatted line inside `node`.
fn first_line_box<'a>(context: &SharedPaintContext, node: &'a BoxNode) -> Option<&'a BoxNode> {
    if !node.text_lines.is_empty() {
        return Some(node);
    }
    node.children
        .iter()
        .filter(|child| {
            context.styles.get(&child.id).is_none_or(|values| {
                !floats(values)
                    && !matches!(
                        super::style_values::keyword(values, "position"),
                        Some("absolute" | "fixed")
                    )
            })
        })
        .find_map(|child| first_line_box(context, child))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;

    fn boxed(json: serde_json::Value) -> BoxNode {
        serde_json::from_value(json).expect("box")
    }

    #[test]
    fn the_colour_goes_to_the_first_in_flow_box_with_lines() {
        // `<div class=r><div style="float:left"></div><p>Hello</p></div>`: Chrome 160 draws
        // the paragraph's first line red and leaves the float alone.
        let style = serde_json::to_value(dui_layout::TextStyle::default()).expect("style");
        let line = serde_json::json!([{"text": "Hello", "line": 0, "x": 0.0, "y": 0.0,
            "width": 30.0, "height": 20.0, "baseline": 15.0, "style": style}]);
        let root = boxed(serde_json::json!({
            "id": "r", "kind": "element", "x": 0.0, "y": 0.0, "width": 100.0, "height": 40.0,
            "children": [
                {"id": "f", "kind": "element", "x": 0.0, "y": 0.0, "width": 10.0,
                 "height": 10.0, "children": [], "textLines": line.clone()},
                {"id": "p", "kind": "element", "x": 0.0, "y": 0.0, "width": 100.0,
                 "height": 20.0, "children": [], "textLines": line}
            ]
        }));
        let mut context = SharedPaintContext::default();
        let float = [("float".to_owned(), RValue::Keyword("left".into()))];
        context
            .styles
            .insert("f".into(), std::sync::Arc::new(float.clone().into()));
        context
            .styles
            .insert("r::first-letter".into(), std::sync::Arc::new(float.into()));
        let red = FirstLine {
            color: 0xff0000ff,
            host: "r".into(),
        };
        context.first_line_colors.insert("r".into(), red.clone());
        locate(&mut context, &root);
        assert_eq!(context.first_line_colors.get("p"), Some(&red));
        assert_eq!(context.first_line_colors.get("f"), None);
        assert_eq!(context.first_line_colors.get("r::first-letter"), Some(&red));
    }
}
