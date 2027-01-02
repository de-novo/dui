//! Classic scroll indicators, compared with Chrome 161 on macOS with overlay scrollbars off:
//! a 200×100 `overflow: scroll` box over 400×300 of content draws its vertical thumb at
//! x 189 (8px wide) from y 3 for about 18px, and its horizontal thumb from x 3 for about 80px
//! at y 89 (8px tall); `scrollbarWidth: thin` draws 11px tracks with 6px thumbs.
use super::*;
use crate::engine::scroll::IndicatorRect;
use sm::StyleProperty as P;

fn scroller(width: f64, style: Vec<(P, sm::StyleValue)>) -> BoxTree {
    scroller_with_thin_thickness(width, style, 11.0)
}

fn scroller_with_thin_thickness(width: f64, style: Vec<(P, sm::StyleValue)>, thin: f64) -> BoxTree {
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
        Some(thin),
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
    let shown = box_by_id(&tree, "s")
        .scroll_indicators
        .as_deref()
        .expect("indicators");
    let vertical = shown.vertical.expect("vertical");
    let horizontal = shown.horizontal.expect("horizontal");
    assert_eq!(rect(Some(vertical.track)), (185.0, 0.0, 15.0, 85.0));
    assert_eq!(rect(vertical.thumb), (189.0, 3.0, 8.0, 18.08));
    assert_eq!(rect(Some(horizontal.track)), (0.0, 85.0, 185.0, 15.0));
    assert_eq!(rect(horizontal.thumb), (3.0, 89.0, 79.56, 8.0));
    assert_eq!(rect(shown.corner), (185.0, 85.0, 15.0, 15.0));
}

#[test]
fn thin_thumbs_stay_within_narrow_and_fractional_tracks() {
    for thin in [4.0, 0.5, 5.5, 6.5] {
        let tree =
            scroller_with_thin_thickness(120.0, vec![(P::ScrollbarWidth, keyword("thin"))], thin);
        let shown = box_by_id(&tree, "s")
            .scroll_indicators
            .as_deref()
            .expect("indicators");
        let vertical = shown.vertical.expect("vertical");
        let horizontal = shown.horizontal.expect("horizontal");
        let v = vertical.thumb.expect("vertical thumb");
        let h = horizontal.thumb.expect("horizontal thumb");
        assert_eq!(
            (vertical.track.width, horizontal.track.height),
            (thin, thin)
        );
        assert!(v.x >= vertical.track.x && v.x + v.width <= vertical.track.x + thin);
        assert!(h.y >= horizontal.track.y && h.y + h.height <= horizontal.track.y + thin);
        assert_eq!((v.width, h.height), (thin.min(6.0), thin.min(6.0)));
    }
}

