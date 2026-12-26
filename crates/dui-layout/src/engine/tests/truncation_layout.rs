//! Line clamps and ellipses.

use super::*;

/// CSS Overflow 4 §max-lines / §line-clamp-containers. Chrome 158 numbers for the
/// same structure (`-webkit-box`, `-webkit-box-orient: vertical`, `overflow:
/// hidden`, 50px wide, 16px/20px, one word per line), measured as a dev fact check:
/// 1, 2, 3 line clamps 20/40/60; two lines under a 3- or 2-line clamp 40/40;
/// `aa<br>bb <b>cc</b><br>dd` under 2 lines 40; inline box 40 wide 50; padding 3 +
/// border 2 with a 1-line clamp 60x30; unclamped 80.
#[test]
fn line_clamp_ends_the_block_size_after_the_nth_line_like_chrome() {
    let clamp = |id: &str, lines: f64, display: &str, children: Vec<sm::Node>| {
        let mut node = element(id, "div", children);
        node.style.extend([
            declaration(sm::StyleProperty::Display, keyword(display)),
            declaration(sm::StyleProperty::Width, px(50.0)),
            declaration(sm::StyleProperty::LineHeight, px(20.0)),
            declaration(sm::StyleProperty::OverflowX, keyword("hidden")),
            declaration(sm::StyleProperty::OverflowY, keyword("hidden")),
            declaration(
                sm::StyleProperty::MaxLines,
                sm::StyleValue::Number { value: lines },
            ),
            declaration(sm::StyleProperty::BlockEllipsis, keyword("ellipsis")),
        ]);
        node
    };
    let words = |id: &str, value: &str| vec![text(id, value)];
    let br = |id: &str| sm::Node::Element(element(id, "br", vec![]));
    let mut padded = clamp("pad", 1.0, "block", words("pad-t", "aaaa bbbb cccc"));
    padded.style.extend([
        declaration(sm::StyleProperty::PaddingTop, px(3.0)),
        declaration(sm::StyleProperty::PaddingBottom, px(3.0)),
        declaration(sm::StyleProperty::PaddingStart, px(3.0)),
        declaration(sm::StyleProperty::PaddingEnd, px(3.0)),
        declaration(sm::StyleProperty::BoxSizing, keyword("content-box")),
        declaration(sm::StyleProperty::BorderStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderTopWidth, px(2.0)),
        declaration(sm::StyleProperty::BorderBottomWidth, px(2.0)),
        declaration(sm::StyleProperty::BorderLeftWidth, px(2.0)),
        declaration(sm::StyleProperty::BorderRightWidth, px(2.0)),
        declaration(sm::StyleProperty::BorderTopStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderBottomStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderLeftStyle, keyword("solid")),
        declaration(sm::StyleProperty::BorderRightStyle, keyword("solid")),
    ]);
    let mut unclamped = clamp("none", 1.0, "block", words("none-t", "aaaa bbbb cccc dddd"));
    unclamped
        .style
        .retain(|d| d.property != sm::StyleProperty::MaxLines);
    let mixed = vec![
        text("br-a", "aa"),
        br("br-1"),
        text("br-b", "bb "),
        sm::Node::Element(element("br-bold", "b", vec![text("br-c", "cc")])),
        br("br-2"),
        text("br-d", "dd"),
    ];
    let inline_host = element(
        "inline-host",
        "div",
        vec![sm::Node::Element(clamp(
            "inl",
            2.0,
            "inline-block",
            words("inl-t", "aaaa bbbb cccc dddd"),
        ))],
    );
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(clamp(
                "c1",
                1.0,
                "block",
                words("c1-t", "aaaa bbbb cccc dddd"),
            )),
            sm::Node::Element(clamp(
                "c2",
                2.0,
                "block",
                words("c2-t", "aaaa bbbb cccc dddd"),
            )),
            sm::Node::Element(clamp(
                "c3",
                3.0,
                "block",
                words("c3-t", "aaaa bbbb cccc dddd"),
            )),
            sm::Node::Element(clamp("fit", 3.0, "block", words("fit-t", "aaaa bbbb"))),
            sm::Node::Element(clamp("exact", 2.0, "block", words("exact-t", "aaaa bbbb"))),
            sm::Node::Element(clamp("br", 2.0, "block", mixed)),
            sm::Node::Element(inline_host),
            sm::Node::Element(padded),
            sm::Node::Element(unclamped),
        ],
    );
    let tree = layout_test_tree(root);
    let size = |id: &str| {
        let node = box_by_id(&tree, id);
        (node.width, node.height)
    };
    assert_eq!(size("c1"), (50.0, 20.0));
    assert_eq!(size("c2"), (50.0, 40.0));
    assert_eq!(size("c3"), (50.0, 60.0));
    assert_eq!(size("fit"), (50.0, 40.0));
    assert_eq!(size("exact"), (50.0, 40.0));
    assert_eq!(size("br"), (50.0, 40.0));
    assert_eq!(size("inl"), (50.0, 40.0));
    assert_eq!(size("pad"), (60.0, 30.0));
    assert_eq!(size("none"), (50.0, 80.0));

    // The clip hides the later lines, which keep their places as in Chrome; the ellipsis
    // follows the last shown line.
    let c2 = box_by_id(&tree, "c2");
    let later = c2.text_lines.iter().filter(|f| f.line >= 2);
    assert_eq!(
        later.map(|f| f.y).collect::<Vec<_>>(),
        [40.0, 60.0],
        "{c2:#?}"
    );
    let anchor = c2.block_ellipsis.as_ref().expect("ellipsis anchor");
    assert_eq!(anchor.line, 1);
    assert_eq!(anchor.y, 20.0);
    let last = c2
        .text_lines
        .iter()
        .filter(|f| f.line == 1 && f.text != "…")
        .map(|f| f.x + f.width)
        .fold(0.0f64, f64::max);
    assert_eq!(anchor.x, last);
    assert!((anchor.available - (50.0 - last)).abs() < 1e-9);
    // Nothing was clamped: no clamp point, no ellipsis.
    assert!(box_by_id(&tree, "fit").block_ellipsis.is_none());
    assert!(box_by_id(&tree, "exact").block_ellipsis.is_none());
    assert!(box_by_id(&tree, "c1").unresolved.is_empty());
}

