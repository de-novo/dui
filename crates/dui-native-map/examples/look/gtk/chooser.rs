//! The palette uses measured overlay inks in column order. The editor uses
//! absolute coordinates relative to the grid and half-pixel crosshairs.
use super::*;
use parts::*;
const CUSTOM: &str = "color-picker-custom";
const EDIT: &str = "color-picker-editor-dark";
const PALETTE: &str = "!variant:editor";
const ANY: &str = "accent:any";
const HUES: [[&str; 5]; 9] = [
    ["#99c1f1", "#62a0ea", "#3584e4", "#1c71d8", "#1a5fb4"],
    ["#8ff0a4", "#57e389", "#33d17a", "#2ec27e", "#26a269"],
    ["#f9f06b", "#f8e45c", "#f6d32d", "#f5c211", "#e5a50a"],
    ["#ffbe6f", "#ffa348", "#ff7800", "#e66100", "#c64600"],
    ["#f66151", "#ed333b", "#e01b24", "#c01c28", "#a51d2d"],
    ["#dc8add", "#c061cb", "#9141ac", "#813d9c", "#613583"],
    ["#cdab8f", "#b5835a", "#986a44", "#865e3c", "#63452c"],
    ["#ffffff", "#f6f5f4", "#deddda", "#c0bfbc", "#9a9996"],
    ["#77767b", "#5e5c64", "#3d3846", "#241f31", "#000000"],
];
struct Boxes {
    swatch: Js,
    chosen: Js,
    add: Js,
    field: Js,
    knob: Js,
}
fn surfaces(f: Js, gtk: bool) -> Result<Boxes, String> {
    if !gtk {
        let shared = |id, key| {
            facts::share(f, t(id), t(key), t("text")).map(|value| object([("background", value)]))
        };
        return Ok(Boxes {
            swatch: Js::object(),
            chosen: t("check"),
            add: shared(CUSTOM, "add")?,
            field: shared(EDIT, "entry")?,
            knob: object([
                ("background", t("#ffffff/0.8")),
                (
                    "boxShadow",
                    t("0px 0px 0px 1px #0000001a, 0px 2px 4px 0px #00000033"),
                ),
            ]),
        });
    }
    facts::paint(
        f,
        CUSTOM,
        "swatchLine",
        t("$swatchLine over #99c1f1"),
        Js::UNDEFINED,
    )?;
    let bordered = |color| object([("border", n(1.)), ("borderColor", t(color))]);
    let add = bordered("$line");
    merge(add, boxes::graded("raised"));
    let field = object([("border", n(1.))]);
    merge(
        field,
        boxes::style(
            f,
            t("text-field"),
            object([
                ("edge", t("$line")),
                ("fill", t("$view")),
                ("below", t("none")),
            ]),
        )?,
    );
    field.write("color", t("$viewText"));
    let knob = add.copy();
    knob.write("opacity", n(0.8));
    Ok(Boxes {
        swatch: bordered("$swatchLine"),
        chosen: t("chosen"),
        add,
        field,
        knob,
    })
}
fn gradient<const N: usize>(angle: f64, colors: [&'static str; N]) -> Js {
    let stops = list(colors.map(|c| object([("color", t(c))])));
    let paint = object([
        ("kind", t("linearGradient")),
        ("angle", n(angle)),
        ("stops", stops),
    ]);
    object([
        ("kind", t("fillLayers")),
        ("layers", list([object([("paint", paint)])])),
    ])
}
fn at(p: Js, corner: f64) -> Js {
    object([
        ("position", t("absolute")),
        ("left", n(x(p) - corner)),
        ("top", p.field("y")),
        ("width", p.field("width")),
        ("height", p.field("height")),
    ])
}
fn accent() -> Js {
    object([("author", t("accentColor")), ("else", t("#00000000"))])
}
fn plane(f: Js, corner: f64, floor: Js) -> Reply {
    let p = frame(f, EDIT, "plane", 0)?;
    let paint = facts::paint(
        f,
        EDIT,
        "line",
        t("#cccccc/0.8"),
        object([("ground", t("#000000"))]),
    )?;
    let style = at(p, corner);
    style.write(
        "background",
        object([
            ("author", t("accentColor")),
            ("as", t("hue")),
            ("else", t("#ff0000")),
        ]),
    );
    let cover = |name, layers| part(name, object([("inset", n(0.)), ("fillLayers", layers)]));
    let line = |horizontal: bool| {
        let dp = |v| object([("value", n(v)), ("unit", t("dp"))]);
        let (name, start, end, dimension, offset, axis, dx, dy) = if horizontal {
            (
                "across",
                "left",
                "right",
                "height",
                "top",
                "saturation",
                0.,
                -0.5,
            )
        } else {
            (
                "down",
                "top",
                "bottom",
                "width",
                "left",
                "brightness",
                -0.5,
                0.,
            )
        };
        let translate = object([("x", dp(dx)), ("y", dp(dy))]);
        let transform = object([
            ("kind", t("transforms")),
            ("operations", list([object([("translate", translate)])])),
        ]);
        let extent = p.field(dimension).n();
        let position = object([
            ("times", t(axis)),
            ("by", n(if horizontal { -extent } else { extent })),
        ]);
        if horizontal {
            position.write("plus", n(extent));
            position.write("most", n(extent - 1.))
        }
        position.write("floor", floor);
        let s = object([
            ("position", t("absolute")),
            ("background", paint),
            (start, n(0.)),
            (end, n(0.)),
            (dimension, n(1.)),
            ("transform", transform),
            (offset, position),
        ]);
        object([("name", t(name)), ("only", list([t(ANY)])), ("style", s)])
    };
    let out = part("plane", style);
    out.write(
        "parts",
        list([
            cover("white", gradient(180., ["#ffffff00", "#ffffff"])),
            cover("black", gradient(90., ["#000000", "#00000000"])),
            line(true),
            line(false),
        ]),
    );
    Ok(out)
}
fn editor(f: Js, b: &Boxes) -> Reply {
    let size = case(f, t(EDIT))?.field("geometry").field("frame");
    let node = |name| frame(f, EDIT, name, 0);
    let grid = node("grid")?;
    let color = node("colorswatch")?;
    let entry = node("entry")?;
    let scale = node("trough")?;
    let knob = node("slider")?;
    let text = node("text")?;
    let radius = |key| facts::radius(f, t(EDIT), t(key), f.field("radiusScale"));
    let swatch = at(color, x(grid));
    swatch.write("borderRadius", radius("swatchRadius")?);
    swatch.write("background", accent());
    merge(swatch, b.swatch);
    let field = at(entry, x(grid));
    field.write("alignItems", t("center"));
    let edge = b.field.field("border");
    field.write(
        "paddingX",
        n(x(text) - x(entry) - if edge.yes() { edge.n() } else { 0. }),
    );
    field.write("borderRadius", radius("entryRadius")?);
    merge(field, b.field);
    field.write("whiteSpace", t("nowrap"));
    field.write("textTransform", t("uppercase"));
    let words = object([
        ("name", t("entry")),
        ("type", t("body")),
        ("style", field),
        ("text", t("{accent}")),
    ]);
    let track = at(scale, x(grid));
    track.write("borderRadius", n(scale.field("width").n() / 2.));
    track.write(
        "fillLayers",
        gradient(
            180.,
            [
                "#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ff0000",
            ],
        ),
    );
    let floor = transfer(&F::Bool(true))?;
    let top = object([
        ("times", t("hue")),
        (
            "by",
            n(scale.field("height").n() - knob.field("height").n()),
        ),
        ("floor", floor),
    ]);
    let handle = object([
        ("position", t("absolute")),
        ("left", n(0.)),
        ("top", top),
        ("square", knob.field("width")),
        ("borderRadius", n(knob.field("width").n() / 2.)),
    ]);
    merge(handle, b.knob);
    let hues = part("hues", track);
    hues.write(
        "parts",
        list([object([
            ("name", t("knob")),
            ("only", list([t(ANY)])),
            ("style", handle),
        ])]),
    );
    let layout = part(
        "grid",
        object([
            ("width", grid.field("width")),
            ("height", grid.field("height")),
        ]),
    );
    layout.write(
        "parts",
        list([
            part("color", swatch),
            words,
            hues,
            plane(f, x(grid), floor)?,
        ]),
    );
    let style = object([
        ("width", size.field("width")),
        ("height", size.field("height")),
        ("justifyContent", t("center")),
        ("color", t("$text")),
    ]);
    Ok(object([
        ("name", t("editor")),
        ("only", list([t("variant:editor")])),
        ("style", style),
        ("parts", list([layout])),
    ]))
}
fn chooser(f: Js, gtk: bool) -> Reply {
    let b = surfaces(f, gtk)?;
    let first = frame(f, CUSTOM, "overlay", 0)?;
    let below = frame(f, CUSTOM, "overlay", 1)?;
    let beside = frame(f, CUSTOM, "overlay", 5)?;
    let one = case(f, t(CUSTOM))?;
    let parts = one.field("parts");
    let word = required(parts.field("labels").at(n(0.)), t("frame"));
    let own = frame(f, CUSTOM, "box", 1)?;
    let grid = frame(f, CUSTOM, "grid", 0)?;
    let radius = facts::radius(f, t(CUSTOM), t("radius"), f.field("radiusScale"))?;
    let inks = Js::array();
    for (i, p) in parts.field("nodes").items().enumerate() {
        if p.field("name").text() == "overlay" {
            push(
                inks,
                required(one.field("scenes").field("light"), t("colors")).at(n(i as f64)),
            )
        }
    }
    let centered = object([("alignItems", t("center")), ("justifyContent", t("center"))]);
    let chosen = |ink| {
        object([
            ("name", t("chosen")),
            ("style", object([("square", n(20.)), ("color", ink)])),
            ("glyph", b.chosen),
        ])
    };
    let other = Js::str(&format!("!accent:{}", HUES.concat().join("|")));
    let custom = list([t(ANY), other]);
    let base = centered.copy();
    base.write("width", first.field("width"));
    base.write("height", own.field("height"));
    let picked = base.copy();
    picked.write("borderRadius", list([n(0.), radius, radius, n(0.)]));
    picked.write("background", accent());
    merge(picked, b.swatch);
    let picked = object([
        ("name", t("picked")),
        ("only", custom),
        ("style", picked),
        ("parts", list([chosen(t("#ffffff"))])),
    ]);
    base.write("borderRadius", radius);
    merge(base, b.add);
    base.write("color", t("$text"));
    let add = part("add", base);
    add.write(
        "when",
        list([object([
            ("if", custom),
            (
                "style",
                object([
                    ("borderTopRightRadius", n(0.)),
                    ("borderBottomRightRadius", n(0.)),
                ]),
            ),
        ])]),
    );
    add.write(
        "parts",
        list([object([
            ("name", t("plus")),
            ("style", object([("square", n(14.))])),
            ("glyph", t("addColor")),
        ])]),
    );
    let columns = Js::array();
    for (column, hue) in HUES.iter().enumerate() {
        let colors = Js::array();
        for (i, &color) in hue.iter().enumerate() {
            let s = object([
                ("width", first.field("width")),
                ("height", first.field("height")),
            ]);
            merge(s, centered);
            s.write("background", t(color));
            if i == 0 {
                s.write("borderTopLeftRadius", radius);
                s.write("borderTopRightRadius", radius)
            }
            if i + 1 == hue.len() {
                s.write("borderBottomLeftRadius", radius);
                s.write("borderBottomRightRadius", radius)
            }
            merge(s, b.swatch);
            let mark = chosen(inks.at(n((column * hue.len() + i) as f64)));
            mark.write("only", list([Js::str(&format!("accent:{color}"))]));
            let swatch = part("color", s);
            swatch.write("parts", list([mark]));
            push(colors, swatch)
        }
        let style = object([
            ("direction", t("column")),
            ("gap", n(y(below) - y(first) - first.field("height").n())),
        ]);
        push(
            columns,
            object([
                ("name", t("column")),
                ("style", style),
                ("source", t("palette")),
                ("parts", colors),
            ]),
        )
    }
    let gap = object([("gap", n(x(beside) - x(first) - first.field("width").n()))]);
    let only = list([t(PALETTE)]);
    let row = |name, children| {
        object([
            ("name", t(name)),
            ("only", only),
            ("style", gap),
            ("parts", children),
        ])
    };
    let margins = object([
        ("marginTop", n(y(word) - grid.field("height").n())),
        (
            "marginBottom",
            n(y(own) - y(word) - word.field("height").n()),
        ),
    ]);
    let label = object([
        ("name", t("custom")),
        ("only", only),
        ("type", t("body")),
        ("style", margins),
        ("text", t("Custom")),
    ]);
    let content = part("content", gap);
    content.write("slot", t("content"));
    let root = part(
        "chooser",
        object([("direction", t("column")), ("color", t("$text"))]),
    );
    root.write(
        "parts",
        list([
            editor(f, &b)?,
            row("palette", columns),
            label,
            row("own", list([add, picked, content])),
        ]),
    );
    let missing = |states, what| object([("if", states), ("what", t(what))]);
    Ok(measured(
        root,
        list([
            missing(only, "The colors the user saved"),
            missing(
                list([t(PALETTE), t(ANY), other]),
                "GTK marks a light color of the app's own in a dark tone",
            ),
        ]),
    ))
}
pub(super) fn build_chooser(f: Js, gtk: bool) -> Reply {
    chooser(f, gtk)
}
