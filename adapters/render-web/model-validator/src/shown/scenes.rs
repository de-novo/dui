//! One scene for each property. The surroundings make the value move or change something
//! large, and no part of it is text where the property does not need text.
use super::{Decl, Node, Scene, Val, color, css, number, px, word};

const DOTS: &str = "adapter composes the neutral dot pattern as a radial-gradient tile";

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
fn above() -> Node {
    let boxes = vec![
        block("target", 60.0, 16.0, "#cc0000"),
        block("next", 60.0, 16.0, "#0000cc"),
    ];
    root(vec![], boxes)
}

/// The space after the target moves the box beside it.
fn beside() -> Node {
    let boxes = vec![
        block("target", 20.0, 40.0, "#cc0000"),
        block("next", 20.0, 40.0, "#0000cc"),
    ];
    root(decls([("display", word("flex"))]), boxes)
}

/// The height is definite, because a percentage of the gap refers to it.
fn column() -> Node {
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
fn line() -> Node {
    let mut target = block("target", 14.0, 14.0, "#cc0000");
    target
        .style
        .extend(decls([("display", word("inline-block"))]));
    let children = vec![text("before", "Ag"), target, text("after", "xg")];
    root(vec![], children)
}

fn dots(radius: f64, width: f64, height: f64) -> Node {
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

/// Half as large as it is laid out, so the origin decides where the box lies.
fn shrunk() -> Node {
    let mut target = block("target", 120.0, 80.0, "#cc0000");
    target.style.extend(decls([
        ("transform", css::scale(0.5)),
        ("transformOriginX", px(0.0)),
        ("transformOriginY", px(0.0)),
    ]));
    root(vec![], vec![target])
}

/// One period of the dashes is longer than the values, so that none comes back to the start.
fn dashed() -> Node {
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

fn scene(property: &'static str, contrast: f64, other: f64, tree: fn() -> Node) -> Scene {
    Scene {
        property,
        contrast: px(contrast),
        other: px(other),
        tree,
        mapping: None,
    }
}

pub fn all() -> Vec<Scene> {
    let dotted = |property, contrast, other, tree| Scene {
        mapping: Some(DOTS),
        ..scene(property, contrast, other, tree)
    };
    vec![
        scene("marginBottom", 6.0, 15.0, above),
        scene("marginEnd", 6.0, 15.0, beside),
        scene("rowGap", 6.0, 15.0, column),
        scene("verticalAlign", 10.0, 15.0, line),
        scene("strokeDashOffset", 5.0, 15.0, dashed),
        dotted("tileWidth", 11.0, 15.0, || dots(4.0, 20.0, 20.0)),
        dotted("tileHeight", 11.0, 15.0, || dots(4.0, 20.0, 20.0)),
        dotted("dotRadius", 5.0, 12.0, || dots(4.0, 40.0, 40.0)),
        scene("transformOriginX", 4.0, 15.0, shrunk),
        scene("transformOriginY", 4.0, 15.0, shrunk),
    ]
}

pub fn of(property: &str) -> Option<Scene> {
    all().into_iter().find(|scene| scene.property == property)
}
