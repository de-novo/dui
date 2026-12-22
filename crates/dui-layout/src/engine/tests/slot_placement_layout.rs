//! `slotPlacement` in a 300px bar with an 8px column gap: start and end items at the edges,
//! the principal item centered (a navigation bar title), bottom items along the bottom.
use super::*;
use crate::engine::slot_placement::{IN_OVERFLOW_MENU, NO_KEYBOARD, STATUS_AREA};
use sm::StyleProperty as P;

fn item(id: &str, slot: &str, width: f64, height: f64) -> sm::Node {
    let mut node = element(id, "div", Vec::new());
    node.style = vec![
        declaration(P::Width, px(width)),
        declaration(P::Height, px(height)),
        declaration(P::SlotPlacement, keyword(slot)),
    ];
    sm::Node::Element(node)
}

fn bar(height: Option<f64>, rtl: bool, items: Vec<sm::Node>) -> BoxTree {
    let mut bar = element("bar", "div", items);
    bar.style = vec![
        declaration(P::Width, px(300.0)),
        declaration(P::ColumnGap, px(8.0)),
    ];
    if let Some(height) = height {
        bar.style.push(declaration(P::Height, px(height)));
    }
    if rtl {
        bar.style
            .push(declaration(P::WritingDirection, keyword("rtl")));
    }
    layout_test_tree(element("root", "div", vec![sm::Node::Element(bar)]))
}

fn at(tree: &BoxTree, id: &str) -> (f64, f64) {
    let bar = box_by_id(tree, "bar");
    let node = box_by_id(tree, id);
    (node.x - bar.x, node.y - bar.y)
}

#[test]
fn items_sit_in_their_slots() {
    let tree = bar(
        Some(44.0),
        false,
        vec![
            item("back", "start", 40.0, 20.0),
            item("title", "center", 100.0, 24.0),
            item("menu", "start", 30.0, 20.0),
            item("done", "end", 50.0, 20.0),
        ],
    );
    assert_eq!(at(&tree, "back"), (0.0, 12.0));
    assert_eq!(at(&tree, "menu"), (48.0, 12.0));
    assert_eq!(at(&tree, "title"), (100.0, 10.0));
    assert_eq!(at(&tree, "done"), (250.0, 12.0));
}

#[test]
fn a_wide_title_moves_away_from_the_start_items() {
    let tree = bar(
        Some(44.0),
        false,
        vec![
            item("back", "start", 80.0, 20.0),
            item("title", "center", 150.0, 24.0),
            item("done", "end", 50.0, 20.0),
        ],
    );
    assert_eq!(at(&tree, "title").0, 88.0);
}

#[test]
fn bottom_items_and_an_automatic_height() {
    let tree = bar(
        None,
        true,
        vec![
            item("back", "start", 40.0, 30.0),
            item("share", "bottom", 40.0, 20.0),
        ],
    );
    assert_eq!(box_by_id(&tree, "bar").height, 50.0);
    assert_eq!(at(&tree, "back"), (260.0, 0.0));
    assert_eq!(at(&tree, "share"), (260.0, 30.0));
}

#[test]
fn hidden_and_unplaced_slots_are_reported() {
    let tree = bar(
        Some(44.0),
        false,
        vec![
            item("more", "overflow", 40.0, 20.0),
            item("accessory", "keyboard", 40.0, 20.0),
            item("sync", "status", 40.0, 20.0),
        ],
    );
    let reasons = |id: &str| box_by_id(&tree, id).unresolved.clone();
    assert!(box_by_id(&tree, "more").placement_hidden);
    assert!(
        reasons("more")
            .iter()
            .any(|reason| reason == IN_OVERFLOW_MENU)
    );
    assert!(box_by_id(&tree, "accessory").placement_hidden);
    assert!(
        reasons("accessory")
            .iter()
            .any(|reason| reason == NO_KEYBOARD)
    );
    assert!(!box_by_id(&tree, "sync").placement_hidden);
    assert!(reasons("sync").iter().any(|reason| reason == STATUS_AREA));
}
