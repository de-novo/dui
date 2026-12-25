//! Reads beside elements whose display is `inline` and that hold a block.

use super::*;
use crate::measurement_boxes;
use dui_layout::BoxTree;

/// Whether the 100x20 box after `<span><div></div></span>` is proven in a parent that is
/// laid out as `parent`.
fn proven_beside_span(parent: &str) -> bool {
    let mut block = element("block", "div", vec![]);
    xpath(&mut block, "/div[1]/span[1]/div[1]");
    let mut span = element("span", "span", vec![sm::Node::Element(block)]);
    xpath(&mut span, "/div[1]/span[1]");
    let mut read = element("read", "div", vec![]);
    xpath(&mut read, "/div[1]/div[1]");
    let mut root = element(
        "root",
        "div",
        vec![sm::Node::Element(span), sm::Node::Element(read)],
    );
    display(&mut root, parent);
    xpath(&mut root, "/div[1]");
    let root = sm::Node::Element(root);

    let block_box = test_box("block", "div", 0.0, 0.0, 100.0, 20.0, vec![]);
    let span_box = test_box("span", "span", 0.0, 0.0, 100.0, 20.0, vec![block_box]);
    let read_box = test_box("read", "div", 0.0, 20.0, 100.0, 20.0, vec![]);
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: dui_layout::Size2 {
            width: 100.0,
            height: 100.0,
        },
        root: test_box(
            "root",
            "div",
            0.0,
            0.0,
            100.0,
            40.0,
            vec![span_box, read_box],
        ),
    };
    let facts = LayoutFacts::from([
        ("root".into(), fact(parent)),
        ("span".into(), fact("inline")),
        ("block".into(), fact("block")),
        ("read".into(), fact("block")),
    ]);
    let (boxes, _) = measurement_boxes(
        measurement_elements(&root, None, None, None),
        &tree,
        &facts,
        &BTreeMap::new(),
        true,
        None,
        &Default::default(),
    );
    boxes.contains_key("/div[1]/div[1]")
}

/// CSS Display 3 §2.7: an item of a flex or grid box is a block, whatever its `display`
/// says, so no line of it is broken around the block that it holds.
#[test]
fn an_item_that_holds_a_block_does_not_hold_back_the_boxes_beside_it() {
    assert!(proven_beside_span("flex"));
    assert!(proven_beside_span("grid"));
    assert!(!proven_beside_span("block"));
}
