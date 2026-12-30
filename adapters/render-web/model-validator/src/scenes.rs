//! The shared scene of each property, where its value visibly matters.
use crate::{
    Result,
    css::{kebab, word},
    replaced::replaced_content,
    scene::{Decl, SceneNode, decl, div, el, px},
    style,
};
use serde_json::{Value, json};

pub fn tracks(list: impl IntoIterator<Item = Value>) -> Value {
    json!({ "kind": "tracks", "tracks": list.into_iter().collect::<Vec<_>>() })
}

pub fn fr(share: i32) -> Value {
    json!({ "fr": share })
}

pub fn fill_layers(paint: Value) -> Value {
    json!({ "kind": "fillLayers", "layers": [{ "paint": paint }] })
}

pub fn grid_areas(rows: Value) -> Value {
    json!({ "kind": "gridAreas", "rows": rows })
}

pub fn border_spacing(horizontal: i32, vertical: i32) -> Value {
    let part = |value: i32| json!({ "kind": "dimension", "value": value, "unit": "px" });
    json!({
        "kind": "borderSpacing",
        "horizontal": part(horizontal),
        "vertical": part(vertical),
    })
}

fn root(style: Vec<Decl>) -> SceneNode {
    div(style! { width: "160px", height: "100px" })
        .id("root")
        .and(style)
}

/// An unnamed colour block of a scene.
fn block(id: &str, width: &str, height: &str, background: &str) -> SceneNode {
    div(style! { width: width, height: height, background: background }).id(id)
}

/// The declarations of `own` in the places of those they replace in `base`, the others after.
pub fn over(mut base: Vec<Decl>, own: Vec<Decl>) -> Vec<Decl> {
    for entry in own {
        match base.iter_mut().find(|old| old.property == entry.property) {
            Some(old) => *old = entry,
            None => base.push(entry),
        }
    }
    base
}

/// The numbers of the elements of a scene written without ids, from their place in it.
fn number_nodes(node: &mut SceneNode, id: String) {
    for (index, child) in node.children.iter_mut().enumerate() {
        number_nodes(child, format!("{id}.{index}"));
    }
    for (side, child) in &mut node.generated_boxes {
        number_nodes(child, format!("{id}::{}", kebab(side)));
    }
    node.id = id;
}

/// The scene root: a 160x100 white page with 20px text, as the shared scenes have it.
pub fn stage(children: impl IntoIterator<Item = SceneNode>) -> SceneNode {
    let mut stage = root(style! {
        background: "#ffffff", fontSize: "20px", color: "#111111", position: "relative",
    })
    .with(children);
    number_nodes(&mut stage, "root".to_owned());
    stage
}

/// A bordered box of text, or with a small block after the text.
pub fn box_scene(parent: Vec<Decl>, target: Vec<Decl>, child: bool) -> SceneNode {
    let small = child.then(|| block("target-child", "18px", "18px", "#ff0000"));
    let boxed = block("target", "80px", "50px", "#dddddd")
        .target()
        .text("Ag\nMoon")
        .and(style! { borderWidth: "2px", borderStyle: "solid", borderColor: "#111111" })
        .and(target)
        .with(small);
    root(style! {
        background: "#ffffff", fontSize: "20px", color: "#111111", position: "relative",
    })
    .and(parent)
    .with([boxed])
}

/// A shape for SVG 2 section 13 vector paint. The target carries its paint as markup
/// presentation attributes, so every cell also proves the cascade winner painted from the
/// model overrides the attribute instead of leaking it (SVG 2 section 6.6). The open path of
/// line caps has visible stroke ends, that of joins and miter limits a sharp corner, and the
/// rectangle shows fill and stroke uniformly.
fn vector_scene(property: &str) -> SceneNode {
    let shape = |tag: &str, props: &[(&str, &str)]| {
        let shape = el(tag, Vec::new()).id("target").target();
        props
            .iter()
            .fold(shape, |shape, (name, value)| shape.prop(name, *value))
    };
    let rect = |paint: &[(&str, &str)]| {
        let place = [("x", "20"), ("y", "20"), ("width", "80"), ("height", "60")];
        shape("rect", &[&place, paint].concat())
    };
    let target = match property {
        "strokeLineCap" => shape(
            "path",
            &[
                ("d", "M 20 60 L 100 60"),
                ("fill", "none"),
                ("stroke", "#0000ff"),
                ("stroke-width", "16"),
            ],
        ),
        "strokeLineJoin" | "strokeMiterlimit" => shape(
            "path",
            &[
                ("d", "M 30 90 L 60 30 L 90 90"),
                ("fill", "none"),
                ("stroke", "#0000ff"),
                ("stroke-width", "14"),
                ("stroke-linejoin", "miter"),
            ],
        ),
        "fillPaint" | "fillOpacity" => rect(&[("fill", "#ff0000")]),
        _ => rect(&[
            ("fill", "#ff0000"),
            ("stroke", "#0000ff"),
            ("stroke-width", "8"),
        ]),
    };
    let icon = el("svg", style! { width: "120px", height: "100px" })
        .id("icon")
        .prop("viewBox", "0 0 120 100");
    root(style! {
        background: "#ffffff", fontSize: "20px", color: "#111111", position: "relative",
    })
    .with([icon.with([target])])
}

