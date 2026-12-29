//! SDK values that something around the element chooses: a shape style, a
//! value of the theme, or a place between the two ends of a `Tween`.
//! https://api.flutter.dev/flutter/animation/Tween/transform.html
use super::*;
fn api_of(value: Js) -> Js {
    let api = value.field("api");
    if is_string(api) {
        api
    } else {
        js_string(value)
    }
}
fn describe(handles: Js, style: Js) -> Js {
    let index = numeric(f64::from(length(handles)));
    append(handles, style);
    object([
        ("index", index),
        ("api", style.field("api")),
        ("nested", boolean(style.field("args").yes("self"))),
    ])
}
fn shape_style(input: Js) -> Outcome {
    let rule = input.field("rule");
    let around = input.field("around");
    let handles = array();
    let receiver = enter("receiver", &[member(input.field("args"), "self")?])?;
    let request = object([
        ("rule", rule),
        ("name", input.field("name")),
        ("path", member(input.field("fact"), "path")?),
        (
            "receiver",
            if truth(receiver) {
                describe(handles, receiver)
            } else {
                NONE
            },
        ),
    ]);
    loop {
        let out = appearance(text("role"), request)?;
        if out.yes("error") {
            return Err(missing(out.field("error")));
        }
        let reason = out.field("reason");
        if out.is("ask", "foreground") {
            let source = pair(around, rule.field("foreground"), reason)?;
            let styles = enter("foreground", &[source])?;
            let styles = if absent(styles) {
                nil()
            } else {
                mapped(styles, "styles", "map", |_, v| Ok(describe(handles, v)))?
            };
            set(request, text("foreground"), styles)
        } else if out.is("ask", "replacement") {
            let place = get(rule.field("only"), out.field("name")).field("around");
            let source = pair(around, place, reason)?;
            let style = if null(source) {
                source
            } else {
                describe(handles, source)
            };
            set(request, text("replacement"), style)
        } else if out.is("ask", "prominence") {
            let key = rule.field("prominence");
            let value = if out.yes("optional") {
                single(around.field("ifGiven"), key)?
            } else {
                pair(around, key, reason)?
            };
            let role = views::ask("role", [("api", api_of(value))])?;
            set(request, text("prominence"), role)
        } else {
            return Ok(live::style(out, handles));
        }
    }
}
/// `Color.primary` and `Color.secondary`, which only a prominent background changes.
fn label_on_ground(input: Js) -> Outcome {
    let rule = input.field("rule");
    let given = input.field("around").field("ifGiven");
    let api = api_of(single(given, rule.field("prominence"))?);
    enter(
        "project_label",
        &[rule, views::ask("label", [("api", api)])?],
    )
}
/// The same names in another type or framework.
fn same_style(input: Js) -> Outcome {
    let owner = js_string(input.field("rule").field("of"));
    let name = js_string(input.field("name"));
    let api = views::ask("style", [("owner", owner), ("name", name)])?;
    Ok(object([("api", api), ("args", input.field("args"))]))
}
fn sorted_keys(v: Js) -> String {
    let mut names: Vec<_> = v.fields().map(string_value).collect();
    names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    names.join(",")
}
/// What lies between two values of one form: numbers, and colors, offsets or insets of them.
pub(super) fn between(one: Js, other: Js, share: Js) -> Outcome {
    if is_number(one) && is_number(other) {
        let (a, b, t) = (as_number(one), as_number(other), as_number(share));
        return Ok(numeric(crate::playback::play_tween(a, b, t)));
    }
    if is_array(one) && is_array(other) && length(one) == length(other) {
        return mapped(one, "one", "map", |i, v| between(v, at(other, i), share));
    }
    if node(one) && node(other) {
        if sorted_keys(one) == sorted_keys(other) {
            let members: Vec<_> = one.fields().map(|k| (k, get(one, k))).collect();
            let out = fresh();
            for (key, v) in members {
                define(out, key, between(v, get(other, key), share)?)
            }
            return Ok(out);
        }
    } else if equal(one, other) {
        return Ok(one);
    }
    Err(missing(text(
        "The two ends of the animation have different forms",
    )))
}
/// Each end is exact at its own end of the way.
pub(super) fn tween(begin: Js, end: Js, share: Js) -> Outcome {
    if equal(share, numeric(0.)) {
        Ok(begin)
    } else if equal(share, numeric(1.)) {
        Ok(end)
    } else {
        between(begin, end, share)
    }
}
pub(super) const NO_ENDS: &str = "The animation needs both ends of its values";
/// `begin` at the start, `end` at the end, and a share of both between them.
fn by_progress(input: Js) -> Outcome {
    let progress = input.field("rule").field("progress");
    let args = input.field("args");
    let begin = destructured(args, "begin")?;
    let end = args.field("end");
    if begin == NONE || end == NONE {
        return Err(missing(text(NO_ENDS)));
    }
    let reason = text("how far the animation is");
    let share = pair(input.field("around"), progress, reason)?;
    if !finite(share) {
        return Err(missing(joined(&[progress, text(" is not a number")])));
    }
    tween(begin, end, share)
}
pub(super) fn apple() -> Js {
    object([
        ("shapeStyle", bind("choices.shapeStyle", NONE)),
        ("labelOnGround", bind("choices.labelOnGround", NONE)),
        ("sameStyle", bind("choices.sameStyle", NONE)),
    ])
}
pub(super) fn flutter() -> Js {
    object([
        ("byTheme", bind("choices.byTheme", NONE)),
        ("byProgress", bind("choices.byProgress", NONE)),
    ])
}
pub(super) fn apply(name: &str, input: Js) -> Outcome {
    match name {
        "shapeStyle" => shape_style(input),
        "labelOnGround" => label_on_ground(input),
        "sameStyle" => same_style(input),
        // https://api.flutter.dev/flutter/material/Theme/of.html
        "byTheme" => pair(
            input.field("around"),
            input.field("api"),
            text("the theme of the app"),
        ),
        "byProgress" => by_progress(input),
        _ => Err(failure("Error", text("Unknown choice"))),
    }
}
