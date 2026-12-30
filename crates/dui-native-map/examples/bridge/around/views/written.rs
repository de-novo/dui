//! The facts that the plans of Apple views become.
use super::*;
pub(super) fn projection(out: Js, rule: Js, value: Js) -> Js {
    let rows = array();
    let model = out.field("model");
    if out.yes("tiles") {
        set(model.field("value"), text("repeat"), rule.field("tiles"))
    }
    let mode = crate::views::projection(
        out.yes("empty"),
        truth(model),
        out.yes("content"),
        own(out, text("value")),
        out.yes("plain"),
    );
    let Some(mode) = mode else { return NONE };
    if mode == "empty" {
        return rows;
    }
    if mode == "model" {
        if model.is("property", "maskBorder") {
            let slice = model.field("value").field("slice");
            for edge in slice.fields() {
                if null(get(slice, edge)) {
                    set(slice, edge, numeric(f64::NAN))
                }
            }
        }
        append(
            rows,
            list(&[text("model"), NONE, object([("model", model)])]),
        );
    } else if mode == "content" {
        let content = out.field("content");
        for key in content.fields() {
            let model = object([("property", key), ("value", get(content, key))]);
            append(
                rows,
                list(&[
                    text("model"),
                    NONE,
                    object([("on", text("content")), ("model", model)]),
                ]),
            );
        }
    } else {
        let result = out.field("value");
        if out.yes("align") {
            set(
                result,
                text("alignment"),
                wrap(value.field("alignment").unwrapped()),
            )
        }
        for key in result.fields() {
            let item = get(result, key);
            if item.is("unit", "dp") && null(item.field("value")) {
                set(item, text("value"), numeric(f64::NAN))
            }
        }
        let path = rule.field(mode);
        let args = list(&[path, result]);
        if out.yes("yAxis") {
            append(args, object([("yAxis", out.field("yAxis"))]))
        }
        append(rows, args);
    }
    rows
}
pub(super) fn stroke_args(input: Js) -> Js {
    let args = fresh();
    for key in ["style", "lineWidth", "antialiased"] {
        let value = input.field(key);
        if value != NONE {
            set(args, text(key), value)
        }
    }
    args
}
pub(super) fn stroke(out: Js, rule: Js, source: Js, args: Js, fill: Js, foreground: Js) -> Js {
    let rows = array();
    let shape = source.field("self");
    let content = source.field("content");
    let content = if content == NONE { foreground } else { content };
    let mode = crate::views::stroke(out.yes("paint"), out.yes("width"));
    if mode == "width" {
        let value = object([
            ("self", shape),
            ("lineWidth", out.field("width")),
            ("content", content),
        ]);
        return list(&[list(&[rule.field("plain"), value])]);
    }
    let paint = if mode == "paint" {
        let color = fill.field("content");
        if color == NONE || null(color) {
            foreground
        } else {
            color
        }
    } else {
        let inset = object([("self", shape), ("amount", out.field("amount"))]);
        let inner = object([("api", rule.field("inset")), ("args", inset)]);
        let path = object([("self", wrap(inner)), ("rect", out.field("rect"))]);
        append(rows, list(&[rule.field("path"), path]));
        content
    };
    let call = copy(args);
    set(call, text("content"), paint);
    append(rows, list(&[rule.field("gives"), call]));
    rows
}
pub(super) fn style(out: Js, handles: Js) -> Js {
    let index = out.field("index");
    let style = if index == NONE {
        out.field("style")
    } else {
        get(handles, index)
    };
    if !out.yes("thin") {
        return style;
    }
    let args = object([("self", wrap(style)), ("opacity", wrap(out.field("share")))]);
    object([
        ("api", text("SwiftUICore.ShapeStyle.opacity(_:)")),
        ("args", args),
    ])
}
/// What `Color.primary` becomes on a background.
pub(super) fn label(rule: Js, prominent: Js) -> Js {
    if truth(prominent) {
        rule.field("prominent")
    } else {
        object([("api", rule.field("usual"))])
    }
}
/// The rule of a font weight as the plan of a view reads it.
pub(super) fn weight(rule: Js) -> Js {
    let weight = rule.field("weight");
    object([
        ("weight", weight),
        ("gives", weight),
        ("font", text("font(_:)")),
        ("own", text("fontWeight(_:)")),
    ])
}
/// The name of the fact that a plan asks for.
pub(super) fn asked_key(rule: Js, query: Js) -> Js {
    let key = query.field("key");
    if query.is("op", "given") {
        return key;
    }
    let scaled = (query.is("op", "near") && query.is("key", "near"))
        || (query.is("op", "around") && query.is("key", "around"));
    get(if scaled { rule.field("scaling") } else { rule }, key)
}
pub(super) fn input(action: Js, fact: Js) -> Js {
    let value = fact.field("value");
    let has_top = equal(action, text("capInsets")) && has(value, text("top"));
    object([
        ("action", action),
        ("value", value),
        ("path", fact.field("path")),
        ("yAxis", fact.field("yAxis")),
        ("size", fact.field("size")),
        ("hasTop", boolean(has_top)),
    ])
}
/// The styles of a foreground: a color is one of them, a list holds several.
pub(super) fn foreground(input: Js) -> Js {
    if null(input) {
        return input;
    }
    let present = |place: u32| has(input, numeric(f64::from(place)));
    if is_array(input) && (0..length(input)).any(|i| present(i) && !finite(at(input, i))) {
        return input;
    }
    list(&[input])
}
