//! Fill, stroke and stop colours of SVG content.

use crate::support::cases::{expand, expand_with_execution};
use crate::support::model::{
    close_static_document, direct_declaration, element, model, nested_target,
};
use crate::support::rules::{parsed_class_css_rule, rule, unused_width_rule};
use crate::support::values::assert_length_px;
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn paint_rule(id: &str, tag: &str, order: u32, css_property: &str, value: Value) -> Value {
    rule(
        id,
        tag,
        json!({"compounds":[{"tag":tag}]}),
        ([0, 0, 1], None, order + 10, false),
        css_property,
        vec![json!({"cssProperty":css_property,"value":value})],
        json!(null),
    )
}

fn svg_paint_case(path_props: &[(&str, &str)], rules: Vec<Value>) -> sm::Element {
    let mut path = element("path@0", "path", "icon-stroke", vec![], vec![]);
    for (name, value) in path_props {
        path["props"][*name] = json!({"kind":"literal","value":value});
    }
    let image = element("image@0", "svg", "icon", vec![path], vec![]);
    let root = element("root@0", "section", "shell", vec![image], vec![]);
    let mut all_rules = vec![unused_width_rule()];
    all_rules.extend(rules);
    let expanded = expand(&model(root, all_rules, vec![]), Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

fn paint_style(element: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

#[test]
fn measured_lab_support_selects_inherited_svg_paint_over_a_distinct_fallback() {
    for (condition, proven) in [("color:lab(0% 0 0)", true), ("color:lab(50% 0 0)", false)] {
        let mut path = element("path@0", "path", "shape", vec![], vec![]);
        for attr in ["fill", "stroke"] {
            path["props"][attr] = json!({"kind":"literal","value":"var(--ink)"});
        }
        let svg = element("svg@0", "svg", "art", vec![path], vec![]);
        let root = element("root@0", "div", "scope", vec![svg], vec![]);
        let mut source = model(root, vec![], vec![]);
        let sheet = dui_css::StylesheetFile::parse(
            "styles/app.css",
            format!(".scope{{--ink:#123456}}@supports ({condition}){{.scope{{--ink:lab(27.8806% .774384 -11.0783)}}}}"),
        )
        .expect("sheet");
        source.files.push(sm::SourceFile {
            path: "styles/app.css".into(),
            language: sm::Language::Css,
            sha256: "0".repeat(64),
            imports: vec![],
        });
        source.files.sort_by(|a, b| a.path.cmp(&b.path));
        source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
        let result = expand_with_execution(&source, Some(390.), true);
        let path = nested_target(&result.model, &[0, 0]);
        for property in [sm::StyleProperty::FillPaint, sm::StyleProperty::StrokePaint] {
            let paint = paint_style(&path, property);
            if proven {
                assert!(
                    matches!(paint, Some(sm::StyleValue::Color { value, .. }) if value == "#3c4253"),
                    "{paint:?}"
                );
            } else {
                assert!(
                    matches!(paint, Some(sm::StyleValue::Unresolved { .. })),
                    "{paint:?}"
                );
            }
        }
    }
}

#[test]
fn svg_fill_presentation_attribute_types_as_paint_color() {
    let path = svg_paint_case(&[("fill", "#ff0000")], vec![]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#ff0000"
        ),
        "the fill attribute must type as a solid paint color: {path:#?}"
    );
}

#[test]
fn stylesheet_fill_beats_svg_fill_presentation_attribute() {
    let winner = paint_rule(
        "r-fill",
        "path",
        1,
        "fill",
        json!({"kind":"color","value":"#0000ff"}),
    );
    let path = svg_paint_case(&[("fill", "#ff0000")], vec![winner]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#0000ff"
        ),
        "any author rule must beat the specificity-0 presentation attribute: {path:#?}"
    );
}

#[test]
fn svg_fill_none_keyword_survives_the_cascade() {
    let path = svg_paint_case(&[("fill", "none")], vec![]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        ),
        "fill:none is the explicit absence of interior paint, not a missing value: {path:#?}"
    );
}

