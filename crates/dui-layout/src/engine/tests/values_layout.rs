//! Values that take their meaning from the parent, the line style or the page around a box,
//! as Chrome 158 lays them out.
use super::*;
use sm::StyleProperty as P;

type Style = Vec<(P, sm::StyleValue)>;

fn tagged(id: &str, tag: &str, style: Style, children: Vec<sm::Node>) -> sm::Node {
    let mut out = element(id, tag, children);
    out.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    sm::Node::Element(out)
}

fn div(id: &str, style: Style, children: Vec<sm::Node>) -> sm::Node {
    tagged(id, "div", style, children)
}

fn laid_out(root: sm::Node) -> BoxTree {
    let sm::Node::Element(root) = root else {
        panic!("the root is an element");
    };
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 390.0,
        height: 844.0,
        root_font_size: Some(20.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    layout_model(
        &test_model(root),
        &input,
        &mut DeterministicTextMeasurer::default(),
    )
    .expect("layout")
}

/// The box of `<div style="width:80px;height:50px;{style}">` in a parent with `parent`.
fn bordered(parent: Style, style: Style) -> BoxNode {
    let mut own = vec![(P::Width, px(80.0)), (P::Height, px(50.0))];
    own.extend(style);
    let tree = laid_out(div("root", parent, vec![div("t", own, Vec::new())]));
    box_by_id(&tree, "t").clone()
}

fn solid(width: f64) -> Style {
    vec![
        (P::BorderWidth, px(width)),
        (P::BorderStyle, keyword("solid")),
    ]
}

#[test]
fn an_inherited_border_width_is_the_computed_width_of_the_parent() {
    let top = |parent: Style| {
        let mut style = solid(2.0);
        style.push((P::BorderTopWidth, keyword("inherit")));
        bordered(parent, style).border.top
    };
    // The computed width stays when the parent has no line, and `medium` is 3px.
    assert_eq!(top(vec![(P::BorderTopWidth, px(4.0))]), 4.0);
    assert_eq!(top(Vec::new()), 3.0);
    assert_eq!(top(vec![(P::BorderTopStyle, keyword("dashed"))]), 3.0);
}

#[test]
fn a_border_needs_a_line_style_and_a_length() {
    let medium = bordered(Vec::new(), vec![(P::BorderStyle, keyword("solid"))]);
    assert_eq!((medium.width, medium.height), (86.0, 56.0));
    let no_line = bordered(Vec::new(), vec![(P::BorderWidth, px(9.0))]);
    assert_eq!((no_line.width, no_line.height), (80.0, 50.0));
    // A percentage is not a border width, so the declaration before it stays.
    let mut percent = solid(2.0);
    percent.push((P::BorderTopWidth, length(30.0, sm::LengthUnit::Percent)));
    assert_eq!(bordered(Vec::new(), percent).border.top, 2.0);
}

#[test]
fn inherited_lengths_keep_the_px_of_the_element_that_declares_them() {
    let tree = laid_out(div(
        "root",
        vec![
            (P::FontSize, px(32.0)),
            (P::TextIndent, length(2.0, sm::LengthUnit::Em)),
            (P::WordSpacing, length(0.5, sm::LengthUnit::Em)),
        ],
        vec![div(
            "t",
            vec![(P::FontSize, px(10.0))],
            vec![text("t/text", "ab c")],
        )],
    ));
    let line = &box_by_id(&tree, "t").text_lines[0];
    assert_eq!(line.x, 64.0);
    assert_eq!(line.style.font.word_spacing, 16.0);
}

#[test]
fn the_page_places_the_root_of_a_component() {
    let x = |property, value: &str| {
        let style = vec![
            (property, keyword(value)),
            (P::Width, px(160.0)),
            (P::Height, px(40.0)),
        ];
        laid_out(div("root", style, Vec::new())).root.x
    };
    assert_eq!(x(P::WritingDirection, "rtl"), 0.0);
    assert_eq!(x(P::Float, "right"), 230.0);
    assert_eq!(x(P::Float, "left"), 0.0);
}

/// A button of 80px with a 2px border and `style` around `child`.
fn button(style: Style, child: sm::Node) -> BoxTree {
    let mut own = solid(2.0);
    own.extend([(P::Width, px(80.0)), (P::LineHeight, px(24.0))]);
    own.extend(style);
    laid_out(div(
        "root",
        Vec::new(),
        vec![tagged("t", "button", own, vec![child])],
    ))
}

#[test]
fn a_button_centers_its_contents() {
    let line = |style: Style| {
        let tree = button(style, text("t/text", "x"));
        let line = &box_by_id(&tree, "t").text_lines[0];
        line.baseline
    };
    let top = line(vec![(P::Height, px(24.0))]);
    assert_eq!(line(vec![(P::Height, px(50.0))]) - top, 13.0);
    // Contents taller than the button start at its top.
    assert_eq!(line(vec![(P::Height, px(20.0))]), top);
    assert_eq!(
        line(vec![(P::MinHeight, px(50.0)), (P::PaddingTop, px(10.0))]) - top,
        23.0
    );
    // A flex container places its own items.
    assert_eq!(
        line(vec![(P::Height, px(50.0)), (P::Display, keyword("flex"))]),
        top
    );
}

#[test]
fn a_button_centers_block_contents_with_their_margins() {
    let child = |style: Style| {
        let tree = button(
            vec![(P::Height, px(50.0)), (P::Position, keyword("relative"))],
            div("c", style, Vec::new()),
        );
        let (outer, inner) = (box_by_id(&tree, "t"), box_by_id(&tree, "c"));
        inner.y - outer.y
    };
    assert_eq!(
        child(vec![(P::Height, px(24.0)), (P::MarginTop, px(4.0))]),
        17.0
    );
    // An absolutely positioned child stays where its offsets put it.
    assert_eq!(
        child(vec![
            (P::Height, px(24.0)),
            (P::Position, keyword("absolute")),
            (P::Top, px(0.0)),
        ]),
        2.0
    );
}

#[test]
fn a_tab_stop_can_be_a_clamped_length() {
    let side = |value| sm::Length {
        value,
        unit: sm::LengthUnit::Px,
    };
    let tree = laid_out(div(
        "root",
        vec![
            (P::WhiteSpace, keyword("pre")),
            (
                P::TabSize,
                sm::StyleValue::Clamp {
                    min: side(12.0),
                    preferred: side(40.0),
                    max: side(24.0),
                },
            ),
        ],
        vec![
            text("a", "A\t"),
            tagged("b", "span", Vec::new(), vec![text("b/text", "B")]),
        ],
    ));
    let line = tree
        .root
        .text_lines
        .iter()
        .find(|line| line.text.contains('B'));
    assert_eq!(line.expect("the text after the tab").x, 24.0);
}

/// `margin: 5px 0; {style}` around a block with `margin: 12px 0 9px` that holds one of 20px
/// with `margin-top: -4px` and one of 20px with `margin-bottom: 16px`.
fn joined(tag: &str, style: Style) -> [f64; 4] {
    let leaf = |id: &str, side, margin| {
        div(
            id,
            vec![(P::Height, px(20.0)), (side, px(margin))],
            Vec::new(),
        )
    };
    let block = div(
        "block",
        vec![(P::MarginTop, px(12.0)), (P::MarginBottom, px(9.0))],
        vec![
            leaf("first", P::MarginTop, -4.0),
            leaf("last", P::MarginBottom, 16.0),
        ],
    );
    let mut own = vec![(P::MarginTop, px(5.0)), (P::MarginBottom, px(5.0))];
    own.extend(style);
    let tree = laid_out(tagged("root", tag, own, vec![block]));
    let block = box_by_id(&tree, "block");
    [tree.root.y, tree.root.height, block.y, block.height]
}

#[test]
fn margins_of_the_first_and_last_block_join_those_of_the_root() {
    assert_eq!(joined("div", Vec::new()), [8.0, 40.0, 8.0, 40.0]);
    // An edge between the margins keeps them apart.
    let edges = vec![(P::PaddingTop, px(1.0)), (P::PaddingBottom, px(1.0))];
    assert_eq!(joined("div", edges), [5.0, 66.0, 14.0, 40.0]);
    // A height ends the root before the last margin.
    let height = vec![(P::Height, px(70.0))];
    assert_eq!(joined("div", height), [8.0, 70.0, 8.0, 40.0]);
    // Nothing is around the root element of a document.
    assert_eq!(joined("html", Vec::new())[2], 13.0);
}

/// `<span style="border: 2px solid; padding: 0 6px 0 4px; margin: 0 3px 0 5px">`
fn edged(id: &str, extra: Style, children: Vec<sm::Node>) -> sm::Node {
    let mut style = solid(2.0);
    style.extend([
        (P::PaddingStart, px(4.0)),
        (P::PaddingEnd, px(6.0)),
        (P::MarginStart, px(5.0)),
        (P::MarginEnd, px(3.0)),
    ]);
    style.extend(extra);
    tagged(id, "span", style, children)
}

/// A line of 24px, a block of 40px by 20px and another line in a page of 390px.
fn around_block(content: impl FnOnce(sm::Node) -> sm::Node) -> BoxTree {
    let block = div(
        "b",
        vec![(P::Width, px(40.0)), (P::Height, px(20.0))],
        Vec::new(),
    );
    laid_out(div(
        "root",
        vec![(P::FontSize, px(20.0)), (P::LineHeight, px(24.0))],
        vec![content(block)],
    ))
}

#[test]
fn a_block_breaks_the_inline_box_around_it() {
    // Without text the two parts only have their own edges, but each still makes a line.
    let tree = around_block(|block| edged("w", Vec::new(), vec![block]));
    assert_eq!(tree.root.height, 68.0);
    assert_eq!(box_by_id(&tree, "b").y, 24.0);
    let broken = box_by_id(&tree, "w");
    assert_eq!((broken.x, broken.width), (0.0, 390.0));
    let parts: Vec<_> = broken
        .inline_fragments
        .iter()
        .map(|part| (part.line, broken.x + part.x, part.width))
        .collect();
    assert_eq!(parts, [(0, 5.0, 6.0), (1, 0.0, 8.0)]);
    let step = broken.inline_fragments[1].y - broken.inline_fragments[0].y;
    assert_eq!(step, 44.0);
    assert_eq!(
        (
            broken.border.left,
            broken.border.right,
            broken.padding.right
        ),
        (2.0, 2.0, 6.0)
    );
    assert_eq!(broken.unresolved, Vec::<String>::new());
}

#[test]
fn a_block_breaks_every_inline_box_around_it() {
    let tree = around_block(|block| {
        let inner = edged("i", Vec::new(), vec![text("i/1", "i"), block]);
        edged(
            "w",
            vec![(P::Opacity, sm::StyleValue::Number { value: 0.5 })],
            vec![text("w/1", "o"), inner, text("w/2", "p")],
        )
    });
    assert_eq!(tree.root.height, 68.0);
    let (outer, inner) = (box_by_id(&tree, "w"), box_by_id(&tree, "i"));
    assert_eq!((outer.width, inner.width), (390.0, 390.0));
    assert_eq!(outer.inline_fragments.len(), 2);
    // The last part of the inner box is its end edge, at the start of the second line.
    let last = inner.inline_fragments[1];
    assert_eq!((inner.x + last.x, last.width), (0.0, 8.0));
    // The block is not in the group of the box, which is said.
    assert_eq!(
        outer.unresolved,
        ["opacity: the blocks in this inline box are laid out outside it"]
    );
}
