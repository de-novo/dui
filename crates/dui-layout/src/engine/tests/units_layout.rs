//! Lengths in relative units outside the box geometry, as Chrome 158 computes them.
use super::*;
use crate::engine::{layout_model_with_units, units::LengthUnitsById};
use sm::LengthUnit as U;
use sm::StyleProperty as P;

fn styled(id: &str, style: Vec<(P, sm::StyleValue)>, children: Vec<sm::Node>) -> sm::Node {
    let mut out = element(id, "div", children);
    out.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    sm::Node::Element(out)
}

fn laid_out(root: sm::Node) -> (BoxTree, LengthUnitsById) {
    let sm::Node::Element(root) = root else {
        panic!("the root is an element");
    };
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(20.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    crate::turns::finish(layout_model_with_units(
        &test_model(root),
        &input,
        &mut DeterministicTextMeasurer::default(),
    ))
    .expect("layout")
}

/// `html { font: 20px/24px } #c { container-type: inline-size; width: 200px }
/// #k { font-size: 6cqw; line-height: 2lh; letter-spacing: .5cqi }` with a span of 1.5em, an
/// inline-block of .5em and 10cqw under `zoom: 2`, and a container of 100px with 20cqw text.
fn nested_containers() -> (BoxTree, LengthUnitsById) {
    let container = |width| {
        vec![
            (P::ContainerType, keyword("inline-size")),
            (P::Width, px(width)),
        ]
    };
    let mut span = element("s", "span", vec![text("s/text", "x")]);
    span.style
        .push(declaration(P::FontSize, length(1.5, U::Em)));
    let atomic = styled(
        "ib",
        vec![
            (P::Display, keyword("inline-block")),
            (P::FontSize, length(0.5, U::Em)),
            (P::Width, length(10.0, U::Cqw)),
        ],
        vec![text("ib/text", "y")],
    );
    let zoomed = styled(
        "z",
        vec![(P::Zoom, sm::StyleValue::Number { value: 2.0 })],
        vec![atomic],
    );
    let inner = styled(
        "n",
        vec![(P::FontSize, length(20.0, U::Cqw))],
        vec![text("n/text", "n")],
    );
    let kid = styled(
        "k",
        vec![
            (P::FontSize, length(6.0, U::Cqw)),
            (P::LineHeight, length(2.0, U::Lh)),
            (P::LetterSpacing, length(0.5, U::Cqi)),
        ],
        vec![
            text("k/text", "Ag"),
            sm::Node::Element(span),
            zoomed,
            styled("inner", container(100.0), vec![inner]),
        ],
    );
    laid_out(styled(
        "root",
        vec![(P::FontSize, px(20.0)), (P::LineHeight, px(24.0))],
        vec![styled("c", container(200.0), vec![kid])],
    ))
}

#[test]
fn units_of_every_element_follow_its_font_and_its_query_container() {
    let (_, units) = nested_containers();
    let at = |id: &str, value, unit| units[id].px(&sm::Length { value, unit });
    assert_eq!(at("k", 1.0, U::Cqw), Some(2.0));
    assert_eq!(at("k", 1.0, U::Em), Some(12.0));
    assert_eq!(at("k", 1.0, U::Lh), Some(48.0));
    assert_eq!(at("s", 1.0, U::Em), Some(18.0));
    assert_eq!(at("s", 1.0, U::Rlh), Some(24.0));
    // Computed lengths are before zoom.
    assert_eq!(at("ib", 2.0, U::Em), Some(12.0));
    assert_eq!(units["ib"].zoom(), 2.0);
    assert_eq!(at("n", 10.0, U::Cqw), Some(10.0));
    // The container itself and the block axis count from the viewport.
    assert_eq!(at("c", 10.0, U::Cqw), Some(50.0));
    assert_eq!(at("n", 10.0, U::Cqh), Some(50.0));
    assert_eq!(at("n", 10.0, U::Percent), None);
    assert_eq!(
        units["n"].value_px(&length(10.0, U::Percent), Some(80.0)),
        Some(8.0)
    );
}

#[test]
fn text_and_boxes_use_the_units_of_a_laid_out_query_container() {
    let (tree, _) = nested_containers();
    let lines = &box_by_id(&tree, "k").children[0].text_lines;
    let style = |id: &str| {
        let line = lines
            .iter()
            .find(|line| line.node_id.as_deref() == Some(id));
        &line.expect("a line").style
    };
    assert_eq!(style("k/text").font.size, 12.0);
    assert_eq!(style("k/text").font.letter_spacing, 1.0);
    assert_eq!(style("k/text").line_height, Some(48.0));
    // An inline box takes `em` from its parent, not from the root.
    assert_eq!(style("s/text").font.size, 18.0);
    let atomic = box_by_id(&tree, "ib");
    assert_eq!(atomic.width, 40.0);
    assert_eq!(atomic.text_lines[0].style.font.size, 12.0);
    assert_eq!(box_by_id(&tree, "n").text_lines[0].style.font.size, 20.0);
}

#[test]
fn boxes_follow_one_rounded_line_without_rounding_the_inherited_height() {
    for mode in ["line", "line-from-bottom"] {
        let square = |id, mut style: Vec<_>| {
            style.extend([
                (P::Width, length(1.0, U::Lh)),
                (P::Height, length(1.0, U::Lh)),
            ]);
            styled(id, style, vec![])
        };
        let (tree, units) = laid_out(styled(
            "root",
            vec![
                (P::FontMetricsRounding, keyword(mode)),
                (P::PixelSnapping, keyword("none")),
                (P::LineHeight, length(20.02, U::Sp)),
            ],
            vec![
                styled("inner", vec![], vec![square("slot", vec![])]),
                square("reset", vec![(P::FontMetricsRounding, keyword("auto"))]),
                styled("label", vec![], vec![text("word", "Ab")]),
            ],
        ));
        let slot = box_by_id(&tree, "slot");
        assert_eq!((slot.width, slot.height), (20.0, 20.0));
        let unit = |id: &str, unit| units[id].px(&sm::Length { value: 1.0, unit });
        assert_eq!(unit("slot", U::Lh), Some(20.0));
        assert_eq!(unit("slot", U::Rlh), Some(20.02));
        assert_eq!(unit("reset", U::Lh), Some(20.02));
        let label = box_by_id(&tree, "label");
        assert_eq!(label.text_lines[0].style.line_height, Some(20.02));
        assert_eq!(label.height, 20.0);
    }
}

#[test]
fn lh_rounds_the_local_unit_only_after_resolving_the_height() {
    let (tree, units) = laid_out(styled(
        "root",
        vec![
            (P::LineHeight, px(20.25)),
            (P::FontMetricsRounding, keyword("line")),
        ],
        vec![styled(
            "child",
            vec![
                (P::LineHeight, length(2.0, U::Lh)),
                (P::Width, length(1.5, U::Lh)),
                (P::PixelSnapping, keyword("none")),
            ],
            vec![text("x", "x")],
        )],
    ));
    let child = box_by_id(&tree, "child");
    assert_eq!(child.text_lines[0].style.line_height, Some(40.5));
    assert_eq!(child.width, 61.5);
    assert_eq!(
        units["child"].px(&sm::Length {
            value: 1.0,
            unit: U::Rlh
        }),
        Some(20.25)
    );
}

#[test]
fn fractional_css_line_units_keep_their_computed_sizes() {
    let (tree, _) = laid_out(styled(
        "root",
        vec![(P::LineHeight, px(21.25))],
        vec![styled(
            "child",
            vec![
                (P::LineHeight, px(15.75)),
                (P::Width, length(2.0, U::Lh)),
                (P::Height, length(2.0, U::Rlh)),
                (P::PixelSnapping, keyword("none")),
            ],
            vec![],
        )],
    ));
    let child = box_by_id(&tree, "child");
    assert_eq!((child.width, child.height), (31.5, 42.5));
}

#[test]
fn a_line_factor_follows_the_local_font_and_normal_keeps_its_metrics() {
    let (_, units) = laid_out(styled(
        "root",
        vec![
            (P::FontSize, px(14.0)),
            (P::LineHeight, sm::StyleValue::Number { value: 1.43 }),
            (P::FontMetricsRounding, keyword("line")),
        ],
        vec![
            styled("larger", vec![(P::FontSize, px(18.0))], vec![]),
            styled("normal", vec![(P::LineHeight, keyword("normal"))], vec![]),
        ],
    ));
    let lh = |id: &str| {
        units[id].px(&sm::Length {
            value: 1.0,
            unit: U::Lh,
        })
    };
    assert_eq!(lh("root"), Some(20.0));
    assert_eq!(lh("larger"), Some(26.0));
    assert_eq!(lh("normal"), Some(14.0 * 1.2));
}

#[test]
fn resolved_insets_belong_to_the_live_layout_only() {
    let expr = math_sum(vec![
        math_dimension(25.0, U::Percent),
        math_dimension(4.0, U::Px),
    ]);
    let child = |id, x, y| {
        styled(
            id,
            vec![
                (P::Position, keyword("absolute")),
                (P::Width, px(20.0)),
                (P::Height, px(10.0)),
                (x, math_expression(expr.clone())),
                (y, math_expression(expr.clone())),
            ],
            vec![],
        )
    };
    let root = styled(
        "outer",
        vec![
            (P::Position, keyword("relative")),
            (P::Width, px(320.0)),
            (P::Height, px(160.0)),
        ],
        vec![
            child("near", P::Left, P::Top),
            child("far", P::Right, P::Bottom),
        ],
    );
    let sm::Node::Element(root) = root else {
        panic!("element")
    };
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(20.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let (tree, facts) = layout_model_with_facts(
        &test_model(root),
        &input,
        &mut DeterministicTextMeasurer::default(),
    )
    .expect("layout");
    assert!(facts["outer"].resolved_insets.is_none());
    for (id, x, y, point) in [
        ("near", P::Left, P::Top, (84.0, 44.0)),
        ("far", P::Right, P::Bottom, (216.0, 106.0)),
    ] {
        let node = box_by_id(&tree, id);
        assert_eq!((node.x, node.y), point);
        let solved = facts[id].resolved_insets.as_deref().expect("solved insets");
        assert_eq!(
            solved,
            &BTreeMap::from([(x, expr.clone()), (y, expr.clone())])
        );
    }
    let bytes = serde_json::to_string(&facts).expect("save");
    assert!(!bytes.contains("resolvedInsets"));
    let restored: LayoutFacts = serde_json::from_str(&bytes).expect("read");
    assert!(restored.values().all(|f| f.resolved_insets.is_none()));
}
