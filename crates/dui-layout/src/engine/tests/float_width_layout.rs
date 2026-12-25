//! The width of boxes that fit contents with floats, and the limits of a picture on a line.

use super::*;
use sm::StyleProperty as P;

/// CSS 2.1 §10.3.5: a separator that floats before a word is on its line.
#[test]
fn a_float_beside_text_counts_in_the_width_of_the_box() {
    let item = |children| {
        layout_test_tree(sm::Element {
            children: vec![sm::Node::Element(styled(
                "item",
                "div",
                vec![(P::Display, keyword("block"))],
                children,
            ))],
            ..styled("row", "div", vec![(P::Display, keyword("flex"))], vec![])
        })
    };
    let mark = || {
        let style = vec![(P::Float, keyword("left")), (P::PaddingEnd, px(8.0))];
        sm::Node::Element(styled("mark", "span", style, vec![text("slash", "/")]))
    };
    let alone = box_by_id(&item(vec![text("a", "Widgets")]), "item").clone();
    let tree = item(vec![mark(), text("a", "Widgets")]);
    let (both, mark) = (box_by_id(&tree, "item"), box_by_id(&tree, "mark"));
    assert!(
        (both.width - alone.width - mark.width).abs() < 0.1,
        "{both:?}"
    );
    assert_eq!(both.height, alone.height);
}

/// CSS 2.1 §10.4: a share of the line stays inside limits in pixels, and the open side follows.
#[test]
fn a_picture_as_wide_as_its_line_keeps_its_limit_in_pixels() {
    let size = |limit: Vec<(P, sm::StyleValue)>| {
        let mut picture = element("picture", "svg", Vec::new());
        let view_box = serde_json::Value::String("0 0 200 50".to_owned());
        let view_box = sm::Expr::Literal { value: view_box };
        picture.props.insert("viewBox".to_owned(), view_box);
        let own = [
            (P::Display, keyword("inline-block")),
            (P::Width, length(100.0, sm::LengthUnit::Percent)),
            (P::Height, keyword("auto")),
        ];
        let style = own.into_iter().chain(limit);
        (picture.style).extend(style.map(|(property, value)| declaration(property, value)));
        let tree = layout_test_tree(styled(
            "host",
            "div",
            vec![(P::Width, px(300.0))],
            vec![text("before", " "), sm::Node::Element(picture)],
        ));
        let picture = box_by_id(&tree, "picture");
        (picture.width, picture.height)
    };
    assert_eq!(size(vec![]), (300.0, 75.0));
    assert_eq!(size(vec![(P::MaxWidth, px(120.0))]), (120.0, 30.0));
    assert_eq!(size(vec![(P::MinWidth, px(400.0))]), (400.0, 100.0));
    assert_eq!(size(vec![(P::MaxHeight, px(40.0))]), (300.0, 40.0));
}
