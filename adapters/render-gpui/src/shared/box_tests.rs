//! Tests of how boxes, their outlines, backgrounds and shadows, and the drawings and
//! lengths inside them are painted. The expected values are Chrome's.

use super::{
    background::background_area,
    border_sides::outline_width,
    box_shadow,
    clips::overflow_clip,
    context::is_image,
    decorated_box::use_edges,
    node_styles::{paint_context, shared_paint_context},
    radii::{circular_radii, contour_point, elliptical_radii},
    style_values::{Rect, Values, length_px_value},
};
use crate::{
    LengthValue::{Fraction, Px},
    RValue::{Color, Keyword, Length},
    RenderEnv, hsla, serialized_inline_svg,
};
use dui_core::source_model::SourceModel;
use dui_layout::{BoxNode, LayoutInput, layout_model_with_units};
use gpui::{Bounds, px, size};
use serde_json::{Value, json};
use std::rc::Rc;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Bounds {
        origin: contour_point(x, y),
        size: size(px(width), px(height)),
    }
}

#[test]
fn an_outline_has_the_medium_width_and_whole_pixels() {
    let width = |value: Option<crate::RValue>| {
        let values: Values = value
            .into_iter()
            .map(|value| ("outlineWidth".to_owned(), value))
            .collect();
        outline_width(&values, 1.)
    };
    // `getComputedStyle(element).outlineWidth` with `outline-style: solid`.
    assert_eq!(width(None), 3.);
    assert_eq!(width(Some(Keyword("thin".into()))), 1.);
    assert_eq!(width(Some(Keyword("medium".into()))), 3.);
    assert_eq!(width(Some(Keyword("thick".into()))), 5.);
    assert_eq!(width(Some(Length(Px(2.6)))), 2.);
    assert_eq!(width(Some(Length(Px(0.4)))), 1.);
    assert_eq!(width(Some(Length(Px(0.)))), 0.);
    // The camera scales the snapped width.
    let values = Values::from([("outlineWidth".into(), Length(Px(5.2)))]);
    assert_eq!(outline_width(&values, 2.), 4.);
}

#[test]
fn a_background_fills_the_box_its_clip_names() {
    // `width: 80px; height: 50px; border: 4px solid; padding: 6px; border-radius: 10px`.
    let mut values = Values::from([("borderRadius".into(), Length(Px(10.)))]);
    for side in ["Top", "Right", "Bottom", "Left"] {
        values.insert(format!("border{side}Width"), Length(Px(4.)));
    }
    for side in ["Top", "Bottom", "Start", "End"] {
        values.insert(format!("padding{side}"), Length(Px(6.)));
    }
    let area = |kind| {
        let (area, radii) = background_area(&values, rect(0., 0., 80., 50.), kind);
        (area, radii.top_left.horizontal)
    };
    assert_eq!(area("border-box"), (rect(0., 0., 80., 50.), 10.));
    assert_eq!(area("padding-box"), (rect(4., 4., 72., 42.), 6.));
    assert_eq!(area("content-box"), (rect(10., 10., 60., 30.), 0.));
}

#[test]
fn separate_shadow_values_make_one_outer_shadow() {
    // `box-shadow: 4px 5px 6px 7px` computes to `rgb(1, 2, 3) 4px 5px 6px 7px`.
    let mut values = Values::from([
        ("color".into(), Color(0x010203ff)),
        ("shadowX".into(), Length(Px(4.))),
        ("shadowY".into(), Length(Px(5.))),
        ("shadowBlur".into(), Length(Px(6.))),
        ("shadowSpread".into(), Length(Px(7.))),
    ]);
    let layers = |values: &Values| box_shadow::layers(values, 1., 1.);
    let shadow = layers(&values).remove(0);
    assert_eq!(shadow.color, hsla(0x010203ff));
    assert_eq!(shadow.offset, contour_point(4., 5.));
    assert_eq!((shadow.blur_radius, shadow.spread_radius), (px(6.), px(7.)));
    assert!(!shadow.inset);
    values.insert("shadowColor".into(), Color(0xff0000ff));
    assert_eq!(layers(&values)[0].color, hsla(0xff0000ff));
    assert!(layers(&Values::new()).is_empty());
}