#[test]
fn inline_items_use_their_blockified_box_for_ellipsis() {
    use sm::StyleProperty as P;
    for display in ["grid", "inline-grid", "flex", "inline-flex"] {
        let mut item = element("name", "span", vec![text("label", "abcdefgh")]);
        item.style.extend([
            declaration(P::Width, px(50.)),
            declaration(P::WhiteSpace, keyword("nowrap")),
            declaration(P::OverflowX, keyword("hidden")),
            declaration(P::InlineTruncation, keyword("ellipsis")),
        ]);
        let mut parent = element("parent", "div", vec![sm::Node::Element(item)]);
        parent.style.push(declaration(P::Display, keyword(display)));
        let tree = layout_test_tree(parent);
        let name = box_by_id(&tree, "name");
        assert_eq!(name.width, 50., "{display}");
        assert_eq!(
            name.text_lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<String>(),
            "abcd…",
            "{display}"
        );
    }
}

#[test]
fn ordinary_inline_does_not_ellipsize_its_parent_line() {
    use sm::StyleProperty as P;
    let mut span = element("name", "span", vec![text("label", "abcdefgh")]);
    span.style.extend([
        declaration(P::OverflowX, keyword("hidden")),
        declaration(P::InlineTruncation, keyword("ellipsis")),
    ]);
    let parent = inline_truncation_case("parent", vec![sm::Node::Element(span)], "clip");
    let tree = layout_test_tree(parent);
    let line = box_by_id(&tree, "parent");
    assert!(line.inline_ellipses.is_empty());
    assert_eq!(
        line.text_lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<String>(),
        "abcdefgh"
    );
}

