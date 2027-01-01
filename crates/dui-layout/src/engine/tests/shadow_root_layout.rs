//! Hosts of shadow roots and what they show of their light children.

use super::*;
use crate::engine::inline::content::SHADOW_ROOT_UNKNOWN;

fn shadow_host(shadow_root: sm::ShadowRoot) -> sm::Element {
    let mut light = element("light-child", "div", Vec::new());
    light
        .style
        .push(declaration(sm::StyleProperty::Width, px(20.0)));
    light
        .style
        .push(declaration(sm::StyleProperty::Height, px(20.0)));
    let mut host = element("shadow-host", "div", vec![sm::Node::Element(light)]);
    host.shadow_root = Some(Box::new(shadow_root));
    element("layout-root", "div", vec![sm::Node::Element(host)])
}

#[test]
fn unresolved_shadow_host_does_not_layout_light_children() {
    let mut root = shadow_root(sm::ShadowRootProjection::Omitted, None, None, None);
    root.mode = sm::ShadowRootMode::Closed;
    root.omitted_cause = Some(sm::ShadowRootOmission::Closed);
    let tree = layout_test_tree(shadow_host(root));
    assert!(!tree_has_box(&tree, "light-child"));
    assert!(
        box_by_id(&tree, "shadow-host")
            .unresolved
            .iter()
            .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
    );
}

#[test]
fn exact_default_slot_shadow_host_lays_out_light_children() {
    let root = shadow_root(
        sm::ShadowRootProjection::DefaultSlot,
        Some(vec![sm::Node::Element(element(
            "shadow-slot",
            "slot",
            Vec::new(),
        ))]),
        Some(vec![sm::ShadowSlot {
            slot: "shadow-slot".to_owned(),
            name: String::new(),
            assigned: vec![sm::ShadowAssignedNode {
                kind: sm::ShadowAssignedNodeKind::Element,
                node: Some("light-child".to_owned()),
            }],
        }]),
        Some(Vec::new()),
    );
    let tree = layout_test_tree(shadow_host(root));
    assert!(tree_has_box(&tree, "light-child"));
    assert!(
        !box_by_id(&tree, "shadow-host")
            .unresolved
            .iter()
            .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
    );
}

#[test]
fn empty_shadow_tree_suppresses_light_children_but_scoped_sheets_stay_unknown() {
    let empty = shadow_root(
        sm::ShadowRootProjection::Represented,
        Some(Vec::new()),
        Some(Vec::new()),
        Some(Vec::new()),
    );
    let tree = layout_test_tree(shadow_host(empty));
    assert!(!tree_has_box(&tree, "light-child"));
    assert!(
        !box_by_id(&tree, "shadow-host")
            .unresolved
            .iter()
            .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
    );

    let sheeted = shadow_root(
        sm::ShadowRootProjection::Represented,
        Some(Vec::new()),
        Some(Vec::new()),
        Some(vec![sm::ShadowStyleSheet {
            kind: sm::ShadowStyleSheetKind::Adopted,
            owner: None,
            href: None,
            media: None,
            disabled: false,
            status: sm::ShadowStyleSheetStatus::Readable,
            css_text: Some(":host { display: block; }".to_owned()),
            reason: None,
        }]),
    );
    let tree = layout_test_tree(shadow_host(sheeted));
    assert!(!tree_has_box(&tree, "light-child"));
    assert!(
        box_by_id(&tree, "shadow-host")
            .unresolved
            .iter()
            .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
    );
}

#[test]
fn a_shadow_tree_of_text_is_laid_out_in_the_font_of_its_host() {
    let laid_out = |font: f64, slots: bool| {
        let span = element(
            "shadow-span",
            "span",
            vec![text("shadow-text", "2 hours ago")],
        );
        let slot = sm::ShadowSlot {
            slot: "shadow-span".to_owned(),
            name: String::new(),
            assigned: Vec::new(),
        };
        let mut root = shadow_host(shadow_root(
            sm::ShadowRootProjection::Represented,
            Some(vec![sm::Node::Element(span)]),
            Some(if slots { vec![slot] } else { Vec::new() }),
            Some(Vec::new()),
        ));
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(font)));
        layout_test_tree(root)
    };
    let height = |tree: &BoxTree| box_by_id(tree, "shadow-host").height;
    let small = laid_out(10.0, false);
    assert!(!tree_has_box(&small, "light-child"));
    assert!(
        !box_by_id(&small, "shadow-host")
            .unresolved
            .iter()
            .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
    );
    assert!(height(&small) > 0.0);
    assert_eq!(height(&laid_out(20.0, false)), height(&small) * 2.0);
    // One slot is enough to leave the whole tree out.
    assert_eq!(height(&laid_out(10.0, true)), 0.0);
}
