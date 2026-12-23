use super::*;
use crate::test_support::*;
use crate::*;
use serde_json::{Value, json};

#[test]
fn inline_svg_serializes_proven_scalar_geometry_and_current_color() {
    let svg = json!({
        "kind":"element",
        "tag":"svg",
        "props":{"viewBox":{"kind":"literal","value":"0 0 24 24"}},
        "children":[{
            "kind":"element",
            "tag":"circle",
            "props":{
                "cx":{"kind":"literal","value":"12"},
                "cy":{"kind":"literal","value":"12"},
                "r":{"kind":"literal","value":"8.75"},
                "fill":{"kind":"literal","value":"none"},
                "stroke":{"kind":"literal","value":"currentColor"},
                "strokeWidth":{"kind":"literal","value":"2.5"}
            }
        }]
    });
    let serialized =
        serialized_inline_svg(&svg, Some(0xff0000ff), &env()).expect("serializable svg");
    assert!(serialized.contains("xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(serialized.contains("stroke-width=\"2.5\""));
    assert!(serialized.contains("color=\"#ff0000\""));
    assert!(serialized.contains("stroke=\"currentColor\""));
}

#[test]
fn inline_svg_rasterizes_clipped_gradient_local_use_and_mixed_text() {
    let el = |tag: &str, attrs: &[(&str, &str)], children: Vec<Value>| {
        let props = attrs
            .iter()
            .map(|(k, v)| (k.to_string(), json!({"kind":"literal","value":v})))
            .collect::<serde_json::Map<_, _>>();
        json!({"kind":"element","tag":tag,"props":props,"children":children})
    };
    let text = |s: &str| json!({"kind":"text","parts":[{"kind":"literal","value":s}]});
    let defs = el(
        "defs",
        &[],
        vec![
            el(
                "linearGradient",
                &[("id", "shade")],
                vec![
                    el("stop", &[("offset", "0"), ("stopColor", "#ff0000")], vec![]),
                    el(
                        "stop",
                        &[("offset", "1"), ("stop-color", "#0000ff")],
                        vec![],
                    ),
                ],
            ),
            el(
                "clipPath",
                &[("id", "limit")],
                vec![el("rect", &[("width", "48"), ("height", "12")], vec![])],
            ),
            el(
                "path",
                &[
                    ("id", "curve"),
                    ("d", "M0 0H64V12H0Z"),
                    ("fill", "url(#shade)"),
                ],
                vec![],
            ),
        ],
    );
    let mut label = el(
        "text",
        &[
            ("x", "1"),
            ("y", "30"),
            ("fill", "red"),
            ("style", "fill: blue"),
        ],
        vec![text("A&"), el("tspan", &[], vec![text("B")]), text("C")],
    );
    label["style"] = json!([{"property":"fillPaint","value":{"kind":"color","value":"#00ff00"}},{"property":"fillPaint","when":{"interaction":"hover"},"value":{"kind":"color","value":"#ff0000"}}]);
    let node = el(
        "svg",
        &[("viewBox", "0 0 64 32")],
        vec![
            defs,
            el(
                "use",
                &[("xlink:href", "#curve"), ("clipPath", "url(#limit)")],
                vec![],
            ),
            label,
        ],
    );
    let svg = serialized_inline_svg(&node, None, &env()).expect("serialize");
    assert!(svg.contains("A&amp;<tspan>B</tspan>C"));
    assert!(!svg.contains("fill: blue"));
    let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("valid svg");
    let mut pixels = resvg::tiny_skia::Pixmap::new(64, 32).expect("pixmap");
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    let data = pixels.pixels();
    assert!(data[4].red() > data[4].blue());
    assert!(data[44].blue() > data[44].red());
    assert_eq!(data[54].alpha(), 0);
    assert!(
        data[64 * 14..]
            .iter()
            .any(|p| p.green() > 0 && p.red() == 0 && p.blue() == 0)
    );
}