#[test]
fn an_axis_that_scrolls_clips_the_other_one() {
    let node: BoxNode = serde_json::from_value(json!({
        "id": "a", "kind": "element", "x": 10, "y": 20, "width": 100, "height": 50}))
    .expect("box");
    let parent = rect(0., 0., 400., 300.);
    let clip = |value: &str| {
        let values = Values::from([("overflowX".into(), Keyword(value.into()))]);
        overflow_clip(&node, &values, parent).map(|clip| clip.0)
    };
    // `overflow-x: hidden; overflow-y: visible` computes to `hidden auto`, and
    // `clip visible` stays as it is.
    assert_eq!(clip("hidden"), Some(rect(10., 20., 100., 50.)));
    assert_eq!(clip("clip"), Some(rect(10., 0., 100., 300.)));
    assert_eq!(clip("visible"), None);
}

#[test]
fn corners_larger_than_half_the_box_are_paths() {
    // `width: 80px; height: 50px; border-top-left-radius: 36px`: the curve reaches 36px
    // down the left side, more than GPUI's rounded rectangles can.
    let area = rect(0., 0., 80., 50.);
    let radii = |radius| {
        let values = Values::from([("borderTopLeftRadius".into(), Length(Px(radius)))]);
        elliptical_radii(&values, area)
    };
    assert_eq!(circular_radii(area, radii(36.)), None);
    assert!(circular_radii(area, radii(25.)).is_some());
    let percent = Values::from([("borderRadius".into(), Length(Fraction(0.5)))]);
    assert_eq!(
        circular_radii(
            rect(0., 0., 50., 50.),
            elliptical_radii(&percent, rect(0., 0., 50., 50.))
        )
        .map(|corners| corners.top_left),
        Some(px(25.))
    );
}

#[test]
fn a_share_of_the_shorter_side_is_round_on_both_axes() {
    let area = rect(0., 0., 100., 40.);
    let mut values = Values::from([("borderRadius".into(), Length(Fraction(0.25)))]);
    assert_eq!(circular_radii(area, elliptical_radii(&values, area)), None);
    values.insert("cornerRadiusBasis".into(), Keyword("short-side".into()));
    assert_eq!(
        circular_radii(area, elliptical_radii(&values, area)).map(|corners| corners.top_left),
        Some(px(10.))
    );
}

#[test]
fn used_edge_widths_replace_the_declared_ones() {
    let node: BoxNode = serde_json::from_value(json!({
        "id": "a", "kind": "element", "x": 0, "y": 0, "width": 100, "height": 50,
        "border": {"top": 2, "right": 0, "bottom": 2, "left": 2},
        "padding": {"top": 5, "right": 0, "bottom": 0, "left": 0}}))
    .expect("box");
    let mut values = Values::from([
        ("borderWidth".into(), Length(Px(2.6))),
        ("paddingTop".into(), Length(Fraction(0.1))),
    ]);
    use_edges(&mut values, &node);
    let width = |name: &str| length_px_value(&values, name);
    assert_eq!(width("borderTopWidth"), Some(2.));
    // The side has no style, so it has no width.
    assert_eq!(width("borderRightWidth"), Some(0.));
    assert_eq!(width("paddingTop"), Some(5.));
    assert_eq!(width("paddingEnd"), None);
}

/// A model with one element of these declarations and children.
fn model(tag: &str, style: Value, children: Value) -> Value {
    let location = json!({"file": "a", "line": 1, "column": 1, "start": 0, "end": 1});
    fn placed(node: &mut Value, location: &Value) {
        node["location"] = location.clone();
        for declaration in node["style"].as_array_mut().into_iter().flatten() {
            declaration["from"] = json!({"syntax": "inline", "text": "", "location": location});
        }
        for child in node["children"].as_array_mut().into_iter().flatten() {
            placed(child, location);
        }
    }
    let mut root = json!({
        "kind": "element", "id": "root", "tag": tag, "style": style, "children": children});
    placed(&mut root, &location);
    json!({"components": [{"id": "c", "name": "c", "location": location, "root": root}]})
}

fn declaration(property: &str, value: Value) -> Value {
    json!({"property": property, "value": value})
}

