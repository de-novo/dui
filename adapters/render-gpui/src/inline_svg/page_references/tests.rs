use super::{Page, PageReferences};
use serde_json::{Value, json};

fn el(id: &str, tag: &str, props: Value, children: Vec<Value>) -> Value {
    let props = props
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, value)| (name.clone(), json!({"kind":"literal","value":value})))
        .collect::<serde_json::Map<_, _>>();
    json!({"kind":"element","id":id,"tag":tag,"props":props,"style":[],"children":children})
}

fn svg(id: &str, children: Vec<Value>) -> Value {
    el(
        id,
        "svg",
        json!({"width":16,"height":16,"viewBox":"0 0 16 16"}),
        children,
    )
}

/// `<symbol id="i">` with a red square, filled from a gradient of the drawing `paints`.
fn symbol(fill: &str) -> Value {
    let square = el(
        "square",
        "rect",
        json!({"width":16,"height":16,"fill":fill}),
        vec![],
    );
    el(
        "symbol",
        "symbol",
        json!({"id":"i","viewBox":"0 0 16 16"}),
        vec![square],
    )
}

fn icon(id: &str) -> Value {
    svg(id, vec![el("use", "use", json!({"href":"#i"}), vec![])])
}

fn page(children: Vec<Value>) -> Value {
    el("page", "div", json!({}), children)
}

/// The colour in the middle of the drawing `id` of `page`, and what the report says.
fn middle(page: &Value, id: &str) -> ([u8; 4], usize) {
    let node = page["children"]
        .as_array()
        .and_then(|children| children.iter().find(|child| child["id"] == id))
        .expect("drawing");
    let env = crate::RenderEnv {
        page_references: PageReferences::of(Some(page)),
        ..crate::RenderEnv::default()
    };
    let text = crate::serialized_inline_svg(node, None, &env).expect("serialize");
    let tree = usvg::Tree::from_str(&text, &crate::svg_options(&text)).expect("parse");
    let mut pixels = resvg::tiny_skia::Pixmap::new(16, 16).expect("pixmap");
    let still = resvg::tiny_skia::Transform::identity();
    resvg::render(&tree, still, &mut pixels.as_mut());
    let mut report = crate::RenderReport::default();
    super::report(page, &mut report);
    let pixel = pixels.pixel(8, 8).expect("pixel");
    (
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
        report.unrenderable.len(),
    )
}

const RED: [u8; 4] = [255, 0, 0, 255];
const CLEAR: [u8; 4] = [0; 4];

#[test]
fn a_symbol_is_drawn_wherever_the_page_uses_it() {
    let page = page(vec![
        icon("before"),
        svg(
            "sprite",
            vec![
                symbol("#ff0000"),
                el("use", "use", json!({"href":"#i"}), vec![]),
            ],
        ),
        icon("after"),
    ]);
    for id in ["before", "sprite", "after"] {
        assert_eq!(middle(&page, id), (RED, 0), "{id}");
    }
}

#[test]
fn a_symbol_brings_the_gradient_of_a_third_drawing() {
    let stop = |offset: u32| {
        el(
            &format!("stop{offset}"),
            "stop",
            json!({"offset":offset,"stop-color":"#ff0000"}),
            vec![],
        )
    };
    let gradient = el(
        "gradient",
        "linearGradient",
        json!({"id":"red"}),
        vec![stop(0), stop(1)],
    );
    let page = |hidden: bool| {
        let mut paints = svg("paints", vec![gradient.clone()]);
        if hidden {
            paints["style"] =
                json!([{"property":"display","value":{"kind":"keyword","value":"none"}}]);
        }
        page(vec![
            paints,
            svg("sprite", vec![symbol("url(#red)")]),
            icon("icon"),
        ])
    };
    assert_eq!(middle(&page(false), "icon"), (RED, 0));
    // Chrome finds no gradient in a drawing that is not displayed.
    assert_eq!(middle(&page(true), "icon"), (CLEAR, 0));
}