#[test]
fn inline_svg_unresolved_stop_does_not_become_a_black_gradient() {
    let node = json!({"kind":"element","tag":"svg","props":{"viewBox":{"kind":"literal","value":"0 0 8 8"}},"children":[
        {"kind":"element","tag":"linearGradient","props":{"id":{"kind":"literal","value":"paint"}},"children":[
            {"kind":"element","tag":"stop","props":{"stop-color":{"kind":"literal","value":"var(--unknown)"}}}
        ]},
        {"kind":"element","tag":"path","props":{"d":{"kind":"literal","value":"M0 0H8V8H0Z"},"fill":{"kind":"literal","value":"url(#paint)"}}}
    ]});
    let svg = serialized_inline_svg(&node, None, &env()).expect("local reference");
    assert!(svg.contains("url(#paint)"));
    assert!(!svg.contains("linearGradient"));
    let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("valid svg");
    let mut pixels = resvg::tiny_skia::Pixmap::new(8, 8).expect("pixmap");
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    assert!(pixels.pixels().iter().all(|p| p.alpha() == 0));
}

#[test]
fn inline_svg_local_paints_and_color_matrix_obey_references() {
    let mut node = json!({"kind":"element","tag":"svg","props":{"width":{"kind":"literal","value":16},"height":{"kind":"literal","value":8}},"children":[
        {"kind":"element","tag":"defs","children":[
            {"kind":"element","tag":"filter","props":{"id":{"kind":"literal","value":"gray"}},"children":[
                {"kind":"element","tag":"feColorMatrix","props":{"in":{"kind":"literal","value":"SourceGraphic"},"type":{"kind":"literal","value":"saturate"},"values":{"kind":"literal","value":"0"}}}
            ]},
            {"kind":"element","tag":"clipPath","props":{"id":{"kind":"literal","value":"left"}},"children":[
                {"kind":"element","tag":"rect","props":{"width":{"kind":"literal","value":"8"},"height":{"kind":"literal","value":"8"}}}
            ]},
            {"kind":"element","tag":"linearGradient","props":{"id":{"kind":"literal","value":"red"}},"children":[
                {"kind":"element","tag":"stop","props":{"offset":{"kind":"literal","value":"0"},"stop-color":{"kind":"literal","value":"#ff0000"}}}
            ]}
        ]},
        {"kind":"element","tag":"rect","props":{"width":{"kind":"literal","value":"16"},"height":{"kind":"literal","value":"8"},"style":{"kind":"literal","value":{"fill":"url(\"#red\")","clip-path":"url('#left')"}}},"style":[{"property":"opacity","value":{"kind":"number","value":0.6}}]}
    ]});
    let render = |node: &Value| {
        let svg = serialized_inline_svg(node, None, &env()).expect("serialize");
        let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("parse");
        let mut pixels = resvg::tiny_skia::Pixmap::new(16, 8).expect("pixmap");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut pixels.as_mut(),
        );
        assert_eq!(pixels.pixels()[76].alpha(), 0);
        pixels.pixels()[68]
    };
    let red = render(&node);
    assert!(red.red() > 140 && red.green() == 0 && red.alpha() < 160);
    node["children"][1]["props"]["style"]["value"]["filter"] = json!("url(#gray)");
    let gray = render(&node);
    assert!(gray.red() > 0 && gray.red().abs_diff(gray.green()) <= 1);
    node["children"][0]["children"][0]["children"][0]["tag"] = json!("feUnsupported");
    assert!(serialized_inline_svg(&node, None, &env()).is_err());
    node["children"][0]["children"][0]["children"][0]["tag"] = json!("feColorMatrix");
    node["children"][1]["props"]["style"]["value"]["filter"] =
        json!("url(https://example.org/other.svg#gray)");
    // The rectangle with the external filter is left out; the definitions remain.
    let serialized = serialized_inline_svg(&node, None, &env()).expect("drawing");
    assert!(!serialized.contains("<rect width=\"16\""), "{serialized}");
}