fn multicol_scene(property: &str) -> SceneNode {
    let on_child = ["columnSpan", "breakInside"].contains(&property);
    let part = |id: &str, height: i32, background: &str| {
        div(style! {
            height: format!("{height}px"), background: background, breakInside: "avoid",
        })
        .id(id)
    };
    let second = match property {
        "breakInside" => div(style! { background: "#0000ff" })
            .id("target")
            .target()
            .with([
                part("target-part-a", 10, "#0000ff"),
                part("target-part-b", 12, "#0000cc"),
                part("target-part-c", 8, "#000099"),
            ]),
        "columnSpan" => part("target", 22, "#0000ff").target(),
        _ => part("b", 22, "#0000ff"),
    };
    let mut columns = div(style! { width: "170px", background: "#eeeeee", columnGap: "10px" })
        .id(if on_child { "multicol" } else { "target" })
        .with([
            part("a", 28, "#ff0000"),
            second,
            part("c", 18, "#008000"),
            part("d", 14, "#ff00ff"),
            part("e", 10, "#000000"),
        ]);
    columns.target = !on_child;
    if on_child || property == "columnFill" {
        columns.style.push(decl("columnCount", 2));
    }
    div(style! { width: "176px", height: "100px", fontSize: "20px" })
        .id("root")
        .with([div(style! { display: "contents" })
            .id("inheritance-parent")
            .with([columns])])
}

fn flex_container_scene() -> SceneNode {
    root(style! { fontSize: "20px" }).with([div(style! {
        display: "flex", width: "140px", height: "80px", background: "#eeeeee",
    })
    .id("target")
    .target()
    .with([
        block("a", "24px", "24px", "#ff0000"),
        block("b", "30px", "30px", "#0000ff"),
        block("c", "20px", "20px", "#008000"),
    ])])
}

fn flex_child_scene() -> SceneNode {
    div(style! {
        display: "flex", width: "160px", height: "100px", fontSize: "20px",
        background: "#eeeeee",
    })
    .id("root")
    .with([
        block("before", "24px", "24px", "#ff0000"),
        block("target", "30px", "30px", "#0000ff")
            .target()
            .text("Ag"),
        block("after", "24px", "24px", "#008000"),
    ])
}

fn grid_scene(style: Vec<Decl>, on_child: bool) -> SceneNode {
    let mut first = block("target", "24px", "20px", "#ff0000").text("Ag");
    first.target = on_child;
    let mut grid = div(style! {
        display: "grid", width: "150px", height: "90px", background: "#eeeeee",
    })
    .id("grid")
    .and(style)
    .with([
        first,
        block("b", "24px", "20px", "#0000ff"),
        block("c", "24px", "20px", "#008000"),
        block("d", "22px", "18px", "#aa00aa"),
        block("e", "20px", "18px", "#aa5500"),
        block("f", "18px", "18px", "#008888"),
    ]);
    grid.target = !on_child;
    root(style! { fontSize: "20px" }).with([grid])
}

pub fn overflow_scene(target: Vec<Decl>) -> SceneNode {
    root(style! { background: "#ffffff" }).with([block("target", "60px", "45px", "#dddddd")
        .target()
        .and(target)
        .with([block("wide", "110px", "80px", "#ff0000")])])
}

fn position_scene() -> SceneNode {
    root(style! { position: "relative", background: "#eeeeee" }).with([
        div(style! { width: "1px", height: "30px" }).id("position-spacer"),
        block("target", "40px", "30px", "#0000ff")
            .target()
            .text("Ag")
            .and(style! { position: "relative" }),
        block("sibling", "40px", "30px", "#ff0000")
            .and(style! { position: "absolute", top: "15px", left: "20px" }),
    ])
}

