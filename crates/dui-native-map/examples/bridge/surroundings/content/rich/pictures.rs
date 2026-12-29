//! Nested reads can call back into the same instance. Keep each reply scoped.
use super::*;
fn read(value: Js, context: Js) -> Outcome {
    single(
        context.field("read"),
        spread(object([("platform", context.field("platform"))]), value),
    )
}
fn appearance(input: Js) -> Outcome {
    pair(port("appearance"), text("content"), input)
}
fn inline(found: Js, value: Js, context: Js) -> Outcome {
    if !node(value) {
        return pair(port("children"), found, value);
    }
    let inner = read(value, context)?;
    let ok = appearance(object([
        ("action", text("inline")),
        ("slots", boolean(length(keys(inner.field("slots"))) > 0)),
        ("rest", boolean(length(keys(inner.field("rest"))) > 0)),
        ("unresolved", boolean(length(inner.field("unresolved")) > 0)),
        (
            "picture",
            boolean(inner.yes("symbol") || inner.yes("image")),
        ),
    ]))?;
    if !truth(ok) {
        return Ok(boolean(false));
    }
    pair(
        port("push"),
        found.field("children"),
        inner.field("children"),
    )?;
    Ok(NONE)
}
fn image(found: Js, value: Js, context: Js) -> Outcome {
    if !node(value) {
        if !is_string(value) || !truth(value) {
            return Ok(boolean(false));
        }
        set(found, text("image"), value);
        return Ok(NONE);
    }
    let inner = read(value, context)?;
    let picture = inner.yes("image") || inner.yes("symbol");
    let props = if picture {
        mapped(inner.field("style"), |_, row| Ok(at(row, 0)))?
    } else {
        array()
    };
    let styles = appearance(object([
        ("action", text("image")),
        ("picture", boolean(picture)),
        (
            "icon",
            boolean(picture && context.field("rule").yes("asIcon")),
        ),
        ("properties", props),
    ]))?;
    if !truth(styles) {
        return Ok(boolean(false));
    }
    for key in ["image", "symbol"] {
        set(found, text(key), inner.field(key))
    }
    let picked = mapped(styles, |_, i| Ok(get(inner.field("style"), i)))?;
    pair(port("push"), found.field("style"), picked)?;
    pair(
        port("push"),
        found.field("unresolved"),
        inner.field("unresolved"),
    )?;
    Ok(NONE)
}
fn first(found: Js, value: Js, context: Js) -> Outcome {
    let items = mapped(
        if is_array(value) {
            value
        } else {
            list(&[value])
        },
        |_, item| {
            Ok(if is_number(item) {
                js_string(item)
            } else {
                item
            })
        },
    )?;
    let facts = mapped(items, |_, item| {
        Ok(object([
            ("null", boolean(null(item))),
            ("text", if is_string(item) { item } else { NONE }),
            ("node", boolean(node(item))),
            ("control", boolean(item.yes("control"))),
        ]))
    })?;
    let index = appearance(object([("action", text("first")), ("items", facts)]))?;
    if index == NONE {
        return Ok(boolean(false));
    }
    image(found, get(items, index), context)
}
fn symbol(found: Js, value: Js, context: Js) -> Outcome {
    if node(value) {
        return image(found, value, context);
    }
    let rule = context.field("rule");
    let options = fallback(rule.field("options"), fresh);
    let resolved = fresh();
    for k in options.fields() {
        define(resolved, k, get(context.field("given"), get(options, k)))
    }
    set(resolved, text("apple"), context.field("apple"));
    let icon = triple(port("iconSymbol"), rule.field("symbol"), value, resolved)?;
    if !truth(icon) {
        return Ok(boolean(false));
    }
    set(found, text("symbol"), icon.field("symbol"));
    if icon.yes("mirrored") {
        append(
            found.field("style"),
            list(&[text("contentMirroring"), text("rtl")]),
        )
    }
    Ok(NONE)
}
pub(super) fn apply(name: &str, found: Js, value: Js, context: Js) -> Outcome {
    match name {
        "image" => image(found, value, context),
        "firstPicture" => first(found, value, context),
        "symbol" => symbol(found, value, context),
        "inline" => inline(found, value, context),
        "mesh" => {
            let layers = single(port("meshView"), context.field("given"))?;
            if truth(layers) {
                append(found.field("style"), list(&[text("fillLayers"), layers]))
            }
            Ok(boolean(truth(layers)))
        }
        "particles" => {
            let read = pair(
                port("particles"),
                context.field("given"),
                context.field("platform"),
            )?;
            if !truth(read) {
                return Ok(boolean(false));
            }
            set(found, text("particles"), read.field("particles"));
            pair(
                port("push"),
                found.field("unresolved"),
                read.field("unresolved"),
            )?;
            Ok(NONE)
        }
        _ => Ok(NONE),
    }
}