#[test]
fn svg_fill_paint_server_reference_stays_unresolved_with_reason() {
    let path = svg_paint_case(&[("fill", "url(#grad)")], vec![]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Unresolved { reason, .. }) if reason.contains("paint server")
        ),
        "a url() paint server never becomes a guessed color: {path:#?}"
    );
}

#[test]
fn svg_stroke_geometry_attributes_type_their_model_values() {
    let path = svg_paint_case(
        &[
            ("stroke", "#336699"),
            ("stroke-width", "2"),
            ("stroke-linecap", "round"),
            ("stroke-linejoin", "bevel"),
            ("stroke-miterlimit", "6"),
            ("stroke-dasharray", "4 2"),
            ("stroke-dashoffset", "1"),
        ],
        vec![],
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokePaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#336699"
        ),
        "stroke must type as a paint color: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeWidth),
            Some(sm::StyleValue::Length { value, unit }) if *value == 2.0 && *unit == sm::LengthUnit::Px
        ),
        "unitless stroke-width converts to user units: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeLineCap),
            Some(sm::StyleValue::Keyword { value }) if value == "round"
        ),
        "linecap: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeLineJoin),
            Some(sm::StyleValue::Keyword { value }) if value == "bevel"
        ),
        "linejoin: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeMiterlimit),
            Some(sm::StyleValue::Number { value }) if *value == 6.0
        ),
        "miterlimit: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeDashArray),
            Some(sm::StyleValue::DashPattern { dashes }) if dashes.len() == 2
        ),
        "dasharray: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeDashOffset),
            Some(sm::StyleValue::Length { value, .. }) if *value == 1.0
        ),
        "dashoffset: {path:#?}"
    );
}

#[test]
fn svg_fill_inherits_from_the_group_to_the_path() {
    let mut group = element("group@0", "g", "icon-part", vec![], vec![]);
    group["props"]["fill"] = json!({"kind":"literal","value":"#00ff00"});
    let path = element("path@0", "path", "icon-stroke", vec![], vec![]);
    let grouped = {
        let mut group = group;
        group["children"] = json!([path]);
        group
    };
    let image = element("image@0", "svg", "icon", vec![grouped], vec![]);
    let root = element("root@0", "section", "shell", vec![image], vec![]);
    let expanded = expand(&model(root, vec![unused_width_rule()], vec![]), Some(800.0));
    let path = nested_target(&expanded.model, &[0, 0, 0]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#00ff00"
        ),
        "fill inherits through the SVG tree: {path:#?}"
    );
}

