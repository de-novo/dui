//! White space in and around atomic inline boxes.

use super::*;

/// The space inside the end of an atomic box is not the one after the box (CSS Display 3 §2.4).
#[test]
fn a_space_inside_an_atomic_box_leaves_the_one_after_it() {
    use sm::StyleProperty as P;
    let start_of_rest = |inside: &str| {
        let tree = layout_test_tree(element(
            "host",
            "p",
            vec![
                sm::Node::Element(styled(
                    "box",
                    "a",
                    vec![(P::Display, keyword("inline-block"))],
                    vec![text("a", inside)],
                )),
                text("rest", " and"),
            ],
        ));
        let rest = (tree.root.text_lines.iter())
            .find(|line| line.text.contains("and"))
            .expect("the text after the box");
        (rest.x, box_by_id(&tree, "box").width)
    };
    assert_eq!(start_of_rest(" terms "), start_of_rest("terms"));
}

/// A box that holds only white space still stands on the line.
#[test]
fn an_atomic_box_with_only_a_space_keeps_its_place() {
    use sm::StyleProperty as P;
    let tree = layout_test_tree(element(
        "host",
        "p",
        vec![
            text("a", "a"),
            sm::Node::Element(styled(
                "dot",
                "span",
                vec![
                    (P::Display, keyword("inline-block")),
                    (P::Width, px(8.0)),
                    (P::Height, px(8.0)),
                ],
                vec![text("space", " ")],
            )),
            text("b", "b"),
        ],
    ));
    assert_eq!(box_by_id(&tree, "dot").width, 8.0);
}
