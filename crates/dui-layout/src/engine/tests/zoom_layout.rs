//! Zoom on elements and on the document around the component.

use super::*;

#[test]
fn zoom_scales_non_percentage_used_lengths_and_multiplies_through_nested_boxes() {
    let mut zoomed = element("zoomed", "div", Vec::new());
    for (property, value) in [
        (
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: 2.0 },
        ),
        (sm::StyleProperty::Width, px(100.0)),
        (sm::StyleProperty::Height, px(30.0)),
        (sm::StyleProperty::PaddingStart, px(10.0)),
        (sm::StyleProperty::PaddingEnd, px(10.0)),
        (sm::StyleProperty::PaddingTop, px(10.0)),
        (sm::StyleProperty::PaddingBottom, px(10.0)),
        (sm::StyleProperty::MarginStart, px(5.0)),
        (sm::StyleProperty::BorderStyle, keyword("solid")),
        (sm::StyleProperty::BorderWidth, px(1.0)),
    ] {
        zoomed.style.push(declaration(property, value));
    }
    let mut percent = element("percent-child", "div", Vec::new());
    percent.style.push(declaration(
        sm::StyleProperty::Width,
        length(50.0, sm::LengthUnit::Percent),
    ));
    percent
        .style
        .push(declaration(sm::StyleProperty::Height, px(10.0)));
    let mut em = element("em-child", "div", Vec::new());
    em.style.push(font_declaration(px(20.0), 20.0, 20.0));
    em.style.push(declaration(
        sm::StyleProperty::Width,
        length(2.0, sm::LengthUnit::Em),
    ));
    em.style.push(declaration(
        sm::StyleProperty::Height,
        length(1.0, sm::LengthUnit::Em),
    ));
    let mut nested = element("nested-zoom", "div", Vec::new());
    nested.style.push(declaration(
        sm::StyleProperty::Zoom,
        sm::StyleValue::Number { value: 1.5 },
    ));
    nested
        .style
        .push(declaration(sm::StyleProperty::Width, px(40.0)));
    nested
        .style
        .push(declaration(sm::StyleProperty::Height, px(10.0)));
    zoomed.children = vec![
        sm::Node::Element(percent),
        sm::Node::Element(em),
        sm::Node::Element(nested),
    ];
    let root = element("zoom-root", "div", vec![sm::Node::Element(zoomed)]);
    let model = test_model(root);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let (tree, facts) =
        layout_model_with_facts(&model, &input, &mut measurer).expect("zoom layout test model");
    let zoomed = box_by_id(&tree, "zoomed");
    assert!((zoomed.x - 10.0).abs() < 0.001, "{zoomed:?}");
    assert!((zoomed.width - 244.0).abs() < 0.001, "{zoomed:?}");
    assert!((zoomed.height - 104.0).abs() < 0.001, "{zoomed:?}");
    let percent = box_by_id(&tree, "percent-child");
    assert!((percent.x - 32.0).abs() < 0.001, "{percent:?}");
    assert!((percent.width - 100.0).abs() < 0.001, "{percent:?}");
    assert!((percent.height - 20.0).abs() < 0.001, "{percent:?}");
    let em = box_by_id(&tree, "em-child");
    assert!((em.width - 80.0).abs() < 0.001, "{em:?}");
    assert!((em.height - 40.0).abs() < 0.001, "{em:?}");
    let nested = box_by_id(&tree, "nested-zoom");
    assert!((nested.width - 120.0).abs() < 0.001, "{nested:?}");
    assert!((nested.height - 30.0).abs() < 0.001, "{nested:?}");
    for (id, expected) in [
        ("zoomed", 2.0),
        ("percent-child", 2.0),
        ("em-child", 2.0),
        ("nested-zoom", 3.0),
    ] {
        let actual = facts
            .get(id)
            .and_then(|fact| fact.effective_zoom)
            .unwrap_or(1.0);
        assert!((actual - expected).abs() < 0.001, "{id}: {actual}");
    }
}

fn zoom_document_style(root_zoom: f64, body_zoom: f64) -> sm::DocumentStyle {
    let element_style = |zoom| sm::DocumentElementStyle {
        style: vec![declaration(
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: zoom },
        )],
    };
    sm::DocumentStyle {
        root: Some(element_style(root_zoom)),
        body: Some(element_style(body_zoom)),
        ..Default::default()
    }
}

#[test]
fn document_shell_zoom_supplies_missing_component_ancestors_once() {
    let mut content = element("document-zoom-content", "div", Vec::new());
    content
        .style
        .push(declaration(sm::StyleProperty::Width, px(100.0)));
    let root = element(
        "document-zoom-root",
        "div",
        vec![sm::Node::Element(content)],
    );
    let mut model = test_model(root);
    model.document_style = Some(zoom_document_style(2.0, 1.5));
    let (tree, facts) = zoom_layout(&model);
    let content = box_by_id(&tree, "document-zoom-content");
    assert!((content.width - 300.0).abs() < 0.001, "{content:?}");
    let zoom = facts
        .get("document-zoom-content")
        .and_then(|fact| fact.effective_zoom)
        .expect("content zoom fact");
    assert!((zoom - 3.0).abs() < 0.001, "{zoom}");
}

