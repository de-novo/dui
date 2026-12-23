//! Reads of shapes inside SVG content.

use crate::layout_reads::{
    indexing::measurement_elements_with_report,
    measurement_boxes,
    rects::{VisualMatrix, VisualRect},
    svg::{
        element_bbox::svg_element_bbox, geometry::SvgRect, lengths::svg_numbers,
        path_bbox::svg_path_object_bbox, transforms::svg_attribute_transform_matrix,
        viewports::svg_viewport_matrix,
    },
    tests::{
        dependency_context, element, fact, keyword_style, length_style, literal, location, metric,
        test_box, xpath,
    },
};
use dui_core::source_model as sm;
use dui_layout::{BoxTree, LayoutFacts};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

fn translated_visual(x: f64, y: f64, width: f64, height: f64) -> VisualRect {
    VisualRect {
        x,
        y,
        width,
        height,
        matrix: Some(VisualMatrix {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: x,
            f: y,
        }),
    }
}

fn measurement_fixture(children: Vec<sm::Node>) -> (Map<String, Value>, Vec<Value>) {
    viewport_fixture(element("svg", "svg", children))
}

fn viewport_fixture(mut svg: sm::Element) -> (Map<String, Value>, Vec<Value>) {
    svg.props.insert("width".to_owned(), literal("100"));
    svg.props.insert("height".to_owned(), literal("100"));
    svg.props
        .insert("viewBox".to_owned(), literal("0 0 100 100"));
    xpath(&mut svg, "/svg[1]");
    let root = sm::Node::Element(element("root", "div", vec![sm::Node::Element(svg)]));
    let svg_box = test_box("svg", "svg", 20.0, 30.0, 100.0, 100.0, Vec::new());
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: dui_layout::Size2 {
            width: 200.0,
            height: 200.0,
        },
        root: test_box("root", "div", 0.0, 0.0, 200.0, 200.0, vec![svg_box]),
    };
    let mut facts = LayoutFacts::new();
    facts.insert("root".to_owned(), fact("block"));
    facts.insert("svg".to_owned(), fact("inline-block"));
    let visuals = BTreeMap::from([(
        "svg".to_owned(),
        Some(translated_visual(20.0, 30.0, 100.0, 100.0)),
    )]);
    measurement_boxes(
        measurement_elements_with_report(&root, None, None, None),
        &tree,
        &facts,
        &visuals,
        true,
        None,
        &Default::default(),
    )
}

#[test]
fn svg_path_object_bbox_solves_cubic_extrema() {
    // SVG 2 §8.10: the bbox encloses the curve edge, not merely its control points.
    let rect = svg_path_object_bbox("M0 0 C0 10 10 10 10 0")
        .expect("proven cubic")
        .expect("non-empty path");
    assert!((rect.x - 0.0).abs() < 0.001, "{rect:?}");
    assert!((rect.y - 0.0).abs() < 0.001, "{rect:?}");
    assert!((rect.width - 10.0).abs() < 0.001, "{rect:?}");
    assert!((rect.height - 7.5).abs() < 0.001, "{rect:?}");
    let relative = svg_path_object_bbox("m6 9 6 6 6-6")
        .expect("proven relative lines")
        .expect("non-empty path");
    assert_eq!(
        relative,
        SvgRect {
            x: 6.0,
            y: 9.0,
            width: 12.0,
            height: 6.0,
        }
    );
}

