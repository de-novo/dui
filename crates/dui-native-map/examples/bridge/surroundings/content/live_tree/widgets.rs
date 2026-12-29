//! The SDK consumes a reduced request. Keep a no-op view, slot or list by
//! reference. Returned patches change the existing screen and child objects.
use super::*;
fn tree(action: &str, input: Js) -> Outcome {
    let reader = object([
        ("op", text("widget")),
        ("action", object([("tree", text(action))])),
    ]);
    Ok(fallback(transfer(reader, input)?, || NONE))
}
fn rules(platform: Js) -> Outcome {
    actions::call("catalog.changes", &[platform])
}
fn window(view: Js, parent: Js, root: Js) -> Outcome {
    let platform = parent.field("platform");
    let changes = rules(platform)?;
    let kind = fallback(view.field("type"), || text(""));
    if !changes.yes("windows")
        && !truth(get(changes.field("tooltips").field("holders"), kind))
        && !actions::call("catalog.rules", &[platform, kind, text("")])?
            .field("exact")
            .yes("$opens")
    {
        return Ok(list(&[view, boolean(false)]));
    }
    tree(
        "window",
        object([
            ("platform", platform),
            ("view", view),
            ("parent", pick(parent, ["type", "arguments", "theme"])),
            ("root", root),
        ]),
    )
}
fn layout(platform: Js, view: Js) -> Outcome {
    let changes = rules(platform)?;
    if is_string(view) {
        return Ok(view);
    }
    if !own(view, text("result")) {
        let kind = view.field("type");
        let mut applies = false;
        for key in ["layouts", "replacedBy"] {
            let table = changes.field(key);
            if truth(table)
                && truth(kind)
                && own(
                    table,
                    actions::call("catalog.name", &[platform, kind, table])?,
                )
            {
                applies = true;
                break;
            }
        }
        if !applies {
            return Ok(view);
        }
    }
    tree("layout", object([("platform", platform), ("view", view)]))
}
/// How many signs a text shows. The host has the tables of Unicode for it.
fn graphemes(value: Js) -> Outcome {
    let segmenter = builtins::lasting("graphemes", || {
        let options = object([("granularity", text("grapheme"))]);
        builtins::construct(
            builtins::global("Intl").field("Segmenter"),
            &[text("en"), options],
        )
    })?;
    let segments = builtins::method(segmenter, "segment", &[value])?;
    let segments = builtins::items(segments, "segments is not iterable", None)?;
    Ok(numeric(f64::from(length(segments))))
}
fn count(out: Js, value: Js) -> Result<(), Js> {
    if is_string(value)
        && string_value(value)
            .bytes()
            .any(|byte| !(32..=126).contains(&byte))
    {
        define(out, value, graphemes(value)?);
    }
    Ok(())
}
fn lengths(given: Js) -> Outcome {
    let out = fresh();
    if !absent(given) {
        for key in entries(keys(given)) {
            let value = get(given, key);
            count(out, value)?;
            if is_object(value) && !absent(value) {
                let args = value.field("arguments");
                if !absent(args) {
                    for name in entries(keys(args)) {
                        count(out, get(args, name))?
                    }
                }
            }
        }
    }
    Ok(out)
}
fn context(platform: Js, view: Js) -> Outcome {
    let changes = rules(platform)?;
    if !changes.yes("tabPages") && !changes.yes("fieldCounter") {
        return Ok(view);
    }
    let lengths = if changes.yes("fieldCounter") {
        lengths(view.field("arguments"))?
    } else {
        NONE
    };
    tree(
        "context",
        object([("platform", platform), ("view", view), ("lengths", lengths)]),
    )
}
fn arrange(platform: Js, view: Js, theme: Js) -> Outcome {
    let changes = rules(platform)?;
    if [
        "windows",
        "drawers",
        "overflow",
        "carousels",
        "modelLists",
        "lazyItems",
        "movedBars",
    ]
    .iter()
    .any(|k| changes.yes(k))
    {
        tree(
            "arrange",
            object([("platform", platform), ("view", view), ("theme", theme)]),
        )
    } else {
        Ok(view)
    }
}
fn scroll(children: Js, style: Js, from: Js) -> Outcome {
    if length(children) == 0 || length(style) == 0 {
        return Ok(NONE);
    }
    let items = mapped(children, |_, child| Ok(pick(child, ["kind", "style"])))?;
    let answer = tree(
        "scroll",
        object([("items", items), ("style", style), ("from", from)]),
    )?;
    if truth(answer) {
        for index in entries(answer.field("indices")) {
            let child = get(children, index);
            let style = array();
            extend(style, child.field("style"));
            append(style, answer.field("declaration"));
            set(child, text("style"), style)
        }
    }
    Ok(NONE)
}
fn items(node: Js, items: Js, style: Js) -> Outcome {
    let platform = node.field("platform");
    if !node.yes("slides") && !rules(platform)?.yes("lazyItems") {
        return Ok(list(&[items, NONE, array()]));
    }
    let view = pick(
        node,
        [
            "type",
            "arguments",
            "facts",
            "location",
            "start",
            "pageCount",
            "slides",
        ],
    );
    tree(
        "children",
        object([
            ("platform", platform),
            ("view", view),
            ("items", items),
            ("style", style),
        ]),
    )
}
fn slots(op: &str, found: Js, value: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let given = context.field("given");
    let body = match op {
        "panes" => object([("items", value), ("rule", rule)]),
        "column" => object([("width", value), ("rule", rule), ("given", given)]),
        "selection" => object([("value", value), ("rule", rule)]),
        "ground" => object([
            ("view", value),
            ("alignment", strict_get(given, rule.field("by"))),
        ]),
        _ => unreachable!(),
    };
    let answer = tree(op, body)?;
    if !truth(answer) {
        return Ok(boolean(false));
    }
    let slots = found.field("slots");
    match op {
        "panes" => {
            for key in entries(keys(answer)) {
                let mut target = get(slots, key);
                if absent(target) {
                    target = array();
                    set(slots, key, target)
                }
                extend(target, get(answer, key));
            }
        }
        "column" => assign(slots, answer),
        "ground" => set(slots, rule.field("ground"), list(&[answer])),
        "selection" => {
            if answer.yes("selected") {
                set(found, text("selected"), answer.field("selected"))
            }
            if answer.yes("selecting") {
                set(
                    found.field("numbers"),
                    text("selecting"),
                    answer.field("selecting"),
                )
            }
        }
        _ => unreachable!(),
    }
    Ok(NONE)
}
pub(super) fn apply(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "window" => window(a, b, c),
        "layout" => layout(a, b),
        "arrange" => arrange(a, b, c),
        "context" => context(a, b),
        "scroll" => scroll(a, b, c),
        "items" => items(a, b, c),
        "panes" | "column" | "selection" | "ground" => slots(op, a, b, c),
        "select" => {
            let answer = tree(
                "select",
                object([
                    ("view", b),
                    ("selected", c),
                    ("occupied", boolean(a.yes("textSelection"))),
                ]),
            )?;
            if is_string(answer) {
                return Ok(answer);
            }
            if truth(answer) {
                set(a, text("textSelection"), answer)
            }
            Ok(NONE)
        }
        "settle" => tree(op, a),
        "call" => tree(op, object([("platform", a), ("type", b), ("name", c)])),
        "overlay" => tree(op, object([("place", a), ("items", b)])),
        "anchored" => tree(op, object([("place", a)])),
        "bar" => tree(op, object([("slots", a), ("kind", b), ("values", c)])),
        "top" => tree(op, object([("items", a), ("bar", b)])),
        "tabNumbers" => tree(op, object([("bar", a)])),
        "tint" if absent(a) => Ok(NONE),
        "tint" => tree(op, object([("view", a)])),
        "beside" => tree(op, spread(object([("view", a), ("items", b)]), c)),
        _ => Err(actions::unknown(op)),
    }
}
