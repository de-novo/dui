//! The surroundings in which a value moves or changes something large. No part of them is text
//! where the property does not need text.
use super::{Decl, Node, Val, color, css, font, length, number, px, word};

fn decls<const N: usize>(style: [(&'static str, Val); N]) -> Vec<Decl> {
    let of = |(property, value)| Decl { property, value };
    style.into_iter().map(of).collect()
}

fn node<const N: usize>(id: &'static str, style: [(&'static str, Val); N]) -> Node {
    Node {
        id,
        tag: "div",
        style: decls(style),
        ..Node::default()
    }
}

/// A plain box. A flex container does not shrink it.
fn block(id: &'static str, width: f64, height: f64, fill: &str) -> Node {
    node(
        id,
        [
            ("width", px(width)),
            ("height", px(height)),
            ("shrink", number(0.0)),
            ("background", color(fill)),
        ],
    )
}

fn text(id: &'static str, text: &'static str) -> Node {
    Node {
        id,
        text,
        ..Node::default()
    }
}

fn root(more: Vec<Decl>, children: Vec<Node>) -> Node {
    let mut root = node(
        "root",
        [
            ("width", px(160.0)),
            ("height", px(100.0)),
            ("background", color("#ffffff")),
            ("fontSize", px(20.0)),
            ("color", color("#111111")),
        ],
    );
    root.style.extend(more);
    root.children = children;
    root
}

/// The space after the target moves the box below it.
pub fn above() -> Node {
    let boxes = vec![
        block("target", 60.0, 16.0, "#cc0000"),
        block("next", 60.0, 16.0, "#0000cc"),
    ];
    root(vec![], boxes)
}

/// The space after the target moves the box beside it.
pub fn beside() -> Node {
    let boxes = vec![
        block("target", 20.0, 40.0, "#cc0000"),
        block("next", 20.0, 40.0, "#0000cc"),
    ];
    root(decls([("display", word("flex"))]), boxes)
}

/// The height is definite, because a percentage of the gap refers to it.
pub fn column() -> Node {
    let mut target = node(
        "target",
        [
            ("display", word("flex")),
            ("direction", word("column")),
            ("height", px(100.0)),
        ],
    );
    target.children = vec![
        block("first", 60.0, 14.0, "#cc0000"),
        block("second", 60.0, 14.0, "#0000cc"),
    ];
    root(vec![], vec![target])
}

/// A box in a line of text, which the value lifts from the baseline.
pub fn line() -> Node {
    let mut target = block("target", 14.0, 14.0, "#cc0000");
    target
        .style
        .extend(decls([("display", word("inline-block"))]));
    let children = vec![text("before", "Ag"), target, text("after", "xg")];
    root(vec![], children)
}

/// A box of 14px in a line of 60px, whose font has known metrics.
pub fn high_line() -> Node {
    let mut root = line();
    root.style.extend(decls([
        ("fontFamily", word(font::BOXES.family)),
        ("lineHeight", px(60.0)),
    ]));
    root
}

pub fn dots(radius: f64, width: f64, height: f64) -> Node {
    let target = node(
        "target",
        [
            ("width", px(120.0)),
            ("height", px(80.0)),
            ("dotColor", color("#000000")),
            ("dotRadius", px(radius)),
            ("tileWidth", px(width)),
            ("tileHeight", px(height)),
        ],
    );
    // One of these properties alone is a pattern with the defaults of the others. The root has
    // one too when the target inherits, in white on white.
    let hidden = decls([
        ("dotColor", color("#ffffff")),
        ("tileWidth", px(40.0)),
        ("tileHeight", px(40.0)),
    ]);
    root(hidden, vec![target])
}

/// The root shows the color that the target inherits, in dots of its own size.
pub fn colored_dots() -> Node {
    let mut root = dots(4.0, 20.0, 20.0);
    root.style.extend(decls([("dotRadius", px(4.0))]));
    root.children[0]
        .style
        .retain(|decl| decl.property != "dotColor");
    root
}

/// Half as large as it is laid out, so the origin decides where the box lies.
pub fn shrunk() -> Node {
    let mut target = block("target", 120.0, 80.0, "#cc0000");
    target.style.extend(decls([
        ("transform", css::scale(0.5)),
        ("transformOriginX", px(0.0)),
        ("transformOriginY", px(0.0)),
    ]));
    root(vec![], vec![target])
}

