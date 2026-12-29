//! Native content writes with live icon, string and selection handles.
mod icons;
mod themes;
use super::*;
mod boxes;
mod markup;
mod pictures;
mod spans;
fn code_point(code: u32) -> Js {
    apply_one(
        builtins::global("String").field("fromCodePoint"),
        numeric(f64::from(code)),
    )
}
fn appearance(input: Js) -> Outcome {
    actions::resolved(object([("family", text("content"))]), input)
}
fn drawing(name: &str, value: &[Js]) -> Outcome {
    actions::drawing(text(name), list(value))
}
fn node(value: Js) -> bool {
    is_object(value) && is_string(value.field("type"))
}
fn part(item: Js, kind: Js, state: Js) -> Js {
    let control = if is_string(kind) {
        object([("kind", kind)])
    } else {
        copy(kind)
    };
    if state.yes("length") {
        set(control, text("state"), state)
    }
    object([("control", control), ("content", list(&[item]))])
}
fn select(found: Js, value: Js, rule: Js, given: Js, by: bool) -> Outcome {
    let key = rule.field("selectBy");
    let values = flat_one(list(&[value]));
    let (rule, mode) = if by {
        let more = fresh();
        let keys = fallback(rule.field("with"), array);
        for name in entries(keys) {
            if own(given, name) && !absent(get(given, name)) {
                define(more, name, get(given, name))
            }
        }
        (
            object([
                ("select", rule.field("is")),
                ("on", rule.field("on")),
                ("more", more),
            ]),
            text("by"),
        )
    } else {
        let items = mapped(values, |_, item| {
            if node(item) {
                Ok(text("node"))
            } else {
                Ok(builtins::kind(item))
            }
        })?;
        let mode = actions::plan(
            text("selection"),
            object([
                ("array", boolean(is_array(value))),
                ("items", items),
                (
                    "index",
                    boolean(finite(value) && as_number(value).fract() == 0.),
                ),
                ("none", boolean(null(value))),
            ]),
        )?;
        if !truth(mode) {
            return Ok(boolean(false));
        }
        if equal(mode, text("nodes")) {
            assign(found.field("numbers"), rule.field("numbers"))
        }
        (rule, mode)
    };
    let data = object([
        ("mode", mode),
        ("value", value),
        ("values", values),
        ("key", key),
    ]);
    let is = builtins::bound("texts.testSelection", &[data]);
    set(found, text("select"), object([("rule", rule), ("is", is)]));
    Ok(NONE)
}
fn predicate(data: Js, item: Js, index: Js) -> Outcome {
    let values = data.field("values");
    match string_value(data.field("mode")).as_str() {
        "flags" => Ok(get(data.field("value"), index)),
        "index" => Ok(boolean(equal(index, data.field("value")))),
        "by" => {
            let control = item.field("control");
            let carrier =
                if truth(control) && equal(item.field("content").field("length"), numeric(1.)) {
                    at(item.field("content"), 0)
                } else {
                    item
                };
            Ok(boolean(includes(
                values,
                get(carrier.field("arguments"), data.field("key")),
            )))
        }
        _ => {
            for x in entries(values) {
                if crate::views::live::collection::deep_equal(item, x) {
                    return Ok(boolean(true));
                }
            }
            Ok(boolean(false))
        }
    }
}
fn markup(found: Js, value: Js, rule: Js, given: Js) -> Outcome {
    if !is_string(value) {
        return Ok(boolean(false));
    }
    let read = if rule.yes("by") && !equal(get(given, rule.field("by")), boolean(true)) {
        list(&[value])
    } else {
        markup::read(value)
    };
    if read == NONE {
        return Ok(boolean(false));
    }
    let item = if entries(read).all(is_string) {
        builtins::method(read, "join", &[text("")])?
    } else {
        object([
            ("type", text("markup")),
            ("declares", list(&[list(&[text("display"), text("block")])])),
            ("children", read),
        ])
    };
    if rule.is("markup", "children") {
        append(found.field("children"), item);
        Ok(NONE)
    } else {
        prepared::push(found, rule.field("markup"), list(&[item]))
    }
}
fn ticks(found: Js, value: Js, rule: Js, given: Js) -> Outcome {
    if !is_array(value) {
        return Ok(boolean(false));
    }
    let items = mapped(value, |_, item| {
        let args = item.field("arguments");
        Ok(object([
            ("key", js_string(get(args, rule.field("at")))),
            ("valid", boolean(finite(args.field("value")))),
        ]))
    })?;
    let names = appearance(object([
        ("action", text("ticks")),
        ("sides", rule.field("ticks")),
        ("items", items),
    ]))?;
    for i in 0..length(value) {
        let tick = at(value, i).field("arguments");
        let name = at(names, i);
        if !truth(name) {
            return Ok(boolean(false));
        }
        set(found.field("numbers"), name, tick.field("value"));
        let label = get(tick, rule.field("text"));
        if !absent(label)
            && equal(
                markup(found, label, object([("markup", name)]), given)?,
                boolean(false),
            )
        {
            return Ok(boolean(false));
        }
    }
    Ok(NONE)
}
fn written(found: Js, value: Js, rule: Js, given: Js) -> Outcome {
    let number = if rule.yes("of") {
        get(given, rule.field("of"))
    } else {
        value
    };
    if !finite(number) {
        return Ok(boolean(false));
    }
    let decimals = fallback(get(given, rule.field("decimals")), || {
        fallback(rule.field("else"), || numeric(0.))
    });
    let rendered = builtins::method(number, "toFixed", &[decimals])?;
    prepared::push(found, rule.field("written"), list(&[rendered]))?;
    if rule.yes("variant") && absent(found.field("variant")) {
        set(found, text("variant"), rule.field("variant"))
    }
    Ok(NONE)
}
pub(super) fn apply(name: &str, found: Js, value: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let given = context.field("given");
    match name {
        "iconSymbol" => icons::read(found, value, context),
        "usualIcons" | "iconsInside" | "withIcons" => themes::read(name, found, value, context),
        "partOf" => Ok(part(found, value, context)),
        "testSelection" => predicate(found, value, context),
        "select" | "selectBy" => select(found, value, rule, given, name == "selectBy"),
        "markup" => markup(found, value, rule, given),
        "ticks" => ticks(found, value, rule, given),
        "written" => written(found, value, rule, given),
        "pangoMarkup" => Ok(markup::read(found)),
        "withInlineContent" => boxes::replace(found, value, context),
        "styled" | "resource" | "piece" => spans::act(name, found, value, context),
        "calendar" => {
            let key = rule.field("calendar");
            if !truth(actions::call("dates.isCalendarValue", &[key, value])?) {
                return Ok(boolean(false));
            }
            assign(
                found.field("calendar"),
                actions::call("dates.calendarParts", &[key, value])?,
            );
            Ok(NONE)
        }
        _ => pictures::apply(name, found, value, context),
    }
}
