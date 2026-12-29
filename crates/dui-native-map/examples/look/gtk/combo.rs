//! In-place editors overlay a text box and the end of a drop-down.
//! Only GTK's own theme gives the button a separate border.
use super::*;
const ID: &str = "drop-down-list";
const COMBO: &str = "drop-down-list-combo-entry";
const EDIT: &str = "tree-edited-combo-entry";
const ENTRY: &str = "has:entry";
const EDITOR: &str = "has:editor";
const OTHER: &str = "!has:entry or !has:editor";
fn layer(name: &'static str, only: Js, style: Js) -> Js {
    object([("name", t(name)), ("only", only), ("style", style)])
}
fn ordinary(f: Js, gtk: bool) -> Reply {
    let entry = frame(f, COMBO, "entry", 0)?;
    let only = terms([ENTRY, "!has:editor"]);
    if gtk {
        let corner = radius(f, "text-field")?;
        let style = object([
            ("position", t("absolute")),
            ("left", n(-1.)),
            ("top", n(-1.)),
            ("width", n(entry.field("width").n() + 1.)),
            ("height", entry.field("height")),
            ("border", n(1.)),
            ("borderColor", t("$line")),
            ("borderTopLeftRadius", corner),
            ("borderBottomLeftRadius", corner),
            ("background", t("$view")),
        ]);
        let p = layer("entry", only, style);
        p.write("when", list([condition(DISABLED, bg(t("$dim")))]));
        Ok(p)
    } else {
        let end = frame(f, COMBO, "button", 0)?;
        let style = object([
            ("position", t("absolute")),
            ("top", n(0.)),
            ("bottom", n(0.)),
            ("left", end.field("x")),
            ("width", n(entry.field("width").n() - x(end))),
            ("background", share(f, "text-field", "text")?),
        ]);
        Ok(layer("joint", only, style))
    }
}
fn editor(f: Js, gtk: bool, children: Js) -> Reply {
    let only = terms([ENTRY, EDITOR]);
    let end = if gtk {
        0.
    } else {
        let area = frame(f, EDIT, "combobox", 0)?;
        let entry = frame(f, EDIT, "entry", 0)?;
        right(area) - x(entry) - entry.field("width").n()
    };
    let width = frame(f, EDIT, "button", 0)?.field("width");
    let corner = radius(f, ID)?;
    let offset = n(-f64::from(gtk));
    let style = object([
        ("position", t("absolute")),
        ("top", offset),
        ("bottom", offset),
        ("right", offset),
        ("width", width),
        ("borderTopRightRadius", corner),
        ("borderBottomRightRadius", corner),
    ]);
    let side = layer("side", only, style);
    let entry = if gtk {
        style.write("border", n(1.));
        merge(style, surface(f, ID)?);
        side.write("when", choices::states(f, false)?);
        let style = object([
            ("position", t("absolute")),
            ("left", offset),
            ("top", offset),
            ("bottom", offset),
            ("right", n(width.n() - 1.)),
            ("border", n(1.)),
            ("borderRightWidth", n(0.)),
            ("borderColor", t("$accent")),
            ("background", t("$view")),
        ]);
        let p = layer("entry", only, style);
        p.write(
            "parts",
            list([boxes::ring(
                t("$ring"),
                n(0.),
                Js::array(),
                object([("right", n(0.))]),
            )]),
        );
        p
    } else {
        style.write("background", share(f, ID, "text")?);
        let s = object([
            ("position", t("absolute")),
            ("top", n(0.)),
            ("bottom", n(0.)),
            ("left", n(0.)),
            ("right", n(end)),
            ("background", t("$view")),
        ]);
        merge(s, inside("$accentText/0.5"));
        layer("entry", only, s)
    };
    push(children, side);
    push(children, entry);
    Ok(children)
}
fn rules(f: Js, gtk: bool) -> Reply {
    let rules = if gtk {
        choices::states(f, false)?
    } else {
        let r = fills(f, ID)?;
        push(r, focus(f, false, "button-flat-focused")?);
        push(r, dim());
        r
    };
    let cell = frame(f, "drop-down-list-combo", "cellview", 0)?;
    let word = frame(f, COMBO, "text", 0)?;
    let edge = f64::from(gtk);
    push(
        rules,
        condition(
            "has:cell",
            object([("paddingStart", n(x(cell) + 2. - edge))]),
        ),
    );
    push(rules, condition(EDITOR, object([("width", t("fill"))])));
    push(
        rules,
        object([
            ("if", terms([ENTRY])),
            ("type", t("body")),
            ("style", object([("paddingStart", n(x(word) - edge))])),
        ]),
    );
    push(
        rules,
        condition(
            ICON,
            object([("paddingStart", n(x(cell) - edge)), ("gap", n(0.))]),
        ),
    );
    let entry = frame(f, EDIT, "entry", 0)?;
    let word = frame(f, EDIT, "text", 0)?;
    let style = if gtk {
        boxes::flat(t(CLEAR))
    } else {
        Js::object()
    };
    style.write("paddingStart", n(x(word) - x(entry) - edge));
    style.write(if gtk { "borderColor" } else { "background" }, t(CLEAR));
    style.write("boxShadow", t("none"));
    push(rules, rule([ENTRY, EDITOR], style));
    Ok(rules)
}
fn dropdown(f: Js, gtk: bool) -> Reply {
    let children = list([ordinary(f, gtk)?]);
    let word = required(label(f, ID)?, t("frame"))?;
    let arrow = frame(f, ID, "arrow", 0)?;
    let style = base(f, gtk, ID)?;
    style.write("justifyContent", t("spaceBetween"));
    style.write("gap", n(x(arrow) - x(word) - word.field("width").n()));
    let rules = rules(f, gtk)?;
    editor(f, gtk, children)?;
    let icon = layer("icon", terms([ICON]), square());
    icon.write("slot", t("icon"));
    push(children, icon);
    let selection = selected(terms([ENTRY, EDITOR]), gtk);
    if gtk {
        selection.write("when", list([rule([ENTRY, EDITOR], color(t("$viewText")))]));
        push(children, selection)
    }
    for name in ["text", "content", "placeholder"] {
        let part = text(name);
        let when = Js::array();
        if name == "text" {
            part.write("only", terms([OTHER]));
            push(
                when,
                condition(ICON, object([("marginStart", n(2.)), ("grow", n(1.))])),
            )
        }
        if gtk {
            push(
                when,
                condition(
                    ENTRY,
                    object([("position", t("relative")), ("color", t("$viewText"))]),
                ),
            );
            push(when, rule([ENTRY, DISABLED], color(t("$dimText"))))
        }
        if gtk || name == "text" {
            part.write("when", when)
        }
        push(children, part);
        if !gtk && name == "text" {
            push(children, selection)
        }
    }
    let arrow = mark("arrow", "down");
    arrow.write(
        "when",
        list([rule([ENTRY, EDITOR], object([("position", t("relative"))]))]),
    );
    push(children, arrow);
    if gtk {
        push(
            children,
            boxes::ring(
                t("$ring"),
                radius(f, BUTTON)?,
                terms([FOCUSED, OTHER]),
                NONE,
            ),
        )
    }
    let root = object([
        ("name", t("button")),
        ("type", t(if gtk { "body" } else { "bold" })),
        ("style", style),
        ("when", rules),
        ("parts", children),
    ]);
    Ok(measured(root, Js::array()))
}
pub(in super::super) fn build_drop_down_list(f: Js, gtk: bool) -> Reply {
    dropdown(f, gtk)
}