pub fn text_scene(target: Vec<Decl>, text: &str) -> SceneNode {
    root(style! { fontSize: "20px", color: "#111111" }).with([div(style! {
        width: "120px", background: "#eeeeee", fontSize: "20px",
    })
    .id("target")
    .target()
    .text(text)
    .and(target)])
}

/// The text of the scenes that need no words of their own.
pub const TEXT: &str = "Ag jy\nMoon lines";

fn table_scene(on_cell: bool) -> SceneNode {
    let cell = |id: &str, text: &str| {
        el(
            "td",
            style! {
                borderWidth: "2px", borderStyle: "solid", borderColor: "#0000ff",
                width: "50px", height: "30px", background: "#eeeeee",
            },
        )
        .id(id)
        .text(text)
    };
    let mut first = cell("target", "Ag");
    first.target = on_cell;
    let row = el("tr", Vec::new()).id("row");
    let mut table = el("table", Vec::new())
        .id("table")
        .with([row.with([first, cell("other", "zz")])]);
    table.target = !on_cell;
    root(style! { fontSize: "20px" }).with([table])
}

pub fn list_scene() -> SceneNode {
    let list = el(
        "ul",
        style! { marginTop: "0px", marginBottom: "0px", paddingStart: "28px" },
    );
    root(style! { fontSize: "20px", fontFamily: "serif", color: "#111111" }).with([list
        .id("list")
        .with([
            el("li", style! { background: "#eeeeee" })
                .id("target")
                .target()
                .text("Item"),
            el("li", Vec::new()).id("other").text("Next"),
        ])])
}

/// A small box between two words of a line 40px high, in the box test font, whose ascent and
/// descent at 20px are 18px and 2px.
fn inline_box_scene() -> Result<SceneNode> {
    let word = |id: &str, text: &str| el("span", Vec::new()).id(id).text(text);
    let small = div(style! {
        display: "inline-block", width: "20px", height: "10px", background: "#4080ff",
    });
    root(style! { color: "#111111" })
        .with([div(style! {
            fontFamily: "DuiCellBoxes", fontSize: "20px", lineHeight: "40px",
            background: "#eeeeee",
        })
        .id("line")
        .with([
            word("before", "Ag "),
            small.id("target").target(),
            word("after", " jy"),
        ])])
        .font("cell-boxes.ttf", "DuiCellBoxes")
}

/// A grid of three pixel lanes whose items differ in length along them, so stacking each in
/// the lane that ends first differs from rows or columns across the lanes.
fn lane_grid_scene(down: bool) -> SceneNode {
    let pick = |down_name, along_name| if down { down_name } else { along_name };
    let lanes = tracks([(); 3].map(|()| px(if down { 40 } else { 20 })));
    let items = [
        (30, "#ff0000"),
        (50, "#0000ff"),
        (20, "#008000"),
        (40, "#aa00aa"),
        (25, "#aa5500"),
    ];
    let grid = div(vec![
        decl("display", "grid"),
        decl("width", "150px"),
        decl(pick("gridTemplateColumns", "gridTemplateRows"), lanes),
        decl("columnGap", pick("10px", "8px")),
        decl("rowGap", "6px"),
        decl("paddingTop", "4px"),
        decl("paddingStart", "3px"),
        decl("background", "#eeeeee"),
    ]);
    let items = items.into_iter().enumerate().map(|(index, (size, fill))| {
        div(vec![
            decl(pick("height", "width"), format!("{size}px")),
            decl("background", fill),
        ])
        .id(&format!("item{index}"))
    });
    root(Vec::new()).with([grid.id("grid").target().with(items)])
}

/// A table with room left over and two columns whose cells ask for blocks of different widths
/// and grow by different shares, the widest block of a column in another row than its share.
fn grow_table_scene() -> SceneNode {
    let cell = |id: &str, width: &str, fill: &str, grow: Option<i32>| {
        el(
            "td",
            style! {
                borderWidth: "2px", borderStyle: "solid", borderColor: "#0000ff",
                paddingStart: "0px", paddingEnd: "0px", background: "#eeeeee",
            },
        )
        .id(id)
        .and(grow.map(|share| decl("grow", share)))
        .with([block(&format!("{id}block"), width, "16px", fill)])
    };
    let row = |id: &str, cells: [SceneNode; 2]| el("tr", Vec::new()).id(id).with(cells);
    let style = style! { width: "160px", borderSpacing: border_spacing(4, 4) };
    let first = [
        cell("a", "30px", "#ff0000", Some(1)),
        cell("b", "20px", "#008000", Some(3)),
    ];
    let second = [
        cell("c", "10px", "#aa00aa", None),
        cell("d", "30px", "#aa5500", None),
    ];
    root(Vec::new()).with([el("table", style)
        .id("table")
        .target()
        .with([row("first", first), row("second", second)])])
}