#[test]
fn an_element_that_is_no_drawing_is_reported() {
    let page = page(vec![
        el("block", "div", json!({"id":"i"}), vec![]),
        icon("icon"),
    ]);
    assert_eq!(middle(&page, "icon"), (CLEAR, 1));
}

#[test]
fn a_symbol_takes_the_color_of_the_place_that_uses_it() {
    // An executed page writes the color of the definition's place on every element there.
    let ink = |property: &str, color: &str, provenance: Value| {
        json!({"property":property,"value":{"kind":"color","value":color},"provenance":provenance,
               "from":{"syntax":"stylesheet","text":property}})
    };
    let blue =
        |node: &mut Value| node["style"] = json!([ink("color", "#0000ff", json!("inherited"))]);
    let sprite = |paint: Value| {
        let mut symbol = symbol("currentColor");
        blue(&mut symbol);
        blue(&mut symbol["children"][0]);
        let style = symbol["children"][0]["style"].as_array_mut();
        style.expect("style").push(paint);
        let mut sprite = svg(
            "sprite",
            vec![symbol, el("use", "use", json!({"href":"#i"}), vec![])],
        );
        sprite["style"] = json!([ink("color", "#0000ff", Value::Null)]);
        sprite
    };
    let page = |paint: Value| {
        let mut icon = icon("icon");
        icon["style"] = json!([ink("color", "#ff0000", Value::Null)]);
        page(vec![sprite(paint), icon])
    };
    let recorded = json!(dui_core::source_model::StyleDeclarationProvenance::CurrentColor);
    let own = page(ink("fillPaint", "#0000ff", recorded));
    assert_eq!(middle(&own, "icon"), (RED, 0));
    assert_eq!(middle(&own, "sprite"), ([0, 0, 255, 255], 0));
    // A paint that the symbol declares stays.
    let fixed = page(ink("fillPaint", "#0000ff", Value::Null));
    assert_eq!(middle(&fixed, "icon"), ([0, 0, 255, 255], 0));
}

#[test]
fn many_references_out_of_a_drawing_are_one_reason() {
    let uses = ["a", "b"].map(|id| {
        let target = json!({"href": format!("#{id}")});
        el(id, "use", target, vec![])
    });
    let targets = ["a", "b"].map(|id| el(id, "div", json!({"id": id}), vec![]));
    let mut children = vec![svg("logo", uses.to_vec())];
    children.extend(targets);
    let mut report = crate::RenderReport::default();
    super::report(&page(children), &mut report);
    let reasons: Vec<_> = report
        .unrenderable
        .iter()
        .map(|issue| &issue.reason)
        .collect();
    assert_eq!(reasons.len(), 2);
    assert_eq!(reasons[0], reasons[1]);
}

#[test]
fn a_page_is_searched_for_ids_only_when_a_drawing_names_one() {
    let square = el("square", "rect", json!({"fill":"red"}), vec![]);
    let plain = page(vec![svg("a", vec![square])]);
    let found = Page::of(&plain);
    assert!(found.used_elsewhere(0).copies.is_empty());
    assert!(found.first.get().is_none());
    let naming = page(vec![icon("a"), svg("b", vec![symbol("red")])]);
    let found = Page::of(&naming);
    assert_eq!(found.used_elsewhere(0).copies.len(), 1);
    assert!(found.first.get().is_some());
}

fn notices_for(children: Vec<Value>) -> std::collections::BTreeSet<String> {
    let drawing = svg("scene", children);
    super::visible_references(&drawing, &crate::RenderEnv::default(), Default::default())
}

