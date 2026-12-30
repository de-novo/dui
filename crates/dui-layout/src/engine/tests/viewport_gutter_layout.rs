//! `scrollbarGutter` of the root element, which reserves its gutter in the viewport.
//!
//! The places are those of Chrome 159.0.8154.112 on Linux with classic scrollbars of 15 and
//! 10 px (2026-12-30, #2252), and follow CSS Overflow 3 §3.3 for the boxes and CSS Values 4
//! §6.1.2.1 for the viewport units. That media conditions keep the whole width is from the
//! latter alone.

use super::*;
use sm::StyleProperty as P;

const SIZES: [(f64, f64); 2] = [(390.0, 844.0), (1440.0, 920.0)];
const CLASSIC: sm::ScrollbarEnvironment = sm::ScrollbarEnvironment {
    kind: sm::ScrollbarType::Classic,
    auto_thickness: Some(15.0),
    thin_thickness: Some(10.0),
};
/// Knows the character widths of a text field, as the measurer of the viewer does.
struct WithFields;

impl TextMeasurer for WithFields {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        BrowserRoundedMetricsMeasurer.measure(text, style, width)
    }

    fn field_character_widths(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some((style.font.size * 0.5, style.font.size))
    }
}

type Style = Vec<(P, sm::StyleValue)>;

fn block(id: &str, style: Style, children: Vec<sm::Node>) -> sm::Node {
    sm::Node::Element(styled(id, "div", style, children))
}

/// A page with boxes that fill, halve and ignore the containing block, and one that scrolls.
fn page(viewport: f64, html: Style, body: Style) -> sm::Element {
    let height = || (P::Height, px(2.0));
    let out_of_flow = |position: &str| {
        vec![
            (P::Position, keyword(position)),
            (P::Left, px(0.0)),
            (P::Right, px(0.0)),
            height(),
        ]
    };
    let mut field = styled(
        "field",
        "input",
        vec![
            (P::Display, keyword("inline-block")),
            (P::BoxSizing, keyword("border-box")),
            (P::Width, length(100.0, sm::LengthUnit::Percent)),
            (P::Height, px(32.0)),
        ],
        Vec::new(),
    );
    string_prop(&mut field, "type", "text");
    let column = vec![
        (P::Width, length(100.0, sm::LengthUnit::Percent)),
        (P::MaxWidth, px(384.0)),
        (P::BoxSizing, keyword("border-box")),
        (P::PaddingStart, px(25.0)),
        (P::PaddingEnd, px(25.0)),
        (P::MarginStart, keyword("auto")),
        (P::MarginEnd, keyword("auto")),
    ];
    let scroller = vec![
        (P::Width, px(100.0)),
        (P::Height, px(20.0)),
        (P::OverflowX, keyword("hidden")),
        (P::OverflowY, keyword("hidden")),
        (P::ScrollbarGutter, keyword("stable")),
    ];
    let half = vec![(P::Width, length(50.0, sm::LengthUnit::Percent)), height()];
    let vw = vec![(P::Width, length(50.0, sm::LengthUnit::Vw)), height()];
    let mut media = styled("media", "div", vec![(P::Height, px(1.0))], Vec::new());
    let mut wide = declaration(P::Height, px(3.0));
    wide.when = Some(sm::Condition {
        min_width: Some(sm::Length {
            value: viewport,
            unit: sm::LengthUnit::Px,
        }),
        ..Default::default()
    });
    media.style.push(wide);
    let children = vec![
        block("vw", vw, Vec::new()),
        block("half", half, Vec::new()),
        sm::Node::Element(media),
        block("fixed", out_of_flow("fixed"), Vec::new()),
        block("absolute", out_of_flow("absolute"), Vec::new()),
        block("column", column, vec![sm::Node::Element(field)]),
        block(
            "scroller",
            scroller,
            vec![block("inner", vec![height()], Vec::new())],
        ),
    ];
    let body = styled("body", "body", body, children);
    styled("html", "html", html, vec![sm::Node::Element(body)])
}

fn lay_out(
    root: sm::Element,
    environment: Option<sm::ScrollbarEnvironment>,
    (width, height): (f64, f64),
) -> (BoxTree, LayoutFacts) {
    let mut model = test_model(root);
    model.environment = Some(sm::ExpansionEnvironment {
        scrollbar: environment,
        ..Default::default()
    });
    let input = LayoutInput {
        component: "component".to_owned(),
        width,
        height,
        root_font_size: Some(16.0),
        font_scale: None,
        color_scheme: None,
        zoom: None,
    };
    layout_model_with_facts(&model, &input, &mut WithFields).expect("a page")
}

fn gutter(value: &str) -> Style {
    vec![(P::ScrollbarGutter, keyword(value))]
}

