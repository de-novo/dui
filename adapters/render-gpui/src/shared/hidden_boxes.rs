//! Boxes that `position-visibility` hides (CSS Anchor Positioning 1 §6), and the children a
//! `fittingAlternative` container does not show. dui-layout decides which boxes are hidden
//! and marks them `placement_hidden`; the painter leaves out each such box with everything in
//! it, as Chrome 159 does for the first. Their geometry stays in the layout. A box of
//! `display: none` makes no box at all (CSS Display 3 §2.5), so its shadow, border and outline
//! are left out with it.

use super::{style_table::StyleTable, style_values::keyword};
use dui_layout::BoxNode;

/// Remove every box that its placement or `display: none` hides, with its subtree.
pub(crate) fn drop_hidden(node: &mut BoxNode, styles: &StyleTable) {
    let none = |id: &str| {
        styles
            .get(id)
            .is_some_and(|values| keyword(values, "display") == Some("none"))
    };
    node.children
        .retain(|child| !child.placement_hidden && !none(&child.id));
    for child in &mut node.children {
        drop_hidden(child, styles);
    }
}

#[cfg(test)]
mod tests {
    use super::{super::style_values::Values, *};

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
        drop_hidden(&mut root, &StyleTable::default());
        let ids: Vec<&str> = root
            .children
            .iter()
            .map(|child| child.id.as_str())
            .collect();
        assert_eq!(ids, ["shown"]);
        assert!(root.children[0].children.is_empty());
    }

    #[test]
    fn a_box_that_is_not_displayed_leaves_the_painted_tree() {
        // Regression: layout keeps an empty box for it, and its shadow was painted as a dot.
        let styles = StyleTable::from_iter([
            ("gone".to_owned(), display("none")),
            ("shown".to_owned(), display("block")),
        ]);
        let mut root = node(
            "root",
            false,
            vec![
                node("gone", false, vec![node("inside", false, vec![])]),
                node("shown", false, vec![]),
            ],
        );
        drop_hidden(&mut root, &styles);
        assert_eq!(root.children.len(), 1);
        assert_eq!(root.children[0].id, "shown");
    }

    fn display(word: &str) -> Values {
        Values::from([("display".into(), crate::RValue::Keyword(word.into()))])
    }
}
