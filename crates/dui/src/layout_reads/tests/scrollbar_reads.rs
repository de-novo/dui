//! Reads of boxes with scrollbars, against values Chrome gave.

use super::*;
use crate::layout_reads::measurement_boxes;
use dui_layout::BoxTree;
use serde_json::{Map, json};

fn scrollbar_measurement_fixture(unresolved: bool) -> (Map<String, Value>, Vec<Value>) {
    scrollbar_measurement_fixture_with_edges(
        unresolved,
        dui_layout::EdgeSizes {
            left: 0.0,
            top: 0.0,
            right: 15.0,
            bottom: 15.0,
        },
    )
}

fn scrollbar_measurement_fixture_with_edges(
    unresolved: bool,
    scrollbar: dui_layout::EdgeSizes,
) -> (Map<String, Value>, Vec<Value>) {
    let mut target = element("target", "div", vec![]);
    xpath(&mut target, "/html[1]/body[1]/div[1]");
    let mut body = element("body", "body", vec![sm::Node::Element(target)]);
    xpath(&mut body, "/html[1]/body[1]");
    let mut html = element("html", "html", vec![sm::Node::Element(body)]);
    xpath(&mut html, "/html[1]");
    let root = sm::Node::Element(html);

    let mut target_box = test_box("target", "div", 20.0, 30.0, 142.0, 134.0, vec![]);
    target_box.border = dui_layout::EdgeSizes {
        left: 9.0,
        top: 3.0,
        right: 5.0,
        bottom: 7.0,
    };
    target_box.padding = dui_layout::EdgeSizes {
        left: 16.0,
        top: 10.0,
        right: 12.0,
        bottom: 14.0,
    };
    target_box.scrollbar = scrollbar;
    // Unproven classic scroll-indicator space is axis-scoped fact evidence, never a
    // whole-box unresolved entry: the outer border box does not depend on it.
    let axis_unknowns = if unresolved {
        vec!["scrollbarWidth: scrollbar type is not proven by the environment".to_owned()]
    } else {
        Vec::new()
    };
    let body_box = test_box("body", "body", 0.0, 0.0, 200.0, 200.0, vec![target_box]);
    let html_box = test_box("html", "html", 0.0, 0.0, 200.0, 200.0, vec![body_box]);
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: dui_layout::Size2 {
            width: 200.0,
            height: 200.0,
        },
        root: html_box,
    };
    // The gutter evidence only applies to scroll containers, so the fixture target
    // is one: both overflow axes sit in the scrolling keywords.
    let facts = LayoutFacts::from([
        ("html".into(), fact("block")),
        ("body".into(), fact("block")),
        (
            "target".into(),
            NodeLayoutFacts {
                display: Some("block".to_owned()),
                overflow_x: Some("auto".to_owned()),
                overflow_y: Some("auto".to_owned()),
                scrollbar_inline_unknowns: axis_unknowns.clone(),
                scrollbar_block_unknowns: axis_unknowns.clone(),
                ..Default::default()
            },
        ),
    ]);
    measurement_boxes(
        measurement_elements_with_report(&root, None, None, None),
        &tree,
        &facts,
        &Default::default(),
        true,
        None,
        &Default::default(),
    )
}

#[test]
fn proven_scrollbar_gutters_reduce_client_and_resize_measurements() {
    let (boxes, unresolved) = scrollbar_measurement_fixture(false);
    assert!(unresolved.is_empty(), "{unresolved:?}");
    let target = &boxes["/html[1]/body[1]/div[1]"];
    assert_eq!(target["clientWidth"], json!(113.0), "{target:#?}");
    assert_eq!(target["clientHeight"], json!(109.0), "{target:#?}");
    assert_eq!(target["clientLeft"], json!(9.0), "{target:#?}");
    assert_eq!(target["clientTop"], json!(3.0), "{target:#?}");
    assert_eq!(target["resize"]["contentWidth"], json!(85.0), "{target:#?}");
    assert_eq!(
        target["resize"]["contentHeight"],
        json!(85.0),
        "{target:#?}"
    );
}