#[test]
fn inherited_paint_stops_at_the_consumers_own_fill() {
    let inside = |child| {
        notices_for(vec![el(
            "group",
            "g",
            json!({"visibility":"hidden","fill":"url(#red)","stroke":"url(#edge)"}),
            vec![child],
        )])
    };
    let rect = |props| el("child", "rect", props, vec![]);
    let shown = inside(rect(json!({"visibility":"visible"})));
    assert!(shown.contains("red") && shown.contains("edge"));
    for props in [
        json!({"visibility":"visible","fill":"none"}),
        json!({"visibility":"visible","fill":"blue"}),
        json!({"visibility":"visible","style":{"fill":"none"}}),
    ] {
        let ids = inside(rect(props));
        assert!(ids.contains("edge") && !ids.contains("red"), "{ids:?}");
    }
    let other = inside(rect(json!({"visibility":"visible","fill":"url(#blue)"})));
    assert!(other.contains("blue") && !other.contains("red"));
    let mut typed = rect(json!({"visibility":"visible","fill":"url(#red)"}));
    typed["style"] = json!([{"property":"fillPaint","value":{"kind":"color","value":"#112233"}}]);
    assert!(!inside(typed).contains("red"));
    assert!(inside(rect(json!({}))).is_empty());
}

#[test]
fn a_cycle_or_hidden_leaf_alone_does_not_establish_group_visibility() {
    let instance = el("u", "use", json!({"href":"#tile"}), vec![]);
    let tile = el(
        "g",
        "g",
        json!({"id":"tile","fill":"url(#red)"}),
        vec![
            el("loop", "use", json!({"href":"#tile"}), vec![]),
            el("r", "rect", json!({"visibility":"hidden"}), vec![]),
        ],
    );
    let defs = el("defs", "defs", json!({}), vec![tile]);
    assert!(notices_for(vec![defs, instance]).is_empty());
    for tag in [
        "symbol",
        "pattern",
        "mask",
        "marker",
        "clipPath",
        "linearGradient",
    ] {
        let unused = el(
            "unused",
            tag,
            json!({"id":"unused"}),
            vec![el("leaf", "rect", json!({"fill":"url(#red)"}), vec![])],
        );
        assert!(notices_for(vec![unused]).is_empty(), "{tag}");
    }
}

#[test]
fn every_caller_of_a_shared_leaf_keeps_its_own_paint_and_owner() {
    let leaf = el(
        "path",
        "rect",
        json!({"id":"shape","visibility":"visible"}),
        vec![],
    );
    let group = |name: &str| {
        el(
            name,
            "g",
            json!({"id":name,"visibility":"hidden"}),
            vec![el(
                &format!("{name}-use"),
                "use",
                json!({"href":"#shape"}),
                vec![],
            )],
        )
    };
    let defs = el(
        "defs",
        "defs",
        json!({}),
        vec![leaf, group("a"), group("b")],
    );
    let a = el(
        "one",
        "use",
        json!({"href":"#a","fill":"url(#red)"}),
        vec![],
    );
    let b = el(
        "two",
        "use",
        json!({"href":"#b","fill":"url(#blue)"}),
        vec![],
    );
    for calls in [vec![defs.clone(), a.clone(), b.clone()], vec![defs, b, a]] {
        let ids = notices_for(calls);
        for id in ["a", "b", "shape", "red", "blue"] {
            assert!(ids.contains(id), "{id}: {ids:?}");
        }
    }
}

#[test]
fn marker_notice_follows_the_serialized_winner() {
    let check = |props, style, expected: &[&str]| {
        let mut path = el("p", "path", props, vec![]);
        path["style"] = style;
        assert_eq!(
            notices_for(vec![path]),
            expected.iter().map(|id| id.to_string()).collect()
        );
    };
    let marker =
        |value: &str| json!({"property":"pathMarkerEnd","value":{"kind":"keyword","value":value}});
    let props = json!({"markerEnd":"url(#attr)","style":{"marker-end":"url(#style)"}});
    check(props.clone(), json!([]), &["style"]);
    check(props.clone(), json!([marker("#old"), marker("none")]), &[]);
    check(
        props.clone(),
        json!([marker("none"), marker("#new")]),
        &["new"],
    );
    check(props, json!([marker("inherit")]), &[]);
    check(
        json!({"markerEnd":"url(#attr)","style":{"marker-end":"none"}}),
        json!([]),
        &["attr"],
    );
    check(
        json!({"markerEnd":"url(#attr)","style":{"markerEnd":"url(#ignored)"}}),
        json!([]),
        &["attr"],
    );
    check(
        json!({"marker-end":"url(#first)","markerEnd":"url(#second)"}),
        json!([]),
        &["first"],
    );
}

