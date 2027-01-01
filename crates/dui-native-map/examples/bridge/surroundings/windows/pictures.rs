//! Keep the picture's declarations and source facts inside its own control.
use super::*;
pub(super) fn omit(v: Js, keys: &[Js]) -> Outcome {
    builtins::without(v, list(keys))
}
pub(super) fn frame(view: Js, rule: Js) -> Outcome {
    let args = view.field("arguments");
    let cell = args.field("cell").field("arguments");
    let key = rule.field("by");
    let mut value = get(args, key);
    if absent(value) {
        value = get(cell, key)
    }
    let variant = get(rule.field("of"), last(value));
    if !truth(variant) {
        return Ok(view);
    }
    let outer = omit(
        view,
        &[
            text("arguments"),
            text("facts"),
            text("children"),
            text("content"),
        ],
    )?;
    let picture = array();
    let rest = array();
    let facts = view.field("facts");
    if facts != NONE {
        for fact in entries(facts) {
            let selected = includes(rule.field("picture"), last(fact.field("path")));
            append(if selected { picture } else { rest }, fact)
        }
    }
    let args = spread(omit(cell, &[key])?, omit(args, &[key, text("cell")])?);
    let inner = object([
        ("type", view.field("type")),
        ("arguments", args),
        ("facts", picture),
        ("declares", rule.field("declares")),
    ]);
    let control = object([("kind", rule.field("control")), ("variant", variant)]);
    let slots = fresh();
    define(slots, rule.field("slot"), list(&[inner]));
    Ok(spread(
        outer,
        object([("facts", rest), ("control", control), ("slots", slots)]),
    ))
}
pub(super) fn card(found: Js, value: Js, rule: Js) -> Outcome {
    if !node(value) {
        return Ok(boolean(false));
    }
    let below = rule.field("below");
    let full = |name: &str| list(&[text(name), text("100%")]);
    let mut size = list(&[full("width"), full("height")]);
    if truth(below) {
        let args = value.field("arguments");
        let mut bounds = args.field("size");
        if absent(bounds)
            && !absent(args)
            && let Some(inner) = args.fields().map(|k| get(args, k)).find(|v| node(*v))
        {
            bounds = inner.field("arguments").field("size")
        }
        let width = bounds.field("width");
        if !is_number(width) {
            return Ok(boolean(false));
        }
        if as_number(width) < as_number(below) {
            size = rule.field("declares")
        }
    }
    let declares = declarations(value.field("declares"), size)?;
    append(declares, list(&[text("replacedContentFit"), text("cover")]));
    set(
        found.field("slots"),
        text("image"),
        list(&[spread(value, object([("declares", declares)]))]),
    );
    Ok(NONE)
}
pub(super) fn preview(found: Js, value: Js, context: Js) -> Outcome {
    if !node(value) {
        return Ok(boolean(false));
    }
    let input = spread(value, object([("platform", context.field("platform"))]));
    let result = single(context.field("read"), input)?;
    let slots = result.field("slots");
    // A reader always says what it left out. An answer without that is a mistake.
    let left = |name: &str| {
        let given = result.field(name);
        builtins::required(given, "length").map(|_| given)
    };
    if !slots.yes("image") || length(left("unresolved")?) > 0 || length(keys(left("rest")?)) > 0 {
        return Ok(boolean(false));
    }
    let content = object([
        ("control", object([("kind", text("share-sheet"))])),
        ("slots", slots),
        ("content", array()),
    ]);
    let overlay = overlay("bottom", list(&[content]))?;
    append(found.field("children"), overlay);
    Ok(NONE)
}
