//! Vector drawing: SVG geometry, paint servers, filters, masks and markers (SVG 2, CSS Masking
//! 1, Filter Effects 1). The scenes follow the vector pictures of `src/pictures.ts`.
use super::{Table, is_screen_unit, row};
use crate::{
    css::{text, word},
    scene::{Decl, SceneNode, el, px},
    scenes::stage,
    style, table,
};
use serde_json::{Value, json};

/// A tag with attributes.
pub fn shape(tag: &str, own: Vec<Decl>, props: &[(&str, &str)]) -> SceneNode {
    let bare = el(tag, own);
    props
        .iter()
        .fold(bare, |node, (name, value)| node.prop(name, *value))
}

/// An SVG canvas of 150x95 pixels on the 160x100 page.
fn canvas(props: &[(&str, &str)]) -> SceneNode {
    let size = style! { display: "block", width: "150px", height: "95px" };
    shape("svg", size, props)
}

/// Drawings in user units of a pixel.
fn page(children: impl IntoIterator<Item = SceneNode>) -> SceneNode {
    stage([canvas(&[("viewBox", "0 0 150 95")]).with(children)])
}

fn blue() -> Vec<Decl> {
    style! { fillPaint: "#4040ff" }
}

const STAR: &str = "M60 5 L85 90 L15 35 L105 35 L35 90 Z";

/// A closed outline of straight segments, as a one-entry clip shape list.
fn outline(points: &[[i32; 2]]) -> Value {
    let segment = |(index, [x, y]): (usize, &[i32; 2])| {
        let kind = if index == 0 { "move" } else { "line" };
        json!({ "kind": kind, "x": x, "y": y })
    };
    let mut segments: Vec<Value> = points.iter().enumerate().map(segment).collect();
    segments.push(json!({ "kind": "close" }));
    json!({ "kind": "clipShape", "clips": [{ "shape": { "path": { "segments": segments } } }] })
}

/// SVG 2 §9.2: the `d` property is a `path()` of the path data.
fn path_css(value: &Value) -> String {
    if let Some(word) = word(Some(value)) {
        return format!("d: {word}");
    }
    let segments = value["clips"][0]["shape"]["path"]["segments"].as_array();
    let segment = |segment: &Value| {
        let letter = match segment["kind"].as_str() {
            Some("close") => return "Z".to_owned(),
            Some("move") => "M",
            _ => "L",
        };
        format!("{letter} {} {}", text(&segment["x"]), text(&segment["y"]))
    };
    let data: Vec<String> = segments.into_iter().flatten().map(segment).collect();
    format!("d: path(\"{}\")", data.join(" "))
}

fn view_box(x: i32, y: i32, width: i32, height: i32) -> Value {
    json!({ "kind": "clipShape", "clips": [{ "shape": { "xywh": {
        "x": px(x), "y": px(y), "width": px(width), "height": px(height),
    } } }] })
}

/// SVG 2 §8.6: the view box attribute, `min-x min-y width height` in user units.
fn view_box_attribute(value: &Value) -> Vec<(String, String)> {
    let own = &value["clips"][0]["shape"]["xywh"];
    if own.is_null() {
        return Vec::new();
    }
    let parts = ["x", "y", "width", "height"].map(|part| text(&own[part]["value"]));
    vec![("viewBox".to_owned(), parts.join(" "))]
}

fn geometry_rows() -> Table {
    let circle = || {
        let at = [("cx", "60"), ("cy", "45"), ("r", "12")];
        page([shape("circle", blue(), &at).target()])
    };
    let rect = |x, y, width, height| {
        let at = [("x", x), ("y", y), ("width", width), ("height", height)];
        page([shape("rect", blue(), &at).target()])
    };
    let small = || rect("20", "20", "70", "40");
    let wide = || rect("5", "2", "140", "90");
    // One viewport or container unit, where the shared example would reach a limit.
    let one_of_screen = |unit: &str| is_screen_unit(unit).then_some(1.0);
    let drawing = canvas(&[]).target().with([
        shape("path", blue(), &[("d", "M20 10 L140 30 L50 90 Z")]),
        shape(
            "circle",
            style! { fillPaint: "#ff8000" },
            &[("cx", "50"), ("cy", "35"), ("r", "20")],
        ),
    ]);
    let turned = style! {
        fillPaint: "#8888ff",
        transform: json!({ "kind": "transforms", "operations": [{ "rotate": { "degrees": 20 } }] }),
        transformOriginX: "0%",
        transformOriginY: "0%",
    };
    let turned = shape(
        "rect",
        turned,
        &[("x", "60"), ("y", "20"), ("width", "60"), ("height", "40")],
    );
    table! {
        shapeX: row("30px", "10px", small()).css("x"),
        shapeY: row("30px", "10px", small()).css("y"),
        shapeCenterX: row("30px", "10px", circle()).css("cx"),
        shapeCenterY: row("30px", "10px", circle()).css("cy"),
        shapeRadius: row("30px", "8px", circle()).css("r"),
        // A radius is clamped to half the rectangle (SVG 2 §10.2), so the amounts stay below.
        shapeRadiusX: row("20px", "4px", wide()).css("rx").amounts(one_of_screen),
        shapeRadiusY: row("20px", "4px", wide()).css("ry").amounts(one_of_screen),
        pathData: row(
            outline(&[[20, 10], [140, 30], [50, 90]]),
            outline(&[[10, 10], [140, 10], [140, 80], [10, 80]]),
            page([el("path", blue()).target()]),
        )
        .draw(|case| vec![path_css(case.value)])
        .named("d"),
        vectorViewBox: row(
            view_box(0, 0, 75, 50), view_box(-20, -10, 200, 130), stage([drawing]),
        )
        .attributes(view_box_attribute)
        .mapping("adapter writes the model view box as the SVG viewBox attribute of the drawing"),
        // An unstroked SVG shape's content, border and stroke boxes are its fill box.
        transformReferenceBox: row("fillBox", "viewBox", page([turned.target()]))
            .css_words("transform-box", &[
                ("contentBox", "content-box"),
                ("borderBox", "border-box"),
                ("fillBox", "fill-box"),
                ("strokeBox", "stroke-box"),
                ("viewBox", "view-box"),
            ])
            .unless("contentBox", "viewBox")
            .unless("borderBox", "viewBox")
            .unless("strokeBox", "viewBox"),
    }
}

