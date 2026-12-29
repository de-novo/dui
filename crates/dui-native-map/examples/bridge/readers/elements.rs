//! Values that the element itself owns. A rule names its siblings, and the
//! caller resolves them in table order before the declaration is read.
use super::*;
use dui_native_map::{
    drawing::groups::GROUPS,
    inputs::{self, AREA, placement},
};
use serde_json::Value as V;
use std::sync::LazyLock;
static FRAMES: LazyLock<Option<V>> = LazyLock::new(inputs::frame_inputs);
fn group_reader(kind: Js, element: Js) -> Js {
    object([("op", text("group")), ("kind", kind), ("element", element)])
}
fn placeholder(options: Js, platform: Js, key: &str) -> Outcome {
    let value = if key == "platform" {
        platform
    } else {
        options.field(key)
    };
    builtins::written(fallback(value, || text("")))
}
/// Replace each `{word}` with a member of the rule.
fn template(names: &str, options: Js, platform: Js) -> Outcome {
    let mut out = text("");
    let mut rest = names;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let end = after
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(after.len());
        if end > 0 && after[end..].starts_with('}') {
            out = add(out, text(&rest[..open]));
            out = add(out, placeholder(options, platform, &after[..end])?);
            rest = &after[end + 1..];
        } else {
            out = add(out, text(&rest[..=open]));
            rest = after;
        }
    }
    Ok(add(out, text(rest)))
}
fn named(names: &V, options: Js, platform: Js) -> Outcome {
    match names.as_str() {
        Some(names) => template(names, options, platform),
        None => Ok(plain(names)),
    }
}
/// The tables hold one input name or a list of them.
fn plain(names: &V) -> Js {
    if let Some(name) = names.as_str() {
        return text(name);
    }
    let names = names.as_array().into_iter().flatten();
    list(&names.filter_map(V::as_str).map(text).collect::<Vec<_>>())
}
fn roles<'a>(table: Option<&'a V>, kind: &str) -> impl Iterator<Item = (&'a String, &'a V)> {
    table
        .and_then(|v| v.get(kind)?.as_object())
        .into_iter()
        .flatten()
}
fn element(kind: &str, options: Js, context: Js) -> Outcome {
    let siblings = context.field("siblings");
    let facts = fresh();
    if truth(siblings) {
        for key in ["translation", "first", "width", "height", "surface"] {
            let name = options.field(key);
            if is_string(name) || is_array(name) {
                set(facts, text(key), pair(siblings, name, own_fact())?)
            }
        }
        for (role, names) in roles(placement::siblings(), kind) {
            let names = named(names, options, context.field("platform"))?;
            set(facts, text(role), single(siblings, names)?)
        }
        for (role, names) in roles(FRAMES.as_ref(), kind) {
            set(facts, text(role), pair(siblings, plain(names), own_fact())?)
        }
    }
    Ok(object([
        ("direction", context.field("direction")),
        ("siblings", facts),
    ]))
}
/// Resolve SDK identity and source handles before the declaration reader
/// selects the shape conversion and the model property together.
pub(in super::super) fn shape(kind: Js, value: Js, unit: Js, options: Js, binding: Js) -> Outcome {
    let name = string_value(kind);
    // A graphics context call carries the typed filter alongside its options.
    let subject = if name == "contextFilter" {
        value.field("filter").field("value")
    } else {
        value
    };
    let context = element(&name, options, options)?;
    set(
        context,
        text("sdkType"),
        single(builtins::host("typeOf"), subject)?,
    );
    let request = object([
        ("reader", declaration("write")),
        (
            "value",
            spread(
                binding,
                object([
                    ("value", value),
                    ("unit", unit),
                    ("element", context),
                    ("size", options.field("size")),
                    ("container", options.field("container")),
                    ("parent", options.field("parent")),
                    ("owner", options.field("owner")),
                ]),
            ),
        ),
    ]);
    let encode = match name.as_str() {
        "shapePath" | "outlineClip" | "outlineBox" => builtins::host("withTypes"),
        _ => NONE,
    };
    Ok(fallback(
        pair(builtins::host("call"), request, encode)?,
        || NONE,
    ))
}
pub(in super::super) fn declaration(action: &str) -> Js {
    object([("op", text("declaration")), ("action", text(action))])
}
pub(super) fn combine(kind: Js, items: Js) -> Outcome {
    let first = at(items, 0);
    let element = if truth(first) {
        element(
            &string_value(kind),
            first.field("rule"),
            first.field("fact"),
        )?
    } else {
        fresh()
    };
    answer(object([
        ("reader", group_reader(kind, element)),
        ("value", items),
    ]))
}
/// A group is its combining callback and the reason when it has no result.
fn add_group(out: Js, name: &str, combine: Js, unresolved: &str) {
    define(out, text(name), list(&[combine, text(unresolved)]))
}
pub(super) fn input_groups() -> Outcome {
    let out = fresh();
    for group in AREA.groups {
        let combine = builtins::bound("readers.inputGroup", &[text(group.name)]);
        add_group(out, group.name, combine, group.unresolved)
    }
    Ok(out)
}
pub(in super::super) fn style_groups() -> Outcome {
    let out = input_groups()?;
    // Use the same projections for a resolved drawable and its separate fields.
    let background = text("Android/R.attr.background");
    let writes = entries(styles::registry()?)
        .find(|rule| equal(rule.field("input"), background))
        .unwrap_or(NONE)
        .field("writes");
    add_group(
        out,
        "androidDrawable",
        builtins::bound("readers.androidDrawable", &[writes]),
        "The drawable needs its owning shape, resolved fields and compatible geometry",
    );
    add_group(
        out,
        "layerTransform",
        builtins::bound("readers.layerTransform", &[]),
        "Native transform parts are invalid or compose in an undocumented order",
    );
    add_group(
        out,
        "siblingEdges",
        builtins::bound("geometry.siblingEdges", &[]),
        "The other child of the layout, or a margin, is not known",
    );
    for group in GROUPS {
        let combine = builtins::bound("readers.drawingGroup", &[text(group.name)]);
        add_group(out, group.name, combine, group.unresolved)
    }
    Ok(out)
}
pub(in super::super) fn outline_gap(record: Js, size: Js) -> Outcome {
    let types = array();
    if !absent(record) {
        for key in record.fields() {
            let value = get(record, key).field("value");
            append(
                types,
                if truth(value) {
                    single(builtins::host("typeOf"), value)?
                } else {
                    value
                },
            )
        }
    }
    let reader = object([("op", text("outlineGap")), ("size", size)]);
    answer(object([("reader", reader), ("value", types)]))
}