#[test]
fn svg_path_numbers_follow_compressed_decimal_and_exponent_grammar() {
    // SVG 2 §8.3.2 path numbers need no separator when a second decimal point or sign
    // starts the next number. Chrome's neutral-fixture bbox for `M0 0L10.5.5` is
    // (0,0,10.5,0.5); see issue-957 handoff evidence.
    let rect = svg_path_object_bbox("M0 0L10.5.5")
        .expect("compressed decimal path")
        .expect("non-empty path");
    assert!((rect.width - 10.5).abs() < 0.001, "{rect:?}");
    assert!((rect.height - 0.5).abs() < 0.001, "{rect:?}");
    let exponent = svg_path_object_bbox("M0 0L1e1 5e-1")
        .expect("exponent path")
        .expect("non-empty path");
    assert!((exponent.width - 10.0).abs() < 0.001, "{exponent:?}");
    assert!((exponent.height - 0.5).abs() < 0.001, "{exponent:?}");
    for invalid in ["M0 0L1e 1", "M0 0L. 1", "M0 0L1e999 1"] {
        assert!(svg_path_object_bbox(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn svg_arc_flags_end_before_the_first_coordinate_digit_or_decimal() {
    for (compact, separated) in [
        ("M0 0A8 8 0 014.7-7.6", "M0 0A8 8 0 0 1 4.7 -7.6"),
        ("M1 2a3 3 0 10.5.7", "M1 2a3 3 0 1 0 .5 .7"),
        ("M0 0A8 8 0 0 15e-1 2", "M0 0A8 8 0 0 1 0.5 2"),
        (
            "M2 2a3 3 0 01.4 2 4 4 0 114.2 3L0 0",
            "M2 2a3 3 0 0 1 .4 2 4 4 0 1 1 4.2 3L0 0",
        ),
        ("M0 0A2 2 0 010e400 2", "M0 0A2 2 0 0 1 0 2"),
    ] {
        let expected = svg_path_object_bbox(separated)
            .expect("valid separated arc")
            .expect("arc bounds");
        assert_eq!(
            svg_path_object_bbox(compact),
            Ok(Some(expected)),
            "{compact}"
        );
    }
    for invalid in [
        "02.5 1",
        "20.5 1",
        "-01 2 1",
        "0.5 2 1",
        "01e1 2",
        "01. 2",
        "01.5",
        "011e999 2",
    ] {
        assert!(
            svg_path_object_bbox(&format!("M0 0A3 3 0 {invalid}")).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn svg_path_arcs_use_exact_endpoint_parameterization() {
    // Chrome `getBBox` oracle for these neutral paths (issue-957 handoff):
    // semicircle (0,-50,100,50), reverse semicircle (0,0,100,50), rotated arc
    // (10,20,76.37086486816406,60.35685729980469), and compressed flags matching the
    // same semicircle.
    let assert_bbox = |data: &str, expected: (f64, f64, f64, f64)| {
        let rect = svg_path_object_bbox(data)
            .unwrap_or_else(|error| panic!("{data}: {error}"))
            .expect("non-empty path");
        for (actual, expected) in [
            (rect.x, expected.0),
            (rect.y, expected.1),
            (rect.width, expected.2),
            (rect.height, expected.3),
        ] {
            assert!(
                (actual - expected).abs() < 0.001,
                "{data}: actual {rect:?}, expected {expected:?}"
            );
        }
    };
    assert_bbox("M0 0 A50 50 0 0 1 100 0", (0.0, -50.0, 100.0, 50.0));
    assert_bbox("M0 0 A50 50 0 0 0 100 0", (0.0, 0.0, 100.0, 50.0));
    assert_bbox(
        "M10 20 A30 10 30 0 1 70 80",
        (10.0, 20.0, 76.37086486816406, 60.35685729980469),
    );
    assert_bbox("M0 0 A10 10 0 0 1 100 0", (0.0, -50.0, 100.0, 50.0));
    assert_bbox("M0 0A50 50 0 01100 0", (0.0, -50.0, 100.0, 50.0));
    assert!(svg_path_object_bbox("M0 0 A-1 1 0 0 1 10 0").is_err());
    assert!(svg_path_object_bbox("M0 0 A1 1 0 2 1 10 0").is_err());
}

#[test]
fn svg_element_bbox_applies_view_independent_shape_transform() {
    // SVG 2 §8.5 transform lists compose in document order; this neutral fixture uses only
    // axis-aligned translate/scale so transforming the object bbox is exact.
    let mut path = element("shape", "path", Vec::new());
    path.props.insert("d".to_owned(), literal("M1 2 L5 8"));
    path.props
        .insert("transform".to_owned(), literal("translate(3 4) scale(2)"));
    let rect = svg_element_bbox(&path, 0).expect("proven shape bbox");
    assert_eq!(
        rect,
        SvgRect {
            x: 5.0,
            y: 8.0,
            width: 8.0,
            height: 12.0,
        }
    );
}

#[test]
fn svg_never_rendered_sources_have_empty_boxes() {
    for tag in ["defs", "title", "marker", "pattern"] {
        let source = element("source", tag, Vec::new());
        assert_eq!(
            svg_element_bbox(&source, 0).expect("never-rendered source"),
            SvgRect::empty(),
            "{tag}"
        );
    }
}

#[test]
fn svg_measurement_matches_chrome_derived_basic_rects() {
    let mut rect = element("rect-el", "rect", Vec::new());
    rect.props.insert("x".to_owned(), literal("10"));
    rect.props.insert("y".to_owned(), literal("20"));
    rect.props.insert("width".to_owned(), literal("30"));
    rect.props.insert("height".to_owned(), literal("40"));
    xpath(&mut rect, "/svg[1]/rect[1]");
    let mut circle = element("circle-el", "circle", Vec::new());
    circle.props.insert("cx".to_owned(), literal("50"));
    circle.props.insert("cy".to_owned(), literal("50"));
    circle.props.insert("r".to_owned(), literal("10"));
    xpath(&mut circle, "/svg[1]/circle[1]");
    let mut path = element("path-el", "path", Vec::new());
    path.props
        .insert("d".to_owned(), literal("M0 0 C0 10 10 10 10 0"));
    xpath(&mut path, "/svg[1]/path[1]");
    let (boxes, unresolved) = measurement_fixture(vec![
        sm::Node::Element(rect),
        sm::Node::Element(circle),
        sm::Node::Element(path),
    ]);
    assert!(unresolved.is_empty(), "{unresolved:?}");
    let rect = boxes.get("/svg[1]/rect[1]").expect("rect box");
    assert_eq!(metric(rect, "x"), 30.0);
    assert_eq!(metric(rect, "y"), 50.0);
    assert_eq!(metric(rect, "width"), 30.0);
    assert_eq!(metric(rect, "height"), 40.0);
    let circle = boxes.get("/svg[1]/circle[1]").expect("circle box");
    assert_eq!(metric(circle, "x"), 60.0);
    assert_eq!(metric(circle, "y"), 70.0);
    assert_eq!(metric(circle, "width"), 20.0);
    assert_eq!(metric(circle, "height"), 20.0);
    let path = boxes.get("/svg[1]/path[1]").expect("path box");
    assert!((metric(path, "x") - 20.0).abs() < 0.001);
    assert!((metric(path, "y") - 30.0).abs() < 0.001);
    assert!((metric(path, "width") - 10.0).abs() < 0.001);
    assert!((metric(path, "height") - 7.5).abs() < 0.001);
}

#[test]
fn svg_measurement_applies_ancestor_transforms() {
    let mut path = element("path-el", "path", Vec::new());
    path.props.insert("d".to_owned(), literal("M1 2 L5 8"));
    path.props
        .insert("transform".to_owned(), literal("translate(3 4) scale(2)"));
    xpath(&mut path, "/svg[1]/g[1]/path[1]");
    let mut group = element("group", "g", vec![sm::Node::Element(path)]);
    group
        .props
        .insert("transform".to_owned(), literal("translate(10 20) scale(2)"));
    xpath(&mut group, "/svg[1]/g[1]");
    let (boxes, unresolved) = measurement_fixture(vec![sm::Node::Element(group)]);
    assert!(unresolved.is_empty(), "{unresolved:?}");
    for key in ["/svg[1]/g[1]", "/svg[1]/g[1]/path[1]"] {
        let rect = boxes.get(key).expect(key);
        assert!((metric(rect, "x") - 40.0).abs() < 0.001, "{key}: {rect}");
        assert!((metric(rect, "y") - 66.0).abs() < 0.001, "{key}: {rect}");
        assert!(
            (metric(rect, "width") - 16.0).abs() < 0.001,
            "{key}: {rect}"
        );
        assert!(
            (metric(rect, "height") - 24.0).abs() < 0.001,
            "{key}: {rect}"
        );
    }
}

#[test]
fn svg_measurement_empty_sources_do_not_expand_parent_boxes() {
    let mut inner = element("inner", "rect", Vec::new());
    inner.props.insert("x".to_owned(), literal("10"));
    inner.props.insert("y".to_owned(), literal("10"));
    inner.props.insert("width".to_owned(), literal("20"));
    inner.props.insert("height".to_owned(), literal("20"));
    xpath(&mut inner, "/svg[1]/g[1]/defs[1]/rect[1]");
    let mut defs = element("defs", "defs", vec![sm::Node::Element(inner)]);
    xpath(&mut defs, "/svg[1]/g[1]/defs[1]");
    let mut drawn = element("drawn", "rect", Vec::new());
    drawn.props.insert("x".to_owned(), literal("50"));
    drawn.props.insert("y".to_owned(), literal("50"));
    drawn.props.insert("width".to_owned(), literal("10"));
    drawn.props.insert("height".to_owned(), literal("10"));
    xpath(&mut drawn, "/svg[1]/g[1]/rect[1]");
    let mut empty = element("empty", "g", Vec::new());
    xpath(&mut empty, "/svg[1]/g[1]/g[1]");
    let mut parent = element(
        "parent",
        "g",
        vec![
            sm::Node::Element(defs),
            sm::Node::Element(empty),
            sm::Node::Element(drawn),
        ],
    );
    xpath(&mut parent, "/svg[1]/g[1]");
    let (boxes, unresolved) = measurement_fixture(vec![sm::Node::Element(parent)]);
    assert!(unresolved.is_empty(), "{unresolved:?}");
    let parent = boxes.get("/svg[1]/g[1]").expect("parent box");
    assert_eq!(metric(parent, "x"), 70.0);
    assert_eq!(metric(parent, "y"), 80.0);
    assert_eq!(metric(parent, "width"), 10.0);
    assert_eq!(metric(parent, "height"), 10.0);
    for key in ["/svg[1]/g[1]/defs[1]", "/svg[1]/g[1]/defs[1]/rect[1]"] {
        let hidden = boxes.get(key).expect(key);
        assert_eq!(hidden.get("hidden"), Some(&Value::Bool(true)));
        assert_eq!(metric(hidden, "x"), 0.0);
        assert_eq!(metric(hidden, "width"), 0.0);
    }
    let empty = boxes.get("/svg[1]/g[1]/g[1]").expect("empty group");
    assert_eq!(metric(empty, "x"), 20.0);
    assert_eq!(metric(empty, "y"), 30.0);
    assert_eq!(metric(empty, "width"), 0.0);
    assert_eq!(metric(empty, "height"), 0.0);
}

#[test]
fn svg_stroke_paint_does_not_block_viewport_boxes() {
    let mut unproven = element("unproven", "switch", Vec::new());
    xpath(&mut unproven, "/svg[1]/switch[1]");
    let mut svg = element("svg", "svg", vec![sm::Node::Element(unproven)]);
    for (property, name) in [
        (sm::StyleProperty::Width, "width"),
        (sm::StyleProperty::Height, "height"),
    ] {
        length_style(&mut svg, property, name, 100.0, sm::LengthUnit::Px);
    }
    keyword_style(
        &mut svg,
        sm::StyleProperty::OverflowX,
        "overflow-x",
        "hidden",
    );
    keyword_style(
        &mut svg,
        sm::StyleProperty::OverflowY,
        "overflow-y",
        "hidden",
    );
    for (property, value) in [
        ("stroke-linecap", "round"),
        ("stroke-linejoin", "miter"),
        ("stroke-miterlimit", "2"),
        ("stroke-dasharray", "8 3"),
        ("stroke-dashoffset", "4"),
    ] {
        let text = format!("{property}:{value};");
        svg.unmodeled_style.push(sm::UnmodeledStyle {
            substituted_value: None,
            css_property: property.to_owned(),
            syntax: sm::StyleSyntax::Inline,
            text: text.clone(),
            affects_paint: true,
            affects_layout: true,
            location: location(),
        });
        svg.unresolved_style.push(sm::UnresolvedStyle {
            css_property: Some(property.to_owned()),
            syntax: sm::StyleSyntax::Inline,
            text,
            reason: format!("unmodeled property {property}"),
            location: location(),
        });
    }
    let (boxes, unresolved) = viewport_fixture(svg.clone());
    assert_eq!(metric(&boxes["/svg[1]"], "width"), 100.0);
    assert!(boxes["/svg[1]"].get("scrollWidth").is_none());
    assert!(!boxes.contains_key("/svg[1]/switch[1]"));
    assert_eq!(unresolved[0]["xpath"], "/svg[1]/switch[1]");
    let mut transformed = svg.clone();
    transformed.unmodeled_style.push(sm::UnmodeledStyle {
        substituted_value: None,
        css_property: "transform-box".to_owned(),
        syntax: sm::StyleSyntax::Inline,
        text: "transform-box:stroke-box;".to_owned(),
        affects_paint: true,
        affects_layout: true,
        location: location(),
    });
    assert!(!viewport_fixture(transformed).0.contains_key("/svg[1]"));
    for missing in [
        sm::StyleProperty::Width,
        sm::StyleProperty::Height,
        sm::StyleProperty::OverflowX,
        sm::StyleProperty::OverflowY,
    ] {
        let mut incomplete = svg.clone();
        incomplete.style.retain(|style| style.property != missing);
        assert!(
            viewport_fixture(incomplete).0.contains_key("/svg[1]"),
            "{missing:?}"
        );
    }
}

#[test]
fn svg_content_unknowns_do_not_taint_html_layout_scope() {
    let facts = LayoutFacts::new();
    let mut shape = element("shape", "g", Vec::new());
    shape.style.push(sm::StyleDeclaration {
        important: None,
        property: sm::StyleProperty::Transform,
        value: sm::StyleValue::Unresolved {
            text: "translate(2 3)".to_owned(),
            reason: "test-unresolved-transform".to_owned(),
            refinement: None,
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: "transform:translate(2 3)".to_owned(),
            location: location(),
        },
    });
    let svg = element("svg", "svg", vec![sm::Node::Element(shape)]);
    let root = sm::Node::Element(element("root", "main", vec![sm::Node::Element(svg)]));
    let mut context = dependency_context(&root, &facts);
    context.collect_unknowns();
    assert!(
        !context.unknowns.contains_key("shape"),
        "SVG shape transforms are proof requirements for shape reads, not HTML-layout unknowns: {:?}",
        context.unknowns
    );
}

fn source(syntax: sm::StyleSyntax, text: &str) -> sm::StyleSource {
    sm::StyleSource {
        syntax,
        text: text.to_owned(),
        location: sm::Location {
            file: String::new(),
            line: 0,
            column: 0,
            start: 0,
            end: 0,
        },
    }
}

#[test]
fn svg_number_lists_reject_unparsed_text_instead_of_skipping_it() {
    assert_eq!(svg_numbers("0,0 24 24"), Some(vec![0.0, 0.0, 24.0, 24.0]));
    assert_eq!(svg_numbers("1e1-2.5"), Some(vec![10.0, -2.5]));
    // Adjacent decimal points are not split into two numbers here; unproven, not guessed.
    assert_eq!(svg_numbers("2.5.5"), None);
    for invalid in ["0 0 24 24px", "0 0 a 24 24", "1 inf", "1e999"] {
        assert_eq!(svg_numbers(invalid), None, "{invalid}");
    }
}

#[test]
fn svg_viewport_attributes_outside_the_exact_grammar_stay_unproven() {
    let mut svg = element("svg", "svg", Vec::new());
    svg.props
        .insert("viewBox".to_owned(), literal("0 0 24 24px"));
    assert!(svg_viewport_matrix(&svg, 24.0, 24.0).is_err());
    svg.props.insert("viewBox".to_owned(), literal("0 0 0 24"));
    assert!(svg_viewport_matrix(&svg, 24.0, 24.0).is_err());
    svg.props.insert("viewBox".to_owned(), literal("0 0 10 20"));
    for invalid in [
        "xMidYMidfoo",
        "fooxMinYMin",
        "xMinYMin meet extra",
        "xMinYMin clip",
        "",
    ] {
        svg.props
            .insert("preserveAspectRatio".to_owned(), literal(invalid));
        assert!(
            svg_viewport_matrix(&svg, 40.0, 40.0).is_err(),
            "{invalid:?}"
        );
    }
    svg.props
        .insert("preserveAspectRatio".to_owned(), literal("xMaxYMin slice"));
    let matrix = svg_viewport_matrix(&svg, 40.0, 40.0).expect("exact grammar");
    assert_eq!(
        (matrix.a, matrix.d, matrix.e, matrix.f),
        (4.0, 4.0, 0.0, 0.0)
    );
    svg.props
        .insert("preserveAspectRatio".to_owned(), literal("xMaxYMid"));
    let matrix = svg_viewport_matrix(&svg, 40.0, 40.0).expect("default meet");
    assert_eq!(
        (matrix.a, matrix.d, matrix.e, matrix.f),
        (2.0, 2.0, 20.0, 0.0)
    );
}

#[test]
fn svg_transform_lists_outside_the_grammar_stay_unproven() {
    for invalid in [
        "Translate(1 2)",
        "translate(10px)",
        "rotate(10 5)",
        "skewx(10)",
        "skewX(90)",
        "skewY(10 20)",
        "foo translate(1)",
    ] {
        assert!(
            svg_attribute_transform_matrix(invalid).is_err(),
            "{invalid}"
        );
    }
    assert!(svg_attribute_transform_matrix("translate(1,2) rotate(90 1 1)").is_ok());
    assert!(svg_attribute_transform_matrix("skewX(15) skewY(-10)").is_ok());
}

#[test]
fn svg_path_data_must_begin_with_moveto() {
    assert!(svg_path_object_bbox("L 1 1").is_err());
    assert!(svg_path_object_bbox("M0 0 L1e999 1").is_err());
    assert_eq!(svg_path_object_bbox("").expect("empty path"), None);
}

#[test]
fn svg_bbox_refuses_unmodeled_or_engine_specific_shapes() {
    let shape = |id: &str, tag: &str, attrs: &[(&str, &str)]| {
        let mut node = element(id, tag, Vec::new());
        for (name, value) in attrs {
            node.props.insert((*name).to_owned(), literal(value));
        }
        node
    };
    let child =
        |id: &str, tag: &str, attrs: &[(&str, &str)]| sm::Node::Element(shape(id, tag, attrs));
    let rect = child("r", "rect", &[("width", "10"), ("height", "10")]);
    // `switch` renders only its first passing child.
    let switch = element("s", "switch", vec![rect.clone()]);
    assert!(svg_element_bbox(&switch, 0).is_err());
    // A nested viewport maps children through its own x/y/viewBox.
    let nested = element("n", "svg", vec![rect.clone()]);
    let group = element("g", "g", vec![sm::Node::Element(nested)]);
    assert!(svg_element_bbox(&group, 0).is_err());
    // An image without both sizes uses its natural size (`auto`).
    let image = shape("i", "image", &[("width", "10")]);
    assert!(svg_element_bbox(&image, 0).is_err());
    // An ellipse with one radius uses it for both (`auto`, SVG 2 §10.4).
    let ellipse = shape("e", "ellipse", &[("rx", "4")]);
    assert_eq!(
        svg_element_bbox(&ellipse, 0).expect("ellipse auto ry"),
        SvgRect {
            x: -4.0,
            y: -4.0,
            width: 8.0,
            height: 8.0,
        }
    );
    // A zero-height child box: whether it widens the parent union is engine-specific.
    let line = child(
        "l",
        "line",
        &[("x1", "0"), ("y1", "5"), ("x2", "50"), ("y2", "5")],
    );
    let group = element("g2", "g", vec![rect.clone(), line]);
    assert!(svg_element_bbox(&group, 0).is_err());
    let negative = shape("neg", "circle", &[("r", "-1")]);
    assert!(svg_element_bbox(&negative, 0).is_err());
    let group = element("g3", "g", vec![rect]);
    assert_eq!(
        svg_element_bbox(&group, 0).expect("plain group"),
        SvgRect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        }
    );
}

#[test]
fn svg_geometry_decided_by_css_stays_unproven() {
    // Geometry properties are CSS properties; the attribute is only the presentation
    // declaration. Any other recorded winner leaves the geometry unproven.
    let mut rect = element("r", "rect", Vec::new());
    rect.props.insert("width".to_owned(), literal("10"));
    rect.props.insert("height".to_owned(), literal("10"));
    rect.style.push(sm::StyleDeclaration {
        important: None,
        property: sm::StyleProperty::Width,
        value: sm::StyleValue::Length {
            value: 10.0,
            unit: sm::LengthUnit::Px,
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: source(sm::StyleSyntax::Inline, "width:10;"),
    });
    assert!(
        svg_element_bbox(&rect, 0).is_ok(),
        "presentation declaration"
    );
    rect.style.push(sm::StyleDeclaration {
        important: None,
        property: sm::StyleProperty::Width,
        value: sm::StyleValue::Length {
            value: 50.0,
            unit: sm::LengthUnit::Px,
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: source(sm::StyleSyntax::Stylesheet, "width: 50px"),
    });
    assert!(svg_element_bbox(&rect, 0).is_err(), "author width");

    let mut circle = element("c", "circle", Vec::new());
    circle.props.insert("r".to_owned(), literal("4"));
    circle.unmodeled_style.push(sm::UnmodeledStyle {
        substituted_value: None,
        css_property: "r".to_owned(),
        syntax: sm::StyleSyntax::Inline,
        text: "r:4;".to_owned(),
        affects_paint: true,
        affects_layout: false,
        location: source(sm::StyleSyntax::Inline, "").location,
    });
    assert!(svg_element_bbox(&circle, 0).is_ok(), "presentation r");
    circle.unmodeled_style[0].syntax = sm::StyleSyntax::Stylesheet;
    circle.unmodeled_style[0].text = "r: 8px".to_owned();
    assert!(svg_element_bbox(&circle, 0).is_err(), "author r");
}
