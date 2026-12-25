//! What an atomic inline box asks of the width of the boxes around it.

use super::*;
use sm::StyleProperty as P;

/// A grid of 300 px with an item of 16 px padding, whose block of at most 384 px holds an atomic
/// inline box with two pieces of 150 and 160 px. Chrome 161, `getBoundingClientRect` of the item
/// and of the atomic box.
#[test]
fn a_percentage_width_counts_as_auto_in_the_width_of_the_boxes_around_it() {
    let percent = |value| length(value, sm::LengthUnit::Percent);
    for (display, width, item_width, atomic_width) in [
        ("inline-flex", Some(percent(100.0)), 342.0, 310.0),
        ("inline-block", Some(percent(50.0)), 300.0, 134.0),
        ("inline-block", Some(percent(100.0)), 300.0, 268.0),
        ("inline-block", None, 300.0, 268.0),
    ] {
        let piece = |id: &str, width| {
            sm::Node::Element(styled(
                id,
                "span",
                vec![
                    (P::Display, keyword("inline-block")),
                    (P::Width, px(width)),
                    (P::Height, px(8.0)),
                ],
                Vec::new(),
            ))
        };
        let mut style = vec![(P::Display, keyword(display))];
        style.extend(width.clone().map(|width| (P::Width, width)));
        let atomic = styled(
            "atomic",
            "a",
            style,
            vec![piece("one", 150.0), piece("two", 160.0)],
        );
        let above = styled("above", "div", vec![(P::Height, px(10.0))], Vec::new());
        let block = styled(
            "block",
            "div",
            vec![(P::Width, percent(100.0)), (P::MaxWidth, px(384.0))],
            vec![sm::Node::Element(above), sm::Node::Element(atomic)],
        );
        let item = styled(
            "item",
            "div",
            vec![(P::PaddingStart, px(16.0)), (P::PaddingEnd, px(16.0))],
            vec![sm::Node::Element(block)],
        );
        let grid = styled(
            "grid",
            "div",
            vec![(P::Display, keyword("grid")), (P::Width, px(300.0))],
            vec![sm::Node::Element(item)],
        );
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(grid)]));
        let found = (
            box_by_id(&tree, "item").width,
            box_by_id(&tree, "atomic").width,
        );
        assert_eq!(found, (item_width, atomic_width), "{display} {width:?}");
    }
}
