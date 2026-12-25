//! Each opt-in has an omission control with the ordinary web flex semantics.
use super::*;
use sm::StyleProperty as P;

fn line(direction: &str, rules: &[(P, &str)], children: Vec<Vec<sm::StyleDeclaration>>) -> BoxTree {
    let items = children
        .into_iter()
        .enumerate()
        .map(|(i, style)| {
            let mut child = element(&format!("item{i}"), "div", vec![]);
            child.style = style;
            sm::Node::Element(child)
        })
        .collect();
    let mut parent = element("flex", "div", items);
    parent.style = vec![
        declaration(P::Display, keyword("flex")),
        declaration(P::Direction, keyword(direction)),
        declaration(P::AlignItems, keyword("stretch")),
        declaration(P::Position, keyword("relative")),
        declaration(P::Width, px(180.0)),
        declaration(P::Height, px(120.0)),
        declaration(P::PaddingTop, px(20.0)),
        declaration(P::PaddingStart, px(20.0)),
        declaration(P::BoxSizing, keyword("border-box")),
    ];
    parent
        .style
        .extend(rules.iter().map(|&(p, v)| declaration(p, keyword(v))));
    layout_test_tree(element("root", "div", vec![sm::Node::Element(parent)]))
}

#[test]
fn a_stretched_ratio_can_follow_the_main_size() {
    let item = vec![
        declaration(P::Width, px(24.0)),
        declaration(P::AspectRatio, sm::StyleValue::Number { value: 1.5 }),
    ];
    let css = line("row", &[], vec![item.clone()]);
    let policy = [(P::FlexRatioPriority, "main-size")];
    let flex = line("row", &policy, vec![item.clone()]);
    assert_eq!(box_by_id(&css, "item0").height, 100.0);
    assert_eq!(box_by_id(&flex, "item0").height, 16.0);
    let mut fixed = item;
    fixed.push(declaration(P::AlignSelf, keyword("center")));
    let centered = line("row", &policy, vec![fixed]);
    assert_eq!(box_by_id(&centered, "item0").y, 62.0);
}

#[test]
fn absolute_sizing_changes_only_the_percentage_basis() {
    let percent = length(50.0, sm::LengthUnit::Percent);
    let mut item = vec![
        declaration(P::Position, keyword("absolute")),
        declaration(P::Width, percent.clone()),
        declaration(P::Height, percent),
        declaration(P::Left, px(8.0)),
        declaration(P::Bottom, px(10.0)),
    ];
    let css = line("row-reverse", &[], vec![item.clone()]);
    let rect = |tree: &BoxTree| {
        let b = box_by_id(tree, "item0");
        (b.x, b.y, b.width, b.height)
    };
    assert_eq!(rect(&css), (8.0, 50.0, 90.0, 60.0));
    item.push(declaration(P::AbsoluteSizeBasis, keyword("content-box")));
    let content = line(
        "row-reverse",
        &[(P::RelativeOffsetAxis, "flex-flow")],
        vec![item],
    );
    assert_eq!(rect(&content), (8.0, 60.0, 80.0, 50.0));
}

#[test]
fn a_minimum_can_reserve_space_before_growth() {
    let grow = vec![
        declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
        declaration(P::FlexBasis, px(0.0)),
    ];
    let mut constrained = grow.clone();
    constrained.push(declaration(P::MinHeight, px(20.0)));
    let items = vec![grow, constrained];
    let css = line("column", &[], items.clone());
    let flex = line("column", &[(P::FlexBasisClamping, "before-sharing")], items);
    assert_eq!(box_by_id(&css, "item0").height, 50.0);
    assert_eq!(box_by_id(&flex, "item0").height, 40.0);
    assert_eq!(box_by_id(&flex, "item1").height, 60.0);
}

#[test]
fn reversing_the_flow_can_reverse_only_the_main_offset() {
    let item = vec![
        declaration(P::Width, px(32.0)),
        declaration(P::Height, px(20.0)),
        declaration(P::Position, keyword("relative")),
        declaration(P::Left, px(7.0)),
        declaration(P::Bottom, px(2.0)),
    ];
    for (axis, dx, dy) in [
        ("row", 0.0, 0.0),
        ("row-reverse", -14.0, 0.0),
        ("column-reverse", 0.0, 4.0),
    ] {
        let css = line(axis, &[], vec![item.clone()]);
        let flex = line(
            axis,
            &[(P::RelativeOffsetAxis, "flex-flow")],
            vec![item.clone()],
        );
        let a = box_by_id(&css, "item0");
        let b = box_by_id(&flex, "item0");
        assert_eq!((b.x - a.x, b.y - a.y), (dx, dy), "{axis}");
    }
}