#[test]
fn inline_truncation_places_the_ellipsis_without_changing_geometry() {
    let ellipsis =
        inline_truncation_case("target", vec![text("target-text", "abcdefgh")], "ellipsis");
    let fit = inline_truncation_case("fit", vec![text("fit-text", "abc")], "ellipsis");
    let clip = inline_truncation_case("clip", vec![text("clip-text", "abcdefgh")], "clip");
    let tree = layout_test_tree(element(
        "root",
        "div",
        vec![
            sm::Node::Element(ellipsis),
            sm::Node::Element(fit),
            sm::Node::Element(clip),
        ],
    ));
    let target = box_by_id(&tree, "target");
    assert_eq!(target.width, 50.0);
    assert!(target.unresolved.is_empty(), "{target:#?}");
    let texts: Vec<_> = target
        .text_lines
        .iter()
        .map(|fragment| fragment.text.as_str())
        .collect();
    assert_eq!(texts, vec!["abcd", "…"], "{target:#?}");
    let kept = &target.text_lines[0];
    let ellipsis = &target.text_lines[1];
    assert!((kept.width - 33.28).abs() < 0.01, "{kept:#?}");
    assert!((ellipsis.x - (kept.x + kept.width)).abs() < 0.01);
    assert!((ellipsis.width - 16.0).abs() < 0.01);
    assert_eq!(target.inline_ellipses.len(), 1);
    let anchor = &target.inline_ellipses[0];
    assert_eq!(anchor.line, 0);
    assert!((anchor.x - ellipsis.x).abs() < 0.01);
    assert!((anchor.y - ellipsis.y).abs() < 0.01);
    assert!((anchor.baseline - ellipsis.baseline).abs() < 0.01);

    let fit = box_by_id(&tree, "fit");
    assert_eq!(
        fit.text_lines
            .iter()
            .map(|fragment| fragment.text.as_str())
            .collect::<Vec<_>>(),
        vec!["abc"]
    );
    assert!(fit.inline_ellipses.is_empty());
    let clip = box_by_id(&tree, "clip");
    assert_eq!(
        clip.text_lines
            .iter()
            .map(|fragment| fragment.text.as_str())
            .collect::<Vec<_>>(),
        vec!["abcdefgh"]
    );
    assert!(clip.inline_ellipses.is_empty());
    assert_eq!(clip.width, target.width);
    assert_eq!(clip.height, target.height);
}

#[test]
fn inline_truncation_rtl_uses_the_opposite_physical_edge() {
    let mut target = inline_truncation_case("rtl", vec![text("rtl-text", "abcdefgh")], "ellipsis");
    target.style.push(declaration(
        sm::StyleProperty::WritingDirection,
        keyword("rtl"),
    ));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
    let target = box_by_id(&tree, "rtl");
    let texts: Vec<_> = target
        .text_lines
        .iter()
        .map(|fragment| fragment.text.as_str())
        .collect();
    assert_eq!(texts, vec!["…", "efgh"], "{target:#?}");
    let ellipsis = &target.text_lines[0];
    let kept = &target.text_lines[1];
    assert!(ellipsis.x < kept.x, "{target:#?}");
    assert!((ellipsis.x + ellipsis.width - kept.x).abs() < 0.01);
    assert!((kept.x + kept.width - 50.0).abs() < 0.01);
    assert_eq!(target.inline_ellipses.len(), 1);
}

