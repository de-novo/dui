//! Themed splash icon, plate and branding dimensions.
use super::*;
fn pair(k: &str, v: Js) -> Js {
    list(&[text(k), v])
}
fn dp(value: Js) -> Js {
    object([
        ("kind", text("length")),
        ("value", value),
        ("unit", text("px")),
    ])
}
fn square(n: Js) -> Js {
    list(&[
        pair("width", dp(n)),
        pair("height", dp(n)),
        pair("shrink", numeric(0.)),
    ])
}
#[unsafe(no_mangle)]
pub extern "C" fn device_center() -> u32 {
    list(&[
        pair("display", text("flex")),
        pair("alignItems", text("center")),
        pair("justifyContent", text("center")),
    ])
    .0
}
fn clear(v: Js) -> bool {
    if absent(v) {
        return true;
    }
    let name = string_value(js_string(v)).to_ascii_lowercase();
    if name == "transparent"
        || (!name.contains(['\r', '\n', '\u{2028}', '\u{2029}'])
            && (name.ends_with(".transparent") || name.ends_with("/transparent")))
    {
        return true;
    }
    let Some(hex) = name.strip_prefix('#') else {
        return false;
    };
    ((hex.len() == 8 && hex.starts_with("00")) || (hex.len() == 4 && hex.starts_with('0')))
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
}
pub(super) fn apply(rule: Js, node: Js) -> Js {
    if !truth(rule) || !includes(rule.field("types"), node.field("type")) {
        return node;
    }
    let args = node.field("arguments");
    let names = rule.field("names");
    let keys = ["icon", "branding", "plate", "background"].map(|key| names.field(key));
    let [picture, brand, plate, behind] = keys.map(|key| lookup(args, key));
    let image = |src, declares| {
        object([
            ("type", rule.field("image")),
            ("location", node.field("location")),
            ("arguments", object([("src", src)])),
            ("declares", declares),
        ])
    };
    let parts = array();
    let add = |key: &str, declares, child| {
        append(
            parts,
            object([
                ("type", text(key)),
                ("declares", declares),
                ("children", list(&[child])),
            ]),
        )
    };
    if !absent(picture) {
        let icon = rule.field("icon");
        let bare = clear(plate) || equal(plate, behind);
        let size = icon.field("size");
        let n = if bare {
            numeric(as_number(size) * as_number(icon.field("bare")))
        } else {
            size
        };
        let style = square(n);
        collection::extend(style, Js(4));
        append(style, pair("borderRadius", dp(numeric(as_number(n) / 2.))));
        for k in ["overflowX", "overflowY"] {
            append(style, pair(k, text("hidden")))
        }
        if !bare {
            append(style, pair("background", plate))
        }
        add(
            "icon",
            style,
            image(
                picture,
                square(numeric(as_number(n) * as_number(icon.field("picture")))),
            ),
        )
    }
    if !absent(brand) {
        let branding = rule.field("branding");
        let style = list(&[
            pair("position", text("absolute")),
            pair("left", numeric(0.)),
            pair("right", numeric(0.)),
            pair("bottom", dp(branding.field("bottom"))),
        ]);
        collection::extend(style, Js(4));
        add(
            "branding",
            style,
            image(
                brand,
                list(&["width", "height"].map(|key| pair(key, dp(branding.field(key))))),
            ),
        )
    }
    let declarations = array();
    collection::extend(declarations, or(node.field("declares"), array()));
    for (k, v) in [
        ("position", "relative"),
        ("width", "100%"),
        ("height", "100%"),
    ] {
        append(declarations, pair(k, text(v)))
    }
    collection::extend(declarations, Js(4));
    if !clear(behind) {
        append(declarations, pair("background", behind))
    }
    collection::extend(parts, or(node.field("children"), array()));
    spread(
        node,
        object([
            ("arguments", omit(args, &keys)),
            ("declares", declarations),
            ("children", parts),
        ]),
    )
}
