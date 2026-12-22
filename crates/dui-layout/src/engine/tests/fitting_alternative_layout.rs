//! `fittingAlternative` on a 200px-wide container: SwiftUI's `ViewThatFits` shows the first
//! child whose ideal size fits along the named axes, or the last one when none fits.
use super::*;
use crate::engine::fitting_alternative::NO_HEIGHT;
use sm::StyleProperty as P;

fn child(id: &str, width: f64, height: f64) -> sm::Node {
    let mut node = element(id, "div", Vec::new());
    node.style = vec![
        declaration(P::Width, px(width)),
        declaration(P::Height, px(height)),
    ];
    sm::Node::Element(node)
}

fn fit(axes: &str, height: Option<f64>, children: Vec<sm::Node>) -> BoxTree {
    let mut holder = element("fit", "div", children);
    holder.style = vec![
        declaration(P::Width, px(200.0)),
        declaration(P::FittingAlternative, keyword(axes)),
    ];
    if let Some(height) = height {
        holder.style.push(declaration(P::Height, px(height)));
    }
    layout_test_tree(element("root", "div", vec![sm::Node::Element(holder)]))
}

fn shown(tree: &BoxTree) -> Vec<&str> {
    box_by_id(tree, "fit")
        .children
        .iter()
        .filter(|child| !child.placement_hidden)
        .map(|child| child.id.as_str())
        .collect()
}

#[test]
fn the_first_child_that_fits_is_shown() {
    let tree = fit(
        "horizontal",
        None,
        vec![
            child("wide", 300.0, 20.0),
            child("narrow", 150.0, 20.0),
            child("narrower", 100.0, 20.0),
        ],
    );
    assert_eq!(shown(&tree), ["narrow"]);
    let fit_box = box_by_id(&tree, "fit");
    let narrow = box_by_id(&tree, "narrow");
    assert_eq!((narrow.y - fit_box.y, fit_box.height), (0.0, 20.0));
}

#[test]
fn the_last_child_is_shown_when_none_fits() {
    let tree = fit(
        "both",
        Some(50.0),
        vec![child("tall", 100.0, 80.0), child("wide", 300.0, 40.0)],
    );
    assert_eq!(shown(&tree), ["wide"]);
    let tree = fit(
        "vertical",
        Some(50.0),
        vec![child("tall", 100.0, 80.0), child("short", 300.0, 40.0)],
    );
    assert_eq!(shown(&tree), ["short"]);
}

#[test]
fn an_automatic_height_does_not_rule_out_a_child() {
    let tree = fit(
        "vertical",
        None,
        vec![child("tall", 100.0, 80.0), child("short", 100.0, 40.0)],
    );
    assert_eq!(shown(&tree), ["tall"]);
    assert!(
        box_by_id(&tree, "fit")
            .unresolved
            .iter()
            .any(|reason| reason == NO_HEIGHT)
    );
}