fn with(mut style: Style, property: P, value: &str) -> Style {
    style.push((property, keyword(value)));
    style
}

/// The page is `left` from the edge of the viewport and leaves `left + right` of it.
fn assert_page(tree: &BoxTree, viewport: f64, left: f64, right: f64) {
    let content = viewport - left - right;
    let near = |id: &str, x: f64, width: f64| {
        let node = box_by_id(tree, id);
        assert!(
            (node.x - x).abs() < 0.01 && (node.width - width).abs() < 0.01,
            "{id} at {viewport}: x {} width {}, not {x} {width}",
            node.x,
            node.width
        );
    };
    assert_eq!(tree.viewport.width, viewport);
    near("html", left, content);
    near("body", left, content);
    near("half", left, content / 2.0);
    near("fixed", left, content);
    near("absolute", left, content);
    let column = content.min(384.0);
    near("column", left + (content - column) / 2.0, column);
    near(
        "field",
        left + (content - column) / 2.0 + 25.0,
        column - 50.0,
    );
    near("vw", left, content / 2.0);
    // A media condition of the whole viewport holds.
    assert_eq!(box_by_id(tree, "media").height, 3.0);
}

#[test]
fn a_stable_gutter_of_the_root_makes_the_page_narrower() {
    for size in SIZES {
        for (html, left, right) in [
            (gutter("stable"), 0.0, 15.0),
            (with(gutter("stable"), P::ScrollbarWidth, "thin"), 0.0, 10.0),
            (gutter("stable both-edges"), 15.0, 15.0),
            (
                with(gutter("stable both-edges"), P::ScrollbarWidth, "thin"),
                10.0,
                10.0,
            ),
            (gutter("auto"), 0.0, 0.0),
            (Vec::new(), 0.0, 0.0),
            (with(gutter("stable"), P::ScrollbarWidth, "none"), 0.0, 0.0),
        ] {
            let (tree, facts) = lay_out(page(size.0, html, Vec::new()), Some(CLASSIC), size);
            assert_page(&tree, size.0, left, right);
            assert!(box_by_id(&tree, "html").unresolved.is_empty());
            assert!(facts["html"].scrollbar_inline_unknowns.is_empty());
        }
    }
}

#[test]
fn an_overlay_scrollbar_takes_no_gutter() {
    let overlay = sm::ScrollbarEnvironment {
        kind: sm::ScrollbarType::Overlay,
        auto_thickness: None,
        thin_thickness: None,
    };
    for value in ["stable", "stable both-edges"] {
        let (tree, _) = lay_out(
            page(390.0, gutter(value), Vec::new()),
            Some(overlay),
            SIZES[0],
        );
        assert_page(&tree, 390.0, 0.0, 0.0);
        assert!(box_by_id(&tree, "html").unresolved.is_empty());
    }
}

/// Nothing is reserved where the thickness is not known, and the root says so.
#[test]
fn an_unknown_scrollbar_leaves_the_width_of_the_root_unproven() {
    let no_thickness = sm::ScrollbarEnvironment {
        auto_thickness: None,
        ..CLASSIC
    };
    for (environment, reason) in [
        (
            None,
            "scrollbarWidth: scrollbar type is not proven by the environment",
        ),
        (
            Some(no_thickness),
            "scrollbarWidth: classic auto scrollbar thickness is not proven by the environment",
        ),
    ] {
        let (tree, facts) = lay_out(
            page(390.0, gutter("stable"), Vec::new()),
            environment,
            SIZES[0],
        );
        assert_page(&tree, 390.0, 0.0, 0.0);
        assert_eq!(box_by_id(&tree, "html").unresolved, [reason]);
        assert_eq!(facts["html"].scrollbar_inline_unknowns, [reason]);
        // A root that asks for no gutter depends on none.
        let (tree, _) = lay_out(page(390.0, Vec::new(), Vec::new()), environment, SIZES[0]);
        assert!(box_by_id(&tree, "html").unresolved.is_empty());
    }
}

/// The scrollbar of the viewport has its space once, whichever element asks for the overflow.
#[test]
fn a_scrolling_page_has_one_gutter() {
    let scroll = |mut style: Style, value: &str| {
        style.push((P::OverflowY, keyword(value)));
        style
    };
    for value in ["scroll", "hidden", "auto"] {
        let on_root = page(390.0, scroll(gutter("stable"), value), Vec::new());
        let on_body = page(390.0, gutter("stable"), scroll(Vec::new(), value));
        for root in [on_root, on_body] {
            let (tree, facts) = lay_out(root, Some(CLASSIC), SIZES[0]);
            assert_page(&tree, 390.0, 0.0, 15.0);
            for id in ["html", "body"] {
                assert_eq!(box_by_id(&tree, id).scrollbar.right, 0.0, "{value} {id}");
                assert!(facts[id].scrollbar_inline_unknowns.is_empty(), "{value}");
            }
        }
    }
}