#[test]
fn document_shell_zoom_does_not_apply_twice_inside_a_full_document() {
    let mut content = element("full-document-zoom-content", "div", Vec::new());
    content
        .style
        .push(declaration(sm::StyleProperty::Width, px(100.0)));
    let mut body = element(
        "full-document-zoom-body",
        "body",
        vec![sm::Node::Element(content)],
    );
    body.style.push(declaration(
        sm::StyleProperty::Zoom,
        sm::StyleValue::Number { value: 1.5 },
    ));
    let mut html = element(
        "full-document-zoom-html",
        "html",
        vec![sm::Node::Element(body)],
    );
    html.style.push(declaration(
        sm::StyleProperty::Zoom,
        sm::StyleValue::Number { value: 2.0 },
    ));
    let mut model = test_model(html);
    model.document_style = Some(zoom_document_style(2.0, 1.5));
    let (tree, facts) = zoom_layout(&model);
    let content = box_by_id(&tree, "full-document-zoom-content");
    assert!((content.width - 300.0).abs() < 0.001, "{content:?}");
    let zoom = facts
        .get("full-document-zoom-content")
        .and_then(|fact| fact.effective_zoom)
        .expect("content zoom fact");
    assert!((zoom - 3.0).abs() < 0.001, "{zoom}");
}

#[test]
fn zoom_scales_text_and_normal_line_height_without_scaling_the_inherited_font_twice() {
    let mut zoomed = element("zoomed-text", "div", vec![text("zoomed-text-run", "hello")]);
    zoomed.style.push(declaration(
        sm::StyleProperty::Zoom,
        sm::StyleValue::Number { value: 2.0 },
    ));
    zoomed.style.push(font_declaration(px(10.0), 10.0, 10.0));
    zoomed
        .style
        .push(declaration(sm::StyleProperty::Width, px(100.0)));
    let root = element("text-root", "div", vec![sm::Node::Element(zoomed)]);
    let tree = layout_test_tree(root);
    let zoomed = box_by_id(&tree, "zoomed-text");
    assert!((zoomed.width - 200.0).abs() < 0.001, "{zoomed:?}");
    let line = zoomed.text_lines.first().expect("zoomed text line");
    assert!((line.style.font.size - 20.0).abs() < 0.001, "{line:?}");
    assert!((line.height - 24.0).abs() < 0.001, "{line:?}");
}

#[test]
fn zoom_scales_replaced_element_attribute_and_natural_sizes() {
    fn literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }
    }
    let zoomed = |element: &mut sm::Element| {
        element.style.push(declaration(
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: 2.0 },
        ));
    };
    let mut attributed = element("zoomed-attribute-image", "img", Vec::new());
    attributed.props.insert("width".to_owned(), literal("11"));
    attributed.props.insert("height".to_owned(), literal("7"));
    zoomed(&mut attributed);
    let mut natural = element("zoomed-natural-image", "img", Vec::new());
    natural
        .props
        .insert("intrinsicWidth".to_owned(), literal("13"));
    natural
        .props
        .insert("intrinsicHeight".to_owned(), literal("5"));
    zoomed(&mut natural);
    let mut block_image = element("zoomed-block-image", "img", Vec::new());
    block_image.props.insert("width".to_owned(), literal("11"));
    block_image.props.insert("height".to_owned(), literal("7"));
    block_image
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("block")));
    zoomed(&mut block_image);
    let mut canvas = element("zoomed-canvas", "canvas", Vec::new());
    canvas
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("block")));
    zoomed(&mut canvas);
    let root = element(
        "replaced-zoom-root",
        "div",
        vec![
            sm::Node::Element(attributed),
            sm::Node::Element(natural),
            sm::Node::Element(block_image),
            sm::Node::Element(canvas),
        ],
    );
    let tree = layout_test_tree(root);
    let attributed = box_by_id(&tree, "zoomed-attribute-image");
    assert!((attributed.width - 22.0).abs() < 0.001, "{attributed:?}");
    assert!((attributed.height - 14.0).abs() < 0.001, "{attributed:?}");
    let natural = box_by_id(&tree, "zoomed-natural-image");
    assert!((natural.width - 26.0).abs() < 0.001, "{natural:?}");
    assert!((natural.height - 10.0).abs() < 0.001, "{natural:?}");
    let block_image = box_by_id(&tree, "zoomed-block-image");
    assert!((block_image.width - 22.0).abs() < 0.001, "{block_image:?}");
    assert!((block_image.height - 14.0).abs() < 0.001, "{block_image:?}");
    let canvas = box_by_id(&tree, "zoomed-canvas");
    assert!((canvas.width - 600.0).abs() < 0.001, "{canvas:?}");
    assert!((canvas.height - 300.0).abs() < 0.001, "{canvas:?}");
}