#[test]
fn thin_bars_and_insets() {
    let tree = scroller(120.0, vec![(P::ScrollbarWidth, keyword("thin"))]);
    let shown = box_by_id(&tree, "s")
        .scroll_indicators
        .as_deref()
        .expect("indicators");
    assert_eq!(rect(shown.vertical.and_then(|bar| bar.thumb)).0, 112.0);
    let tree = scroller(
        200.0,
        vec![
            (P::ScrollbarInsetTop, px(10.0)),
            (P::ScrollbarInsetEnd, px(2.0)),
        ],
    );
    let shown = box_by_id(&tree, "s")
        .scroll_indicators
        .as_deref()
        .expect("indicators");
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
    let shown = s.scroll_indicators.as_deref().expect("indicators");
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

#[test]
fn a_bar_with_a_thickness_of_its_own_takes_that_room() {
    // GPUI `scrollbar_width` and Android `scrollbarSize`.
    let tree = scroller(200.0, vec![(P::ScrollbarThickness, px(6.0))]);
    let s = box_by_id(&tree, "s");
    assert_eq!((s.scrollbar.right, s.scrollbar.bottom), (6.0, 6.0));
    let shown = s.scroll_indicators.as_deref().expect("indicators");
    let vertical = shown.vertical.expect("vertical");
    assert_eq!(rect(Some(vertical.track)), (194.0, 0.0, 6.0, 94.0));
    assert_eq!(rect(vertical.thumb), (194.0, 0.0, 6.0, 29.45));
    let none = vec![
        (P::ScrollbarThickness, px(6.0)),
        (P::ScrollbarWidth, keyword("none")),
    ];
    let tree = scroller(200.0, none);
    assert_eq!(box_by_id(&tree, "s").scrollbar.right, 0.0);
}

#[test]
fn an_edge_line_shows_that_content_goes_on() {
    // Android `scrollIndicators`: at the start nothing is above and the rest is below.
    let lines = |words: &str, more: Vec<(P, sm::StyleValue)>| {
        let mut style = vec![(P::ScrollEdgeLine, keyword(words))];
        style.extend(more);
        let tree = scroller(200.0, style);
        let lines = box_by_id(&tree, "s").scroll_edge_lines.clone();
        lines
            .into_iter()
            .map(|line| rect(Some(line)))
            .collect::<Vec<_>>()
    };
    let bottom = (0.0, 99.0, 200.0, 1.0);
    let right = (199.0, 0.0, 1.0, 100.0);
    let left = (0.0, 0.0, 1.0, 100.0);
    assert_eq!(lines("top bottom", Vec::new()), [bottom]);
    assert_eq!(lines("top bottom start end", Vec::new()), [right, bottom]);
    assert!(lines("none", Vec::new()).is_empty());
    let end = |place: &str| vec![(P::InitialScrollPosition, keyword(place))];
    assert_eq!(
        lines("top bottom", end("start end")),
        [(0.0, 0.0, 200.0, 1.0)]
    );
    assert_eq!(lines("top bottom start", end("center center")).len(), 3);
    let rtl = vec![(P::WritingDirection, keyword("rtl"))];
    assert_eq!(lines("start end", rtl), [left]);
}

#[test]
fn content_that_runs_to_the_left_scrolls_from_its_right_end() {
    let rtl = vec![(P::WritingDirection, keyword("rtl"))];
    let tree = scroller(200.0, rtl);
    let shown = box_by_id(&tree, "s")
        .scroll_indicators
        .as_deref()
        .expect("indicators");
    // The mirror of the left-to-right thumb in a track that starts after the left bar.
    let thumb = rect(shown.horizontal.and_then(|bar| bar.thumb));
    assert_eq!(thumb, (117.44, 89.0, 79.56, 8.0));
}

#[test]
fn a_horizontal_inset_bar_keeps_the_full_width_of_its_track() {
    let mut styles = vec![
        (P::OverflowY, keyword("hidden")),
        (P::ScrollbarGutter, keyword("stable")),
    ];
    let web = scroller(200., styles.clone());
    assert_eq!(box_by_id(&web, "s").scrollbar.right, 15.);
    styles.push((P::ScrollbarThickness, px(10.)));
    let tree = scroller(200., styles);
    let shown = box_by_id(&tree, "s")
        .scroll_indicators
        .as_deref()
        .expect("bar");
    assert!(shown.vertical.is_none() && shown.corner.is_none());
    let bar = shown.horizontal.expect("horizontal");
    assert_eq!(rect(Some(bar.track)), (0., 90., 200., 10.));
    assert_eq!(rect(bar.thumb), (0., 90., 100., 10.));
}

#[test]
fn a_strip_kept_free_for_a_bar_has_no_track() {
    let bars = |height: f64, style: &[(P, &str)], width: &str, thin: f64| {
        let mut content = element("content", "div", Vec::new());
        content.style = vec![declaration(P::Height, px(height))];
        let mut scroller = element("s", "div", vec![sm::Node::Element(content)]);
        scroller.style = vec![
            declaration(P::Width, px(200.0)),
            declaration(P::Height, px(100.0)),
            declaration(P::ScrollbarWidth, keyword(width)),
            declaration(P::OverflowX, keyword("hidden")),
        ];
        let more = style
            .iter()
            .map(|(name, word)| declaration(*name, keyword(word)));
        scroller.style.extend(more);
        let tree = scrollbar_test_tree(
            element("root", "div", vec![sm::Node::Element(scroller)]),
            sm::ScrollbarType::Classic,
            Some(15.0),
            Some(thin),
        );
        let s = box_by_id(&tree, "s");
        let vertical = s
            .scroll_indicators
            .as_deref()
            .and_then(|shown| shown.vertical);
        (
            (s.scrollbar.left, s.scrollbar.right),
            vertical.map(|bar| (bar.track.x, bar.track.width, bar.thumb.is_some())),
        )
    };
    let auto = (P::OverflowY, "auto");
    let stable = (P::ScrollbarGutter, "stable");
    let both = (P::ScrollbarGutter, "stable both-edges");
    let rtl = (P::WritingDirection, "rtl");
    let scroll = (P::OverflowY, "scroll");
    for thin in [10.0, 11.0] {
        for (width, size) in [("auto", 15.0), ("thin", thin)] {
            let show = |height, style: &[(P, &str)]| bars(height, style, width, thin);
            let right = 200.0 - size;
            assert_eq!(show(40.0, &[auto, stable]), ((0.0, size), None));
            assert_eq!(show(40.0, &[auto, stable, rtl]), ((size, 0.0), None));
            assert_eq!(show(40.0, &[auto, both]), ((size, size), None));
            assert_eq!(show(40.0, &[auto, both, rtl]), ((size, size), None));
            assert_eq!(show(40.0, &[scroll, stable]).1, Some((right, size, false)));
            assert_eq!(show(400.0, &[auto, stable]).1, Some((right, size, true)));
            assert_eq!(show(400.0, &[auto, both]).1, Some((right, size, true)));
            assert_eq!(show(400.0, &[auto, both, rtl]).1, Some((0.0, size, true)));
        }
    }
}

#[test]
fn both_gutters_preserve_the_selected_vertical_bar_side() {
    for (direction, placement, x) in [
        ("ltr", "left", 0.0),
        ("rtl", "right", 185.0),
        ("ltr", "start", 0.0),
        ("rtl", "start", 185.0),
        ("ltr", "end", 185.0),
        ("rtl", "end", 0.0),
    ] {
        let tree = scroller(
            200.0,
            vec![
                (P::OverflowX, keyword("hidden")),
                (P::ScrollbarGutter, keyword("stable both-edges")),
                (P::WritingDirection, keyword(direction)),
                (P::ScrollbarPlacement, keyword(placement)),
            ],
        );
        let s = box_by_id(&tree, "s");
        let bars = s.scroll_indicators.as_deref().expect("indicators");
        let bar = bars.vertical.expect("vertical");
        assert_eq!(bar.track.x, x, "{direction} {placement}");
        assert_eq!(bar.content_before, x > 0.0, "{direction} {placement}");
    }
}
