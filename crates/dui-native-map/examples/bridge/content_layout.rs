//! Layout and selection of attached pictures, windows, pages and browser columns.
use super::*;

fn push(style: Js, key: &str, value: Js) {
    append(style, list(&[text(key), value]))
}
fn pair(key: &str, value: Js) -> Js {
    list(&[text(key), value])
}
fn length_px(value: Js) -> Js {
    object([
        ("kind", text("length")),
        ("value", value),
        ("unit", text("px")),
    ])
}
fn default(v: Js, other: Js) -> Js {
    if v == NONE { other } else { v }
}
fn missing(reason: &str) -> Js {
    object([("missing", text(reason))])
}
fn attached(style: Js, v: Js) -> Js {
    let [up, w, h] = if is_array(v) {
        [1, 2, 3].map(|i| at(v, i))
    } else {
        ["y", "width", "height"].map(|k| v.field(k))
    };
    if ![up, w, h].iter().all(|&n| finite(n)) {
        return boolean(false);
    }
    if truth(w) && truth(h) {
        push(style, "width", w);
        push(style, "height", h)
    }
    if truth(up) {
        push(style, "verticalAlign", length_px(up))
    }
    NONE
}
fn inset(style: Js, v: Js, given: Js, key: Js) -> Js {
    if !finite(v) {
        return boolean(false);
    }
    if truth(v) {
        if !truth(strict_get(given, key)) {
            return missing("The size of the image, of which the padding takes a part");
        }
        push(style, "boxSizing", text("border-box"));
        push(style, "paddingStart", v);
        push(style, "paddingEnd", v);
    }
    NONE
}
fn window(style: Js, v: Js, rule: Js, given: Js, zoom: bool) -> Js {
    let has_frame = || strict_get(given, rule.field("frame")) != NONE;
    let zoomed = || equal(strict_get(given, rule.field("zoomed")), boolean(true));
    if zoom {
        if has_frame() || !zoomed() {
            return NONE;
        }
        if !equal(last_name(v), text("fitToContent")) {
            return missing("The size of the screen, which a zoomed window fills");
        }
        push(style, "width", text("max-content"));
        push(style, "height", text("max-content"));
        return NONE;
    }
    let side = rule.field("side");
    let sides = if truth(side) {
        vec![(string_value(side), v)]
    } else {
        ["width", "height"]
            .into_iter()
            .enumerate()
            .map(|(i, k)| {
                (
                    k.to_owned(),
                    if is_array(v) {
                        at(v, i as u32)
                    } else {
                        v.field(k)
                    },
                )
            })
            .collect()
    };
    if !sides.iter().all(|(_, n)| finite(*n)) {
        return boolean(false);
    }
    if !has_frame() && !zoomed() {
        for (name, n) in sides {
            push(style, &name, n);
            let least = match name.as_str() {
                "width" => text("minWidth"),
                "height" => text("minHeight"),
                _ => NONE,
            };
            append(style, list(&[least, text("min-content")]));
        }
    }
    NONE
}
fn present(items: Js, i: u32) -> bool {
    has(items, numeric(f64::from(i)))
}
fn nodes(v: Js) -> bool {
    is_array(v) && (0..length(v)).all(|i| !present(v, i) || valid_node(at(v, i)))
}
fn paging(found: Js, views: Js, rule: Js, given: Js) -> Js {
    let args = strict_get(given, rule.field("config")).field("arguments");
    let direction = match args.field("direction") {
        NONE => strict_get(given, rule.field("direction")),
        v => v,
    };
    if !nodes(views) {
        return boolean(false);
    }
    let down = equal(last_name(direction), text("vertical"));
    let shown = strict_get(given, rule.field("page"));
    if shown != NONE && !truth(get(views, shown)) {
        return boolean(false);
    }
    let style = found.field("style");
    let axis = |a, b| if down { b } else { a };
    for (k, v) in [
        ("display", "flex"),
        ("direction", axis("row", "column")),
        ("alignItems", "stretch"),
        (axis("overflowX", "overflowY"), "scroll"),
        (axis("overflowY", "overflowX"), "hidden"),
        ("scrollbarWidth", "none"),
    ] {
        push(style, k, text(v))
    }
    if args.yes("spacing") {
        push(style, "gap", args.field("spacing"))
    }
    let margin = args.field("margin");
    if truth(margin) {
        push(style, axis("paddingStart", "paddingTop"), margin);
        push(style, axis("paddingEnd", "paddingBottom"), margin);
        push(
            style,
            axis("scrollPaddingLeft", "scrollPaddingTop"),
            length_px(margin),
        )
    }
    let size = args.field("size");
    let page = list(&[
        pair("display", text("flex")),
        pair("shrink", numeric(0.)),
        pair(
            axis("width", "height"),
            if null(size) {
                text("100%")
            } else {
                default(size, text("100%"))
            },
        ),
        pair("alignItems", text("center")),
        pair("justifyContent", text("center")),
    ]);
    let items = array();
    for i in 0..length(views) {
        if !present(views, i) {
            append(items, NONE);
            continue;
        }
        let declares = if i != 0 && equal(shown, numeric(f64::from(i))) {
            let selected = array();
            collection::extend(selected, page);
            push(selected, "initialScrollTarget", text("nearest"));
            push(selected, "scrollSnapAlign", text("start start"));
            selected
        } else {
            page
        };
        append(
            items,
            object([
                ("type", text("page")),
                ("declares", declares),
                ("children", list(&[at(views, i)])),
            ]),
        )
    }
    collection::extend(found.field("children"), items);
    NONE
}
pub(super) fn apply(key: &str, found: Js, v: Js, rule: Js, given: Js) -> Js {
    match key {
        "attachedAt" => attached(found.field("style"), v),
        "insetBeside" => inset(found.field("style"), v, given, rule.field("insetBeside")),
        "opensAt" | "zoomsTo" => window(found.field("style"), v, rule, given, key == "zoomsTo"),
        "paging" => paging(found, v, rule, given),
        "browse" => browse(found, v, rule, given),
        _ => boolean(false),
    }
}
// A matrix selects by structural equality. Ordinary columns keep their live array.
fn cells(column: Js) -> Option<(Js, bool)> {
    if !valid_node(column) || !string_value(column.field("type")).ends_with("NSMatrix") {
        return nodes(column).then_some((column, false));
    }
    let args = column.field("arguments");
    let input = args.field("cells");
    if !nodes(input) {
        return None;
    }
    let selected = args.field("selectedCell");
    let rows = array();
    for i in 0..length(input) {
        if !present(input, i) {
            continue;
        }
        let cell = at(input, i);
        let cell = if collection::deep_equal(cell, selected) {
            let args = spread(
                cell.field("arguments"),
                object([("isSelected", boolean(true))]),
            );
            spread(cell, object([("arguments", args)]))
        } else {
            cell
        };
        set(rows, numeric(f64::from(i)), cell);
    }
    set(rows, text("length"), numeric(f64::from(length(input))));
    Some((rows, true))
}
fn browse(found: Js, columns: Js, rule: Js, given: Js) -> Js {
    if !is_array(columns) {
        return boolean(false);
    }
    let mut loaded = Vec::new();
    let mut matrix = false;
    for i in 0..length(columns) {
        let Some((rows, is_matrix)) = cells(at(columns, i)) else {
            return boolean(false);
        };
        loaded.push(rows);
        matrix |= is_matrix;
    }
    let active = if equal(strict_get(given, rule.field("focused")), boolean(true)) {
        loaded.iter().rposition(|&rows| {
            (0..length(rows)).any(|i| at(rows, i).field("arguments").yes("isSelected"))
        })
    } else {
        None
    };
    let room = as_number(strict_get(given, rule.field("room")));
    let empty = collection::array_length(numeric(room - f64::from(length(columns))));
    let items = array();
    for (i, rows) in loaded.into_iter().enumerate() {
        let control = object([("kind", text("browser-column"))]);
        if active == Some(i) {
            set(control, text("state"), list(&[text("focused")]))
        }
        append(items, object([("control", control), ("content", rows)]))
    }
    for _ in 0..empty {
        let control = object([
            ("kind", text("browser-column")),
            ("numbers", object([("empty", numeric(1.))])),
        ]);
        append(items, object([("control", control), ("content", array())]))
    }
    if matrix {
        set(found, text("variant"), text("cells"))
    }
    collection::extend(slot(found, text("content")), items);
    NONE
}
