use super::*;

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

/// The height of two lines of 10px text, with `styles` on the box.
fn two_lines(styles: &[(sm::StyleProperty, sm::StyleValue)]) -> f64 {
    let mut root = sized_text_root("root", "aa bb cc", 30.0);
    for (property, value) in styles {
        root.style.push(declaration(*property, value.clone()));
    }
    box_by_id(&layout_test_tree(root), "root").height
}

#[test]
fn a_line_height_multiple_multiplies_the_normal_line_height() {
    use sm::StyleProperty as P;
    let normal = two_lines(&[]);
    assert!(normal > 0.0);
    assert_eq!(
        two_lines(&[(P::LineHeightMultiple, number(1.5))]),
        normal * 1.5
    );
    assert_eq!(
        two_lines(&[(P::LineHeightMultiple, number(0.5))]),
        normal * 0.5
    );
    // `none` and an explicit line height leave the factor out.
    let none = sm::StyleValue::Keyword {
        value: "none".to_owned(),
    };
    assert_eq!(two_lines(&[(P::LineHeightMultiple, none)]), normal);
    assert_eq!(
        two_lines(&[
            (P::LineHeight, px(20.0)),
            (P::LineHeightMultiple, number(3.0))
        ]),
        40.0
    );
    // NSParagraphStyle: the minimum and maximum line heights constrain the result.
    assert_eq!(
        two_lines(&[
            (P::LineHeightMultiple, number(10.0)),
            (P::MaxLineBoxHeight, px(30.0))
        ]),
        60.0
    );
}

#[test]
fn each_box_multiplies_the_normal_line_height_of_its_own_font() {
    use sm::StyleProperty as P;
    let line = |font: f64, factor: Option<f64>| {
        let mut inner = element("inner", "div", vec![text("copy", "aa")]);
        inner.style.push(declaration(P::FontSize, px(font)));
        let mut root = element("root", "div", vec![sm::Node::Element(inner)]);
        root.style.push(declaration(P::FontSize, px(10.0)));
        if let Some(value) = factor {
            root.style
                .push(declaration(P::LineHeightMultiple, number(value)));
        }
        box_by_id(&layout_test_tree(root), "inner").height
    };
    // The inner box inherits the factor, not the parent's height.
    assert_eq!(line(20.0, Some(2.0)), line(20.0, None) * 2.0);
    assert_eq!(line(40.0, Some(2.0)), line(40.0, None) * 2.0);
}

#[test]
fn an_android_line_height_stands_between_the_lines() {
    use sm::StyleProperty as P;
    let between = || {
        (
            P::LineHeightMode,
            sm::StyleValue::Keyword {
                value: "between".to_owned(),
            },
        )
    };
    let normal = two_lines(&[]);
    // Two lines have one place between them.
    assert_eq!(
        two_lines(&[(P::LineHeightMultiple, number(1.5)), between()]),
        normal * 1.25
    );
    assert_eq!(
        two_lines(&[(P::LineHeight, px(normal / 2.0 + 7.0)), between()]),
        normal + 7.0
    );
    assert_eq!(two_lines(&[between()]), normal);
}