#[test]
fn simple_vector_styles_inherit_only_where_the_model_says_so() {
    let mut path = element("path@0", "path", "icon-stroke", vec![], vec![]);
    path["props"]["cx"] = json!({"kind":"literal","value":"3"});
    let mut circle = element("circle@0", "circle", "dot", vec![], vec![]);
    for (name, value) in [("cx", "12"), ("cy", "50%"), ("r", "4")] {
        circle["props"][name] = json!({"kind":"literal","value":value});
    }
    let image = element("image@0", "svg", "icon", vec![path, circle], vec![]);
    let root = element("root@0", "section", "shell", vec![image], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r1", 1, "icon", "fill-rule", "evenodd"),
            parsed_class_css_rule("r2", 2, "icon", "vector-effect", "non-scaling-stroke"),
            parsed_class_css_rule("r3", 3, "icon", "shape-rendering", "crispEdges"),
            parsed_class_css_rule("r4", 4, "dot", "r", "7px"),
            parsed_class_css_rule("r5", 5, "icon", "color", "#112233"),
            parsed_class_css_rule("r6", 6, "icon", "-webkit-text-fill-color", "currentcolor"),
            parsed_class_css_rule("r7", 7, "dot", "fill-rule", "initial"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let image = nested_target(&expanded.model, &[0]);
    let path = nested_target(&expanded.model, &[0, 0]);
    let circle = nested_target(&expanded.model, &[0, 1]);
    let keyword = |element: &sm::Element, property| match paint_style(element, property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.clone()),
        _ => None,
    };
    use sm::StyleProperty as P;
    assert_eq!(keyword(&path, P::FillRule).as_deref(), Some("evenodd"));
    assert_eq!(keyword(&path, P::EdgeRendering).as_deref(), Some("crisp"));
    assert_eq!(keyword(&circle, P::FillRule).as_deref(), Some("nonzero"));
    // vector-effect does not inherit.
    assert_eq!(keyword(&image, P::StrokeScaling).as_deref(), Some("fixed"));
    assert!(paint_style(&path, P::StrokeScaling).is_none());
    // currentcolor is the element's own computed color.
    assert!(matches!(
        paint_style(&path, P::TextFillColor),
        Some(sm::StyleValue::Color { value, .. }) if value == "#112233"
    ));
    // Geometry attributes are the lowest-priority input of the geometry style, and apply
    // only to the elements that have that geometry.
    assert_length_px(&circle, P::ShapeCenterX, 12.0);
    assert_length_px(&circle, P::ShapeRadius, 7.0);
    assert!(matches!(
        paint_style(&circle, P::ShapeCenterY),
        Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Percent }) if *value == 50.0
    ));
    assert!(paint_style(&path, P::ShapeCenterX).is_none());
    for element in [&image, &path, &circle] {
        assert!(element.unmodeled_style.is_empty(), "{element:#?}");
    }
}

#[test]
fn simple_styles_take_part_in_the_cascade_with_their_shorthands() {
    let child = element("child@0", "p", "text", vec![], vec![]);
    let panel = element("panel@0", "div", "panel", vec![child], vec![]);
    let root = element("root@0", "section", "shell", vec![panel], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r01", 1, "panel", "column-rule-width", "7px"),
            // The later shorthand resets the width it does not mention.
            parsed_class_css_rule("r02", 2, "panel", "column-rule", "dashed #112233"),
            parsed_class_css_rule("r03", 3, "panel", "hyphens", "auto"),
            parsed_class_css_rule("r04", 4, "panel", "mix-blend-mode", "multiply"),
            parsed_class_css_rule("r05", 5, "panel", "perspective-origin", "left 20px"),
            parsed_class_css_rule("r06", 6, "panel", "contain", "content"),
            parsed_class_css_rule("r07", 7, "text", "initial-letter", "2.5"),
            parsed_class_css_rule("r08", 8, "text", "-webkit-text-stroke", "1px currentcolor"),
            parsed_class_css_rule("r09", 9, "panel", "color", "#445566"),
            // Keep small-cap synthesis at its initial value while disabling style synthesis.
            parsed_class_css_rule("r10", 10, "text", "font-synthesis", "small-caps"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let panel = nested_target(&expanded.model, &[0]);
    let text = nested_target(&expanded.model, &[0, 0]);
    let keyword = |element: &sm::Element, property| match paint_style(element, property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.clone()),
        _ => None,
    };
    use sm::StyleProperty as P;
    assert_length_px(&panel, P::ColumnDividerWidth, 3.0);
    assert_eq!(
        keyword(&panel, P::ColumnDividerStyle).as_deref(),
        Some("dashed")
    );
    assert_eq!(keyword(&panel, P::BlendMode).as_deref(), Some("multiply"));
    assert_eq!(
        keyword(&panel, P::Containment).as_deref(),
        Some("layout style paint")
    );
    assert_length_px(&panel, P::PerspectiveOriginY, 20.0);
    assert!(paint_style(&text, P::BlendMode).is_none());
    assert_eq!(keyword(&text, P::Hyphenation).as_deref(), Some("auto"));
    assert_eq!(
        keyword(&text, P::FontSynthesisStyle).as_deref(),
        Some("none")
    );
    assert!(matches!(
        paint_style(&text, P::InitialLetterSink),
        Some(sm::StyleValue::Number { value }) if *value == 2.0
    ));
    assert_length_px(&text, P::TextStrokeWidth, 1.0);
    assert!(matches!(
        paint_style(&text, P::TextStrokeColor),
        Some(sm::StyleValue::Color { value, .. }) if value == "#445566"
    ));
    for element in [&panel, &text] {
        assert!(element.unmodeled_style.is_empty(), "{element:#?}");
    }
}

#[test]
fn svg_fill_currentcolor_resolves_against_the_elements_own_color() {
    // color is #123456 on the group, inherited by the path; the path fill is
    // currentColor, so the used paint is exactly that color.
    let mut group = element("group@0", "g", "icon-part", vec![], vec![]);
    group["props"]["fill"] = json!({"kind":"literal","value":"currentColor"});
    let path = element("path@0", "path", "icon-stroke", vec![], vec![]);
    let mut grouped = group;
    grouped["children"] = json!([path]);
    let image = element("image@0", "svg", "icon", vec![grouped], vec![]);
    let mut root = element("root@0", "section", "shell", vec![image], vec![]);
    root["style"] = json!([direct_declaration(
        "color",
        json!({"kind":"color","value":"#123456"}),
        "color:#123456;",
    )]);
    let expanded = expand(&model(root, vec![unused_width_rule()], vec![]), Some(800.0));
    let path = nested_target(&expanded.model, &[0, 0, 0]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#123456"
        ),
        "currentColor inherits as the keyword and resolves against the element's own color: {path:#?}"
    );
}

