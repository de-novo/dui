//! List markers, counters and counter styles.

use crate::support::cases::expand;
use crate::support::model::{
    class, close_static_document, element, element_with_props, location, model, model_components,
    nested_target,
};
use crate::support::rules::{rule, width_rule};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn list_style_type_inherits_from_the_list_to_items() {
    let item = element("item@0", "li", "item", vec![], vec![]);
    let list = element("list@0", "ul", "list", vec![item], vec![]);
    let root = element("root@0", "section", "shell", vec![list], vec![]);
    let dummy = width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    );
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let item = nested_target(&expanded.model, &[0, 0]);
    let value = item
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ListStyleType)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(value, Some(sm::StyleValue::Keyword { value }) if value == "disc"),
        "the UA list-style-type disc must inherit from the ul onto the li: {item:#?}"
    );
}

#[test]
fn author_list_style_type_none_wins_and_inherits() {
    let none_rule = rule(
        "r-none",
        ".list",
        json!({"compounds":[class(&["list"])]}),
        ([0, 1, 0], None, 1, false),
        "list-style-type",
        vec![json!({"cssProperty":"list-style-type","value":{"kind":"keyword","value":"none"}})],
        json!(null),
    );
    let item = element("item@0", "li", "item", vec![], vec![]);
    let list = element("list@0", "ul", "list", vec![item], vec![]);
    let root = element("root@0", "section", "shell", vec![list], vec![]);
    let expanded = expand(&model(root, vec![none_rule], vec![]), Some(800.0));
    let item = nested_target(&expanded.model, &[0, 0]);
    let value = item
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ListStyleType)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(value, Some(sm::StyleValue::Keyword { value }) if value == "none"),
        "author none beats the UA disc and inherits onto the li: {item:#?}"
    );
}

fn marker_source(root: Value, css: &str) -> sm::SourceModel {
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("parse css");
    let mut source = model_components(
        vec![json!({"id":"root","name":"root","location":location(),"root":root})],
        vec![],
        vec![],
    );
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
    close_static_document(&mut source);
    source
}

fn marker_collect_li(node: &sm::Node, out: &mut Vec<sm::ListMarker>) {
    if let sm::Node::Element(element) = node {
        if element.tag == "li"
            && let Some(marker) = &element.marker
        {
            out.push(marker.as_ref().clone());
        }
        for child in &element.children {
            marker_collect_li(child, out);
        }
    }
}

fn expanded_li_markers(source: &sm::SourceModel) -> Vec<sm::ListMarker> {
    let expanded = expand(source, Some(800.0));
    let mut out = Vec::new();
    marker_collect_li(&expanded.model.components[0].root, &mut out);
    out
}

#[test]
fn list_markers_resolve_html_counters_and_predefined_styles() {
    let first = element_with_props("first@0", "li", json!({}), vec![]);
    let second = element_with_props("second@0", "li", json!({}), vec![]);
    let ordered = element_with_props(
        "ordered@0",
        "ol",
        json!({"start":{"kind":"literal","value":"4"}}),
        vec![first, second],
    );
    let bullet = element_with_props("bullet@0", "li", json!({}), vec![]);
    let unordered = element_with_props("unordered@0", "ul", json!({}), vec![bullet]);
    let root = element("root@0", "main", "root", vec![ordered, unordered], vec![]);
    let source = marker_source(root, ".root { font-family: Arial; }");

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 3, "{markers:#?}");
    let first = markers[0].clone();
    assert_eq!(first.position, sm::ListMarkerPosition::Outside);
    assert_eq!(
        first.content,
        sm::ListMarkerContent::Text {
            text: "4. ".into(),
            counter_style: Some("decimal".into()),
        }
    );
    assert!(
        matches!(first.font, sm::ListMarkerFont::Resolved(_)),
        "plain HTML list markers need a resolved font: {first:#?}"
    );
    let serialized = serde_json::to_value(&first).expect("serialize marker");
    assert!(serialized["content"].get("counterStyle").is_some());
    assert!(serialized["content"].get("counter_style").is_none());
    assert!(serialized["font"].get("letterSpacing").is_some());
    assert!(serialized["font"].get("letter_spacing").is_none());

    let second = markers[1].clone();
    assert_eq!(
        second.content,
        sm::ListMarkerContent::Text {
            text: "5. ".into(),
            counter_style: Some("decimal".into()),
        }
    );
    let bullet = markers[2].clone();
    assert_eq!(
        bullet.content,
        sm::ListMarkerContent::Text {
            text: "\u{2022} ".into(),
            counter_style: Some("disc".into()),
        }
    );
}

