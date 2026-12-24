//! Boxes that `position-visibility` hides (CSS Anchor Positioning 1 §6), and the children a
//! `fittingAlternative` container does not show. dui-layout decides which boxes are hidden
//! and marks them `placement_hidden`; the painter leaves out each such box with everything in
//! it, as Chrome 159 does for the first. Their geometry stays in the layout.

use dui_layout::BoxNode;

/// Remove every box hidden by its placement, with its subtree.
pub(crate) fn drop_hidden(node: &mut BoxNode) {
    node.children.retain(|child| !child.placement_hidden);
    for child in &mut node.children {
        drop_hidden(child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, hidden: bool, children: Vec<BoxNode>) -> BoxNode {
        let mut value = serde_json::from_value::<BoxNode>(serde_json::json!({
            "id": id, "kind": "element", "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0,
        }))
        .expect("box");
        value.placement_hidden = hidden;
        value.children = children;
        value
    }

    #[test]
    fn a_hidden_box_leaves_the_painted_tree_with_its_content() {
        let mut root = node(
            "root",
            false,
            vec![
                node("shown", false, vec![node("deep", true, vec![])]),
                node("hidden", true, vec![node("inside", false, vec![])]),
            ],
        );
        drop_hidden(&mut root);
        let ids: Vec<&str> = root
            .children
            .iter()
            .map(|child| child.id.as_str())
            .collect();
        assert_eq!(ids, ["shown"]);
        assert!(root.children[0].children.is_empty());
    }
}
