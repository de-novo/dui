//! The words of a laid-out screen and where they are painted, so that a comparison with a
//! toolkit's own picture can tell whether each place has the right word. The pixels of two
//! rasterizers do not say that.

use super::control_text;
use dui_layout::transform::{Homography, map_point};
use dui_layout::{BoxNode, BoxTree, TextLineFragment};
use serde::Serialize;

/// One line of text, or the part of a line that one node has, in the points of the screen.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaintedText {
    /// The text node, which all lines of one text have in common, or else the box around it.
    pub node: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The rectangle of a line as the nearest transform of its box paints it.
fn place(node: &BoxNode, line: &TextLineFragment, page: Option<&Homography>) -> Option<[f64; 4]> {
    let (left, top) = (node.x + line.x, node.y + line.y);
    let (right, bottom) = (left + line.width, top + line.height);
    let Some(page) = page else {
        return Some([left, top, right, bottom]);
    };
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
    let mut found: Option<[f64; 4]> = None;
    for (x, y) in corners {
        let (x, y) = map_point(page, x, y)?;
        let [a, b, c, d] = found.unwrap_or([x, y, x, y]);
        found = Some([a.min(x), b.min(y), c.max(x), d.max(y)]);
    }
    found
}

fn walk(node: &BoxNode, page: Option<&Homography>, out: &mut Vec<PaintedText>) {
    let page = node.transform.as_ref().map(|own| &own.page).or(page);
    let words = node
        .text_lines
        .iter()
        .filter(|line| !line.list_marker && !control_text::is_stand_in(line));
    for line in words {
        if let Some([left, top, right, bottom]) = place(node, line, page) {
            out.push(PaintedText {
                node: line.node_id.as_ref().unwrap_or(&node.id).clone(),
                text: line.text.clone(),
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            });
        }
    }
    for child in &node.children {
        walk(child, page, out);
    }
}

/// Every text of a screen in the order of the tree, with its scroll containers where they stand.
pub fn painted_texts(tree: &BoxTree) -> Vec<PaintedText> {
    let mut out = Vec::new();
    walk(&dui_layout::scrolled(&tree.root), None, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box from 10, 20 with these lines, 30 wide and 12 high each.
    fn node(id: &str, lines: &[(&str, Option<&str>)]) -> BoxNode {
        let style = serde_json::json!({"font": {"family": "sans-serif", "size": 10.0, "weight": 400.0, "italic": false, "letterSpacing": 0.0}, "whiteSpace": "normal", "overflowWrap": "normal"});
        let lines = lines.iter().enumerate().map(|(at, (text, node_id))| {
            serde_json::json!({"line": at, "text": text, "nodeId": node_id, "x": 1.0, "y": 12.0 * at as f64, "width": 30.0, "height": 12.0, "baseline": 9.0, "style": style})
        });
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": "element", "x": 10.0, "y": 20.0, "width": 40.0, "height": 24.0,
            "textLines": lines.collect::<Vec<_>>(),
        }))
        .expect("box")
    }

    fn places(node: &BoxNode) -> Vec<(String, [f64; 4])> {
        let mut out = Vec::new();
        walk(node, None, &mut out);
        out.into_iter()
            .map(|one| (one.text, [one.x, one.y, one.width, one.height]))
            .collect()
    }

    #[test]
    fn every_line_has_its_words_and_its_place_on_the_page() {
        let mut outer = node("a", &[("one", None), ("two", None)]);
        outer.children.push(node("b", &[("three", None)]));
        assert_eq!(
            places(&outer),
            [
                ("one".to_owned(), [11.0, 20.0, 30.0, 12.0]),
                ("two".to_owned(), [11.0, 32.0, 30.0, 12.0]),
                ("three".to_owned(), [11.0, 20.0, 30.0, 12.0]),
            ]
        );
    }

    #[test]
    fn a_line_names_its_text_or_the_box_around_it() {
        let mut out = Vec::new();
        walk(
            &node("a", &[("one", Some("t")), ("two", None)]),
            None,
            &mut out,
        );
        assert_eq!(
            out.iter().map(|one| one.node.as_str()).collect::<Vec<_>>(),
            ["t", "a"]
        );
    }

    #[test]
    fn a_control_in_a_line_and_a_mark_of_a_list_are_no_words() {
        let mut list = node("a", &[("\u{fffc}", None), ("1.", None), ("word", None)]);
        list.text_lines[1].list_marker = true;
        assert_eq!(places(&list).len(), 1);
    }

    #[test]
    fn a_text_in_a_moved_box_stands_where_it_is_painted() {
        let mut outer = node("a", &[]);
        let double = [[2.0, 0.0, 5.0], [0.0, 2.0, 0.0], [0.0, 0.0, 1.0]];
        outer.transform = Some(Box::new(dui_layout::BoxTransform {
            local: dui_layout::transform::IDENTITY,
            shares_depth: false,
            back_face_hidden: false,
            page: double,
            page_depth: dui_layout::transform::IDENTITY,
            depth_order: Vec::new(),
            depth_clips: Vec::new(),
        }));
        outer.children.push(node("b", &[("word", None)]));
        assert_eq!(
            places(&outer),
            [("word".to_owned(), [27.0, 40.0, 60.0, 24.0])]
        );
    }
}
