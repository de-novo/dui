//! Breaks inside long words.

use super::*;

#[test]
fn inherited_word_break_uses_the_remaining_line_width() {
    let layout = |width, white_space, reset| {
        let mut root = sized_text_root("root", "ab ", width);
        let mut child = element("child", "span", vec![text("label", "cdefg")]);
        root.style.push(declaration(
            sm::StyleProperty::WhiteSpace,
            keyword(white_space),
        ));
        root.style.push(declaration(
            sm::StyleProperty::WordBreak,
            keyword("break-all"),
        ));
        if reset {
            child
                .style
                .push(declaration(sm::StyleProperty::WordBreak, keyword("normal")));
        }
        root.children.push(sm::Node::Element(child));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        let mut output = Vec::<String>::new();
        for fragment in lines {
            if output.len() <= fragment.line {
                output.push(String::new());
            }
            output.last_mut().expect("line").push_str(&fragment.text);
        }
        output
    };
    // The whole word fits an empty line. Only break-all fills the first line.
    assert_eq!(layout(30.0, "pre-wrap", false), ["ab cde", "fg"]);
    assert_eq!(layout(60.0, "pre-wrap", false), ["ab cdefg"]);
    assert_eq!(layout(30.0, "pre-wrap", true), ["ab ", "cdefg"]);
    for mode in ["nowrap", "pre"] {
        assert_eq!(layout(30.0, mode, false), ["ab cdefg"]);
    }
}

#[test]
fn break_word_preserves_long_identifiers_in_narrow_lines() {
    let label = "Ab9_".repeat(4096);
    let mut root = sized_text_root("root", &label, 21.0);
    root.style.push(declaration(
        sm::StyleProperty::OverflowWrap,
        keyword("break-word"),
    ));
    let tree = layout_test_tree(root);
    let lines = &box_by_id(&tree, "root").text_lines;
    assert_eq!(lines.len(), 4096);
    assert!(
        lines
            .iter()
            .enumerate()
            .all(|(index, line)| line.line == index
                && line.text == "Ab9_"
                && line.width <= 21.0
                && line.node_id.as_deref() == Some("copy"))
    );
}

#[test]
fn word_break_on_plain_text_is_not_emergency_wrapping() {
    let layout = |property, value| {
        let mut root = sized_text_root("root", "ab cdefg", 30.0);
        root.style.push(declaration(property, keyword(value)));
        let tree = layout_test_tree(root);
        box_by_id(&tree, "root")
            .text_lines
            .iter()
            .map(|line| line.text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        layout(sm::StyleProperty::WordBreak, "break-all"),
        ["ab cde", "fg"]
    );
    assert_eq!(
        layout(sm::StyleProperty::OverflowWrap, "break-word"),
        ["ab", "cdefg"]
    );
}

#[test]
fn deprecated_word_break_break_word_wraps_like_overflow_wrap_anywhere() {
    let lines = |property, value, width| {
        let mut root = sized_text_root("root", "ab cdefghij", width);
        root.style.push(declaration(property, keyword(value)));
        root.style.push(declaration(
            sm::StyleProperty::OverflowWrap,
            keyword("normal"),
        ));
        let tree = layout_test_tree(root);
        box_by_id(&tree, "root")
            .text_lines
            .iter()
            .map(|line| line.text.clone())
            .collect::<Vec<_>>()
    };
    for width in [12.0, 30.0, 45.0] {
        let mut anywhere = sized_text_root("root", "ab cdefghij", width);
        anywhere.style.push(declaration(
            sm::StyleProperty::OverflowWrap,
            keyword("anywhere"),
        ));
        let tree = layout_test_tree(anywhere);
        let expected = box_by_id(&tree, "root")
            .text_lines
            .iter()
            .map(|line| line.text.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            lines(sm::StyleProperty::WordBreak, "break-word", width),
            expected
        );
    }
    // An explicit `overflow-wrap: normal` alone keeps the long word whole.
    assert_eq!(
        lines(sm::StyleProperty::WordBreak, "normal", 30.0),
        ["ab", "cdefghij"]
    );
    assert_ne!(
        lines(sm::StyleProperty::WordBreak, "break-word", 30.0),
        ["ab", "cdefghij"]
    );
}

#[test]
fn word_break_keeps_korean_text_and_marks_only_break_all_as_uncertain() {
    let label = "가입하기";
    for rule in ["normal", "break-all"] {
        let mut root = sized_text_root("root", label, 12.0);
        root.style
            .push(declaration(sm::StyleProperty::WordBreak, keyword(rule)));
        let tree = layout_test_tree(root);
        let node = box_by_id(&tree, "root");
        let output: String = node
            .text_lines
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        assert_eq!(output, label);
        assert_eq!(
            node.unresolved
                .iter()
                .any(|reason| reason.starts_with("wordBreak:")),
            rule == "break-all"
        );
    }
}

#[test]
fn word_break_does_not_guess_non_ascii_boundaries() {
    let mut root = sized_text_root("root", "aébc", 12.0);
    root.style.push(declaration(
        sm::StyleProperty::WordBreak,
        keyword("break-all"),
    ));
    let tree = layout_test_tree(root);
    let node = box_by_id(&tree, "root");
    assert!(
        node.unresolved
            .iter()
            .any(|reason| reason.starts_with("wordBreak:"))
    );
    assert_eq!(node.text_lines[0].text, "aéb");
}
