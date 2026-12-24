use super::*;

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn word(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

/// The height of two lines of 10px text with `styles` on the box.
fn two_lines(styles: &[(sm::StyleProperty, sm::StyleValue)]) -> f64 {
    let mut root = sized_text_root("root", "aa bb cc", 30.0);
    root.style
        .push(declaration(sm::StyleProperty::LineHeight, px(12.0)));
    for (property, value) in styles {
        root.style.push(declaration(*property, value.clone()));
    }
    box_by_id(&layout_test_tree(root), "root").height
}

#[test]
fn a_line_strut_of_its_own_font_is_the_least_height_of_every_line() {
    use sm::StyleProperty as P;
    assert_eq!(two_lines(&[]), 24.0);
    // StrutStyle: "fontSize * height + fontSize * leading", the leading half above and half
    // below.
    let strut = |size: f64, height: f64, leading: f64| {
        two_lines(&[
            (P::LineStrutFontSize, px(size)),
            (P::LineStrutLineHeight, number(height)),
            (P::LineStrutLeading, number(leading)),
            (P::LineStrutLeadingDistribution, number(0.5)),
        ])
    };
    assert_eq!(strut(20.0, 1.5, 0.0), 60.0);
    assert_eq!(strut(20.0, 1.0, 0.5), 60.0);
    // "No lines may be shorter than the strut": a smaller strut leaves the text's height.
    assert_eq!(strut(4.0, 1.0, 0.0), 24.0);
    // All `auto` is the block's own strut, as in CSS.
    assert_eq!(two_lines(&[(P::LineStrutLeading, number(3.0))]), 24.0);
}

#[test]
fn an_exact_line_strut_gives_every_line_its_height() {
    use sm::StyleProperty as P;
    let exact = |size: f64| {
        two_lines(&[
            (P::LineStrutFontSize, px(size)),
            (P::LineStrutLineHeight, number(1.0)),
            (P::LineStrutLeading, number(0.0)),
            (P::LineStrutLeadingDistribution, number(0.5)),
            (P::LineStrutMode, word("exact")),
        ])
    };
    // forceStrutHeight: "all lines will be laid out with the height of the strut".
    assert_eq!(exact(5.0), 10.0);
    assert_eq!(exact(20.0), 40.0);
    // The block's own strut, exact: the text's own line height.
    assert_eq!(two_lines(&[(P::LineStrutMode, word("exact"))]), 24.0);
}

#[test]
fn a_strut_of_nothing_leaves_the_line_to_its_text() {
    let mut span = element("span", "span", vec![text("small", "small")]);
    span.style
        .push(declaration(sm::StyleProperty::FontSize, px(16.0)));
    let mut root = element("root", "div", vec![sm::Node::Element(span)]);
    for (property, value) in [
        (sm::StyleProperty::FontSize, px(40.0)),
        (sm::StyleProperty::LineStrutFontSize, px(0.0)),
        (sm::StyleProperty::LineStrutLineHeight, keyword("normal")),
    ] {
        root.style.push(declaration(property, value));
    }
    let tree = layout_test_tree(root);
    assert!(tree.root.height < 25.0, "{}", tree.root.height);
}
