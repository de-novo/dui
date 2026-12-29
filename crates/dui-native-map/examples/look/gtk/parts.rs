//! Shared GTK frame access and ordered part construction.
use super::*;
pub(super) fn t(value: &'static str) -> Js {
    Js::literal(value)
}
pub(super) fn n(value: f64) -> Js {
    Js::num(value)
}
pub(super) fn x(frame: Js) -> f64 {
    frame.field("x").n()
}
pub(super) fn y(frame: Js) -> f64 {
    frame.field("y").n()
}
pub(super) fn low(frame: Js) -> f64 {
    y(frame) + frame.field("height").n()
}
pub(super) fn right(frame: Js) -> f64 {
    x(frame) + frame.field("width").n()
}
pub(super) fn frame(facts: Js, id: &'static str, name: &'static str, index: u32) -> Reply {
    facts::node(facts, t(id), t(name), n(index.into()))
}
pub(super) fn part(name: &'static str, style: Js) -> Js {
    object([("name", t(name)), ("style", style)])
}
pub(super) fn condition(state: &'static str, style: Js) -> Js {
    object([("if", list([t(state)])), ("style", style)])
}
pub(super) fn merge(style: Js, more: Js) {
    if more.yes() {
        for key in more.keys() {
            style.set(key, more.at(key))
        }
    }
}
pub(super) fn push(items: Js, value: Js) {
    items.set(items.field("length"), value)
}
pub(super) fn copied(items: Js) -> Js {
    let out = Js::array();
    for item in items.items() {
        push(out, item)
    }
    out
}

// Editors start selected. Adwaita paints the selection over its letters,
// while GTK's own theme positions the letters above the selection.
pub(super) fn selected(only: Js, under: bool) -> Js {
    let selection = part(
        "selection",
        object([
            ("position", t("absolute")),
            ("inset", n(0.)),
            ("background", t("$nameSelected")),
        ]),
    );
    let style = object([("whiteSpace", t("nowrap"))]);
    if under {
        style.write("position", t("relative"))
    }
    let words = part("words", style);
    words.write("slot", t("text"));
    let parts = if under {
        list([selection, words])
    } else {
        list([words, selection])
    };
    object([
        ("name", t("selected")),
        ("only", only),
        ("style", object([("position", t("relative"))])),
        ("parts", parts),
    ])
}
pub(super) fn measured(root: Js, open: Js) -> Js {
    let entry = object([("source", t("measured"))]);
    if open.field("length").n() > 0. {
        let gaps = Js::array();
        for item in open.items() {
            push(
                gaps,
                if item.kind() == 2 {
                    item
                } else {
                    object([("what", item)])
                },
            );
        }
        entry.write("open", gaps);
    }
    entry.write("root", root);
    entry
}
fn square() -> Js {
    object([("square", n(16.))])
}
pub(super) fn outside(color: Js, radius: Js, only: Js) -> Js {
    let only = if unsafe { equal(only, Js::UNDEFINED) } {
        list([t("focused")])
    } else {
        only
    };
    let style = object([
        ("inset", n(-3.)),
        ("border", n(2.)),
        ("borderColor", color),
        ("borderRadius", n(radius.n() + 3.)),
    ]);
    object([("name", t("ring")), ("only", only), ("style", style)])
}
operation!(gtk_look, |root, open| Ok(measured(root, open)));
operation!(gtk_selected, |only, under| Ok(selected(only, under.yes())));
operation!(gtk_text_part, |name, slot| Ok(object([
    ("name", name),
    ("style", object([("whiteSpace", t("nowrap"))])),
    ("slot", slot)
])));
operation!(gtk_icon_part, |name, slot| Ok(object([
    ("name", name),
    ("style", square()),
    ("slot", slot)
])));
operation!(gtk_mark_part, |name, glyph, more| {
    let style = square();
    merge(style, more);
    Ok(object([("name", name), ("style", style), ("glyph", glyph)]))
});
operation!(gtk_ring_inside, |color| Ok(object([(
    "boxShadow",
    Js::str(&format!("inset 0px 0px 0px 2px {}", color.text()))
)])));
operation!(gtk_ring_outside, |color, radius, only| Ok(outside(
    color, radius, only
)));

// Only an unconditional inactive state applies to the search buttons.
pub(super) fn inactive(button: Js) -> Js {
    let out = Js::array();
    for state in button.field("when").items() {
        let terms = state.field("if");
        if terms.field("length").n() == 1. && terms.at(n(0.)).text() == "inactive" {
            push(out, state)
        }
    }
    out
}