#[test]
fn marker_positions_stop_independently_without_losing_group_effects() {
    let path = |id: &str, props| el(id, "path", props, vec![]);
    let parent = |children| {
        el(
            "g",
            "g",
            json!({
                "markerStart":"url(#start)","marker-mid":"url(#mid)","markerEnd":"url(#end)",
                "clipPath":"url(#clip)","filter":"url(#filter)","mask":"url(#mask)"
            }),
            children,
        )
    };
    let custom = path(
        "a",
        json!({"marker-start":"none","markerMid":"url(#custom)","marker-end":"inherit"}),
    );
    let ids = notices_for(vec![parent(vec![custom.clone()])]);
    for id in ["custom", "end", "clip", "mask", "filter"] {
        assert!(ids.contains(id), "{ids:?}");
    }
    assert!(!ids.contains("start") && !ids.contains("mid"));
    let sibling = path("b", json!({}));
    for children in [vec![custom.clone(), sibling.clone()], vec![sibling, custom]] {
        let ids = notices_for(vec![parent(children)]);
        for id in ["custom", "start", "mid", "end"] {
            assert!(ids.contains(id), "{ids:?}");
        }
    }
    let ids = notices_for(vec![parent(vec![el("r", "rect", json!({}), vec![])])]);
    assert!(
        ids.contains("mask")
            && !ids.contains("start")
            && !ids.contains("mid")
            && !ids.contains("end")
    );
}

#[test]
fn shared_marker_consumers_keep_each_callers_unblocked_positions() {
    let path = el(
        "path",
        "path",
        json!({"id":"shape","markerEnd":"none","marker-mid":"url(#own)"}),
        vec![],
    );
    let defs = el("defs", "defs", json!({}), vec![path]);
    let a = el(
        "a",
        "use",
        json!({"href":"#shape","markerStart":"url(#one)","marker-end":"url(#blocked)"}),
        vec![],
    );
    let b = el(
        "b",
        "use",
        json!({"href":"#shape","marker-start":"url(#two)","markerMid":"url(#replaced)"}),
        vec![],
    );
    for calls in [vec![defs.clone(), a.clone(), b.clone()], vec![defs, b, a]] {
        let ids = notices_for(calls);
        for id in ["one", "two", "own"] {
            assert!(ids.contains(id), "{ids:?}");
        }
        assert!(!ids.contains("blocked") && !ids.contains("replaced"));
    }
}

