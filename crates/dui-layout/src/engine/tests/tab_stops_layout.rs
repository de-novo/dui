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
fn a_stop_of_another_alignment_places_the_text_up_to_the_next_tab() {
    // Glyphs of 5.2px: a column of three is 15.6px wide, and the middle of its point is at 7.8px.
    let starts = |stop: &str| {
        let lines = layout_test_tree(stops_root("a\tb.b\tc", stop))
            .root
            .text_lines;
        let text = lines.iter().find(|line| line.text.contains("b.b"));
        text.expect("the column").x
    };
    assert!((starts("end 40px, start 90px") - 24.4).abs() < 0.01);
    assert!((starts("center 40px, start 90px") - 32.2).abs() < 0.01);
    assert!((starts("decimal 40px, start 90px") - 32.2).abs() < 0.01);
    // Without room before the stop the text follows at once.
    assert!((starts("end 12px, start 90px") - 5.2).abs() < 0.01);
}

#[test]
fn a_shown_space_is_as_wide_as_its_mark() {
    let width = |marks: &str| {
        let mut root = tab_root("a b", "pre", sm::StyleValue::Number { value: 4.0 });
        let marks = declaration(sm::StyleProperty::InvisibleCharacterMarks, keyword(marks));
        root.style.push(marks);
        layout_test_tree(root).root.text_lines[0].text.clone()
    };
    assert_eq!(width("none"), "a b");
    assert_eq!(width("spaces"), "a␣b");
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

fn marked(content: &str, flags: &str) -> BoxTree {
    let mut root = stops_root(content, "start 40px");
    root.style.push(declaration(
        sm::StyleProperty::InvisibleCharacterMarks,
        keyword(flags),
    ));
    layout_test_tree(root)
}

#[test]
fn the_line_separator_shows_a_return_but_paragraph_ends_only_break() {
    let source = "a\u{2028}b\nc\u{2029}d";
    for flags in [
        "spaces tabs separators",
        "line-breaks",
        "line-breaks ignorables",
    ] {
        let tree = marked(source, flags);
        let lines = &tree.root.text_lines;
        let visible = lines
            .iter()
            .filter(|l| l.text == "\u{2028}")
            .collect::<Vec<_>>();
        assert_eq!(
            visible.len(),
            usize::from(flags.contains("line-breaks")),
            "{lines:?}"
        );
        if let Some(line) = visible.first() {
            assert_eq!(line.line, 0);
            assert!(line.width > 0.);
        }
        for (number, letter) in ["a", "b", "c", "d"].iter().enumerate() {
            assert!(
                lines.iter().any(|l| l.line == number && l.text == *letter),
                "{lines:?}"
            );
        }
    }
}

#[test]
fn mark_advances_do_not_move_tab_stops_or_change_text_node_ids() {
    let tree = marked(
        "x\t\u{a0}\u{2003}\u{200b}\u{2060}y",
        "tabs separators ignorables",
    );
    let lines = &tree.root.text_lines;
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert_eq!(lines[2].x, 40.);
    assert_eq!(lines[2].width, lines[3].width);
    assert_eq!(lines[2].width, lines[5].width);
    assert!(lines[4].width > lines[5].width);
    assert!(lines.iter().all(|line| line.node_id == lines[0].node_id));
    assert_eq!(
        lines.iter().map(|l| l.text.as_str()).collect::<String>(),
        "x\t\u{a0}\u{2003}\u{200b}\u{2060}y"
    );
}

#[test]
fn control_marks_do_not_stand_in_for_ignorables_or_change_shaping() {
    let source = "a\u{200b}b";
    assert_eq!(
        marked(source, "controls").root.text_lines,
        marked(source, "none").root.text_lines
    );
    let joined = "👩\u{200d}🚀";
    let tree = marked(joined, "ignorables");
    assert!(tree.root.text_lines.iter().any(|l| l.text == joined));
    assert!(
        tree.root
            .unresolved
            .iter()
            .any(|s| s.contains("invisibleCharacterMarks")),
        "{:?}",
        tree.root.unresolved
    );
}

#[test]
fn visible_marks_keep_unicode_wrap_opportunities() {
    let wraps = |ch: char| {
        let mut root = sized_text_root("root", &format!("a{ch}b"), 16.);
        root.style.push(declaration(
            sm::StyleProperty::InvisibleCharacterMarks,
            keyword("separators ignorables"),
        ));
        let tree = layout_test_tree(root);
        tree.root
            .text_lines
            .iter()
            .any(|l| l.line == 1 && l.text == "b")
    };
    assert!(wraps('\u{200b}'));
    assert!(!wraps('\u{2060}'));
    assert!(!wraps('\u{a0}'));
}