#[test]
fn inline_truncation_trims_across_nested_span_boundaries() {
    let nested = element("nested", "span", vec![text("nested-text", "abcdef")]);
    let target = inline_truncation_case(
        "target",
        vec![text("before", "aa"), sm::Node::Element(nested)],
        "ellipsis",
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
    let target = box_by_id(&tree, "target");
    let texts: Vec<_> = target
        .text_lines
        .iter()
        .map(|fragment| (fragment.node_id.as_deref(), fragment.text.as_str()))
        .collect();
    assert_eq!(
        texts,
        vec![
            (Some("before"), "aa"),
            (Some("nested-text"), "ab"),
            (None, "…")
        ],
        "{target:#?}"
    );
}

#[test]
fn inline_truncation_uses_the_non_anonymous_block_container_value() {
    let block = element("after", "div", vec![text("after-text", "next")]);
    let target = inline_truncation_case(
        "target",
        vec![text("before", "abcdefgh"), sm::Node::Element(block)],
        "ellipsis",
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
    let target = box_by_id(&tree, "target");
    assert!(target.text_lines.is_empty(), "{target:#?}");
    let anonymous = target
        .children
        .iter()
        .find(|child| child.kind == "anonymous-block")
        .expect("anonymous block");
    assert_eq!(
        anonymous
            .text_lines
            .iter()
            .map(|fragment| fragment.text.as_str())
            .collect::<Vec<_>>(),
        vec!["abcd", "…"],
        "{anonymous:#?}"
    );
    assert_eq!(anonymous.inline_ellipses.len(), 1);
}

#[test]
fn inline_truncation_uses_a_non_visible_overflow_in_either_axis() {
    for (x, y, ellipses) in [
        (Some("visible"), Some("hidden"), true),
        (Some("visible"), Some("clip"), true),
        (None, Some("hidden"), true),
        (Some("clip"), None, true),
        (Some("visible"), Some("visible"), false),
    ] {
        let mut target =
            inline_truncation_case("target", vec![text("target-text", "abcdefgh")], "ellipsis");
        target.style.retain(|declaration| {
            !matches!(
                declaration.property,
                sm::StyleProperty::OverflowX | sm::StyleProperty::OverflowY
            )
        });
        if let Some(x) = x {
            target
                .style
                .push(declaration(sm::StyleProperty::OverflowX, keyword(x)));
        }
        if let Some(y) = y {
            target
                .style
                .push(declaration(sm::StyleProperty::OverflowY, keyword(y)));
        }
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
        let target = box_by_id(&tree, "target");
        assert_eq!(
            target
                .text_lines
                .iter()
                .any(|fragment| fragment.text == "…"),
            ellipses,
            "overflow-x: {x:?}, overflow-y: {y:?}: {target:#?}"
        );
    }
}

#[test]
fn inline_truncation_hides_atomic_inlines_without_splitting_them() {
    let mut atomic = element("atomic", "span", vec![]);
    atomic.style.extend([
        declaration(sm::StyleProperty::Display, keyword("inline-block")),
        declaration(sm::StyleProperty::Width, px(40.0)),
        declaration(sm::StyleProperty::Height, px(10.0)),
    ]);
    let target = inline_truncation_case(
        "target",
        vec![
            text("before", "aa"),
            sm::Node::Element(atomic),
            text("after", "z"),
        ],
        "ellipsis",
    );
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
    let target = box_by_id(&tree, "target");
    let texts: Vec<_> = target
        .text_lines
        .iter()
        .map(|fragment| fragment.text.as_str())
        .collect();
    assert_eq!(texts, vec!["aa", "…"], "{target:#?}");
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(
        !boxes.iter().any(|node| node.id == "atomic"),
        "the overflowing atomic inline must be hidden as one unit: {target:#?}"
    );
}

#[test]
fn inline_truncation_leaves_a_partially_visible_first_edge_ellipsis() {
    let mut target =
        inline_truncation_case("target", vec![text("target-text", "abcdefgh")], "ellipsis");
    target
        .style
        .retain(|declaration| declaration.property != sm::StyleProperty::Width);
    target
        .style
        .push(declaration(sm::StyleProperty::Width, px(20.0)));
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
    let target = box_by_id(&tree, "target");
    let texts: Vec<_> = target
        .text_lines
        .iter()
        .map(|fragment| fragment.text.as_str())
        .collect();
    assert_eq!(texts, vec!["a", "…"], "{target:#?}");
    let ellipsis = &target.text_lines[1];
    assert!(ellipsis.x < 20.0, "{target:#?}");
    assert!(ellipsis.x + ellipsis.width > 20.0, "{target:#?}");
    assert_eq!(target.inline_ellipses.len(), 1);
    assert!(
        target.inline_ellipses[0].available < ellipsis.width,
        "{target:#?}"
    );
}

#[test]
fn inline_truncation_clips_a_first_atomic_inline_rather_than_ellipsizing_it() {
    let mut atomic = element("atomic", "span", vec![text("atomic-text", "in")]);
    atomic.style.extend([
        declaration(sm::StyleProperty::Display, keyword("inline-block")),
        declaration(sm::StyleProperty::Width, px(60.0)),
        declaration(sm::StyleProperty::Height, px(10.0)),
    ]);
    let target = inline_truncation_case("target", vec![sm::Node::Element(atomic)], "ellipsis");
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
    let target = box_by_id(&tree, "target");
    assert!(
        !target
            .text_lines
            .iter()
            .any(|fragment| fragment.text == "…"),
        "{target:#?}"
    );
    assert!(target.inline_ellipses.is_empty(), "{target:#?}");
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(boxes.iter().any(|node| node.id == "atomic"));
}

/// The first box of a line stays although it is too wide, also when it holds other boxes, whose
/// places are no text before it.
#[test]
fn inline_truncation_clips_a_first_box_that_holds_boxes() {
    let inline_block = |id: &str, children, more: Vec<sm::StyleDeclaration>| {
        let mut node = element(id, "span", children);
        node.style.push(declaration(
            sm::StyleProperty::Display,
            keyword("inline-block"),
        ));
        node.style.extend(more);
        sm::Node::Element(node)
    };
    let sized = vec![
        declaration(sm::StyleProperty::Width, px(60.0)),
        declaration(sm::StyleProperty::Height, px(10.0)),
    ];
    let clips = [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY]
        .map(|property| declaration(property, keyword("hidden")));
    let inner = inline_block("inner", vec![], sized);
    let middle = inline_block("middle", vec![inner], vec![]);
    let outer = inline_block("outer", vec![middle], clips.into());
    let target = inline_truncation_case("target", vec![outer], "ellipsis");
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
    let target = box_by_id(&tree, "target");
    assert!(target.inline_ellipses.is_empty(), "{target:#?}");
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(boxes.iter().any(|node| node.id == "outer"));
}

/// Lines of nested blocks count toward the clamp (CSS Overflow 4 §max-lines): Chrome
/// 158 clamps three 20px paragraphs to 40px.
#[test]
fn line_clamp_counts_the_lines_of_block_children() {
    let paragraph = |id: &str, value: &str| {
        sm::Node::Element(element(id, "p", vec![text(&format!("{id}-t"), value)]))
    };
    let mut clamp = element(
        "blk",
        "div",
        vec![
            paragraph("p1", "aaaa"),
            paragraph("p2", "bbbb"),
            paragraph("p3", "cccc"),
        ],
    );
    clamp.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(sm::StyleProperty::OverflowY, keyword("hidden")),
        declaration(
            sm::StyleProperty::MaxLines,
            sm::StyleValue::Number { value: 2.0 },
        ),
    ]);
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(clamp)]));
    let node = box_by_id(&tree, "blk");
    // The text of this test has 19.2px lines.
    assert!((node.height - 38.4).abs() < 1e-3, "{node:#?}");
    assert!(node.unresolved.is_empty(), "{node:#?}");
    // Later boxes keep their places, and the ellipsis is on the last counted line.
    assert!((box_by_id(&tree, "p3").y - 38.4).abs() < 1e-3);
    assert!(box_by_id(&tree, "p1").block_ellipsis.is_none());
}