#[test]
fn middle_markers_follow_authored_vertices() {
    let mut failures = Vec::new();
    for (tag, data, expected) in [
        ("path", "", false),
        ("path", "M0 0", false),
        ("path", "M0 0Z", false),
        ("path", "M0 0L0 0", false),
        ("path", "M0 0L8 8", false),
        ("path", "M0 0Q4 2 8 8", false),
        ("path", "M0 0C4 8 6 8 8 0", false),
        ("path", "M0 0A8 8 0 1 1 8 0", false),
        ("path", "M0 0A0 8 0 0 1 8 0", false),
        ("path", "M0 0A8 8 0 1 1 8 0L12 4", true),
        ("path", "M2 2h5a8 8 0 1 1 0 0", false),
        ("path", "M2 2H7A8 8 0 1 1 7 2", false),
        ("path", "M0 0L8 8Z", true),
        ("path", "M0 0 4 2 8 8", true),
        ("path", "M0 0L0 0L8 8", true),
        ("polyline", "", false),
        ("polyline", "0,0", false),
        ("polyline", "0,0 8,8", false),
        ("polyline", "0,0 0,0", false),
        ("polyline", "0,0 4,2 8,8", true),
        ("polygon", "0,0", false),
        ("polygon", "0,0 8,8", true),
        // Unresolved topology cannot prove absence.
        ("polyline", "0,0 8", true),
        ("polyline", "0,0 ?", true),
        ("path", "M0 0 L", true),
    ] {
        let key = if tag == "path" { "d" } else { "points" };
        let leaf = el(
            "leaf",
            tag,
            json!({(key):data,"markerMid":"url(#tip)","marker-end":"url(#end)"}),
            vec![],
        );
        let ids = notices_for(vec![leaf]);
        assert!(ids.contains("end"));
        if ids.contains("tip") != expected {
            failures.push((tag, data));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn typed_path_data_controls_middle_marker_demand() {
    let check = |d: &str, value: Value| {
        let mut path = el("p", "path", json!({"d":d,"marker-mid":"url(#tip)"}), vec![]);
        path["style"] = json!([{"property":"pathData","value":value}]);
        notices_for(vec![path]).contains("tip")
    };
    assert!(!check("M0 0H4V4", json!({"kind":"keyword","value":"none"})));
    let outline = json!({"kind":"clipShape","clips":[{"shape":{"path":{"segments":[
        {"kind":"move","x":0,"y":0},{"kind":"line","x":4,"y":0},{"kind":"close"}]}}}]});
    assert!(check("M0 0H4", outline));
    assert!(check("M0 0H4", json!({"kind":"token","token":"missing"})));
}

#[test]
fn shared_instances_request_middle_markers_only_from_visible_consumers() {
    for (data, restored, expected) in [
        ("M0 0H4", false, false),
        ("M0 0H4V4", false, true),
        ("M0 0H4V4", true, true),
    ] {
        let mut props = json!({"id":"shape","d":data});
        if restored {
            props["visibility"] = json!("visible");
        }
        let defs = el(
            "defs",
            "defs",
            json!({}),
            vec![el("leaf", "path", props, vec![])],
        );
        let shown = el(
            "a",
            "use",
            json!({"href":"#shape","marker-mid":"url(#on)"}),
            vec![],
        );
        let hidden = el(
            "b",
            "use",
            json!({"href":"#shape","visibility":"hidden","markerMid":"url(#off)"}),
            vec![],
        );
        let zero = el(
            "z",
            "use",
            json!({"href":"#shape","opacity":0,"markerMid":"url(#zero)"}),
            vec![],
        );
        for calls in [
            vec![defs.clone(), shown.clone(), hidden.clone(), zero.clone()],
            vec![defs, zero, hidden, shown],
        ] {
            let ids = notices_for(calls);
            assert_eq!(ids.contains("on"), expected, "{ids:?}");
            assert_eq!(ids.contains("off"), restored, "{ids:?}");
            assert!(!ids.contains("zero"));
        }
    }
}

#[test]
fn unknown_vertex_data_does_not_prove_absence() {
    let env = crate::RenderEnv::default();
    for (tag, props, expected) in [
        ("path", json!({}), None),
        ("path", json!({"d":"M0 0L"}), None),
        ("path", json!({"d":"M0 0L4 4 M1 1L5 5"}), None),
        ("polyline", json!({"points":"0,0 3"}), None),
        ("polyline", json!({"points":"   "}), Some(false)),
        ("line", json!({}), Some(false)),
        ("path", json!({"d":"m1 1v4z"}), Some(true)),
    ] {
        let leaf = el("leaf", tag, props, vec![]);
        assert_eq!(
            super::marker_vertices::middle(&leaf, &[], 16.0, &env),
            expected,
            "{leaf}"
        );
    }
}

#[test]
fn repeated_use_chains_with_a_cycle_keep_only_live_middle_marker_callers() {
    let mut definitions = vec![el("p", "path", json!({"id":"s0","d":"M0 0H4V4"}), vec![])];
    for depth in 1..=16 {
        let target = format!("#s{}", depth - 1);
        let mut children = vec![
            el(
                &format!("left{depth}"),
                "use",
                json!({"href":target}),
                vec![],
            ),
            el(
                &format!("right{depth}"),
                "use",
                json!({"href":target}),
                vec![],
            ),
        ];
        if depth == 1 {
            children.push(el("loop", "use", json!({"href":"#s16"}), vec![]));
        }
        definitions.push(el(
            &format!("g{depth}"),
            "g",
            json!({"id":format!("s{depth}")}),
            children,
        ));
    }
    let refs = notices_for(vec![
        el("defs", "defs", json!({}), definitions),
        el(
            "shown",
            "use",
            json!({"href":"#s16","markerMid":"url(#shown-tip)"}),
            vec![],
        ),
        el(
            "hidden",
            "use",
            json!({"href":"#s16","visibility":"hidden","markerMid":"url(#hidden-tip)"}),
            vec![],
        ),
    ]);
    assert!(
        refs.contains("shown-tip") && !refs.contains("hidden-tip"),
        "{refs:?}"
    );
}

fn text_path_notice(props: Value, content: &str, nested: bool) -> Option<(String, bool)> {
    let curve = el(
        "geometry",
        "path",
        json!({"id":"curve","d":"M0 8L16 8","xlink:title":"refused"}),
        vec![],
    );
    let run = json!({"kind":"text","parts":[{"kind":"literal","value":content}]});
    let link = el("link", "textPath", props, vec![run]);
    let child = if nested {
        el("span", "tspan", json!({}), vec![link])
    } else {
        link
    };
    let text = el("label", "text", json!({}), vec![child]);
    let scene = svg("scene", vec![text]);
    let root = page(vec![svg("source", vec![curve]), scene.clone()]);
    let env = crate::RenderEnv {
        page_references: PageReferences::of(Some(&root)),
        ..crate::RenderEnv::default()
    };
    assert_eq!(env.page_references.used_by(&scene).len(), 1);
    crate::inline_svg::missing(&scene, &env)
}

#[test]
fn text_path_reports_a_failed_external_curve_once() {
    for props in [
        json!({"href":"#curve"}),
        json!({"xlink:href":"#curve"}),
        json!({"href":"#curve","xlinkHref":"#curve"}),
    ] {
        let (reason, whole) = text_path_notice(props, "abc", false).expect("missing curve");
        assert!(!whole);
        assert_eq!(
            reason,
            "an element of another drawing: unsupported inline SVG attribute xlink:title"
        );
    }
}

#[test]
fn text_path_ignores_unconsumed_external_curves() {
    for (props, content, nested) in [
        (json!({"href":"#curve","visibility":"hidden"}), "abc", false),
        (json!({"href":"#curve","display":"none"}), "abc", false),
        (json!({"href":"#curve"}), "  ", false),
        (json!({"href":"#curve"}), "abc", true),
        (json!({"href":"#other","xlink:href":"#curve"}), "abc", false),
    ] {
        assert_eq!(text_path_notice(props, content, nested), None);
    }
}

#[test]
fn text_path_uses_geometry_without_painting_the_curve() {
    let curve = el(
        "geometry",
        "path",
        json!({"id":"curve","d":"M0 8L16 8","marker-end":"url(#tip)"}),
        vec![],
    );
    let defs = el("defs", "defs", json!({}), vec![curve]);
    let links = |child| {
        let link = el("link", "textPath", json!({"href":"#curve"}), vec![child]);
        let text = el("label", "text", json!({}), vec![link]);
        notices_for(vec![defs.clone(), text])
    };
    let run = json!({"kind":"text","parts":[{"kind":"literal","value":"abc"}]});
    let span = el("span", "tspan", json!({}), vec![run]);
    assert_eq!(links(span.clone()), ["curve".to_owned()].into());
    let link = el("anchor", "a", json!({}), vec![span]);
    assert_eq!(links(link), ["curve".to_owned()].into());
    let rect = el("box", "rect", json!({"width":8,"height":8}), vec![]);
    assert!(links(rect).is_empty());
}