#[test]
fn typed_vector_styles_change_the_drawn_svg() {
    let alpha = |pixels: &resvg::tiny_skia::Pixmap, x: u32, y: u32| {
        pixels.pixel(x, y).map_or(0, |pixel| pixel.alpha())
    };
    let keyword = |value: &str| json!({"kind":"keyword","value":value});
    let px = |value: f64| json!({"kind":"length","value":value,"unit":"px"});

    // fillRule: the inner square of a same-direction path is filled or a hole.
    let ring = json!({"d":"M0 0H16V16H0Z M4 4H12V12H4Z"});
    let filled = svg_pixels(json!([svg_el("path", ring.clone(), json!({}), json!([]))]));
    let hole = svg_pixels(json!([svg_el(
        "path",
        ring,
        json!({"fillRule":keyword("evenodd")}),
        json!([])
    )]));
    assert_eq!((alpha(&filled, 8, 8), alpha(&hole, 8, 8)), (255, 0));

    // Gradient stop color and opacity come from typed winners.
    let gradient = svg_pixels(json!([
        svg_el(
            "linearGradient",
            json!({"id":"g"}),
            json!({}),
            json!([svg_el(
                "stop",
                json!({"offset":"0"}),
                json!({
                    "gradientStopColor":{"kind":"color","value":"#ff0000"},
                    "gradientStopOpacity":{"kind":"number","value":0.5}
                }),
                json!([])
            )])
        ),
        svg_el(
            "rect",
            json!({"width":"32","height":"16","fill":"url(#g)"}),
            json!({}),
            json!([])
        )
    ]));
    let red = gradient.pixel(5, 5).expect("pixel");
    assert!(red.red() > 100 && red.green() == 0 && red.alpha().abs_diff(128) <= 1);

    // Stroke caps, dashes and geometry replace the authored attributes.
    let line = |style: Value| {
        svg_pixels(json!([svg_el(
            "path",
            json!({"d":"M8 8H24","stroke":"#000","strokeWidth":"8"}),
            style,
            json!([])
        )]))
    };
    assert_eq!(alpha(&line(json!({})), 6, 8), 0);
    assert_eq!(
        alpha(&line(json!({"strokeLineCap":keyword("square")})), 6, 8),
        255
    );
    let dashed = line(json!({"strokeDashArray":{"kind":"dashPattern","dashes":[
        {"value":4,"unit":"px"},{"value":4,"unit":"px"}]}}));
    assert_eq!((alpha(&dashed, 9, 8), alpha(&dashed, 14, 8)), (255, 0));
    let circle = svg_pixels(json!([svg_el(
        "circle",
        json!({"r":"1"}),
        json!({"shapeCenterX":px(16.0),"shapeCenterY":px(8.0),"shapeRadius":px(6.0)}),
        json!([])
    )]));
    assert_eq!((alpha(&circle, 16, 4), alpha(&circle, 1, 1)), (255, 0));

    // edgeRendering: a crisp diagonal has no partly covered pixels.
    let diagonal = |style: Value| {
        svg_pixels(json!([svg_el(
            "path",
            json!({"d":"M0 0L32 16V0Z"}),
            style,
            json!([])
        )]))
    };
    let partial = |pixels: &resvg::tiny_skia::Pixmap| {
        pixels
            .pixels()
            .iter()
            .filter(|pixel| !matches!(pixel.alpha(), 0 | 255))
            .count()
    };
    assert!(partial(&diagonal(json!({}))) > 0);
    assert_eq!(
        partial(&diagonal(json!({"edgeRendering":keyword("crisp")}))),
        0
    );

    // paintOrder: with the stroke below, the fill covers its inner half.
    let bordered = |style: Value| {
        svg_pixels(json!([svg_el(
            "rect",
            json!({"x":"4","y":"4","width":"24","height":"8","fill":"#00f",
                "stroke":"#f00","strokeWidth":"4"}),
            style,
            json!([])
        )]))
    };
    assert_eq!(bordered(json!({})).pixel(5, 8).expect("pixel").red(), 255);
    assert_eq!(
        bordered(json!({"paintOrder":keyword("stroke fill markers")}))
            .pixel(5, 8)
            .expect("pixel")
            .blue(),
        255
    );

    // maskChannel: an opaque black mask shows nothing by luminance, all by alpha.
    let masked = |style: Value| {
        svg_pixels(json!([
            svg_el(
                "mask",
                json!({"id":"m","x":"0","y":"0","width":"32","height":"16",
                "maskUnits":"userSpaceOnUse"}),
                style,
                json!([svg_el(
                    "rect",
                    json!({"width":"32","height":"16"}),
                    json!({}),
                    json!([])
                )])
            ),
            svg_el(
                "rect",
                json!({"width":"32","height":"16","mask":"url(#m)"}),
                json!({}),
                json!([])
            )
        ]))
    };
    assert_eq!(alpha(&masked(json!({})), 8, 8), 0);
    assert_eq!(
        alpha(&masked(json!({"maskChannel":keyword("alpha")})), 8, 8),
        255
    );
}