#[test]
fn a_space_that_hangs_after_a_wrapped_line_brings_no_ellipsis() {
    // CSS Text 3 §4.1.3: preserved spaces at a soft break hang. `abcde` fills 5 × 8.32 of
    // the 45 pixels, and only the space goes past them.
    for position in ["end", "end-filled", "start", "middle"] {
        let mut target =
            inline_truncation_case("target", vec![text("words", "abcde fghij")], "ellipsis");
        for (property, value) in [
            (sm::StyleProperty::WhiteSpace, keyword("pre-wrap")),
            (sm::StyleProperty::Width, px(45.0)),
            (sm::StyleProperty::TruncationPosition, keyword(position)),
        ] {
            target.style.retain(|style| style.property != property);
            target.style.push(declaration(property, value));
        }
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(target)]));
        let target = box_by_id(&tree, "target");
        let shown = target.text_lines.iter().map(|line| line.text.as_str());
        assert_eq!(shown.collect::<String>(), "abcde fghij", "{position}");
        assert!(target.inline_ellipses.is_empty());
    }
}

#[test]
fn flush_ellipsis_leaves_the_suffix_at_the_line_end_without_stretching_ink() {
    use sm::StyleProperty as P;
    let line = |position: &str, width: f64, value: &str, direction: &str| {
        let mut node = inline_truncation_case("label", vec![text("source", value)], "ellipsis");
        node.style[1] = declaration(P::Width, px(width));
        node.style.extend([
            declaration(P::TruncationPosition, keyword(position)),
            declaration(P::WritingDirection, keyword(direction)),
        ]);
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(node)]));
        let label = box_by_id(&tree, "label");
        assert!(label.unresolved.is_empty(), "{label:#?}");
        label.text_lines.clone()
    };
    for position in ["start", "middle"] {
        let flush = format!("{position}-flush");
        for width in [50., 58., 63.] {
            let compact = line(position, width, "abcdefghij", "ltr");
            let filled = line(&flush, width, "abcdefghij", "ltr");
            assert_eq!(compact.len(), filled.len());
            for (before, after) in compact.iter().zip(&filled) {
                assert_eq!(before.text, after.text);
                assert!((before.width - after.width).abs() < 0.01);
                if !after.text.ends_with('j') {
                    assert_eq!(before.x, after.x);
                }
            }
            let tail = filled
                .iter()
                .find(|run| run.text.ends_with('j'))
                .expect("suffix");
            assert!((tail.x + tail.width - width).abs() < 0.01, "{filled:?}");
        }
        let short = line(&flush, 50., "abc", "ltr");
        assert_eq!(short[0].text, "abc");
        assert_eq!(short[0].x, 0.);
        let rtl = line(&flush, 70., "אבגדהוזחטיכל", "rtl");
        let suffix = rtl
            .iter()
            .find(|run| run.text.ends_with('ל'))
            .expect("RTL suffix");
        assert!(suffix.x.abs() < 0.01, "{rtl:?}");
        assert!(rtl.iter().any(|run| run.text == "…"));
    }
}

