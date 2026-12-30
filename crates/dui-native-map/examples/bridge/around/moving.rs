//! Values of Flutter that something around the element chooses: one of the theme, or a place
//! between the two ends of a `Tween`.
//! https://api.flutter.dev/flutter/animation/Tween/transform.html
use super::*;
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
pub(super) fn choices() -> Js {
    object([
        ("byTheme", bind("moving.byTheme", NONE)),
        ("byProgress", bind("moving.byProgress", NONE)),
    ])
}
pub(super) fn apply(name: &str, input: Js) -> Outcome {
    match name {
        // https://api.flutter.dev/flutter/material/Theme/of.html
        "byTheme" => pair(
            input.field("around"),
            input.field("api"),
            text("the theme of the app"),
        ),
        "byProgress" => by_progress(input),
        _ => Err(builtins::failure("Error", "Unknown choice")),
    }
}