/// A scroll container. An overflowing one shows the thickness and colour of its painted scroll
/// indicators. In one that never overflows only a stable gutter reserves inline space, and the
/// bright child's width and offset show it.
fn scrollbar_scene(property: &str) -> SceneNode {
    let (width, overflow, child) = if property == "scrollbarGutter" {
        ("80px", "auto", block("fill", "100%", "20px", "#0080ff"))
    } else {
        ("70px", "scroll", block("wide", "130px", "110px", "#0080ff"))
    };
    root(style! { background: "#ffffff" }).with([block("target", width, "60px", "#dddddd")
        .target()
        .and(style! { overflowX: overflow, overflowY: overflow })
        .with([child])])
}

/// Two stripes of a repeating gradient. A blur shows at their edges, and a filter of the
/// colours on all of them.
fn stripes() -> Value {
    fill_layers(json!({
        "kind": "linearGradient",
        "angle": 90,
        "repeating": true,
        "stops": [
            { "color": "#d04020", "start": px(0), "end": px(12) },
            { "color": "#2060d0", "start": px(12), "end": px(24) },
        ],
    }))
}

/// The scene of a line clamp. It needs a block container, clipped block-axis overflow and
/// enough text to wrap past the clamp point at 120px. The container is a clamp-ready block too
/// (`blockEllipsis` is inherited from it), so an `inherit` cell's parent value lands on a block
/// container the legacy clamp can draw.
fn clamp_scene(property: &str) -> SceneNode {
    let ellipsis = property == "blockEllipsis";
    let mut target = style! { display: "block", overflowY: "hidden" };
    target.extend(ellipsis.then(|| decl("maxLines", 1)));
    let scene = text_scene(target, "Ag jy Moon lines wrap past the clamp point");
    scene
        .and(style! { display: "block" })
        .and((!ellipsis).then(|| decl("blockEllipsis", "ellipsis")))
}