#[test]
fn unproven_scrollbar_gutter_scopes_to_content_box_measurements() {
    let (boxes, unresolved) = scrollbar_measurement_fixture(true);
    // The outer border box and every metric that does not depend on the content-box
    // size stay proven; only the axis-affected content-box measurements are unknown.
    assert!(unresolved.is_empty(), "{unresolved:#?}");
    let target = &boxes["/html[1]/body[1]/div[1]"];
    assert_eq!(target["offsetWidth"], json!(142.0), "{target:#?}");
    assert_eq!(target["offsetHeight"], json!(134.0), "{target:#?}");
    assert_eq!(target["width"], json!(142.0), "{target:#?}");
    assert_eq!(target["height"], json!(134.0), "{target:#?}");
    assert!(target.get("clientWidth").is_none(), "{target:#?}");
    assert!(target.get("clientHeight").is_none(), "{target:#?}");
    for metric in ["clientWidth", "clientHeight"] {
        let reasons = &target["unprovenMetrics"][metric];
        assert!(
            reasons.as_array().is_some_and(|reasons| {
                reasons.iter().any(|reason| {
                    reason
                        .as_str()
                        .is_some_and(|reason| reason.contains("scrollbar type is not proven"))
                })
            }),
            "{metric}: {target:#?}"
        );
    }
}

#[test]
fn proven_left_scrollbar_gutter_counts_in_client_left() {
    let (boxes, unresolved) = scrollbar_measurement_fixture_with_edges(
        false,
        dui_layout::EdgeSizes {
            left: 15.0,
            top: 0.0,
            right: 15.0,
            bottom: 0.0,
        },
    );
    assert!(unresolved.is_empty(), "{unresolved:?}");
    let target = &boxes["/html[1]/body[1]/div[1]"];
    assert_eq!(target["clientLeft"], json!(24.0), "{target:#?}");
    assert_eq!(target["clientWidth"], json!(98.0), "{target:#?}");
    assert_eq!(target["resize"]["contentWidth"], json!(70.0), "{target:#?}");
    assert_eq!(
        target["resize"]["contentHeight"],
        json!(100.0),
        "{target:#?}"
    );
}