#[test]
fn markers_and_flood_filters_no_longer_drop_the_drawing() {
    let pixels = svg_pixels(json!([
        svg_el(
            "marker",
            json!({"id":"dot","markerWidth":"4","markerHeight":"4","refX":"2",
            "refY":"2","markerUnits":"userSpaceOnUse"}),
            json!({}),
            json!([svg_el(
                "rect",
                json!({"width":"4","height":"4","fill":"#0f0"}),
                json!({}),
                json!([])
            )])
        ),
        svg_el(
            "path",
            json!({"d":"M8 8H24","stroke":"#000","markerStart":"url(#dot)"}),
            json!({}),
            json!([])
        )
    ]));
    assert_eq!(pixels.pixel(7, 7).expect("pixel").green(), 255);
    let flood = svg_pixels(json!([
        svg_el(
            "filter",
            json!({"id":"f","x":"0","y":"0","width":"1","height":"1"}),
            json!({"filterColorSpace":{"kind":"keyword","value":"srgb"}}),
            json!([svg_el(
                "feFlood",
                json!({}),
                json!({
                    "filterFloodColor":{"kind":"color","value":"#0000ff"},
                    "filterFloodOpacity":{"kind":"number","value":0.5}
                }),
                json!([])
            )])
        ),
        svg_el(
            "rect",
            json!({"width":"32","height":"16","filter":"url(#f)"}),
            json!({}),
            json!([])
        )
    ]));
    let blue = flood.pixel(8, 8).expect("pixel");
    assert!(blue.alpha().abs_diff(128) <= 1 && blue.blue() > 100 && blue.red() == 0);
}

#[test]
fn inline_svg_rejects_external_references() {
    let path = json!({"kind":"element","tag":"path","props":{"fill":{"kind":"literal","value":"url(https://example.org/a.svg#shade)"}}});
    assert!(serialized_inline_svg(&path, None, &env()).is_err());
    for key in ["href", "xlink:href", "xlinkHref"] {
        let n = json!({"kind":"element","tag":"use","props":{(key):{"kind":"literal","value":"file:///tmp/icon.svg#path"}}});
        assert!(serialized_inline_svg(&n, None, &env()).is_err());
    }
}

#[test]
fn inline_svg_with_an_unproven_attribute_is_not_serialized() {
    let svg = json!({
        "kind":"element",
        "tag":"svg",
        "children":[{
            "kind":"element",
            "tag":"circle",
            "props":{"r":{"kind":"opaque","text":"radius"}}
        }]
    });
    // The circle alone is left out and reported; the rest of the drawing stays.
    let serialized = serialized_inline_svg(&svg, None, &env()).expect("drawing");
    assert!(!serialized.contains("circle"), "{serialized}");
    let mut report = RenderReport::default();
    inline_svg::report(&svg, &env(), &mut report);
    assert!(
        report.unrenderable[0]
            .reason
            .contains("attribute r is unproven"),
        "{report:?}"
    );
    // At the root nothing is left to draw.
    let root = json!({"kind":"element","tag":"svg",
        "props":{"width":{"kind":"opaque","text":"size"}}});
    assert!(serialized_inline_svg(&root, None, &env()).is_err());
}

#[test]
fn a_generic_family_the_machine_lacks_is_drawn_in_the_bundled_font() {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_font_data(damascene_fonts_roboto::ROBOTO_REGULAR.to_vec());
    assert_eq!(held_family(&fonts, "serif"), "Roboto");
    assert!(fonts.faces().any(|face| face.families[0].0 == "Roboto"));
}
