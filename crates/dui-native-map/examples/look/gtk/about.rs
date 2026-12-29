//! The first page and credits jointly determine the geometry of the dialog.
use super::*;
use crate::gtk::window::FRAME;
use parts::*;
const FIRST: &str = "about-dialog-first";
const CREDITS: &str = "about-dialog-credits";
const PLAIN: &str = "about-dialog-type-gpl-3-0";
struct Places {
    logo: Js,
    above: f64,
    side: f64,
    below_logo: f64,
    below_name: f64,
    page: Js,
    narrowest: Js,
    between: f64,
    foot: f64,
    room: f64,
    beside_role: f64,
    between_names: f64,
    between_groups: f64,
}
fn places(f: Js) -> Result<Places, String> {
    let first = case(f, t(FIRST))?;
    let credits = case(f, t(CREDITS))?;
    let label = |sample: Js, index: f64| {
        sample
            .field("parts")
            .field("labels")
            .at(n(index))
            .field("frame")
    };
    let [name, version, comments] = [0., 1., 2.].map(|i| label(first, i));
    let [created, ada, bo, documented] = [1., 2., 3., 4.].map(|i| label(credits, i));
    let logo = frame(f, FIRST, "image", 0)?;
    let stack = frame(f, FIRST, "stack", 0)?;
    let view = frame(f, CREDITS, "viewport", 0)?;
    let above = y(logo) - low(frame(f, FIRST, "headerbar", 0)?);
    let below_logo = required(name, t("y")).n() - low(logo);
    let narrowest = frame(f, PLAIN, "stack", 0)?.field("width");
    let height = first.field("geometry").field("frame").field("height").n();
    Ok(Places {
        logo: logo.field("height"),
        above,
        side: x(stack),
        below_logo,
        below_name: y(stack) - low(name),
        page: stack.field("height"),
        narrowest,
        between: y(comments) - low(version),
        foot: height - low(stack),
        room: y(created) - y(view),
        beside_role: x(ada) - right(created),
        between_names: y(bo) - low(ada),
        between_groups: y(documented) - low(bo),
    })
}
fn slot(name: &'static str, style: Js, key: &'static str) -> Js {
    let out = part(name, style);
    out.write("slot", t(key));
    out
}
fn underline(color: Js) -> Js {
    object([("color", color), ("textDecorationLine", t("underline"))])
}
fn credit(p: Places, link: Js) -> Js {
    let cell = object([
        ("display", t("table-cell")),
        ("verticalAlign", t("top")),
        ("paddingBottom", n(p.between_groups)),
    ]);
    let style = cell.copy();
    style.write("textAlign", t("end"));
    style.write("whiteSpace", t("nowrap"));
    style.write("paddingEnd", n(p.beside_role));
    let work = slot("work", style, "role");
    let people = part("people", cell);
    let lines = part(
        "lines",
        object([
            ("direction", t("column")),
            ("alignItems", t("start")),
            ("gap", n(p.between_names)),
        ]),
    );
    let name = part("name", object([("whiteSpace", t("nowrap"))]));
    name.write("when", list([condition("current:link", underline(link))]));
    name.write("repeat", t("slot:names"));
    name.write("slot", t("item"));
    lines.write("parts", list([name]));
    people.write("parts", list([lines]));
    let root = object([
        ("name", t("row")),
        ("type", t("small")),
        ("style", object([("display", t("table-row"))])),
        ("parts", list([work, people])),
    ]);
    object([("source", t("measured")), ("root", root)])
}
fn centered() -> Js {
    object([("direction", t("column")), ("alignItems", t("center"))])
}
fn license(link: Js) -> Js {
    let words = |name, text| {
        object([
            ("name", t(name)),
            ("style", object([("whiteSpace", t("pre"))])),
            ("text", t(text)),
        ])
    };
    let style = object([("whiteSpace", t("nowrap"))]);
    merge(style, underline(link));
    let line = object([
        ("name", t("line")),
        (
            "parts",
            list([
                words("see", "See the "),
                slot("name", style, "license"),
                words("details", " for details."),
            ]),
        ),
    ]);
    let parts = list([
        words(
            "warranty",
            "This program comes with absolutely no warranty.",
        ),
        line,
    ]);
    object([
        ("name", t("license")),
        ("type", t("small")),
        ("only", list([t("slot:license")])),
        ("style", centered()),
        ("parts", parts),
    ])
}
fn header(spec: Js, above: Js) -> Js {
    let bar = spec.field("bar").copy();
    let parts = Js::array();
    for old in bar.field("parts").items() {
        let item = old.copy();
        let children = match old.field("name").text().as_str() {
            "end" => {
                let controls = spec.field("controls").copy();
                let buttons = Js::array();
                for button in controls.field("parts").items() {
                    if button.field("name").text() != "maximize" {
                        push(buttons, button)
                    }
                }
                controls.write("name", t("buttons"));
                controls.write("parts", buttons);
                list([controls])
            }
            "start" => Js::array(),
            _ => list([object([("name", t("pages")), ("slot", t("pages"))])]),
        };
        item.write("parts", children);
        push(parts, item)
    }
    bar.write("name", t("header"));
    let style = bar.field("style").copy();
    style.write("position", t("relative"));
    bar.write("style", style);
    let when = copied(bar.field("when"));
    push(
        when,
        condition("has:solid", object([("height", above.field("height"))])),
    );
    bar.write("when", when);
    bar.write("parts", parts);
    bar
}
fn page(p: &Places, link: Js) -> Js {
    let style = centered();
    merge(
        style,
        object([
            ("minWidth", p.narrowest),
            ("minHeight", p.page),
            ("marginTop", n(p.below_name)),
            ("gap", n(p.between)),
            ("textAlign", t("center")),
        ]),
    );
    let content = centered();
    content.write("gap", n(p.between));
    let version = object([("name", t("version")), ("slot", t("version"))]);
    let legal = object([
        ("name", t("legal")),
        ("type", t("small")),
        ("slot", t("legal")),
    ]);
    let parts = list([
        version,
        slot("content", content, "content"),
        slot("website", underline(link), "website"),
        legal,
        license(link),
    ]);
    object([
        ("name", t("page")),
        ("only", list([t("!has:page")])),
        ("style", style),
        ("parts", parts),
    ])
}
fn body(p: Places, spec: Js, above: Js) -> Js {
    let scrolled = object([
        ("height", p.page),
        ("minWidth", p.narrowest),
        ("alignSelf", t("stretch")),
        ("marginTop", n(p.below_name)),
        ("border", n(1.)),
        ("borderColor", spec.field("edge")),
        ("background", t("$view")),
        ("color", spec.field("ink")),
        ("overflow", t("hidden")),
        ("padding", n(p.room)),
    ]);
    let besides = p.side - FRAME;
    let style = centered();
    merge(
        style,
        object([
            ("paddingX", n(besides)),
            ("paddingTop", n(p.above)),
            ("paddingBottom", n(besides)),
        ]),
    );
    let root = part("body", style);
    root.write(
        "when",
        list([condition(
            "has:solid",
            object([
                ("paddingX", n(p.side - x(above))),
                ("paddingBottom", n(p.foot - FRAME)),
            ]),
        )]),
    );
    let place = part("place", object([("square", p.logo)]));
    let logo = slot(
        "logo",
        object([
            ("alignItems", t("center")),
            ("justifyContent", t("center")),
            ("square", p.logo),
        ]),
        "icon",
    );
    place.write("parts", list([logo]));
    let selection = object([
        ("name", t("selection")),
        ("only", list([t("!slot:pages")])),
        (
            "style",
            object([
                ("position", t("absolute")),
                ("inset", n(0.)),
                ("background", t("$nameSelected")),
            ]),
        ),
    ]);
    let words = slot("words", object([("whiteSpace", t("nowrap"))]), "title");
    let name = object([
        ("name", t("name")),
        ("type", t("bold")),
        (
            "style",
            object([
                ("position", t("relative")),
                ("whiteSpace", t("nowrap")),
                ("marginTop", n(p.below_logo)),
            ]),
        ),
        ("parts", list([words, selection])),
    ]);
    let table = slot("table", object([("display", t("table"))]), "credits");
    let style = scrolled.copy();
    style.write("justifyContent", t("center"));
    let credits = object([
        ("name", t("credits")),
        ("only", list([t("slot:credits")])),
        ("style", style),
        ("parts", list([table])),
    ]);
    let words = part("words", object([("whiteSpace", t("pre"))]));
    words.write(
        "when",
        list([condition(
            "has:wrapped",
            object([("whiteSpace", t("pre-wrap"))]),
        )]),
    );
    words.write("slot", t("document"));
    scrolled.write("direction", t("column"));
    let document = object([
        ("name", t("document")),
        ("type", t("small")),
        ("only", list([t("slot:document")])),
        ("style", scrolled),
        ("parts", list([words])),
    ]);
    root.write(
        "parts",
        list([place, name, page(&p, spec.field("link")), credits, document]),
    );
    root
}
fn dialog(f: Js, spec: Js) -> Reply {
    let p = places(f)?;
    let above = frame(f, FIRST, "headerbar", 0)?;
    let frame = transfer(&window_host::frame(f, FIRST, above, spec)?.framed())?;
    facts::paint(f, CREDITS, "edge", spec.field("edge"), Js::UNDEFINED)?;
    facts::paint(f, CREDITS, "view", t("$view"), Js::UNDEFINED)?;
    facts::paint(
        f,
        PLAIN,
        "selected",
        t("$nameSelected over $window"),
        Js::UNDEFINED,
    )?;
    let parts = frame.field("parts");
    push(parts, header(spec, above));
    push(parts, body(p, spec, above));
    let root = object([("name", t("window")), ("type", t("body"))]);
    merge(root, frame);
    let open = list([
        object([("what", t("The exact shadow of a window"))]),
        object([
            ("if", list([t("!slot:icon")])),
            ("what", t("The logo of the app")),
        ]),
    ]);
    Ok(object([
        ("source", t("measured")),
        ("open", open),
        ("root", root),
    ]))
}
pub(super) fn build_about_credit(f: Js, gtk: bool) -> Reply {
    let link = t(if gtk { "$link" } else { "$linkInText" });
    places(f).map(|p| credit(p, link))
}
pub(super) fn build_about_dialog(f: Js, gtk: bool) -> Reply {
    let spec = bars::window_parts(f, gtk)?;
    spec.write(
        "edge",
        t(if gtk { "$line" } else { "$border over $window" }),
    );
    spec.write("ink", t(if gtk { "$viewText" } else { "$text" }));
    spec.write("link", t(if gtk { "$link" } else { "$linkInText" }));
    dialog(f, spec)
}