/// `visible` is `auto` on the viewport (CSS Overflow 3 §3.3), so a page that hides its overflow on
/// one axis has the other one as a page without any rule does.
#[test]
fn an_axis_that_is_auto_on_the_viewport_leaves_the_page_proven() {
    let axes = |x: &str, y: &str| vec![(P::OverflowX, keyword(x)), (P::OverflowY, keyword(y))];
    for environment in [Some(CLASSIC), None] {
        for overflow in [
            axes("hidden", "visible"),
            axes("visible", "hidden"),
            axes("auto", "auto"),
        ] {
            let on_root = page(390.0, overflow.clone(), Vec::new());
            let on_body = page(390.0, Vec::new(), overflow.clone());
            for root in [on_root, on_body] {
                let (tree, facts) = lay_out(root, environment, SIZES[0]);
                assert_page(&tree, 390.0, 0.0, 0.0);
                for id in ["html", "body"] {
                    let fact = &facts[id];
                    assert!(
                        fact.scrollbar_inline_unknowns.is_empty(),
                        "{overflow:?} {id}"
                    );
                    assert!(
                        fact.scrollbar_block_unknowns.is_empty(),
                        "{overflow:?} {id}"
                    );
                }
            }
        }
        // The body scrolls by itself when the root has an overflow of its own.
        // It is as high as its contents then and has no bar: Chrome 159, with contents of 390px
        // and of 3900px in a window of 600px. With a height of its own the question is open.
        for (height, proven) in [(None, true), (Some(20.0), false)] {
            let mut body = axes("hidden", "auto");
            body.extend(height.map(|height| (P::Height, px(height))));
            let own = page(390.0, axes("hidden", "auto"), body);
            let (_, facts) = lay_out(own, environment, SIZES[0]);
            assert!(facts["html"].scrollbar_inline_unknowns.is_empty());
            let unknowns = &facts["body"].scrollbar_inline_unknowns;
            assert_eq!(unknowns.is_empty(), proven, "{height:?}");
        }
    }
}

/// `scrollbarGutter` of the body does not reach the viewport, unlike its overflow.
#[test]
fn a_gutter_of_the_body_is_not_that_of_the_viewport() {
    let (tree, _) = lay_out(
        page(390.0, Vec::new(), gutter("stable")),
        Some(CLASSIC),
        SIZES[0],
    );
    assert_page(&tree, 390.0, 0.0, 0.0);
}

#[test]
fn other_scroll_containers_keep_their_gutter_inside() {
    for html in [Vec::new(), gutter("stable")] {
        let (tree, _) = lay_out(page(1440.0, html, Vec::new()), Some(CLASSIC), SIZES[1]);
        assert_eq!(box_by_id(&tree, "scroller").width, 100.0);
        assert_eq!(box_by_id(&tree, "scroller").scrollbar.right, 15.0);
        assert_eq!(box_by_id(&tree, "inner").width, 85.0);
    }
}

/// Chrome keeps the scrollbar of a page on the right in a right-to-left page.
#[test]
fn the_gutter_stays_on_the_right_in_a_right_to_left_page() {
    for (value, left) in [("stable", 0.0), ("stable both-edges", 15.0)] {
        let html = with(gutter(value), P::WritingDirection, "rtl");
        let (tree, _) = lay_out(page(1440.0, html, Vec::new()), Some(CLASSIC), SIZES[1]);
        for id in ["html", "body", "fixed", "absolute"] {
            let node = box_by_id(&tree, id);
            assert_eq!((node.x, node.width), (left, 1425.0 - left), "{id}");
        }
    }
}

/// Percentages of the root count from the viewport without its gutter.
#[test]
fn a_root_with_a_width_of_its_own_takes_it_from_what_is_left() {
    let mut html = gutter("stable");
    html.extend([
        (P::BoxSizing, keyword("border-box")),
        (P::Width, length(50.0, sm::LengthUnit::Percent)),
        (P::PaddingStart, px(20.0)),
        (P::PaddingEnd, px(20.0)),
    ]);
    let (tree, _) = lay_out(page(1440.0, html, Vec::new()), Some(CLASSIC), SIZES[1]);
    let place = |id: &str| (box_by_id(&tree, id).x, box_by_id(&tree, id).width);
    assert_eq!(place("html"), (0.0, 712.5));
    assert_eq!(place("body"), (20.0, 672.5));
    assert_eq!(place("vw").1, 712.5);
    assert_eq!(place("half").1, 336.25);
}
