//! A font chooser and the same chooser inside a dialog. Keep overrides in
//! insertion order, particularly the individual corners of the search filter.
use super::*;
use parts::*;
const ID: &str = "font-picker";
const DIALOG: &str = "variant:dialog";
fn header(bar: Js) -> Js {
    let action = |side: &str, name, label, primary: bool| {
        let end = bar
            .field("parts")
            .items()
            .find(|p| p.field("name").text() == side)
            .map(Js::copy)
            .unwrap_or_else(Js::object);
        let button = object([
            ("kind", t("button")),
            ("texts", object([("label", t(label))])),
        ]);
        if primary {
            button.write("variant", t("suggested"))
        }
        end.write(
            "parts",
            list([object([("name", t(name)), ("use", button)])]),
        );
        end
    };
    let title = object([
        ("name", t("title")),
        ("type", t("bold")),
        ("style", object([("whiteSpace", t("nowrap"))])),
        ("slot", t("title")),
        ("text", t("Pick a Font")),
    ]);
    let out = bar.copy();
    out.write("name", t("header"));
    out.write("only", list([t(DIALOG)]));
    out.write(
        "parts",
        list([
            action("start", "cancel", "Cancel", false),
            title,
            action("end", "select", "Select", true),
        ]),
    );
    out
}
fn search(entry: Js, button: Js, spec: Js) -> Js {
    let field = part(
        "field",
        object([
            ("grow", n(1.)),
            ("minWidth", n(0.)),
            ("borderTopRightRadius", n(0.)),
            ("borderBottomRightRadius", n(0.)),
        ]),
    );
    merge(field.field("style"), spec.field("field"));
    field.write(
        "use",
        object([
            ("kind", t("search-field")),
            ("texts", object([("placeholder", t("Search font name"))])),
        ]),
    );
    let filter = spec.field("filter");
    let original = filter.field("style");
    let corner = original.field("borderRadius");
    let style = Js::object();
    for key in original.keys() {
        if key.text() != "borderRadius" {
            style.set(key, original.at(key))
        }
    }
    merge(
        style,
        object([
            ("minWidth", n(0.)),
            ("width", button.field("width")),
            ("height", button.field("height")),
            ("paddingX", n(0.)),
            ("marginStart", n(x(button) - right(entry))),
            ("borderTopRightRadius", corner),
            ("borderBottomRightRadius", corner),
        ]),
    );
    let dropdown = part("filter", style);
    if filter.field("when").yes() {
        dropdown.write("when", filter.field("when"))
    }
    let arrow = part("arrow", object([("square", n(16.))]));
    arrow.write("glyph", t("down"));
    dropdown.write("parts", list([arrow]));
    let root = part(
        "search",
        object([("height", entry.field("height")), ("shrink", n(0.))]),
    );
    root.write("parts", list([field, dropdown]));
    root
}
fn fonts(facts: Js, above: Js, scroll: Js, spec: Js) -> Reply {
    let row = frame(facts, ID, "row", 0)?;
    let labels = case(facts, t(ID))?.field("parts").field("labels");
    let name = required(labels.at(n(2.)), t("frame"))?;
    let root = part(
        "list",
        object([
            ("direction", t("column")),
            ("grow", n(1.)),
            ("shrink", n(1.)),
            ("flexBasis", n(0.)),
            ("minHeight", n(0.)),
            ("marginTop", n(y(scroll) - low(above))),
            ("border", n(1.)),
            ("borderColor", spec.field("edge")),
            ("background", t("$view")),
            ("color", spec.field("ink")),
            ("overflow", t("hidden")),
        ]),
    );
    let style = object([
        ("alignItems", t("center")),
        ("shrink", n(0.)),
        ("height", row.field("height")),
        ("paddingX", n(x(name) - x(row))),
        ("whiteSpace", t("nowrap")),
    ]);
    let item = object([
        ("name", t("row")),
        ("repeat", t("slot:content")),
        ("style", style),
        (
            "when",
            list([condition("current:chosen", spec.field("chosen"))]),
        ),
        ("slot", t("item")),
    ]);
    root.write("parts", list([item]));
    Ok(root)
}
fn preview(entry: Js, scroll: Js) -> Js {
    let preview = part(
        "preview",
        object([
            ("width", t("fill")),
            ("shrink", n(0.)),
            ("marginTop", n(y(entry) - low(scroll))),
        ]),
    );
    preview.write(
        "use",
        object([
            ("kind", t("text-field")),
            ("slots", object([("text", t("text"))])),
            (
                "texts",
                object([("text", t("The quick brown fox jumps over the lazy dog."))]),
            ),
        ]),
    );
    preview
}
fn size(facts: Js, above: Js) -> Reply {
    let scale = frame(facts, ID, "scale", 0)?;
    let trough = frame(facts, ID, "trough", 1)?;
    let spin = frame(facts, ID, "spinbutton", 0)?;
    let parts = case(facts, t(ID))?.field("parts");
    let labels = parts.field("labels");
    let name = required(labels.at(n(labels.field("length").n() - 2.)), t("frame"))?;
    let down = y(trough) - y(scale) - y(frame(facts, "slider-marks", "trough", 0)?);
    let root = part(
        "size",
        object([
            ("height", scale.field("height")),
            ("marginTop", n(y(scale) - low(above))),
            ("shrink", n(0.)),
        ]),
    );
    let label = part(
        "label",
        object([
            ("alignSelf", t("center")),
            ("whiteSpace", t("nowrap")),
            ("marginEnd", n(x(scale) - right(name))),
        ]),
    );
    label.write("text", t("Size"));
    let slider = part(
        "slider",
        object([
            ("grow", n(1.)),
            ("shrink", n(1.)),
            ("flexBasis", n(0.)),
            ("minWidth", n(0.)),
            ("height", scale.field("height")),
            ("marginTop", n(down)),
            ("marginBottom", n(-down)),
        ]),
    );
    let marks: Vec<_> = parts
        .field("nodes")
        .items()
        .filter(|node| node.field("name").text() == "mark")
        .map(|node| x(node.field("frame")))
        .collect();
    let numbers = Js::object();
    let (by, plus, shares) = crate::gtk::font_marks(&marks);
    numbers.write(
        "value",
        object([
            ("times", t("size")),
            ("by", n(by)),
            ("plus", n(plus)),
            ("least", n(0.)),
            ("most", n(1.)),
        ]),
    );
    for (i, share) in shares.into_iter().enumerate() {
        numbers.set(Js::str(&format!("mark-after-{}", i + 1)), n(share))
    }
    slider.write("use", object([("kind", t("slider")), ("numbers", numbers)]));
    let number = part(
        "number",
        object([
            ("width", spin.field("width")),
            ("alignSelf", t("center")),
            ("marginStart", n(x(spin) - right(scale))),
        ]),
    );
    number.write(
        "use",
        object([
            ("kind", t("number-field")),
            ("slots", object([("text", t("size"))])),
            ("texts", object([("text", t("10"))])),
        ]),
    );
    root.write("parts", list([label, slider, number]));
    Ok(root)
}
fn picker(facts: Js, spec: Js) -> Reply {
    let query = frame(facts, ID, "entry", 0)?;
    let button = frame(facts, ID, "button", 0)?;
    let scroll = frame(facts, ID, "scrolledwindow", 0)?;
    let entry = frame(facts, ID, "entry", 1)?;
    let dialog = object([
        ("width", n(249.)),
        ("height", n(300.)),
        ("background", t("$window")),
        ("overflow", t("hidden")),
        ("borderTopLeftRadius", n(15.)),
        ("borderTopRightRadius", n(15.)),
        ("boxShadow", t("0px 3px 9px 1px #00000080")),
    ]);
    let bar = header(spec.field("bar"));
    let chooser = part(
        "chooser",
        object([
            ("direction", t("column")),
            ("grow", n(1.)),
            ("minHeight", n(0.)),
        ]),
    );
    chooser.write(
        "when",
        list([condition(DIALOG, object([("padding", n(5.))]))]),
    );
    chooser.write(
        "parts",
        list([
            search(query, button, spec),
            fonts(facts, query, scroll, spec)?,
            preview(entry, scroll),
            size(facts, entry)?,
        ]),
    );
    let root = object([
        ("name", t("picker")),
        ("type", t("body")),
        (
            "style",
            object([("direction", t("column")), ("color", t("$text"))]),
        ),
        ("when", list([condition(DIALOG, dialog)])),
        ("parts", list([bar, chooser])),
    ]);
    let gap = |state, what| object([("if", list([t(state)])), ("what", t(what))]);
    let open = list([
        gap("!has:every-font", "The fonts that are installed"),
        gap("!slot:size", "The size of the font"),
        gap(
            DIALOG,
            "The reference host draws the chooser without the window of its dialog",
        ),
        object([(
            "what",
            t("The thumb beside the list, which follows the scroll position"),
        )]),
    ]);
    Ok(object([
        ("source", t("measured")),
        ("open", open),
        ("root", root),
    ]))
}
fn dialog(f: Js, gtk: bool, button: Js) -> Reply {
    let style = button.field("style");
    let paint = |key, color| facts::paint(f, ID, key, t(color), Js::UNDEFINED);
    let ink = |token, index| facts::ink(f, t(ID), t("label"), t(token), n(index), n(0.));
    let spec = if gtk {
        let edge = paint("edge", "$line")?;
        let text = ink("$viewText", 2.)?;
        let chosen = object([
            ("background", paint("chosen", "$tableSelected")?),
            ("color", ink("$onAccent", 1.)?),
        ]);
        object([
            ("edge", edge),
            ("ink", text),
            ("chosen", chosen),
            ("field", object([("borderRightWidth", n(0.))])),
            (
                "filter",
                object([("style", style), ("when", inactive(button))]),
            ),
        ])
    } else {
        paint("joint", "$text/0.1 over $text/0.1")?;
        let edge = paint("edge", "$border")?;
        let chosen = facts::paint(
            f,
            ID,
            "chosen",
            t("$accent/0.25"),
            object([("ground", t("$view"))]),
        )?;
        let radius = facts::radius(f, t("button"), t("radius"), f.field("radiusScale"))?;
        let filter = object([
            ("alignItems", t("center")),
            ("justifyContent", t("center")),
            ("borderRadius", radius),
            ("background", style.field("background")),
            ("color", style.field("color")),
        ]);
        object([
            ("edge", edge),
            ("ink", t("$text")),
            ("chosen", object([("background", chosen)])),
            ("filter", object([("style", filter)])),
        ])
    };
    spec.write("bar", bars::window_parts(f, gtk)?.field("bar"));
    picker(f, spec)
}
pub(super) fn build_font_picker(f: Js, gtk: bool) -> Reply {
    buttons::button(f, gtk, "icon-button").and_then(|entry| dialog(f, gtk, entry.field("root")))
}