pub fn scene_for(property: &str, test: &Value) -> Result<SceneNode> {
    let own = word(Some(test)).unwrap_or_default();
    Ok(match property {
        "gridAutoFlow" if own.ends_with("-lanes") => lane_grid_scene(own == "row-lanes"),
        // Alignments of a box in a line of text, not of a table cell.
        "verticalAlign" if own == "text-middle" || own == "line-middle" => inline_box_scene()?,
        "direction" | "alignItems" | "justifyContent" | "justifyItems" | "alignContent"
        | "wrap" | "rowGap" | "columnGap" | "gap" => flex_container_scene(),
        "order" | "grow" | "shrink" | "flexBasis" | "alignSelf" => flex_child_scene(),
        // With no explicit tracks, auto-placement creates tracks along the flow axis.
        "gridAutoColumns" => grid_scene(style! { gridAutoFlow: "column" }, false),
        "gridAutoFlow"
        | "gridAutoRows"
        | "gridColumnMinimum"
        | "gridTemplateColumns"
        | "gridTemplateRows"
        | "gridTemplateAreas" => grid_scene(Vec::new(), false),
        "gridColumnStart" | "gridColumnEnd" | "gridColumnSpan" | "gridRowStart" | "gridRowEnd"
        | "gridRowSpan" | "justifySelf" => grid_scene(Vec::new(), true),
        "overflowX" | "overflowY" => overflow_scene(Vec::new()),
        "scrollbarWidth" | "scrollbarColor" | "scrollbarGutter" => scrollbar_scene(property),
        "position" | "top" | "right" | "bottom" | "left" | "zIndex" => position_scene(),
        // At 20px Arial distinguishes the automatic two-pixel line from its own one-pixel line.
        "textDecorationThickness" if own == "auto" || own == "from-font" => text_scene(
            style! { fontFamily: "Arial", textDecorationLine: "underline" },
            "HILL",
        ),
        "textDecorationColor"
        | "textDecorationStyle"
        | "textDecorationThickness"
        | "textUnderlineOffset"
        | "textUnderlinePosition"
        | "textDecorationSkipInk" => text_scene(style! { textDecorationLine: "underline" }, TEXT),
        // A font with an optical size axis and known font-relative lengths.
        "fontOpticalSize" => text_scene(
            style! { fontFamily: "DuiCellOptical", lineHeight: "30px" },
            TEXT,
        )
        .font("cell-optical.ttf", "DuiCellOptical")?,
        "fontFamily" | "fontSize" | "fontWeight" | "fontStyle" | "lineHeight" | "letterSpacing"
        | "textAlign" | "textDecorationLine" | "textTransform" | "whiteSpace" | "fontFeatures"
        | "fontVariationAxes" | "lineSpacing" => text_scene(Vec::new(), TEXT),
        "tableLayout" if own == "grow" => grow_table_scene(),
        "tableLayout" => {
            let mut scene = table_scene(false);
            let table = scene.target_mut()?;
            table.style.push(decl("width", "120px"));
            if let Some(other) = table.find_mut(&|node| node.id == "other") {
                other.text = Some("LongUnbrokenAutomaticContent".to_owned());
                other.style.retain(|entry| entry.property != "width");
            }
            scene
        }
        "borderCollapse" | "borderSpacing" => table_scene(false),
        "verticalAlign" => table_scene(true),
        "columnCount" | "columnWidth" | "columnFill" | "columnSpan" | "breakInside" => {
            multicol_scene(property)
        }
        // Both the padding and the area behind the border must be visible.
        "backgroundClip" => box_scene(
            Vec::new(),
            style! {
                borderWidth: "6px", borderColor: "#00000000", paddingTop: "8px",
                paddingStart: "8px",
            },
            false,
        ),
        "fillPaint" | "fillOpacity" | "strokePaint" | "strokeWidth" | "strokeOpacity"
        | "strokeLineCap" | "strokeLineJoin" | "strokeMiterlimit" | "strokeDashArray"
        | "strokeDashOffset" => vector_scene(property),
        "marginTop" | "marginBottom" | "marginStart" | "marginEnd" => {
            box_scene(style! { overflowY: "hidden" }, Vec::new(), true)
        }
        "overflowWrap" => text_scene(Vec::new(), "UnbrokenIdentifier"),
        // Tab characters only move under preserved whitespace, so the scene needs both.
        "tabSize" => text_scene(style! { whiteSpace: "pre" }, "A\tB\nCC\tD"),
        // Japanese phrases: six characters fill a line, so `normal` breaks inside 中野 while
        // `auto-phrase` breaks before it (CSS Text 4 §5.2).
        "wordBreak" if own == "auto-phrase" => text_scene(
            style! { contentLanguage: "\"ja\"", fontFamily: "DuiCellPhrase" },
            "私の名前は中野です",
        )
        .font("cell-phrase.ttf", "DuiCellPhrase")?,
        "wordBreak" => text_scene(Vec::new(), "LongUnbrokenLabel"),
        "inlineTruncation" => text_scene(
            style! { width: "72px", overflowX: "hidden", whiteSpace: "nowrap" },
            "Inline truncation fixture text",
        ),
        "listStyleType" | "listStylePosition" => list_scene(),
        "maxLines" | "blockEllipsis" => clamp_scene(property),
        "writingDirection" => text_scene(style! { paddingStart: "12px", textAlign: "start" }, TEXT),
        "boxSizing" => box_scene(
            Vec::new(),
            style! { paddingStart: "10px", borderWidth: "5px" },
            false,
        ),
        // The backdrop is stripes of two colours, and the target lets most of it through.
        "backdropBlur" => box_scene(
            style! { fillLayers: stripes() },
            style! { background: "#ffffff33" },
            true,
        ),
        // Outlines draw outside the border edge (CSS Basic User Interface 4 §3.1), so the
        // target needs slack on every side inside the clipped stage. Width, color and offset
        // cells are invisible without a line style, which the scene therefore carries; style
        // cells rely on the initial medium thickness both renderers share.
        "outlineWidth" | "outlineColor" | "outlineOffset" | "outlineStyle" => {
            let line = (property != "outlineStyle").then(|| decl("outlineStyle", "solid"));
            let slack = style! { paddingTop: "28px", paddingStart: "28px" };
            box_scene(slack, line.into_iter().collect(), false)
        }
        "replacedContentFit" => replaced_content(None),
        // Positions are only visible when the concrete object differs from the content box.
        // `contain` leaves vertical free space for the landscape source and horizontal free
        // space for the portrait source, so the pair covers both axes.
        "replacedContentPosition" => replaced_content(Some("contain")),
        _ => box_scene(Vec::new(), Vec::new(), true),
    })
}