#[test]
fn balanced_middle_truncation_gives_each_end_its_own_advance_budget() {
    use sm::StyleProperty as P;
    use unicode_segmentation::UnicodeSegmentation;

    struct Advances;
    impl TextMeasurer for Advances {
        fn measure(&mut self, text: &str, _: &TextStyle, _: Option<f64>) -> TextMeasure {
            let width = text
                .graphemes(true)
                .map(|cluster| match cluster {
                    "i" => 4.0,
                    "W" => 16.0,
                    _ => 10.0,
                })
                .sum();
            TextMeasure {
                width,
                height: 20.0,
                ascent: 15.0,
            }
        }
    }
    let shown = |mode: &str, width: f64, value: &str| {
        let mut label = inline_truncation_case("label", vec![text("source", value)], "ellipsis");
        label.style[1] = declaration(P::Width, px(width));
        label
            .style
            .push(declaration(P::TruncationPosition, keyword(mode)));
        let root = element("root", "div", vec![sm::Node::Element(label)]);
        let tree = layout_test_tree_with_measurer(root, &mut Advances);
        let node = box_by_id(&tree, "label");
        assert!(node.unresolved.is_empty(), "{node:#?}");
        node.text_lines
            .iter()
            .map(|run| run.text.as_str())
            .collect::<String>()
    };
    let balanced = "middle-balanced";
    for width in [50., 59., 60., 69.] {
        assert_eq!(shown(balanced, width, "abcdefgh"), "ab…gh");
    }
    assert_eq!(shown(balanced, 70., "abcdefgh"), "abc…fgh");
    assert_eq!(shown(balanced, 80., "abcdefgh"), "abcdefgh");
    assert_eq!(shown(balanced, 60., "ábcdexýz"), "áb…ýz");
    // After the marker each side has 24px. The six narrow letters
    // and one wide letter fit. Android spends the spare 8px on the head.
    let input = "iiiiiiiiiiWWWW";
    assert_eq!(shown(balanced, 58., input), "iiiiii…W");
    assert_eq!(shown("middle", 58., input), "iiiiiiii…W");
    assert_eq!(shown("middle", 60., "abcdefgh"), "abc…gh");
    assert_eq!(shown("middle-flush", 60., "abcdefgh"), "abc…gh");
}

#[test]
fn balanced_middle_truncation_preserves_fractional_advances_at_both_cuts() {
    use sm::StyleProperty as P;
    use unicode_segmentation::UnicodeSegmentation;

    struct Fractional;
    impl TextMeasurer for Fractional {
        fn measure(&mut self, text: &str, _: &TextStyle, _: Option<f64>) -> TextMeasure {
            TextMeasure {
                width: text.graphemes(true).count() as f64 * 10.00390625,
                height: 20.0,
                ascent: 15.0,
            }
        }
    }
    let runs = |mode: &str, value: &str| {
        let mut label = inline_truncation_case("label", vec![text("source", value)], "ellipsis");
        label.style[1] = declaration(P::Width, px(51.0));
        label
            .style
            .push(declaration(P::TruncationPosition, keyword(mode)));
        let root = element("root", "div", vec![sm::Node::Element(label)]);
        let tree = layout_test_tree_with_measurer(root, &mut Fractional);
        let node = box_by_id(&tree, "label");
        assert!(node.unresolved.is_empty(), "{node:#?}");
        node.text_lines
            .iter()
            .map(|run| (run.text.clone(), run.x, run.width))
            .collect::<Vec<_>>()
    };
    for (source, head, tail) in [
        ("abcdefgh", "ab", "gh"),
        ("aaaaaaaa", "aa", "aa"),
        ("ábcdefǵh", "áb", "ǵh"),
    ] {
        assert_eq!(
            runs("middle-balanced", source),
            [
                (head.to_owned(), 0.0, 20.0078125),
                ("…".to_owned(), 20.0078125, 10.00390625),
                (tail.to_owned(), 30.01171875, 20.0078125),
            ]
        );
    }
    // Ordinary middle truncation retains its existing box boundaries.
    assert_eq!(
        runs("middle", "abcdefgh"),
        [
            ("ab".to_owned(), 0.0, 20.015625),
            ("…".to_owned(), 20.015625, 10.015625),
            ("gh".to_owned(), 30.03125, 20.0078125),
        ]
    );
    assert_eq!(
        runs("middle-balanced", "a…b"),
        [("a…b".to_owned(), 0.0, 30.01171875)]
    );
}
