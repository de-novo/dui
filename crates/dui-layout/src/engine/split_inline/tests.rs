use super::{ComputedStyle, DRAWN, LayoutEnvironment, P, may_draw, sm, split};
use crate::engine::tests::{declaration, element, keyword, px};

fn unproven() -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: "unknown".into(),
        reason: "missing sheet".into(),
        refinement: None,
    }
}

fn wrapping(tag: &str) -> sm::Element {
    let block = sm::Node::Element(element("block", "div", vec![]));
    element("wrapper", tag, vec![block])
}

fn split_child(child: sm::Node) -> Option<sm::Node> {
    let root = sm::Node::Element(element("root", "div", vec![child]));
    let env = LayoutEnvironment {
        width: 390.0,
        height: 844.0,
        viewport_gutter: 0.0,
        root_font_size: 16.0,
        font_scale: 1.0,
        zoom: 1.0,
        dark: false,
        font: Default::default(),
    };
    split(&root, &ComputedStyle::default(), env)
}

#[test]
fn missing_edges_do_not_require_a_copy_of_the_page() {
    let mut wrapper = wrapping("span");
    for property in DRAWN {
        assert!(!crate::style::inherited(property), "{property:?}");
        wrapper.style.push(declaration(property, unproven()));
    }
    let child = sm::Node::Element(wrapper);
    assert!(!may_draw(&child));
    assert!(split_child(child).is_none());
}

#[test]
fn an_unresolved_edge_does_not_hide_an_earlier_value_or_an_inherited_display() {
    let mut wrapper = wrapping("div");
    wrapper.style.extend([
        declaration(P::Display, keyword("inherit")),
        declaration(P::PaddingStart, px(4.0)),
        declaration(P::PaddingStart, unproven()),
    ]);
    let mut outer = element("outer", "span", vec![sm::Node::Element(wrapper)]);
    outer.style.push(declaration(P::Background, unproven()));
    let child = sm::Node::Element(outer);
    assert!(may_draw(&child));
    assert!(split_child(child).is_some());
}

#[test]
fn tokens_in_fragments_and_explicit_border_inheritance_are_candidates() {
    let mut wrapper = wrapping("span");
    wrapper.style.push(declaration(
        P::PaddingEnd,
        sm::StyleValue::Token {
            token: "inset".into(),
            resolved: Some(Box::new(px(4.0))),
        },
    ));
    let fragment = sm::Node::Fragment(sm::Fragment {
        id: "fragment".into(),
        location: wrapper.location.clone(),
        provides: None,
        children: vec![sm::Node::Element(wrapper)],
    });
    assert!(may_draw(&fragment));
    assert!(split_child(fragment).is_some());

    let mut wrapper = wrapping("span");
    wrapper
        .style
        .push(declaration(P::BorderWidth, keyword("inherit")));
    assert!(may_draw(&sm::Node::Element(wrapper)));
}
