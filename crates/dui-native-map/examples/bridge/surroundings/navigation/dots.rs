use super::tabs::*;
use super::*;
pub(super) fn swiped(rule: Js, given: Js) -> bool {
    let swiped = rule.field("swiped");
    if !truth(swiped) {
        return false;
    }
    let style = get(given, swiped.field("by"));
    let name = if valid_node(style) {
        or(style.field("name"), last_name(style.field("type")))
    } else {
        last_name(style)
    };
    includes(swiped.field("names"), name)
}
fn picture(node: Js, rule: Js) -> Outcome {
    let kind = rule.field("type");
    let given = or(node.field("arguments"), fresh());
    let pictures = rule.field("pictures");
    for key in pictures.fields() {
        let value = get(given, key);
        if value != NONE && !valid_node(value) {
            let args = fresh();
            set(args, get(pictures, key), value);
            return Ok(object([("type", kind), ("arguments", args)]));
        }
    }
    let children = array();
    for key in given.fields() {
        append(children, get(given, key))
    }
    builtins::push(children, default(node.field("children"), array()))?;
    for child in items(flat_one(children)).filter(|&v| valid_node(v)) {
        if equal(child.field("type"), kind) {
            return Ok(child);
        }
        let found = picture(child, rule)?;
        if found != NONE {
            return Ok(found);
        }
    }
    Ok(NONE)
}
pub(super) fn show(found: Js, pages: Js, rule: Js, given: Js) -> Result<(), Js> {
    let swiped = rule.field("swiped");
    let behind = swiped.field("behind");
    let index = chosen(pages, get(given, rule.field("selected")), rule)?;
    let mode = get(args(get(given, swiped.field("by"))), swiped.field("dots"));
    let background = get(args(get(given, behind.field("by"))), behind.field("mode"));
    let control = plan(
        "dots",
        object([
            ("mode", mode),
            ("background", background),
            ("count", numeric(f64::from(length(pages)))),
            ("index", index),
        ]),
    )?;
    if !truth(control) {
        return Ok(());
    }
    let dot = object([("control", control)]);
    let pictures = array();
    for page in items(pages) {
        let entry = object([(
            "arguments",
            or(tab(page, rule, false).field("arguments"), fresh()),
        )]);
        let image = picture(entry, swiped)?;
        if image == NONE {
            continue;
        }
        let style = swiped.field("style");
        let declares = array();
        for key in style.fields() {
            append(declares, list(&[key, get(style, key)]))
        }
        append(pictures, spread(image, object([("declares", declares)])))
    }
    if length(pictures) > 0 && length(pictures) == length(pages) {
        set(dot, text("content"), pictures)
    }
    put(found, "page-indicator", dot);
    Ok(())
}
