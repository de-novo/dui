//! GTK dialog content from measured fields and installed font names.
use super::*;
mod credits;
fn output(found: Js, name: &str, value: Js) {
    set(found.field("slots"), text(name), value)
}
/// Ask the constructor tables of the shipped crate.
fn constructor(name: &str, value: Js) -> Outcome {
    builtins::answer(object([("constructor", text(name)), ("value", value)]))
}
fn tab(label: &str, selected: bool) -> Js {
    let control = object([("kind", text("segment"))]);
    if selected {
        set(control, text("state"), list(&[text("selected")]))
    }
    object([
        ("control", control),
        ("slots", object([("label", list(&[text(label)]))])),
        ("content", array()),
    ])
}
fn pages(found: Js, context: Js) -> Js {
    if found.field("slots").yes("pages") {
        return NONE;
    }
    let given = context.field("given");
    let Some(groups) = credits::groups(given) else {
        return boolean(false);
    };
    let mut pages = vec![("about", "About", NONE)];
    if length(groups) > 0 {
        pages.push(("credits", "Credits", groups))
    }
    for (name, label, key) in [
        ("license", "License", "license"),
        ("system", "System", "system-information"),
    ] {
        let value = given.field(key);
        if is_string(value) && truth(value) {
            pages.push((name, label, list(&[value])))
        }
    }
    if pages.len() == 1 {
        return boolean(false);
    }
    let shown = get(given, context.field("rule").field("aboutPages"));
    let active = if shown == NONE {
        0
    } else if let Some(index) = pages
        .iter()
        .position(|(name, _, _)| equal(shown, text(name)))
    {
        index
    } else {
        return boolean(false);
    };
    let tabs = array();
    for (i, (_, label, _)) in pages.iter().enumerate() {
        append(tabs, tab(label, i == active))
    }
    output(
        found,
        "pages",
        list(&[object([
            ("control", object([("kind", text("segmented-control"))])),
            ("content", tabs),
        ])]),
    );
    if active != 0 {
        set(found.field("numbers"), text("page"), numeric(1.));
        let (name, _, data) = pages[active];
        output(
            found,
            if name == "credits" {
                "credits"
            } else {
                "document"
            },
            data,
        )
    }
    NONE
}
fn license(found: Js, value: Js, context: Js) -> Outcome {
    let raw = string_value(js_string(value));
    let key = raw
        .strip_prefix("GTK_LICENSE_")
        .unwrap_or(&raw)
        .to_lowercase()
        .replace('_', "-");
    let name = get(context.field("rule").field("license"), text(&key));
    if name == NONE {
        return Ok(boolean(false));
    }
    if truth(name) {
        output(found, "license", list(&[name]))
    }
    Ok(NONE)
}
fn picked(found: Js, name: Js, context: Js) -> Outcome {
    let fonts = get(
        context.field("given"),
        context.field("rule").field("pickedFont"),
    );
    let result = constructor("picker", object([("name", name), ("fonts", fonts)]))?;
    if !truth(result) {
        return Ok(boolean(false));
    }
    let numbers = found.field("numbers");
    if result.yes("rows") {
        for row in entries(result.field("rows")) {
            append(found.field("children"), row)
        }
        set(numbers, text("chosen"), numeric(0.));
        set(numbers, text("every-font"), numeric(1.))
    }
    let size = result.field("size");
    if size != NONE {
        set(numbers, text("size"), size);
        output(found, "size", list(&[js_string(size)]))
    }
    Ok(NONE)
}
/// Fill the control from the value that a rule of this name reads.
pub(super) fn act(op: &str, found: Js, value: Js, context: Js) -> Outcome {
    match op {
        "aboutPages" => Ok(pages(found, context)),
        "license" => license(found, value, context),
        "pickedFont" => picked(found, value, context),
        _ => Ok(NONE),
    }
}