/// The seven scroll containers of the committed `1585.html` probe page, mirrored
/// exactly: three overflowing `overflow: scroll` containers at each `scrollbar-width`
/// keyword, three `overflow: hidden` containers at each `scrollbar-gutter` value, and
/// one overflowing pair-colored container, in the probe page's document order.
/// Positions and xpaths follow the page's own structure so the committed Chrome
/// reference values compare element for element. The gutter cases use `hidden` so
/// presence follows the computed style alone (per css-overflow-3 the gutter is
/// present for `hidden`+`stable`, absent for `hidden`+`auto`): content-overflow
/// dependent presence is reported unknown by design and cannot carry reference
/// geometry.
fn scrollbar_chrome_probe_model(environment: sm::ScrollbarEnvironment) -> sm::SourceModel {
    use sm::StyleProperty as P;
    let mut body_children = Vec::new();
    for (index, (id, overflow, width, gutter, pair, percent_child)) in [
        ("wauto", "scroll", Some("auto"), None, false, false),
        ("wthin", "scroll", Some("thin"), None, false, false),
        ("wnone", "scroll", Some("none"), None, false, false),
        ("gauto", "hidden", None, Some("auto"), false, true),
        ("gstable", "hidden", None, Some("stable"), false, true),
        (
            "gboth",
            "hidden",
            None,
            Some("stable both-edges"),
            false,
            true,
        ),
        ("colorpair", "scroll", Some("auto"), None, true, false),
    ]
    .into_iter()
    .enumerate()
    {
        let container_xpath = format!("/html[1]/body[1]/div[{}]", index + 1);
        let mut child = element(&format!("{id}-child"), "div", vec![]);
        xpath(&mut child, &format!("{container_xpath}/div[1]"));
        px_style(
            &mut child,
            P::Height,
            if percent_child { 20.0 } else { 120.0 },
        );
        if percent_child {
            child.style.push(sm::StyleDeclaration {
                important: None,
                property: P::Width,
                value: sm::StyleValue::Length {
                    value: 100.0,
                    unit: sm::LengthUnit::Percent,
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Inline,
                    text: "width:100%".to_owned(),
                    location: location(),
                },
            });
        } else {
            px_style(&mut child, P::Width, 140.0);
        }
        let mut container = element(id, "div", vec![sm::Node::Element(child)]);
        xpath(&mut container, &container_xpath);
        px_style(&mut container, P::Width, 100.0);
        px_style(&mut container, P::Height, 100.0);
        keyword_style(&mut container, P::OverflowX, "overflow-x", overflow);
        keyword_style(&mut container, P::OverflowY, "overflow-y", overflow);
        keyword_style(&mut container, P::Position, "position", "relative");
        if let Some(width) = width {
            keyword_style(&mut container, P::ScrollbarWidth, "scrollbar-width", width);
        }
        if let Some(gutter) = gutter {
            keyword_style(
                &mut container,
                P::ScrollbarGutter,
                "scrollbar-gutter",
                gutter,
            );
        }
        if pair {
            container.style.push(sm::StyleDeclaration {
                important: None,
                property: P::ScrollbarColor,
                value: sm::StyleValue::ScrollbarColor {
                    thumb: "#ff0000".to_owned(),
                    thumb_css: Some("rgb(255,0,0)".to_owned()),
                    track: "#0000ff".to_owned(),
                    track_css: Some("rgb(0,0,255)".to_owned()),
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Inline,
                    text: "scrollbar-color:rgb(255,0,0) rgb(0,0,255)".to_owned(),
                    location: location(),
                },
            });
        }
        body_children.push(sm::Node::Element(container));
    }
    let mut body = element("body", "body", body_children);
    xpath(&mut body, "/html[1]/body[1]");
    // The probe page zeroes the body margin; every other box keeps initial values.
    px_style(&mut body, P::MarginTop, 0.0);
    px_style(&mut body, P::MarginBottom, 0.0);
    px_style(&mut body, P::MarginStart, 0.0);
    px_style(&mut body, P::MarginEnd, 0.0);
    let mut html = element("html", "html", vec![sm::Node::Element(body)]);
    xpath(&mut html, "/html[1]");
    sm::SourceModel {
        schema_version: sm::SCHEMA_VERSION,
        extractor: sm::Extractor {
            name: "scrollbar-chrome-fixture".to_owned(),
            version: "0".to_owned(),
        },
        files: Vec::new(),
        screens: Vec::new(),
        components: vec![sm::Component {
            id: "probe".to_owned(),
            name: "Scrollbar probe".to_owned(),
            location: location(),
            slots: Vec::new(),
            root: sm::Node::Element(html),
        }],
        document_style: None,
        built_css_cascade: None,
        motion: Vec::new(),
        animations: Vec::new(),
        item_schemas: Vec::new(),
        session_reads: Vec::new(),
        session_writes: Vec::new(),
        fetch_reads: Vec::new(),
        tokens: Vec::new(),
        edges: Vec::new(),
        redirect_edges: Vec::new(),
        diagnostics: Vec::new(),
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        document_ancestry: Vec::new(),
        environment: Some(sm::ExpansionEnvironment {
            language: Some("en-US".to_owned()),
            language_source: sm::LanguageSource::State,
            font_minimums: None,
            scrollbar: Some(environment),
            safe_area: None,
        }),
        executed_document: None,
        text_selection: None,
    }
}

