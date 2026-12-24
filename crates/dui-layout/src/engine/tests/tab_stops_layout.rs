//! Explicit tab stops (`tabStops`) of a paragraph, as a native text system's paragraph style
//! lists them.

use super::*;

fn stops_root(content: &str, stops: &str) -> sm::Element {
    let mut root = tab_root(content, "pre", sm::StyleValue::Number { value: 4.0 });
    root.style
        .push(declaration(sm::StyleProperty::TabStops, keyword(stops)));
    root
}

fn ends(root: sm::Element) -> Vec<f64> {
    let lines = layout_test_tree(root).root.text_lines;
    lines.iter().map(|line| line.x + line.width).collect()
}

#[test]
fn a_tab_goes_to_the_next_start_stop_then_follows_the_tab_size() {
    // A 5.2px glyph, stops at 30px and 31px: the first tab ends at 30, the second at 31,
    // and the third at the next 20.8px interval past 31.
    let runs = ends(stops_root("a\t\t\tb", "start 30px, start 31px"));
    let tabs = runs
        .iter()
        .copied()
        .filter(|end| *end > 5.3)
        .collect::<Vec<_>>();
    assert!((tabs[0] - 30.0).abs() < 0.01, "{runs:?}");
    assert!((tabs[1] - 31.0).abs() < 0.01, "{runs:?}");
    assert!((tabs[2] - 41.6).abs() < 0.01, "{runs:?}");
    let root = layout_test_tree(stops_root("a\tb", "start 30px"));
    assert!(
        root.root.unresolved.is_empty(),
        "{:?}",
        root.root.unresolved
    );
}

#[test]
fn a_text_stands_on_its_stop_by_the_alignment() {
    // Glyphs are 5.2px wide. The text ends at the stop, has its middle there or that of its point.
    for (stop, content, end) in [
        ("end 30px", "a\tbc", 30.0),
        ("center 30px", "a\tbc", 35.2),
        ("decimal 30px", "a\t1.25", 43.0),
        // Too long for the room before the stop: it starts where the tab does.
        ("end 30px", "a\tbcdefg", 36.4),
        // The text up to the next tab alone counts.
        ("end 30px, start 60px", "a\tbc\td", 65.2),
    ] {
        let tree = layout_test_tree(stops_root(content, stop));
        let last = tree.root.text_lines.iter().map(|line| line.x + line.width);
        let last = last.fold(0.0, f64::max);
        assert!((last - end).abs() < 0.01, "{stop} {content}: {last}");
        assert!(
            tree.root.unresolved.is_empty(),
            "{:?}",
            tree.root.unresolved
        );
    }
}

#[test]
fn preserved_tabs_share_the_line_origin_across_spans_and_reset_after_breaks() {
    let mut root = tab_root("", "pre", sm::StyleValue::Number { value: 4.0 });
    root.children = vec![
        text("first", "ab"),
        sm::Node::Element(element("marker", "span", vec![text("tab", "\t")])),
        text("last", "x\n\tx"),
    ];
    let tree = layout_test_tree(root);
    let runs = &tree.root.text_lines;
    // Text after a tab is a fragment of its own, so that a painter puts it at the stop.
    assert_eq!(runs.len(), 5, "{runs:?}");
    assert_eq!(runs[1].text, "\t");
    assert!((runs[1].width - 10.4).abs() < 0.01, "{runs:?}");
    assert!((runs[2].x - 20.8).abs() < 0.01, "{runs:?}");
    assert!((runs[3].width - 20.8).abs() < 0.01, "{runs:?}");
    assert!((runs[4].x - 20.8).abs() < 0.01, "{runs:?}");
    assert_eq!((runs[3].line, runs[4].line), (1, 1));
    let marker = box_by_id(&tree, "marker");
    assert!((marker.width - 10.4).abs() < 0.01, "{marker:?}");
}

#[test]
fn preserved_tabs_use_spaces_lengths_and_the_half_ch_threshold() {
    let width = |content, mode, tab, size| {
        let mut root = tab_root(content, mode, tab);
        root.style[1] = declaration(sm::StyleProperty::FontSize, px(size));
        let lines = layout_test_tree(root).root.text_lines;
        lines
            .iter()
            .map(|line| line.x + line.width)
            .fold(0.0, f64::max)
    };
    for size in [10., 20.] {
        let number = || sm::StyleValue::Number { value: 4.0 };
        let tab = width("a\t\tb", "pre", number(), size);
        let spaces = width("a       b", "pre", number(), size);
        assert!((tab - spaces).abs() < 0.01, "{tab} vs {spaces}");
        assert_eq!(
            width("a\tb", "normal", number(), size),
            width("a b", "normal", number(), size)
        );
        assert_eq!(
            width("a\tb", "pre", px(0.), size),
            width("ab", "pre", number(), size)
        );
    }
    // The first stop at 6px is less than 0.5ch past a 5.2px glyph.
    assert!((width("a\tb", "pre", px(6.), 10.) - 17.2).abs() < 0.01);
}

#[test]
fn preserved_tabs_recompute_after_soft_wrap_and_constrain_flex_min_content() {
    use sm::StyleProperty as P;
    let mut wrapped = tab_root("aa b\tc", "pre-wrap", px(12.));
    wrapped.style[0] = declaration(P::Width, px(18.));
    let tree = layout_test_tree(wrapped);
    let lines = &tree.root.text_lines;
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(
        (lines[1].text.as_str(), lines[2].text.as_str()),
        ("b\t", "c")
    );
    assert!(
        (lines[2].x + lines[2].width - 17.2).abs() < 0.01,
        "{lines:?}"
    );
    let mut hanging = tab_root("a b\tc", "pre-wrap", px(12.));
    hanging.style[0] = declaration(P::Width, px(18.));
    let tree = layout_test_tree(hanging);
    let lines = &tree.root.text_lines;
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].text, "a b\t");
    assert_eq!(lines[1].text, "c");
    assert!((lines[0].width - 24.0).abs() < 0.01);
    let mut child = tab_root("a\tz", "pre", px(32.));
    child.style.remove(0);
    let mut flex = element("flex", "div", vec![sm::Node::Element(child)]);
    flex.style.extend([
        declaration(P::Display, keyword("flex")),
        declaration(P::Width, px(15.)),
    ]);
    let tree = layout_test_tree(flex);
    let child = box_by_id(&tree, "root");
    assert!((child.width - 37.2).abs() < 0.01, "{child:?}");
}