#[test]
fn an_svg_drawing_gets_computed_values() {
    let keyword = |value: &str| json!({"kind": "keyword", "value": value});
    let color = |value: &str| json!({"kind": "color", "value": value});
    let px = |value: f64| json!({"value": value, "unit": "px"});
    let shape = |id: &str, style: Value| {
        json!({"kind": "element", "id": id, "tag": "rect", "style": style, "children": [],
               "props": {"fill": {"kind": "literal", "value": "#ff0000"}}})
    };
    let svg = json!({"kind": "element", "id": "svg", "tag": "svg", "style": [], "children": [
        shape("current", json!([
            declaration("fillPaint", keyword("currentcolor")),
            declaration("strokeWidth", json!({"kind": "clamp",
                "min": px(2.0), "preferred": px(9.0), "max": px(4.0)}))])),
        shape("inherit", json!([declaration("fillPaint", keyword("inherit"))])),
    ]});
    let model = model(
        "div",
        json!([
            declaration("color", color("#112233")),
            declaration("fillPaint", color("#0000ff")),
        ]),
        json!([svg]),
    );
    let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
    let svg = serialized_inline_svg(
        &context.whole_drawing("svg", &context.nodes["svg"]),
        None,
        &RenderEnv::default(),
    )
    .expect("drawing");
    let drawn: Vec<_> = svg.split('<').collect();
    // The drawing takes the fill of the element around it.
    assert!(drawn[1].contains(r##"fill="#0000ffff""##), "{svg}");
    assert!(drawn[2].contains(r##"fill="#112233ff""##), "{svg}");
    assert!(drawn[2].contains(r#"stroke-width="4""#), "{svg}");
    // `inherit` wins over the attribute of the shape and leaves the drawing's fill.
    assert!(!drawn[3].contains("fill="), "{svg}");
}

/// Chrome draws `<svg fill="none"><defs><path id="z"/></defs><use fill="red" href="#z"/>`
/// red: the instance inherits from the `use`, not from where the path is defined.
#[test]
fn an_instance_inherits_from_its_use() {
    let none = json!({"kind": "keyword", "value": "none"});
    let mut inherited = declaration("fillPaint", none.clone());
    inherited["provenance"] = json!("inherited");
    let path = json!({"kind": "element", "id": "z", "tag": "path", "children": [],
        "style": [inherited],
        "props": {"id": {"kind": "literal", "value": "z"},
                  "d": {"kind": "literal", "value": "M0 0H8V8H0Z"}}});
    let defs = json!({"kind": "element", "id": "defs", "tag": "defs", "children": [path],
        "style": [], "props": {}});
    let instance = json!({"kind": "element", "id": "use", "tag": "use", "children": [],
        "style": [], "props": {"href": {"kind": "literal", "value": "#z"},
                                "fill": {"kind": "literal", "value": "#ff0000"}}});
    let svg = json!({"kind": "element", "id": "svg", "tag": "svg", "children": [defs, instance],
        "style": [declaration("fillPaint", none)], "props": {}});
    let model = model("div", json!([]), json!([svg]));
    let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
    let svg = serialized_inline_svg(
        &context.whole_drawing("svg", &context.nodes["svg"]),
        None,
        &RenderEnv::default(),
    )
    .expect("drawing");
    let path = svg.split("<path").nth(1).expect("path");
    assert!(
        !path.split('>').next().unwrap_or_default().contains("fill="),
        "{svg}"
    );
    let tree = usvg::Tree::from_str(&svg, &crate::svg_options(&svg)).expect("parse");
    let mut pixmap = resvg::tiny_skia::Pixmap::new(16, 16).expect("pixmap");
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    let pixel = pixmap.pixel(4, 4).expect("pixel");
    assert_eq!((pixel.red(), pixel.alpha()), (255, 255), "{svg}");
}

#[test]
fn units_of_fonts_and_containers_become_pixels_before_painting() {
    let length = |value: f64, unit: &str| json!({"kind": "length", "value": value, "unit": unit});
    let model = model(
        "div",
        json!([
            declaration("fontSize", length(20.0, "px")),
            declaration("lineHeight", length(24.0, "px")),
            declaration("borderRadius", length(1.5, "lh")),
            declaration("outlineOffset", length(2.0, "cqw")),
            declaration(
                "fillLayers",
                json!({"kind": "fillLayers", "layers": [{
                "paint": {"kind": "solid", "color": "#ff0000"},
                "size": {"kind": "explicit",
                    "width": {"value": 0.5, "unit": "lh"},
                    "height": {"value": 50, "unit": "percent"}}}]})
            ),
        ]),
        json!([]),
    );
    let mut whole = json!({"schemaVersion": 1, "files": [], "screens": [], "edges": [],
        "tokens": [], "diagnostics": [], "extractor": {"name": "test", "version": "0"}});
    whole["components"] = model["components"].clone();
    let source: SourceModel = serde_json::from_value(whole).expect("model");
    let input = LayoutInput {
        component: "c".into(),
        width: 390.0,
        height: 844.0,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let (_, units) = dui_layout::turns::finish(layout_model_with_units(
        &source,
        &input,
        &mut dui_layout::DeterministicTextMeasurer::default(),
    ))
    .expect("layout");
    let context = paint_context(
        &model,
        &RenderEnv::default(),
        Some("c"),
        (Rc::new(units), Rc::default()),
    )
    .expect("context");
    let values = &context.styles["root"];
    assert_eq!(length_px_value(values, "borderRadius"), Some(36.));
    // Without a container the small viewport counts (CSS Contain 3 §6).
    assert_eq!(length_px_value(values, "outlineOffset"), Some(7.8));
    let Some(crate::RValue::FillLayers(layers)) = values.get("fillLayers") else {
        panic!("layers")
    };
    assert_eq!(
        layers["layers"][0]["size"],
        json!({"kind": "explicit", "width": {"value": 12.0, "unit": "px"},
            "height": {"value": 50, "unit": "percent"}})
    );
    // A report made without a layout does not call these units unsupported.
    let report = crate::analyze_model(&model, &RenderEnv::default());
    assert!(
        !report
            .unresolved
            .iter()
            .any(|issue| issue.reason.contains("unit")),
        "{:?}",
        report.unresolved
    );
}

#[test]
fn an_image_role_shows_its_source_instead_of_its_text() {
    let node = json!({"kind": "element", "role": "image", "tag": "Image",
        "props": {"src": {"kind": "literal", "value": "a.svg"}}});
    assert!(is_image(&node));
    assert!(!is_image(
        &json!({"kind": "element", "role": "image", "tag": "div"})
    ));
    assert!(is_image(&json!({"kind": "element", "tag": "img"})));
}

#[test]
fn a_drawing_takes_and_reports_the_vector_styles_of_the_elements_around_it() {
    let keyword = |value: &str| json!({"kind": "keyword", "value": value});
    let svg = json!({"kind": "element", "id": "svg", "tag": "svg", "style": [], "children": []});
    let model = model(
        "div",
        json!([
            declaration("fillRule", keyword("evenodd")),
            declaration("vectorColorInterpolation", keyword("linear-rgb")),
        ]),
        json!([svg]),
    );
    let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
    let svg = serialized_inline_svg(
        &context.whole_drawing("svg", &context.nodes["svg"]),
        None,
        &RenderEnv::default(),
    )
    .expect("drawing");
    assert!(svg.contains(r#"fill-rule="evenodd""#), "{svg}");
    // Gradients in the drawing interpolate in linear light, as the page declares.
    assert!(svg.contains(r#"color-interpolation="linearRGB""#), "{svg}");
    let report = crate::analyze_model(&model, &RenderEnv::default());
    let report = serde_json::to_string(&report).expect("report");
    assert!(!report.contains("vectorColorInterpolation"), "{report}");
    assert!(!report.contains("fillRule"), "{report}");
}

#[test]
fn text_with_its_stroke_below_the_fill_is_drawn() {
    let report = |order: &str, width: f64| {
        let model = model(
            "div",
            json!([
                declaration(
                    "textStrokeWidth",
                    json!({"kind": "length", "value": width, "unit": "px"})
                ),
                declaration("paintOrder", json!({"kind": "keyword", "value": order})),
            ]),
            json!([]),
        );
        let report = crate::analyze_model(&model, &RenderEnv::default());
        serde_json::to_string(&report)
            .expect("report")
            .contains("paintOrder")
    };
    // The painter draws the stroke first when the order names it before the fill.
    for order in ["stroke", "markers stroke", "markers", "normal"] {
        assert!(!report(order, 2.0), "{order}");
    }
}