#[test]
fn string_list_style_type_is_the_exact_marker_text() {
    let item = element("item@0", "li", "string", vec![], vec![]);
    let list = element_with_props("list@0", "ul", json!({}), vec![item]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .string { list-style-type: \"Note: \"; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 1, "{markers:#?}");
    assert_eq!(
        markers[0].content,
        sm::ListMarkerContent::Text {
            text: "Note: ".into(),
            counter_style: None,
        }
    );
}

#[test]
fn predefined_counter_style_names_lowercase_on_parse() {
    let item = element("item@0", "li", "mixed", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![item]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .mixed { list-style-type: LoWeR-AlPhA; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 1, "{markers:#?}");
    assert_eq!(
        markers[0].content,
        sm::ListMarkerContent::Text {
            text: "a. ".into(),
            counter_style: Some("lower-alpha".into()),
        }
    );
}

#[test]
fn list_markers_follow_type_none_alpha_and_marker_content_font_rules() {
    let none = element("none@0", "li", "plain", vec![], vec![]);
    let alpha_a = element("alpha-a@0", "li", "alpha", vec![], vec![]);
    let alpha_b = element("alpha-b@0", "li", "alpha", vec![], vec![]);
    let custom = element("custom@0", "li", "custom", vec![], vec![]);
    let sized = element("sized@0", "li", "sized", vec![], vec![]);
    let list = element_with_props(
        "list@0",
        "ol",
        json!({}),
        vec![none, alpha_a, alpha_b, custom, sized],
    );
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .plain { list-style-type: none; }\n\
         .alpha { list-style-type: lower-alpha; }\n\
         .custom::marker { content: \"*\"; }\n\
         .sized::marker { font-size: 24px; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 5, "{markers:#?}");
    assert_eq!(markers[0].content, sm::ListMarkerContent::None);
    assert_eq!(
        markers[1].content,
        sm::ListMarkerContent::Text {
            text: "b. ".into(),
            counter_style: Some("lower-alpha".into()),
        }
    );
    assert_eq!(
        markers[2].content,
        sm::ListMarkerContent::Text {
            text: "c. ".into(),
            counter_style: Some("lower-alpha".into()),
        }
    );
    assert_eq!(
        markers[3].content,
        sm::ListMarkerContent::Text {
            text: "*".into(),
            counter_style: None,
        }
    );
    let sized = markers[4].clone();
    let sm::ListMarkerFont::Resolved(font) = &sized.font else {
        panic!("::marker font-size must resolve: {sized:#?}");
    };
    let size = &font.size;
    assert_eq!(
        size,
        &sm::StyleValue::Length {
            value: 24.0,
            unit: sm::LengthUnit::Px
        }
    );
}

#[test]
fn marker_content_url_becomes_a_content_image_and_list_style_image_does_not() {
    let content = element("content@0", "li", "content", vec![], vec![]);
    let styled = element("styled@0", "li", "styled", vec![], vec![]);
    let gradient = element("gradient@0", "li", "gradient", vec![], vec![]);
    // A string with a multi-byte character at byte 4 followed by a counter (Chrome draws
    // "😀 1") is not a url() and must not stop the cascade.
    let emoji = element("emoji@0", "li", "emoji", vec![], vec![]);
    let list = element_with_props(
        "list@0",
        "ul",
        json!({}),
        vec![content, styled, gradient, emoji],
    );
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .content::marker { content: url(images/dot.png); }\n\
         .styled { list-style-image: url(images/dot.png); }\n\
         .gradient::marker { content: linear-gradient(red, blue); }\n\
         .emoji::marker { content: \"😀 \" counter(list-item); }",
    );
    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 4, "{markers:#?}");
    assert!(
        !matches!(markers[3].content, sm::ListMarkerContent::Image { .. }),
        "{markers:#?}"
    );
    let image_of = |content: &sm::ListMarkerContent| match content {
        sm::ListMarkerContent::Image {
            image,
            from_content,
        } => match image.as_ref() {
            sm::StyleValue::Image {
                paint: sm::FillPaint::Image { reference, .. },
                ..
            } => Some((format!("{reference:?}"), *from_content)),
            _ => None,
        },
        _ => None,
    };
    let content = image_of(&markers[0].content);
    assert!(
        content
            .as_ref()
            .is_some_and(|(reference, from)| reference.contains("images/dot.png") && *from),
        "{markers:#?}"
    );
    let styled = image_of(&markers[1].content);
    assert!(
        styled.as_ref().is_some_and(|(_, from)| !*from),
        "{markers:#?}"
    );
    assert!(
        matches!(markers[2].content, sm::ListMarkerContent::Unresolved { .. }),
        "{markers:#?}"
    );
}

#[test]
fn spec_allowed_but_unmodeled_marker_properties_keep_the_font_unresolved() {
    let animated = element("animated@0", "li", "animated", vec![], vec![]);
    let combined = element("combined@0", "li", "combined", vec![], vec![]);
    let synthesis = element("synthesis@0", "li", "synthesis", vec![], vec![]);
    let shorthand = element("shorthand@0", "li", "shorthand", vec![], vec![]);
    let list = element_with_props(
        "list@0",
        "ol",
        json!({}),
        vec![animated, combined, synthesis, shorthand],
    );
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         @keyframes marker-pulse { to { font-size: 24px; } }\n\
         .animated::marker { animation: marker-pulse 1s; }\n\
         .combined::marker { text-combine-upright: all; }\n\
         .synthesis::marker { font-synthesis: none; }\n\
         .shorthand::marker { font: 20px Arial; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 4, "{markers:#?}");
    for (index, property) in [
        "animation",
        "text-combine-upright",
        "font-synthesis",
        "font",
    ]
    .into_iter()
    .enumerate()
    {
        let sm::ListMarkerFont::Unresolved { reason } = &markers[index].font else {
            panic!("::marker {property} must not be silently dropped: {markers:#?}");
        };
        assert!(
            reason.contains(property),
            "item {index} reason must name {property}: {reason}"
        );
    }
}

#[test]
fn marker_color_css_wide_keywords_do_not_invent_paint() {
    let initial = element("initial@0", "li", "initial", vec![], vec![]);
    let inherit = element("inherit@0", "li", "inherit", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![initial, inherit]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .initial::marker { color: initial; }\n\
         .inherit::marker { color: inherit; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 2, "{markers:#?}");
    assert!(
        matches!(
            &markers[0].color,
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("::marker color initial is not proven")
        ),
        "initial marker color must stay unresolved: {markers:#?}"
    );
    assert_eq!(
        markers[1].color, None,
        "inherited marker color stays implicit on the originating element: {markers:#?}"
    );
}

#[test]
fn reversed_lists_and_li_values_drive_list_item_counters() {
    let first = element_with_props("first@0", "li", json!({}), vec![]);
    let second = element_with_props("second@0", "li", json!({}), vec![]);
    let valued = element_with_props(
        "valued@0",
        "li",
        json!({"value":{"kind":"literal","value":"2"}}),
        vec![],
    );
    let after = element_with_props("after@0", "li", json!({}), vec![]);
    let ordered = element_with_props(
        "ordered@0",
        "ol",
        json!({
            "reversed":{"kind":"literal","value":true},
            "start":{"kind":"literal","value":"5"},
        }),
        vec![first, second, valued, after],
    );
    let root = element_with_props("root@0", "main", json!({}), vec![ordered]);
    let source = marker_source(root, ".unused { color: red; }");
    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 4, "{markers:#?}");
    for (index, text) in ["5. ", "4. ", "2. ", "1. "].into_iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn nested_list_item_counters_keep_outer_and_inner_scopes() {
    let first = element("first@0", "li", "item", vec![], vec![]);
    let nested_first = element("nested-first@0", "li", "item", vec![], vec![]);
    let nested_second = element("nested-second@0", "li", "item", vec![], vec![]);
    let nested = element_with_props(
        "nested@0",
        "ol",
        json!({}),
        vec![nested_first, nested_second],
    );
    let second = element("second@0", "li", "item", vec![nested], vec![]);
    let third = element("third@0", "li", "item", vec![], vec![]);
    let outer = element_with_props("outer@0", "ol", json!({}), vec![first, second, third]);
    let root = element("root@0", "main", "root", vec![outer], vec![]);
    let source = marker_source(root, ".root { font-family: Arial; }");

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 5, "{markers:#?}");
    for (index, text) in ["1. ", "2. ", "1. ", "2. ", "3. "].into_iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn reversed_list_item_count_skips_display_none_subtrees() {
    let first = element("first@0", "li", "visible", vec![], vec![]);
    let hidden_item = element("hidden-item@0", "li", "hidden-item", vec![], vec![]);
    let hidden = element("hidden@0", "div", "hidden", vec![hidden_item], vec![]);
    let second = element("second@0", "li", "visible", vec![], vec![]);
    let ordered = element_with_props(
        "ordered@0",
        "ol",
        json!({"reversed":{"kind":"literal","value":true}}),
        vec![first, hidden, second],
    );
    let root = element("root@0", "main", "root", vec![ordered], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .hidden { display: none; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 2, "{markers:#?}");
    for (index, text) in ["2. ", "1. "].into_iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn list_item_counter_reset_on_a_list_item_does_not_replace_the_ancestor_counter() {
    let first = element("first@0", "li", "item", vec![], vec![]);
    let reset = element("reset@0", "li", "item reset", vec![], vec![]);
    let third = element("third@0", "li", "item", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![first, reset, third]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .reset { counter-reset: list-item 5; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 3, "{markers:#?}");
    for (index, text) in ["1. ", "6. ", "2. "].into_iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn list_item_counter_reset_replaces_counters_from_any_previous_sibling() {
    let first = element("first@0", "li", "item", vec![], vec![]);
    let reset_a = element("reset-a@0", "li", "item reset-a", vec![], vec![]);
    let middle = element("middle@0", "li", "item", vec![], vec![]);
    let reset_b = element("reset-b@0", "li", "item reset-b", vec![], vec![]);
    let last = element("last@0", "li", "item", vec![], vec![]);
    let group = element(
        "group@0",
        "div",
        "group",
        vec![first, reset_a, middle, reset_b, last],
        vec![],
    );
    let root = element("root@0", "main", "root", vec![group], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .item { list-style-type: decimal; }\n\
         .reset-a { counter-reset: list-item 5; }\n\
         .reset-b { counter-reset: list-item 10; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 5, "{markers:#?}");
    for (index, text) in ["1. ", "6. ", "7. ", "11. ", "12. "]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn symbolic_marker_text_does_not_depend_on_the_numeric_counter() {
    let item = element("item@0", "li", "bullet", vec![], vec![]);
    let list = element_with_props(
        "list@0",
        "ol",
        json!({"start":{"kind":"literal","value":"not-an-integer"}}),
        vec![item],
    );
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .bullet { list-style-type: disc; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 1, "{markers:#?}");
    assert_eq!(
        markers[0].content,
        sm::ListMarkerContent::Text {
            text: "\u{2022} ".into(),
            counter_style: Some("disc".into()),
        }
    );
}

#[test]
fn explicit_counter_increment_and_set_drive_list_item_counters() {
    let step_items: Vec<_> = (0..3)
        .map(|index| element(&format!("step{index}@0"), "li", "step", vec![], vec![]))
        .collect();
    let set_items: Vec<_> = (0..3)
        .map(|index| {
            element(
                &format!("set{index}@0"),
                "li",
                if index == 1 { "set-value" } else { "plain-set" },
                vec![],
                vec![],
            )
        })
        .collect();
    let step_list = element_with_props("step-list@0", "ol", json!({}), step_items);
    let set_list = element_with_props("set-list@0", "ol", json!({}), set_items);
    let root = element("root@0", "main", "root", vec![step_list, set_list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .step { counter-increment: list-item 2; }\n\
         .set-value { counter-set: list-item 10; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 6, "{markers:#?}");
    for (index, text) in ["2. ", "4. ", "6. ", "1. ", "10. ", "11. "]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn display_none_descendants_do_not_drive_list_item_counters() {
    let first = element("first@0", "li", "visible", vec![], vec![]);
    let hidden_item = element("hidden-item@0", "div", "hidden-item", vec![], vec![]);
    let hidden = element("hidden@0", "li", "hidden", vec![hidden_item], vec![]);
    let second = element("second@0", "li", "visible", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![first, hidden, second]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .hidden { display: none; }\n\
         .hidden-item { display: list-item; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 2, "{markers:#?}");
    assert_eq!(
        markers[1].content,
        sm::ListMarkerContent::Text {
            text: "2. ".into(),
            counter_style: Some("decimal".into()),
        }
    );
}

#[test]
fn display_contents_descendants_still_drive_list_item_counters() {
    let first = element("first@0", "li", "visible", vec![], vec![]);
    let contents_item = element("contents-item@0", "div", "contents-item", vec![], vec![]);
    let contents = element("contents@0", "li", "contents", vec![contents_item], vec![]);
    let second = element("second@0", "li", "visible", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![first, contents, second]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .contents { display: contents; }\n\
         .contents-item { display: list-item; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 2, "{markers:#?}");
    assert_eq!(
        markers[1].content,
        sm::ListMarkerContent::Text {
            text: "3. ".into(),
            counter_style: Some("decimal".into()),
        }
    );
}

#[test]
fn predefined_counter_styles_follow_counter_styles_3_ranges_suffixes_and_fallbacks() {
    let cases: [(&str, i64, &str); 48] = [
        ("decimal-leading-zero", -5, "-5. "),
        ("decimal-leading-zero", 5, "05. "),
        ("decimal-leading-zero", 105, "105. "),
        ("lower-alpha", 27, "aa. "),
        ("lower-alpha", 0, "0. "),
        ("lower-alpha", -1, "-1. "),
        ("hiragana", 1, "あ、"),
        ("hiragana", 48, "ん、"),
        ("hiragana", 49, "ああ、"),
        ("hiragana", 0, "0、"),
        ("hiragana", -1, "-1、"),
        ("hiragana-iroha", 1, "い、"),
        ("katakana", 1, "ア、"),
        ("katakana-iroha", 1, "イ、"),
        ("cjk-decimal", 0, "〇、"),
        ("cjk-decimal", 10, "一〇、"),
        ("cjk-decimal", -1, "-1、"),
        ("arabic-indic", -1, "-١. "),
        ("arabic-indic", 1234567890, "١٢٣٤٥٦٧٨٩٠. "),
        ("bengali", 1234567890, "১২৩৪৫৬৭৮৯০. "),
        ("cambodian", 1234567890, "១២៣៤៥៦៧៨៩០. "),
        ("devanagari", 1234567890, "१२३४५६७८९०. "),
        ("gujarati", 1234567890, "૧૨૩૪૫૬૭૮૯૦. "),
        ("gurmukhi", 1234567890, "੧੨੩੪੫੬੭੮੯੦. "),
        ("kannada", 1234567890, "೧೨೩೪೫೬೭೮೯೦. "),
        ("lao", 1234567890, "໑໒໓໔໕໖໗໘໙໐. "),
        ("malayalam", 1234567890, "൧൨൩൪൫൬൭൮൯൦. "),
        ("mongolian", 1234567890, "᠑᠒᠓᠔᠕᠖᠗᠘᠙᠐. "),
        ("myanmar", 1234567890, "၁၂၃၄၅၆၇၈၉၀. "),
        ("oriya", 1234567890, "୧୨୩୪୫୬୭୮୯୦. "),
        ("persian", 1234567890, "۱۲۳۴۵۶۷۸۹۰. "),
        ("tamil", 1234567890, "௧௨௩௪௫௬௭௮௯௦. "),
        ("telugu", 1234567890, "౧౨౩౪౫౬౭౮౯౦. "),
        ("thai", 1234567890, "๑๒๓๔๕๖๗๘๙๐. "),
        ("tibetan", 1234567890, "༡༢༣༤༥༦༧༨༩༠. "),
        ("cjk-decimal", 1234567890, "一二三四五六七八九〇、"),
        ("lower-roman", 3999, "mmmcmxcix. "),
        ("lower-roman", 4000, "4000. "),
        ("upper-roman", 2024, "MMXXIV. "),
        ("upper-armenian", 100, "Ճ. "),
        ("upper-armenian", 9999, "ՔՋՂԹ. "),
        ("upper-armenian", 10000, "10000. "),
        ("lower-armenian", 100, "ճ. "),
        ("georgian", 19999, "ჵჰშჟთ. "),
        ("georgian", 20000, "20000. "),
        ("hebrew", 15, "טו. "),
        ("hebrew", 10999, "י׳תתקצט. "),
        ("hebrew", 11000, "11000. "),
    ];
    let mut lists = Vec::new();
    let mut css = String::from(".root { font-family: Arial; }\n");
    for (index, (style_name, value, _)) in cases.iter().enumerate() {
        let class = format!("c{index}");
        let mut item = element_with_props(
            &format!("item{index}@0"),
            "li",
            json!({"value":{"kind":"literal","value":value.to_string()}}),
            vec![],
        );
        item["props"]["className"] = json!({"kind":"literal","value":class});
        lists.push(element_with_props(
            &format!("list{index}@0"),
            "ol",
            json!({}),
            vec![item],
        ));
        css.push_str(&format!(".c{index} {{ list-style-type: {style_name}; }}\n"));
    }
    let root = element("root@0", "main", "root", lists, vec![]);
    let source = marker_source(root, &css);
    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), cases.len(), "{markers:#?}");
    for (index, (style_name, _, expected)) in cases.iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: (*expected).into(),
                counter_style: Some((*style_name).into()),
            },
            "{style_name} case {index}"
        );
    }
}