fn paint_rows() -> Table {
    let stroked = |width: &str| {
        style! { fillPaint: "#ffcc00", strokePaint: "#0000ff", strokeWidth: width }
    };
    let star = |own: Vec<Decl>| shape("path", own, &[("d", STAR)]).target();
    let clipped = page([
        shape("clipPath", Vec::new(), &[("id", "clip")]).with([star(Vec::new())]),
        shape(
            "rect",
            blue(),
            &[
                ("width", "120"),
                ("height", "95"),
                ("clip-path", "url(#clip)"),
            ],
        ),
    ]);
    let triangle = shape("path", stroked("12px"), &[("d", "M20 15 L110 15 L70 75 Z")]);
    let scaled = canvas(&[("viewBox", "0 0 50 35")]).with([shape(
        "path",
        stroked("4px"),
        &[("d", "M5 5 L45 5 L25 30 Z")],
    )
    .target()]);
    let circle = shape(
        "circle",
        blue(),
        &[("cx", "50.5"), ("cy", "45.5"), ("r", "30")],
    );
    let words = |size: &str, x: &str, y: &str| {
        shape("text", style! { fontSize: size }, &[("x", x), ("y", y)])
    };
    let spans = [
        el("tspan", Vec::new()).text("Ag "),
        el("tspan", style! { fillPaint: "#cc0000" })
            .target()
            .text("Moon"),
    ];
    const EDGES: &[(&str, &str)] = &[
        ("text-bottom", "text-after-edge"),
        ("text-top", "text-before-edge"),
    ];
    table! {
        fillRule: row("evenodd", "nonzero", page([star(blue())])).css("fill-rule"),
        clipFillRule: row("evenodd", "nonzero", clipped).css("clip-rule"),
        // The path has no markers, so these orders paint as stroke then fill does.
        paintOrder: row("stroke fill markers", "fill stroke markers", page([triangle.target()]))
            .css("paint-order")
            .unless("stroke markers fill", "fill stroke markers")
            .unless("markers stroke fill", "fill stroke markers"),
        strokeScaling: row("fixed", "scaled", stage([scaled]))
            .css_words("vector-effect", &[("scaled", "none"), ("fixed", "non-scaling-stroke")]),
        // Chrome draws the edges of optimizeSpeed as crisp ones.
        edgeRendering: row("crisp", "precise", page([circle.target()]))
            .css_words("shape-rendering", &[
                ("speed", "optimizeSpeed"),
                ("crisp", "crispEdges"),
                ("precise", "geometricPrecision"),
            ])
            .unless("speed", "precise"),
        textAnchor: row(
            "middle", "start", page([words("20px", "75", "40").target().text("Ag Moon")]),
        ).css("text-anchor"),
        dominantBaseline: row(
            "hanging", "alphabetic", page([words("24px", "10", "40").target().text("Ag Moon")]),
        ).css_words("dominant-baseline", EDGES),
        alignmentBaseline: row(
            "hanging", "baseline", page([words("24px", "10", "50").with(spans)]),
        ).css_words("alignment-baseline", EDGES),
    }
}

