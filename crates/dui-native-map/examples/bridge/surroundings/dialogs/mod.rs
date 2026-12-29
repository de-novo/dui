//! GTK dialog content from measured fields and installed font names.
use super::*;
mod credits;
fn field(key: &str) -> Js {
    Js(4).field(key)
}
fn output(name: &str, value: Js) {
    set(Js(2).field("slots"), text(name), value)
}
fn constructor(key: &str, value: Js) -> Outcome {
    pair(Js(5).field("request"), text(key), value)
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
fn pages() -> Js {
    if Js(2).field("slots").yes("pages") {
        return NONE;
    }
    let given = field("given");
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
    let shown = get(given, field("rule").field("aboutPages"));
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
        "pages",
        list(&[object([
            ("control", object([("kind", text("segmented-control"))])),
            ("content", tabs),
        ])]),
    );
    if active != 0 {
        set(Js(2).field("numbers"), text("page"), numeric(1.));
        let (name, _, data) = pages[active];
        output(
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
fn license(value: Js) -> Outcome {
    let raw = string_value(single(Js(5).field("string"), value)?);
    let key = raw
        .strip_prefix("GTK_LICENSE_")
        .unwrap_or(&raw)
        .to_lowercase()
        .replace('_', "-");
    let name = get(field("rule").field("license"), text(&key));
    if name == NONE {
        return Ok(boolean(false));
    }
    if truth(name) {
        output("license", list(&[name]))
    }
    Ok(NONE)
}
fn picked(name: Js) -> Outcome {
    let fonts = get(field("given"), field("rule").field("pickedFont"));
    let result = constructor("picker", object([("name", name), ("fonts", fonts)]))?;
    if !truth(result) {
        return Ok(boolean(false));
    }
    let numbers = Js(2).field("numbers");
    if result.yes("rows") {
        for row in entries(result.field("rows")) {
            append(Js(2).field("children"), row)
        }
        set(numbers, text("chosen"), numeric(0.));
        set(numbers, text("every-font"), numeric(1.))
    }
    let size = result.field("size");
    if size != NONE {
        set(numbers, text("size"), size);
        output("size", list(&[js_string(size)]))
    }
    Ok(NONE)
}
fn description(value: Js) -> Outcome {
    let font = constructor("description", value)?;
    if !truth(font) {
        return Ok(font);
    }
    Ok(spread(font, object([("size", font.field("size"))])))
}
#[unsafe(no_mangle)]
pub extern "C" fn dialog_action() -> u32 {
    reply(match string_value(Js(1)).as_str() {
        "aboutPages" => Ok(pages()),
        "license" => license(Js(3)),
        "pickedFont" => picked(Js(3)),
        "fontOf" => description(Js(3)),
        _ => Ok(NONE),
    })
}