/// One period of the dashes is longer than the values, so that none comes back to the start.
pub fn dashed() -> Node {
    let target = Node {
        id: "target",
        tag: "rect",
        attributes: vec![
            ("x", "20"),
            ("y", "20"),
            ("width", "80"),
            ("height", "60"),
            ("fill", "#ff0000"),
            ("stroke", "#0000ff"),
            ("stroke-width", "8"),
        ],
        style: decls([("strokeDashArray", css::dashes(&[60.0, 60.0]))]),
        ..Node::default()
    };
    let icon = Node {
        id: "icon",
        tag: "svg",
        attributes: vec![("viewBox", "0 0 120 100")],
        style: decls([("width", px(120.0)), ("height", px(100.0))]),
        children: vec![target],
        ..Node::default()
    };
    root(vec![], vec![icon])
}

const RED: &str = "#cc0000";
const BLUE: &str = "#0000cc";
const GREY: &str = "#bbbbbb";

fn with<const N: usize>(mut node: Node, style: [(&'static str, Val); N]) -> Node {
    node.style.extend(decls(style));
    node
}

fn holding(mut node: Node, children: Vec<Node>) -> Node {
    node.children = children;
    node
}

fn tagged(mut node: Node, tag: &'static str) -> Node {
    node.tag = tag;
    node
}

/// The target alone on the root.
fn alone(target: Node) -> Node {
    root(vec![], vec![target])
}

/// A target with a fill and no size, around a box.
fn around(width: f64, height: f64) -> Node {
    let target = node("target", [("background", color(GREY))]);
    holding(target, vec![block("inner", width, height, RED)])
}

/// Two lines of boxes in a taller container.
pub fn lines() -> Node {
    let target = node(
        "target",
        [
            ("display", word("flex")),
            ("wrap", word("wrap")),
            ("width", px(120.0)),
            ("height", px(96.0)),
        ],
    );
    let boxes = vec![
        block("first", 50.0, 14.0, RED),
        block("second", 50.0, 14.0, BLUE),
        block("third", 50.0, 14.0, "#008800"),
    ];
    alone(holding(target, boxes))
}

/// The same boxes in one line, which is too short for them.
pub fn full_line() -> Node {
    let target = node("target", [("display", word("flex")), ("width", px(110.0))]);
    let boxes = vec![
        block("first", 50.0, 14.0, RED),
        block("second", 50.0, 14.0, BLUE),
        block("third", 50.0, 14.0, "#008800"),
    ];
    alone(holding(target, boxes))
}

/// The item has no height of its own, so only stretching shows it.
pub fn unsized_item() -> Node {
    let target = node("target", [("display", word("flex")), ("height", px(80.0))]);
    let item = node("item", [("width", px(40.0)), ("background", color(RED))]);
    alone(holding(target, vec![item]))
}

pub fn flex_item() -> Node {
    root(decls([("display", word("flex"))]), vec![around(30.0, 16.0)])
}

pub fn grid_items() -> Node {
    let target = node("target", [("display", word("grid")), ("width", px(140.0))]);
    let item = node("item", [("background", color(GREY))]);
    let item = holding(item, vec![block("inner", 30.0, 30.0, RED)]);
    alone(holding(target, vec![item]))
}

pub fn grid_item() -> Node {
    root(decls([("display", word("grid"))]), vec![around(30.0, 30.0)])
}

pub fn wide() -> Node {
    alone(node(
        "target",
        [("width", px(60.0)), ("background", color(RED))],
    ))
}

pub fn narrow() -> Node {
    alone(with(
        around(30.0, 20.0),
        [("width", px(10.0)), ("height", px(40.0))],
    ))
}

pub fn low() -> Node {
    root(
        vec![],
        vec![with(
            around(20.0, 30.0),
            [("width", px(60.0)), ("height", px(10.0))],
        )],
    )
}

pub fn broad() -> Node {
    alone(with(
        around(30.0, 20.0),
        [("width", px(150.0)), ("height", px(40.0))],
    ))
}

pub fn high() -> Node {
    alone(with(
        around(20.0, 30.0),
        [("width", px(60.0)), ("height", px(90.0))],
    ))
}

pub fn natural() -> Node {
    alone(with(around(20.0, 30.0), [("width", px(60.0))]))
}

/// A plain box on a root whose own edges are white.
pub fn bordered() -> Node {
    let target = with(
        block("target", 60.0, 40.0, GREY),
        [
            ("borderStyle", word("solid")),
            ("borderColor", color(BLUE)),
            ("borderWidth", px(5.0)),
        ],
    );
    root(
        decls([
            ("borderStyle", word("solid")),
            ("borderColor", color("#ffffff")),
            ("borderWidth", px(1.0)),
        ]),
        vec![target],
    )
}

/// Edges in a color that the root would show, so the root has none.
pub fn thick_border() -> Node {
    alone(with(
        block("target", 60.0, 40.0, GREY),
        [("borderStyle", word("solid")), ("borderWidth", px(8.0))],
    ))
}

pub fn plain() -> Node {
    alone(block("target", 90.0, 80.0, RED))
}

pub fn unfilled() -> Node {
    alone(node("target", [("width", px(60.0)), ("height", px(40.0))]))
}

/// The border takes the color of the text.
pub fn colored() -> Node {
    alone(node(
        "target",
        [
            ("width", px(50.0)),
            ("height", px(30.0)),
            ("borderStyle", word("solid")),
            ("borderWidth", px(10.0)),
        ],
    ))
}

pub fn padded() -> Node {
    alone(with(
        block("target", 80.0, 60.0, RED),
        [
            ("paddingTop", px(12.0)),
            ("paddingBottom", px(12.0)),
            ("paddingStart", px(12.0)),
            ("paddingEnd", px(12.0)),
        ],
    ))
}

/// A box of no size but its padding.
pub fn hollow() -> Node {
    alone(block("target", 40.0, 20.0, RED))
}

fn cell(id: &'static str) -> Node {
    let cell = with(
        block(id, 40.0, 24.0, GREY),
        [
            ("borderStyle", word("solid")),
            ("borderColor", color(BLUE)),
            ("borderWidth", px(4.0)),
        ],
    );
    tagged(cell, "td")
}

pub fn table() -> Node {
    let row = tagged(node("row", []), "tr");
    let row = holding(row, vec![cell("first"), cell("second")]);
    alone(holding(tagged(node("target", []), "table"), vec![row]))
}

pub fn captioned() -> Node {
    let caption = node(
        "caption",
        [("height", px(20.0)), ("background", color(RED))],
    );
    let row = tagged(node("row", []), "tr");
    let row = holding(row, vec![cell("first"), cell("second")]);
    alone(holding(
        tagged(node("target", []), "table"),
        vec![tagged(caption, "caption"), row],
    ))
}

/// Below one float on each side, the right one longer.
pub fn below_floats() -> Node {
    let left = with(block("left", 30.0, 20.0, RED), [("float", word("left"))]);
    let right = with(
        block("right", 30.0, 60.0, "#008800"),
        [("float", word("right"))],
    );
    root(
        vec![],
        vec![left, right, block("target", 100.0, 14.0, BLUE)],
    )
}

/// The clip leaves a part of a box.
pub fn clipped() -> Node {
    alone(block("target", 90.0, 80.0, RED))
}

pub fn pair() -> Node {
    let target = node("target", [("display", word("flex"))]);
    let boxes = vec![
        block("first", 30.0, 40.0, RED),
        block("second", 30.0, 40.0, BLUE),
    ];
    alone(holding(target, boxes))
}

/// An element between the columns of its parent.
pub fn columns() -> Node {
    let boxes = vec![
        block("first", 50.0, 20.0, BLUE),
        block("target", 0.0, 0.0, RED),
        block("last", 50.0, 20.0, "#008800"),
    ];
    let mut root = root(decls([("columnCount", number(2.0))]), boxes);
    root.children[1] = node("target", [("height", px(20.0)), ("background", color(RED))]);
    root
}

/// Without its content the box is only as large as its padding.
pub fn contained() -> Node {
    alone(with(
        around(60.0, 40.0),
        [
            ("display", word("inline-block")),
            ("paddingTop", px(8.0)),
            ("paddingStart", px(8.0)),
        ],
    ))
}

/// A text field with a short value.
pub fn field() -> Node {
    let mut target = node(
        "target",
        [
            ("borderWidth", px(0.0)),
            ("paddingTop", px(0.0)),
            ("paddingBottom", px(0.0)),
            ("paddingStart", px(0.0)),
            ("paddingEnd", px(0.0)),
            ("fontSize", px(20.0)),
            // The browser resets both in a field, which the model of a cell lacks.
            ("lineHeight", px(24.0)),
            ("color", color("#111111")),
            ("background", color(GREY)),
        ],
    );
    target.attributes = vec![("value", "Ag")];
    alone(tagged(target, "input"))
}

/// A control that the browser draws itself, unless the appearance is `none`.
pub fn checkbox() -> Node {
    let mut target = node("target", [("width", px(40.0)), ("height", px(40.0))]);
    target.attributes = vec![("type", "checkbox"), ("checked", "")];
    alone(tagged(target, "input"))
}

fn shape(
    tag: &'static str,
    attributes: Vec<(&'static str, &'static str)>,
    style: Vec<Decl>,
) -> Node {
    let target = Node {
        id: "target",
        tag,
        attributes,
        style,
        ..Node::default()
    };
    let icon = Node {
        id: "icon",
        tag: "svg",
        attributes: vec![("viewBox", "0 0 120 100")],
        style: decls([("width", px(120.0)), ("height", px(100.0))]),
        children: vec![target],
        ..Node::default()
    };
    alone(icon)
}

pub fn outlined_rect() -> Node {
    let attributes = vec![
        ("x", "20"),
        ("y", "20"),
        ("width", "80"),
        ("height", "60"),
        ("fill", "#ff0000"),
        ("stroke", "#0000ff"),
        ("stroke-width", "12"),
    ];
    shape("rect", attributes, vec![])
}

/// Lines of 0.4px between two rows of pixels.
pub fn thin_lines() -> Node {
    let attributes = vec![
        ("d", "M10 10H110M10 20H110M10 30H110M10 40H110M10 50H110"),
        ("stroke", "#0000ff"),
        ("stroke-width", "0.4"),
    ];
    shape("path", attributes, vec![])
}

/// The width of the stroke is the value.
pub fn stroked_rect() -> Node {
    let attributes = vec![
        ("x", "20"),
        ("y", "20"),
        ("width", "80"),
        ("height", "60"),
        ("fill", "#ff0000"),
        ("stroke", "#0000ff"),
    ];
    shape("rect", attributes, vec![])
}

/// A corner of 53 degrees, whose miter is 2.2 times the width of the stroke.
pub fn corner() -> Node {
    let attributes = vec![
        ("d", "M 30 90 L 60 30 L 90 90"),
        ("fill", "none"),
        ("stroke", "#0000ff"),
        ("stroke-width", "20"),
        ("stroke-linejoin", "miter"),
    ];
    shape("path", attributes, vec![])
}

pub fn join() -> Node {
    let attributes = vec![
        ("d", "M 30 90 L 60 30 L 90 90"),
        ("fill", "none"),
        ("stroke", "#0000ff"),
        ("stroke-width", "20"),
    ];
    shape("path", attributes, vec![])
}

/// Beside another box that takes a part of the space too.
pub fn growing() -> Node {
    let boxes = vec![
        node("target", [("height", px(40.0)), ("background", color(RED))]),
        node(
            "next",
            [
                ("height", px(40.0)),
                ("background", color(BLUE)),
                ("grow", number(1.0)),
            ],
        ),
    ];
    root(decls([("display", word("flex"))]), boxes)
}

/// Both boxes are too wide together.
pub fn shrinking() -> Node {
    let wide = |id, fill| {
        node(
            id,
            [
                ("width", px(120.0)),
                ("height", px(40.0)),
                ("background", color(fill)),
            ],
        )
    };
    root(
        decls([("display", word("flex"))]),
        vec![wide("target", RED), wide("next", BLUE)],
    )
}

pub fn ordered() -> Node {
    let next = |id, fill| with(block(id, 30.0, 40.0, fill), [("order", number(1.0))]);
    let boxes = vec![
        block("target", 30.0, 40.0, RED),
        next("second", BLUE),
        next("third", "#008800"),
    ];
    root(decls([("display", word("flex"))]), boxes)
}

pub fn based() -> Node {
    let target = node("target", [("height", px(40.0)), ("background", color(RED))]);
    root(decls([("display", word("flex"))]), vec![target])
}

/// Three columns and three rows, of which the target takes some.
pub fn tracked() -> Node {
    let more = decls([
        ("display", word("grid")),
        ("gridTemplateColumns", css::tracks(&[30.0, 30.0, 30.0])),
        ("gridTemplateRows", css::tracks(&[20.0, 20.0, 20.0])),
    ]);
    root(more, vec![node("target", [("background", color(RED))])])
}

/// The same with the first line set, for the last one.
pub fn placed() -> Node {
    let mut root = tracked();
    root.children[0] = with(
        root.children[0].clone(),
        [
            ("gridColumnStart", number(1.0)),
            ("gridRowStart", number(1.0)),
        ],
    );
    root
}

pub fn area() -> Node {
    let target = node(
        "target",
        [
            ("display", word("grid")),
            ("gridTemplateColumns", css::tracks(&[40.0, 40.0, 40.0])),
        ],
    );
    let item = with(
        block("item", 30.0, 30.0, RED),
        [
            ("gridColumnStart", css::line("rail")),
            ("gridColumnEnd", css::line("rail")),
        ],
    );
    alone(holding(target, vec![item]))
}

/// The child mixes with the root unless the target keeps it to itself.
pub fn mixing() -> Node {
    let child = with(
        block("inner", 50.0, 40.0, "#ffcc00"),
        [("blendMode", word("multiply"))],
    );
    let target = holding(node("target", []), vec![child]);
    let mut root = alone(target);
    root.style.extend(decls([("background", color("#00aaff"))]));
    root
}

pub fn overflowing() -> Node {
    let target = block("target", 60.0, 40.0, GREY);
    alone(holding(target, vec![block("inner", 110.0, 80.0, RED)]))
}

/// The box moves by its offsets, from its own place or from the one of its container.
pub fn moved() -> Node {
    let target = with(
        block("target", 40.0, 24.0, BLUE),
        [("top", px(12.0)), ("left", px(30.0))],
    );
    root(vec![], vec![block("before", 60.0, 30.0, RED), target])
}

/// The last box moves under the target when that leaves the flow. The width of the target is
/// 16px in the root, which holds an absolute box, and 39px or 144px in the page.
pub fn out_of_flow() -> Node {
    let target = node(
        "target",
        [
            ("width", length(10.0, "percent")),
            ("height", px(24.0)),
            ("background", color(BLUE)),
        ],
    );
    let boxes = vec![
        block("before", 60.0, 30.0, RED),
        target,
        block("after", 80.0, 40.0, GREY),
    ];
    root(decls([("position", word("relative"))]), boxes)
}

/// The offsets start at the right edge of the root.
pub fn from_right() -> Node {
    let target = with(
        block("target", 30.0, 40.0, RED),
        [("position", word("absolute")), ("top", px(0.0))],
    );
    root(decls([("position", word("relative"))]), vec![target])
}

pub fn outlined() -> Node {
    let target = with(
        block("target", 60.0, 40.0, GREY),
        [
            ("marginTop", px(20.0)),
            ("marginStart", px(20.0)),
            ("outlineStyle", word("solid")),
            ("outlineWidth", px(6.0)),
            ("outlineColor", color(BLUE)),
        ],
    );
    let more = decls([
        ("outlineStyle", word("solid")),
        ("outlineColor", color("#ffffff")),
        ("display", word("flow-root")),
    ]);
    root(more, vec![target])
}

/// The width of the outline is the value.
pub fn outline_width() -> Node {
    let mut root = outlined();
    root.children[0]
        .style
        .retain(|decl| decl.property != "outlineWidth");
    root
}

/// The root has a shadow too when the target inherits. It is white.
fn shadow(own: &'static str) -> Node {
    let parts = [
        ("shadowX", px(10.0)),
        ("shadowY", px(10.0)),
        ("shadowBlur", px(0.0)),
        ("shadowSpread", px(0.0)),
    ];
    let mut target = with(
        block("target", 60.0, 40.0, GREY),
        [("marginTop", px(20.0)), ("marginStart", px(20.0))],
    );
    let of = |(property, value)| Decl { property, value };
    target.style.extend(parts.map(of));
    let mut more = decls([("display", word("flow-root"))]);
    if own != "shadowColor" {
        target.style.extend(decls([("shadowColor", color(BLUE))]));
        more.extend(decls([("shadowColor", color("#ffffff"))]));
    }
    root(more, vec![target])
}

pub fn shadow_part() -> Node {
    shadow("")
}

pub fn shadow_color() -> Node {
    shadow("shadowColor")
}

/// Boxes that a blur mixes, behind a target without a fill.
pub fn behind() -> Node {
    let target = node(
        "target",
        [
            ("position", word("absolute")),
            ("top", px(20.0)),
            ("left", px(0.0)),
            ("width", px(120.0)),
            ("height", px(60.0)),
        ],
    );
    let boxes = vec![
        block("first", 60.0, 30.0, RED),
        block("second", 60.0, 30.0, BLUE),
        target,
    ];
    // Chrome blurs a box at the top edge of the page differently, so it lies below that edge.
    let place = decls([("position", word("relative")), ("paddingTop", px(20.0))]);
    root(place, boxes)
}

pub fn magnified() -> Node {
    alone(block("target", 30.0, 20.0, RED))
}

/// Over its neighbor or under it.
pub fn stacked() -> Node {
    let lifted = |id, fill, at| {
        with(
            block(id, 50.0, 40.0, fill),
            [
                ("position", word("absolute")),
                ("top", px(at)),
                ("left", px(at)),
            ],
        )
    };
    let over = with(lifted("next", BLUE, 20.0), [("zIndex", number(1.0))]);
    root(
        decls([("position", word("relative"))]),
        vec![lifted("target", RED, 5.0), over],
    )
}

/// The text and a box after it, for a float.
pub fn floated() -> Node {
    root(
        vec![],
        vec![
            block("target", 30.0, 30.0, RED),
            block("next", 60.0, 50.0, BLUE),
        ],
    )
}

fn words(style: Vec<Decl>, text: &'static str) -> Node {
    let mut target = node("target", [("fontSize", px(20.0)), ("width", px(150.0))]);
    target.style.extend(style);
    alone(holding(target, vec![self::text("words", text)]))
}

pub fn sentence() -> Node {
    words(vec![], "aaaa bbbb cccc dddd")
}

pub fn lettered() -> Node {
    let style = decls([
        ("fontFamily", word(font::OPTICAL.family)),
        ("lineHeight", px(30.0)),
    ]);
    words(style, "Ag jy")
}

pub fn indented() -> Node {
    words(vec![], "Ag jy")
}

pub fn kerned() -> Node {
    words(vec![], "AVAVAVAVAV")
}

pub fn tabbed() -> Node {
    words(decls([("whiteSpace", word("pre"))]), "a\tM\tM")
}

pub fn underlined() -> Node {
    words(
        decls([
            ("textDecorationLine", word("underline")),
            ("textDecorationThickness", px(6.0)),
        ]),
        "gjpqy gjp",
    )
}

/// The line of the root does not reach into the box, so only an own one is seen.
pub fn lined() -> Node {
    let mut root = words(
        decls([
            ("display", word("inline-block")),
            ("textDecorationThickness", px(4.0)),
        ]),
        "nnnn nnn",
    );
    root.style
        .extend(decls([("textDecorationThickness", px(4.0))]));
    root
}

/// The thickness of the line is the value.
pub fn underline() -> Node {
    words(
        decls([
            ("textDecorationLine", word("underline")),
            ("textDecorationSkipInk", word("none")),
        ]),
        "nnnn nnn",
    )
}

pub fn cut_off() -> Node {
    let more = decls([
        ("display", word("block")),
        ("overflowY", word("hidden")),
        ("maxLines", number(1.0)),
    ]);
    words(more, "aaaa bbbb cccc dddd eee ff g")
}
