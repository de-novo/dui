//! Classic scroll indicators, compared with Chrome 161 on macOS with overlay scrollbars off:
//! a 200×100 `overflow: scroll` box over 400×300 of content draws its vertical thumb at
//! x 189 (8px wide) from y 3 for about 18px, and its horizontal thumb from x 3 for about 80px
//! at y 89 (8px tall); `scrollbarWidth: thin` draws 11px tracks with 6px thumbs.
use super::*;
use crate::engine::scroll::IndicatorRect;
use sm::StyleProperty as P;

fn scroller(width: f64, style: Vec<(P, sm::StyleValue)>) -> BoxTree {
    let mut content = element("content", "div", Vec::new());
    content.style = vec![
        declaration(P::Width, px(400.0)),
        declaration(P::Height, px(300.0)),
    ];
    let mut scroller = element("s", "div", vec![sm::Node::Element(content)]);
    scroller.style = vec![
        declaration(P::Width, px(width)),
        declaration(P::Height, px(100.0)),
        declaration(P::OverflowX, keyword("scroll")),
        declaration(P::OverflowY, keyword("scroll")),
    ];
    scroller.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    scrollbar_test_tree(
        element("root", "div", vec![sm::Node::Element(scroller)]),
        sm::ScrollbarType::Classic,
        Some(15.0),
        Some(11.0),
    )
}

fn rect(rect: Option<IndicatorRect>) -> (f64, f64, f64, f64) {
    let rect = rect.expect("rect");
    let round = |value: f64| (value * 100.0).round() / 100.0;
    (
        round(rect.x),
        round(rect.y),
        round(rect.width),
        round(rect.height),
    )
}

#[test]
fn classic_tracks_and_thumbs_follow_the_content() {
    let tree = scroller(200.0, Vec::new());
    let shown = box_by_id(&tree, "s").scroll_indicators.expect("indicators");
    let vertical = shown.vertical.expect("vertical");
    let horizontal = shown.horizontal.expect("horizontal");
    assert_eq!(rect(Some(vertical.track)), (185.0, 0.0, 15.0, 85.0));
    assert_eq!(rect(vertical.thumb), (189.0, 3.0, 8.0, 18.08));
    assert_eq!(rect(Some(horizontal.track)), (0.0, 85.0, 185.0, 15.0));
    assert_eq!(rect(horizontal.thumb), (3.0, 89.0, 79.56, 8.0));
    assert_eq!(rect(shown.corner), (185.0, 85.0, 15.0, 15.0));
}

#[test]
fn thin_bars_and_insets() {
    let tree = scroller(120.0, vec![(P::ScrollbarWidth, keyword("thin"))]);
    let shown = box_by_id(&tree, "s").scroll_indicators.expect("indicators");
    assert_eq!(rect(shown.vertical.and_then(|bar| bar.thumb)).0, 112.0);
    let tree = scroller(
        200.0,
        vec![
            (P::ScrollbarInsetTop, px(10.0)),
            (P::ScrollbarInsetEnd, px(2.0)),
        ],
    );
    let shown = box_by_id(&tree, "s").scroll_indicators.expect("indicators");
    assert_eq!(
        rect(shown.vertical.map(|bar| bar.track)),
        (183.0, 10.0, 15.0, 75.0)
    );
}

#[test]
fn overlay_indicators_are_not_shown_at_rest() {
    let mut scroller = element("s", "div", Vec::new());
    scroller.style = vec![
        declaration(P::Height, px(100.0)),
        declaration(P::OverflowY, keyword("scroll")),
    ];
    let tree = scrollbar_test_tree(
        element("root", "div", vec![sm::Node::Element(scroller)]),
        sm::ScrollbarType::Overlay,
        None,
        None,
    );
    assert_eq!(box_by_id(&tree, "s").scroll_indicators, None);
}

#[test]
fn a_bar_at_the_start_moves_the_content_over() {
    // Chrome 161 puts the vertical bar of a right-to-left box on the left with its thumb 4px
    // from the bar's left edge; `scrollbarPlacement: left` does the same in left-to-right
    // text and moves the content past the gutter.
    let tree = scroller(200.0, vec![(P::ScrollbarPlacement, keyword("left top"))]);
    let s = box_by_id(&tree, "s");
    let content = box_by_id(&tree, "content");
    assert_eq!((content.x - s.x, content.y - s.y), (15.0, 15.0));
    let shown = s.scroll_indicators.expect("indicators");
    assert_eq!(
        rect(shown.vertical.map(|bar| bar.track)),
        (0.0, 15.0, 15.0, 85.0)
    );
    assert_eq!(rect(shown.vertical.and_then(|bar| bar.thumb)).0, 4.0);
    assert_eq!(
        rect(shown.horizontal.map(|bar| bar.track)),
        (15.0, 0.0, 185.0, 15.0)
    );
    assert_eq!(rect(shown.corner), (0.0, 0.0, 15.0, 15.0));
}