#[test]
fn svg_fill_opacity_clamps_to_the_zero_one_range() {
    let path = svg_paint_case(&[("fill-opacity", "1.5")], vec![]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillOpacity),
            Some(sm::StyleValue::Number { value }) if *value == 1.0
        ),
        "fill-opacity clamps at computed-value time: {path:#?}"
    );
}

#[test]
fn svg_stop_color_substitutes_only_a_proven_presentation_winner() {
    for (attr, extra, expected) in [
        ("stop-color", "", "#123456"),
        ("stopColor", "stop { --ink: #abcdef }", "#abcdef"),
        ("stop-color", "stop { stop-color: #ffffff }", "var(--ink)"),
        (
            "stop-color",
            "@supports (display: unlisted) { stop { stop-color: #ffffff } }",
            "var(--ink)",
        ),
        ("stop-color", "stop { --ink: var(--missing) }", "var(--ink)"),
        ("stop-color", "stop { --ink: 2px }", "var(--ink)"),
        ("stop-color", "stop { --ink: var(--ink) }", "var(--ink)"),
    ] {
        let mut stop = element("stop@0", "stop", "sample", vec![], vec![]);
        stop["props"][attr] = json!({"kind":"literal","value":"var(--ink)"});
        let gradient = element("gradient@0", "linearGradient", "ramp", vec![stop], vec![]);
        let svg = element("svg@0", "svg", "art", vec![gradient], vec![]);
        let root = element("root@0", "div", "scope", vec![svg], vec![]);
        let mut source = model(root, vec![], vec![]);
        let sheet = dui_css::StylesheetFile::parse(
            "styles/app.css",
            format!(".scope {{ --base:#123456 }} .art {{ --ink:var(--base) }} {extra}"),
        )
        .expect("sheet");
        source.files.push(sm::SourceFile {
            path: "styles/app.css".into(),
            language: sm::Language::Css,
            sha256: "0".repeat(64),
            imports: vec![],
        });
        source.files.sort_by(|a, b| a.path.cmp(&b.path));
        source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
        let result = expand_with_execution(&source, Some(390.), true);
        let output = nested_target(&result.model, &[0, 0, 0]);
        assert!(
            matches!(&output.props[attr],sm::Expr::Literal{value} if value==expected),
            "{extra}: {:?}",
            output.props[attr]
        );
        assert!(
            matches!(&nested_target(&source,&[0,0,0]).props[attr],sm::Expr::Literal{value} if value=="var(--ink)")
        );
    }
}
