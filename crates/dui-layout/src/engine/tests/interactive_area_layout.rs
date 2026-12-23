//! `minInteractiveSize`: the frame a control takes part in layout with grows to the minimum
//! interactive size and the control is drawn centered in it at its own size. The numbers are
//! measured from Flutter 3.50.4 with `flutter test` (rules/controls/measured/flutter.v1.json):
//! a material 3 `FilledButton` is 90.0736 by 40 and its padded frame 48 high, with the label
//! 10 below the button's top at 14; a `Checkbox` is 40 by 40 in a frame of 48 by 48.
use super::*;
use sm::StyleProperty as P;

const BUTTON: (f64, f64) = (90.0736, 40.0);

fn control(id: &str, (width, height): (f64, f64), more: Vec<(P, sm::StyleValue)>) -> sm::Node {
    let mut node = element(id, "div", Vec::new());
    node.style = vec![
        declaration(P::Width, px(width)),
        declaration(P::Height, px(height)),
        declaration(P::MinInteractiveSize, px(48.0)),
    ];
    node.style.extend(
        more.into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    sm::Node::Element(node)
}

fn plain(id: &str, (width, height): (f64, f64)) -> sm::Node {
    let mut node = element(id, "div", Vec::new());
    node.style = vec![
        declaration(P::Width, px(width)),
        declaration(P::Height, px(height)),
    ];
    sm::Node::Element(node)
}

fn container(direction: &str, children: Vec<sm::Node>) -> BoxTree {
    let mut row = displayed(element("row", "div", children), "flex");
    row.style
        .push(declaration(P::Direction, keyword(direction)));
    row.style.push(declaration(P::Width, px(300.0)));
    layout_test_tree(element("root", "div", vec![sm::Node::Element(row)]))
}

fn frame(tree: &BoxTree, id: &str) -> (f64, f64, f64, f64) {
    let node = box_by_id(tree, id);
    (node.x, node.y, node.width, node.height)
}

#[test]
fn a_button_is_centered_in_its_padded_frame() {
    let tree = container(
        "row",
        vec![
            control("a", BUTTON, Vec::new()),
            control("b", BUTTON, Vec::new()),
        ],
    );
    let row = box_by_id(&tree, "row");
    assert!(close(row.height, 48.0), "{row:?}");
    let (x0, y0) = (row.x, row.y);
    assert!(near(frame(&tree, "a"), (x0, y0 + 4.0, BUTTON.0, BUTTON.1)));
    assert!(near(
        frame(&tree, "b"),
        (x0 + BUTTON.0, y0 + 4.0, BUTTON.0, BUTTON.1)
    ));
    // The frame draws nothing: the controls are the row's own children.
    let ids: Vec<&str> = row.children.iter().map(|child| child.id.as_str()).collect();
    assert_eq!(ids, ["a", "b"]);
}

#[test]
fn the_next_box_follows_the_frame_not_the_control() {
    let tree = container(
        "column",
        vec![
            control("box", (40.0, 40.0), Vec::new()),
            plain("after", (10.0, 10.0)),
        ],
    );
    let row = box_by_id(&tree, "row");
    let (x0, y0) = (row.x, row.y);
    assert!(near(frame(&tree, "box"), (x0 + 4.0, y0 + 4.0, 40.0, 40.0)));
    assert!(near(frame(&tree, "after"), (x0, y0 + 48.0, 10.0, 10.0)));
}

#[test]
fn a_control_larger_than_the_minimum_keeps_its_place() {
    let tree = container(
        "row",
        vec![
            control("wide", (100.0, 60.0), Vec::new()),
            plain("after", (10.0, 10.0)),
        ],
    );
    let row = box_by_id(&tree, "row");
    assert!(near(frame(&tree, "wide"), (row.x, row.y, 100.0, 60.0)));
    assert!(close(box_by_id(&tree, "after").x, row.x + 100.0));
}

#[test]
fn margins_and_growth_belong_to_the_frame() {
    let tree = container(
        "row",
        vec![control(
            "grown",
            BUTTON,
            vec![
                (P::MarginStart, px(10.0)),
                (P::Grow, sm::StyleValue::Number { value: 1.0 }),
            ],
        )],
    );
    let row = box_by_id(&tree, "row");
    // The frame starts after the margin and fills the row; the control fills the frame's
    // length and stays centered across it.
    let (x, y, width, height) = frame(&tree, "grown");
    assert!(close(x, row.x + 10.0), "{x}");
    assert!(close(y, row.y + 4.0), "{y}");
    assert!(close(width, 290.0), "{width}");
    assert!(close(height, BUTTON.1), "{height}");
}

#[test]
fn an_out_of_flow_control_is_reported() {
    let tree = container(
        "row",
        vec![control(
            "floating",
            BUTTON,
            vec![(P::Position, keyword("absolute"))],
        )],
    );
    let node = box_by_id(&tree, "floating");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.contains("minInteractiveSize")),
        "{node:?}"
    );
    assert!(close(node.height, BUTTON.1));
}