fn server_rows() -> Table {
    let gradient = |last: SceneNode| {
        shape("linearGradient", Vec::new(), &[("id", "paint")]).with([
            shape(
                "stop",
                style! { gradientStopColor: "#ff0000" },
                &[("offset", "0")],
            ),
            last,
        ])
    };
    let stop = |color: &str| {
        shape(
            "stop",
            style! { gradientStopColor: color },
            &[("offset", "1")],
        )
    };
    let painted = |paint: SceneNode| {
        let filled = [("width", "150"), ("height", "80"), ("fill", "url(#paint)")];
        page([paint, shape("rect", Vec::new(), &filled)])
    };
    let stops = || painted(gradient(stop("#00aa00").target()));
    let filtered = |primitive: SceneNode| {
        let area = [
            ("id", "effect"),
            ("x", "0"),
            ("y", "0"),
            ("width", "1"),
            ("height", "1"),
        ];
        let filled = [
            ("width", "120"),
            ("height", "70"),
            ("filter", "url(#effect)"),
        ];
        page([
            shape("filter", Vec::new(), &area).with([primitive.target()]),
            shape("rect", style! { fillPaint: "#808080" }, &filled),
        ])
    };
    let lit = shape("feDiffuseLighting", Vec::new(), &[("surfaceScale", "1")]).with([shape(
        "feDistantLight",
        Vec::new(),
        &[("azimuth", "0"), ("elevation", "50")],
    )]);
    let transfer = el("feComponentTransfer", Vec::new()).with([shape(
        "feFuncR",
        Vec::new(),
        &[("type", "linear"), ("slope", "0.4")],
    )]);
    let part =
        |fill: &str, props: &[(&str, &str)]| shape("rect", style! { fillPaint: fill }, props);
    let mask = shape("mask", Vec::new(), &[("id", "mask")]).with([
        part("#ffffff", &[("width", "50"), ("height", "80")]),
        part("#ff0000", &[("x", "50"), ("width", "50"), ("height", "80")]),
        part(
            "#00000080",
            &[("x", "100"), ("width", "50"), ("height", "80")],
        ),
    ]);
    let masked = [("width", "150"), ("height", "80"), ("mask", "url(#mask)")];
    table! {
        gradientStopColor: row("#0000ff", "#ffcc00", stops()).css("stop-color"),
        gradientStopOpacity: row(0.3, 1, stops()).css("stop-opacity").numbers(0.3, 1.0),
        vectorColorInterpolation: row(
            "linear-rgb", "srgb", painted(gradient(stop("#00ff00")).target()),
        ).css_words("color-interpolation", &[("srgb", "sRGB"), ("linear-rgb", "linearRGB")]),
        filterFloodColor: row("#ff0000", "#0000ff", filtered(el("feFlood", Vec::new())))
            .css("flood-color"),
        filterFloodOpacity: row(
            0.4, 1, filtered(el("feFlood", style! { filterFloodColor: "#00aa00" })),
        ).css("flood-opacity").numbers(0.4, 1.0),
        filterLightingColor: row("#ff8000", "#00aaff", filtered(lit)).css("lighting-color"),
        // `auto` lets the browser choose; Chrome then draws this scene as `srgb`.
        filterColorSpace: row("linear-srgb", "srgb", filtered(transfer))
            .css_words("color-interpolation-filters", &[
                ("srgb", "sRGB"),
                ("linear-srgb", "linearRGB"),
            ]),
        maskChannel: row("alpha", "luminance", page([
            mask.target(), shape("rect", blue(), &masked),
        ])).css("mask-type"),
    }
}

/// SVG 2 §11.6: a marker property names a `marker` element of the document.
fn marker_rows() -> Table {
    let marker = |id: &str, mark: SceneNode| {
        let props = [
            ("id", id),
            ("markerWidth", "10"),
            ("markerHeight", "10"),
            ("refX", "5"),
            ("refY", "5"),
            ("markerUnits", "userSpaceOnUse"),
            ("viewBox", "0 0 10 10"),
        ];
        shape("marker", Vec::new(), &props).with([mark])
    };
    let dot = [("cx", "5"), ("cy", "5"), ("r", "5")];
    let square = [("width", "10"), ("height", "10")];
    let line = style! { fillPaint: "none", strokePaint: "#0000ff", strokeWidth: "2px" };
    let scene = page([
        marker(
            "dot",
            shape("circle", style! { fillPaint: "#00aa00" }, &dot),
        ),
        marker(
            "square",
            shape("rect", style! { fillPaint: "#cc0000" }, &square),
        ),
        shape("path", line, &[("d", "M20 20 L110 20 L70 75")]).target(),
    ]);
    let entry = |name: &'static str| {
        row("#dot", "#square", scene.clone())
            .draw(move |case| {
                let own = word(Some(case.value));
                own.map(|own| match own {
                    "none" => format!("{name}: none"),
                    marker => format!("{name}: url({marker})"),
                })
                .into_iter()
                .collect()
            })
            .named(name)
    };
    table! {
        pathMarkerStart: entry("marker-start"),
        pathMarkerMid: entry("marker-mid"),
        pathMarkerEnd: entry("marker-end"),
    }
}

pub fn rows() -> Table {
    let mut rows = geometry_rows();
    for table in [paint_rows(), server_rows(), marker_rows()] {
        rows.extend(table);
    }
    rows
}
