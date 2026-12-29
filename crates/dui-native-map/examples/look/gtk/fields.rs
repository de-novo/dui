//! Text editors share the frame, placeholder and icon measurements.
//! GTK paints focus rings as children, Adwaita uses inset shadows.
use super::*;
use parts::*;
const FIELD: &str = "text-field";
const NO_FRAME: &str = "has:without-frame";
const CELL: &str = "has:cell";
const EDIT: &str = "tree-edited-spin-0";
const NONE: Js = Js::UNDEFINED;
const CLEAR: &str = "#00000000";
fn size(f: Js, id: &'static str) -> Reply {
    Ok(case(f, t(id))?.field("geometry").field("frame"))
}
fn paint(f: Js, id: &str, key: &str, color: &'static str) -> Reply {
    facts::paint(f, id, key, t(color), NONE)
}
fn opacity(v: f64) -> Js {
    object([("opacity", n(v))])
}
fn line(single: bool) -> Js {
    let s = object([("grow", n(1.)), ("shrink", n(1.)), ("minWidth", n(0.))]);
    if single {
        s.write("whiteSpace", t("nowrap"))
    }
    s
}
fn slot(name: &'static str, style: Js) -> Js {
    let out = part(name, style);
    out.write("slot", t(name));
    out
}
fn progress(f: Js, edge: f64) -> Reply {
    let id = "text-field-progress";
    let area = size(f, id)?;
    let p = frame(f, id, "trough", 0)?;
    let style = object([
        ("position", t("absolute")),
        ("left", n(x(p) - edge)),
        (
            "right",
            n(area.field("width").n() - x(p) - p.field("width").n() - edge),
        ),
        ("top", n(y(p) - edge)),
        ("height", p.field("height")),
    ]);
    let width = object([("times", t("progress")), ("percent", n(100.))]);
    let done = part(
        "done",
        object([
            ("height", p.field("height")),
            ("width", width),
            ("background", paint(f, id, "progress", "$accent")?),
        ]),
    );
    Ok(object([
        ("name", t("progress")),
        ("only", list([t("has:progress")])),
        ("style", style),
        ("parts", list([done])),
    ]))
}
fn icon(gtk: bool, name: &'static str, glyph: Option<&'static str>, only: Js) -> Js {
    let ink = if gtk {
        object([("color", t("$iconText"))])
    } else {
        opacity(0.7)
    };
    let rules = Js::array();
    if gtk {
        push(rules, condition("disabled", opacity(0.5)))
    }
    if let Some(glyph) = glyph {
        let style = object([("square", n(16.))]);
        merge(style, ink);
        let p = part(name, style);
        p.write("glyph", t(glyph));
        if gtk {
            p.write("when", rules)
        }
        if only.yes() {
            p.write("only", only)
        }
        p
    } else {
        let state = Js::str(&format!("has:{name}-disabled"));
        push(
            rules,
            object([
                ("if", list([state])),
                ("style", opacity(if gtk { 0.5 } else { 0.35 })),
            ]),
        );
        object([
            ("name", t(name)),
            ("only", list([Js::str(&format!("slot:{name}"))])),
            ("style", ink),
            ("when", rules),
            ("slot", t(name)),
        ])
    }
}
enum Kind {
    Plain,
    Password,
    Search,
    Number,
}
fn field(f: Js, gtk: bool, kind: Kind) -> Reply {
    let children = Js::array();
    let open = Js::array();
    if !matches!(kind, Kind::Number) {
        let s = line(true);
        let text = slot("text", s);
        if matches!(kind, Kind::Password) {
            text.write(
                "when",
                list([condition(
                    "!styled:textMask",
                    object([("textMask", t("\"●\""))]),
                )]),
            )
        }
        let hint = s.copy();
        let faint = if gtk {
            n(0.55)
        } else {
            facts::dims(f, t("text-field-placeholder"), t("$text"), n(0.55))?
        };
        hint.write("opacity", faint);
        let placeholder = object([
            ("name", t("placeholder")),
            ("only", list([t("!slot:text|content")])),
            ("style", hint),
            ("slot", t("placeholder")),
        ]);
        let space = object([
            ("name", t("space")),
            ("only", list([t("!slot:text|content|placeholder")])),
            ("style", object([("grow", n(1.))])),
        ]);
        match kind {
            Kind::Plain => push(children, icon(gtk, "leading-icon", None, NONE)),
            Kind::Search => push(children, icon(gtk, "search", Some("search"), NONE)),
            Kind::Password | Kind::Number => (),
        }
        for item in [text, slot("content", s), placeholder, space] {
            push(children, item)
        }
        match kind {
            Kind::Plain => {
                push(children, icon(gtk, "trailing-icon", None, NONE));
                push(children, progress(f, f64::from(gtk))?)
            }
            Kind::Password | Kind::Search => {
                let last = if matches!(kind, Kind::Password) {
                    icon(gtk, "peek", Some("eye"), list([t("!has:plain")]))
                } else {
                    icon(gtk, "clear", Some("clear"), list([t("slot:text|content")]))
                };
                push(children, last);
                push(
                    open,
                    t("The outline of the symbolic icon; an equivalent simple shape is drawn"),
                )
            }
            Kind::Number => (),
        }
    }
    let area = size(f, FIELD)?;
    let word = frame(f, FIELD, "text", 0)?;
    let icon = frame(f, "text-field-icons", "image", 0)?;
    let beside = frame(f, "text-field-icons", "text", 0)?;
    let radius = facts::radius(f, t(FIELD), t("radius"), f.field("radiusScale"))?;
    let style = object([
        ("alignItems", t("center")),
        ("minHeight", area.field("height")),
        ("width", t("fit")),
    ]);
    let ink = |id, color| facts::ink(f, t(id), t("text"), t(color), n(0.), n(0.));
    let surface = |id, fill| {
        boxes::style(
            f,
            t(id),
            object([
                ("edge", t("$line")),
                ("fill", t(fill)),
                ("below", t("none")),
            ]),
        )
    };
    let error = "text-field-error";
    let rules = if gtk {
        paint(f, "text-field-focused", "ring", "$ring over $view")?;
        paint(
            f,
            "text-field-error-focused",
            "ring",
            "$errorText/0.5 over $view",
        )?;
        style.write("border", n(1.));
        style.write("borderRadius", radius);
        merge(style, surface(FIELD, "$view")?);
        style.write("color", ink(FIELD, "$viewText")?);
        let error_color = ink(error, "$errorText")?;
        let dim = surface("text-field-disabled", "$dim")?;
        dim.write("color", ink("text-field-disabled", "$dimText")?);
        let focus = boxes::ring(t("$ring"), radius, list([t("focused"), t("!error")]), NONE);
        focus.write(
            "when",
            list([condition(NO_FRAME, object([("borderRadius", n(0.))]))]),
        );
        let red = boxes::ring(
            t("$errorText/0.5"),
            radius,
            list([t("focused"), t("error")]),
            NONE,
        );
        red.write("name", t("error-ring"));
        push(children, focus);
        push(children, red);
        list([
            condition("error", object([("color", error_color)])),
            condition("disabled", dim),
        ])
    } else {
        style.write("borderRadius", radius);
        style.write(
            "background",
            facts::share(f, t(FIELD), t("fill"), t("text"))?,
        );
        style.write("color", ink(FIELD, "$text")?);
        let ring = |color: &str| {
            object([(
                "boxShadow",
                Js::str(&format!("inset 0px 0px 0px 2px {color}")),
            )])
        };
        let red = object([
            (
                "background",
                facts::share(f, t(error), t("fill"), t("errorText"))?,
            ),
            ("color", ink(error, "$errorText")?),
        ]);
        list([
            condition("focused", ring("$accentText/0.5")),
            condition("error", red),
            object([
                ("if", list([t("error"), t("focused")])),
                ("style", ring("$errorText/0.5")),
            ]),
            condition("disabled", opacity(0.5)),
        ])
    };
    let edge = f64::from(gtk);
    style.write("paddingX", n(x(word) - edge));
    style.write("gap", n(x(beside) - x(icon) - icon.field("width").n()));
    let id = "text-field-without-frame";
    let bare = size(f, id)?;
    let word = frame(f, id, "text", 0)?;
    let no_frame = object([("background", paint(f, id, "fill", CLEAR)?)]);
    if gtk {
        no_frame.write("borderColor", t(CLEAR))
    }
    merge(
        no_frame,
        object([
            ("borderRadius", n(0.)),
            ("minHeight", bare.field("height")),
            ("paddingX", n(x(word) - edge)),
        ]),
    );
    push(rules, condition(NO_FRAME, no_frame));
    let root = object([
        ("name", t("box")),
        ("type", t("body")),
        ("style", style),
        ("when", rules),
        ("parts", children),
    ]);
    if matches!(kind, Kind::Number) {
        spin(f, gtk, root)?;
    }
    Ok(measured(root, open))
}
fn text_node(f: Js, id: &'static str) -> Reply {
    Ok(case(f, t(id))?
        .field("parts")
        .field("nodes")
        .items()
        .find(|p| p.field("name").text() == "text")
        .unwrap_or(NONE))
}
fn spin(f: Js, gtk: bool, root: Js) -> Reply {
    let id = "number-field";
    let text = frame(f, id, "text", 0)?;
    let less = frame(f, id, "button", 0)?;
    let more = frame(f, id, "button", 1)?;
    let inner = required(text_node(f, id)?, t("content"))?;
    if gtk {
        paint(f, id, "lines.0", "$line/0.3 over $view")?;
        paint(f, id, "icons.0.color", "$dimText/0.15 over $view")?;
    }
    let edge = f64::from(gtk);
    let step = |name, glyph, end| -> Reply {
        let style = object([
            ("alignItems", t("center")),
            ("justifyContent", t("center")),
            ("width", less.field("width")),
            ("height", less.field("height")),
            ("borderLeftWidth", n(1.)),
            ("borderLeftStyle", t("solid")),
            (
                "borderLeftColor",
                t(if gtk { "$line/0.3" } else { "$text/0.1" }),
            ),
        ]);
        let dim = if gtk {
            style.write("color", t("$stepText"));
            object([("color", t("$dimText/0.15"))])
        } else {
            opacity(0.3)
        };
        let cell = object([("height", frame(f, EDIT, "spinbutton", 0)?.field("height"))]);
        let rules = list([
            condition("disabled", dim),
            object([("if", end), ("style", dim)]),
            condition(CELL, cell),
        ]);
        let mark = part("mark", object([("square", n(16.))]));
        mark.write("glyph", t(glyph));
        Ok(object([
            ("name", t(name)),
            ("style", style),
            ("when", rules),
            ("parts", list([mark])),
        ]))
    };
    let shown = line(true);
    shown.write("minWidth", inner.field("width"));
    let style = root.field("style");
    style.write("paddingX", NONE);
    style.write("paddingStart", n(x(inner) - edge));
    let end = if gtk {
        right(text)
    } else {
        text.field("width").n()
    };
    style.write("gap", n(end - x(inner) - inner.field("width").n()));
    let buttons = list([
        step("less", "minus", list([t("has:value"), t("!above:0")]))?,
        step("more", "plus", list([t("is:value=1")]))?,
    ]);
    let children = list([
        object([
            ("name", t("text")),
            ("only", list([t("!has:cell")])),
            ("style", shown),
            ("slot", t("text")),
        ]),
        selected(list([t(CELL)]), gtk),
        object([
            ("name", t("rest")),
            ("only", list([t(CELL)])),
            ("style", object([("grow", n(1.))])),
        ]),
        slot("content", shown),
        object([
            ("name", t("zero")),
            ("only", list([t("!slot:text|content")])),
            ("style", shown),
            ("text", t("0")),
        ]),
        object([("name", t("buttons")), ("parts", buttons)]),
    ]);
    for p in root.field("parts").items() {
        push(children, p)
    }
    root.write("parts", children);
    crate::gtk::check_steps(x(less), x(more), less.field("width").n())?;
    let editor = text_node(f, EDIT)?;
    let height = required(editor, t("frame"))?.field("height");
    let cell = object([
        ("minHeight", height),
        ("height", height),
        ("width", t("fill")),
        ("borderRadius", n(0.)),
        ("paddingStart", n(x(editor.field("content")) - edge)),
        ("paddingY", n(0.)),
    ]);
    push(root.field("when"), condition(CELL, cell));
    if gtk {
        push(
            root.field("when"),
            condition(CELL, object([("borderColor", t(CLEAR))])),
        )
    }
    Ok(root)
}
fn area(f: Js, gtk: bool) -> Reply {
    let ink = |id, color| facts::ink(f, t(id), t("textview"), t(color), n(0.), n(0.));
    let style = object([
        ("width", t("fill")),
        ("background", paint(f, "text-area", "fill", "$view")?),
        (
            "color",
            ink("text-area", if gtk { "$viewText" } else { "$text" })?,
        ),
    ]);
    let id = "text-area-disabled";
    let fill = if gtk {
        paint(f, id, "low", "$dim")?
    } else {
        t("$view/0.5")
    };
    let dim = object([
        ("background", fill),
        (
            "color",
            ink(id, if gtk { "$dimText" } else { "$text/0.5" })?,
        ),
    ]);
    let root = object([
        ("name", t("box")),
        ("type", t("body")),
        ("style", style),
        ("when", list([condition("disabled", dim)])),
        (
            "parts",
            list([slot("text", line(false)), slot("content", line(false))]),
        ),
    ]);
    Ok(measured(root, Js::array()))
}
pub(super) fn build_text_field(f: Js, gtk: bool) -> Reply {
    field(f, gtk, Kind::Plain)
}
pub(super) fn build_password_field(f: Js, gtk: bool) -> Reply {
    field(f, gtk, Kind::Password)
}
pub(super) fn build_search_field(f: Js, gtk: bool) -> Reply {
    field(f, gtk, Kind::Search)
}
pub(super) fn build_number_field(f: Js, gtk: bool) -> Reply {
    field(f, gtk, Kind::Number)
}
pub(super) fn build_text_area(f: Js, gtk: bool) -> Reply {
    area(f, gtk)
}