fn assert_reference_close(actual: &Value, expected: f64, label: String) {
    let value = actual.as_f64().unwrap_or(f64::NAN);
    assert!(
        (value - expected).abs() < 0.01,
        "{label}: expected {expected}, got {actual}"
    );
}

/// Lays out the mirrored probe model under one scroll-indicator environment and
/// compares every container's measurement reads and child geometry with the committed
/// Chrome reference values of that configuration.
fn assert_scrollbar_chrome_reference(reference_json: &str, environment: sm::ScrollbarEnvironment) {
    let reference: Value = serde_json::from_str(reference_json).expect("reference json");
    let model = scrollbar_chrome_probe_model(environment);
    let input = dui_layout::LayoutInput {
        component: "probe".to_owned(),
        width: 800.0,
        height: 600.0,
        root_font_size: None,
        font_scale: None,
        color_scheme: None,
        zoom: None,
    };
    let mut measurer = dui_layout::DeterministicTextMeasurer::default();
    let (tree, facts) = dui_layout::layout_model_with_facts(&model, &input, &mut measurer)
        .expect("scrollbar probe layout");
    let elements = measurement_elements_with_report(&model.components[0].root, None, None, None);
    let (boxes, unresolved) = measurement_boxes(
        elements,
        &tree,
        &facts,
        &Default::default(),
        true,
        None,
        &Default::default(),
    );
    assert!(unresolved.is_empty(), "{unresolved:#?}");
    let order = [
        "wauto",
        "wthin",
        "wnone",
        "gauto",
        "gstable",
        "gboth",
        "colorpair",
    ];
    let containers = reference["containers"].as_object().expect("containers");
    for (index, id) in order.into_iter().enumerate() {
        let expected = &containers[id];
        let container_xpath = format!("/html[1]/body[1]/div[{}]", index + 1);
        let child_xpath = format!("{container_xpath}/div[1]");
        let container = &boxes[&container_xpath];
        let child = &boxes[&child_xpath];
        for key in [
            "clientWidth",
            "clientHeight",
            "clientLeft",
            "clientTop",
            "offsetWidth",
            "offsetHeight",
            "scrollWidth",
            "scrollHeight",
        ] {
            assert_reference_close(
                &container[key],
                expected[key].as_f64().expect("reference number"),
                format!("{id} {key}"),
            );
        }
        assert_reference_close(
            &child["offsetWidth"],
            expected["childWidth"].as_f64().expect("reference number"),
            format!("{id} childWidth"),
        );
        assert_reference_close(
            &child["offsetHeight"],
            expected["childHeight"].as_f64().expect("reference number"),
            format!("{id} childHeight"),
        );
        assert_reference_close(
            &child["offsetLeft"],
            expected["childX"].as_f64().expect("reference number"),
            format!("{id} childX"),
        );
        assert_reference_close(
            &child["offsetTop"],
            expected["childY"].as_f64().expect("reference number"),
            format!("{id} childY"),
        );
    }
}

/// The classic configuration reserves proven thickness: `auto` 15px and `thin` 11px
/// on the probed platform build, recorded in the committed reference data.
#[test]
fn chrome_reference_scrollbar_geometry_and_reads_match_classic() {
    assert_scrollbar_chrome_reference(
        include_str!("../../../tests/fixtures/chrome-facts/1585.classic.chrome.json"),
        sm::ScrollbarEnvironment {
            kind: sm::ScrollbarType::Classic,
            auto_thickness: Some(15.0),
            thin_thickness: Some(11.0),
        },
    );
}

/// Overlay scroll indicators reserve no space at any width or gutter value.
#[test]
fn chrome_reference_scrollbar_geometry_and_reads_match_overlay() {
    assert_scrollbar_chrome_reference(
        include_str!("../../../tests/fixtures/chrome-facts/1585.overlay.chrome.json"),
        sm::ScrollbarEnvironment {
            kind: sm::ScrollbarType::Overlay,
            auto_thickness: None,
            thin_thickness: None,
        },
    );
}