/// The scene of an `inherit` cell of a structured value that does not inherit by default. The
/// child has no earlier declaration, so that dropping its sole `inherit` measures exactly the
/// default behavior.
pub fn structured_inheritance(property: &str) -> Option<SceneNode> {
    let fade = |from: &str, to: &str| {
        fill_layers(json!({
            "kind": "linearGradient", "angle": 90, "stops": [{ "color": from }, { "color": to }],
        }))
    };
    let two = |first: i32, second: i32| tracks([px(first), px(second)]);
    let value = match property {
        "transform" => json!({ "kind": "transforms", "operations": [
            { "translate": { "x": px(12), "y": px(6) } },
        ] }),
        "filter" => json!({ "kind": "filters", "operations": [{ "kind": "invert", "amount": 1 }] }),
        "fillLayers" => fade("#15457b", "#12ad92"),
        "maskLayers" => fade("#000000", "#00000000"),
        "gridAutoRows" => two(18, 32),
        "gridAutoColumns" => two(22, 46),
        "gridTemplateRows" => two(14, 38),
        "gridTemplateColumns" => two(34, 52),
        _ => return None,
    };
    let mut target = div(style! { width: "96px", height: "64px", background: "#da532d" }).target();
    if value["kind"] == "tracks" {
        // Only the child is a grid. Two stretched items reveal the inherited track
        // boundaries even when the omitted tracks would divide the space equally.
        let (flow, across, size) = if property.ends_with("Columns") {
            ("column", "gridTemplateRows", 64)
        } else {
            ("row", "gridTemplateColumns", 96)
        };
        target = target
            .and(style! { display: "grid", gridAutoFlow: flow })
            .and([decl(across, tracks([px(size)]))])
            .with(["#15457b", "#12ad92"].map(|fill| div(style! { background: fill })));
    }
    // Different widths give the child its own gradient origin and scale. Its colored backing
    // remains visible if the inherited layer is lost.
    let parent = div(style! { width: "128px", height: "80px", background: "#d4e1ef" })
        .and([decl(property, value)])
        .with([target]);
    Some(stage([parent]))
}

/// The scene changes a few cells need: the legacy hidden rectangle and a rounded box of the
/// clip shapes, and the tracks and lines of the grid area cells.
pub fn fit_scene(scene: &mut SceneNode, property: &str, cell: &Value) -> Result<()> {
    let rail = || json!({ "kind": "gridLine", "name": "rail" });
    let around = |last: i32| tracks([fr(1), px(last)]);
    match property {
        "clipShape" if cell["shape"] == "rect" => {
            // The legacy visually hidden pattern is an absolutely positioned 1px box.
            let target = scene.target_mut()?;
            target
                .style
                .retain(|entry| entry.property != "width" && entry.property != "height");
            target
                .style
                .extend(style! { width: "1px", height: "1px", position: "absolute" });
        }
        "clipShape" if cell["shape"] == "box" => {
            // A bare geometry box clips with the corner shaping the element's own border
            // radius gives that box, so the scene needs a radius to show it.
            scene.target_mut()?.style.push(decl("borderRadius", "10px"));
        }
        "gridTemplateAreas" => {
            let target = scene.target_mut()?;
            target.style.extend(style! {
                gridTemplateColumns: around(32), gridTemplateRows: around(24),
            });
            if let Some(first) = target.children.first_mut() {
                first.style.extend(style! {
                    gridRowStart: rail(), gridRowEnd: rail(), gridColumnStart: rail(),
                    gridColumnEnd: rail(),
                });
            }
        }
        // CSS accepts only the single keyword `auto`. The baseline resets the companion edge
        // when the tested keyword drops out, keeping a valid two-length pair.
        "textDecorationInsetStart" | "textDecorationInsetEnd" if cell["keyword"] == "auto" => {
            let other = match property {
                "textDecorationInsetStart" => "textDecorationInsetEnd",
                _ => "textDecorationInsetStart",
            };
            let target = scene.target_mut()?;
            target.style.push(decl(other, "auto"));
            target.baseline_style = vec![decl(other, "0px")];
        }
        _ if cell["kind"] == "gridLine" => {
            if let Some(grid) = scene.children.first_mut() {
                grid.style.extend(style! {
                    gridTemplateColumns: around(36),
                    gridTemplateRows: around(24),
                    gridTemplateAreas: grid_areas(json!([[null, "rail"], ["foot", null]])),
                });
            }
        }
        _ => {}
    }
    Ok(())
}
