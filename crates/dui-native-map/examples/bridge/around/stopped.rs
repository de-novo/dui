//! The objects of Flutter that hold a value which moves: at the moment on show
//! each is one value. The source gives it (`value`), or it follows from the
//! objects that it is made from. `animations` of rules/input/content names the
//! classes. A value is `{type, arguments}` in the content and `{api, args}` in
//! the style facts. Facts: animation/animations.dart of the Flutter framework,
//! https://api.flutter.dev/flutter/animation/Animation/value.html
use super::*;
use crate::playback::{play_flip, play_mean};
fn own_of(owner: Js, key: Js) -> Js {
    if truth(owner) && own(owner, key) {
        get(owner, key)
    } else {
        NONE
    }
}
fn name_of(v: Js) -> Js {
    if is_string(v) {
        v
    } else if node(v) {
        or(v.field("type"), v.field("api"))
    } else {
        NONE
    }
}
/// What the table says about a value of the source, when it is one of these objects.
fn rule_for(rules: Js, v: Js) -> Js {
    let name = name_of(v);
    if is_string(name) {
        own_of(rules, last_name(name))
    } else {
        NONE
    }
}
fn arguments(v: Js) -> Js {
    or(v.field("arguments"), v.field("args"))
}
/// A `Tween` is one with the animation that drives it. Alone it is a way
/// without a place on it.
pub(super) fn is_animation(rules: Js, v: Js) -> Result<bool, Js> {
    let rule = rule_for(rules, v);
    if !truth(rule) || !rule.yes("driven") {
        return Ok(truth(rule));
    }
    let from = rule.field("from");
    member(from, "some")?;
    Ok(entries(from).any(|name| !absent(own_of(arguments(v), name))))
}
/// The easing of a curve, which the motion table reads as a widget-like value.
fn easing_of(ports: Js, curve: Js) -> Outcome {
    let source = if node(curve) && curve.yes("api") {
        object([
            ("type", curve.field("api")),
            ("arguments", curve.field("args")),
        ])
    } else {
        curve
    };
    pair(ports.field("curveOf"), text("flutter"), source).map_err(|failed| {
        let error = failed.field("error");
        if truth(apply_one(ports.field("isGap"), error)) {
            missing(error.field("message"))
        } else {
            failed
        }
    })
}
fn six(n: f64) -> Js {
    numeric(dui_native_map::foundation::number::six_decimals(n))
}
/// `reverse` as the last whole word of the status.
fn goes_back(status: Js) -> bool {
    string_value(js_string(or(status, text(""))))
        .strip_suffix("reverse")
        .is_some_and(|rest| !rest.ends_with(|c: char| c == '_' || c.is_ascii_alphanumeric()))
}
/// The end of a way is exact, whatever the curve says.
fn curved(ports: Js, share: Js, args: Js) -> Outcome {
    let back = args.field("reverseCurve");
    let is_back = !absent(back) && goes_back(args.field("status"));
    if equal(share, numeric(0.)) || equal(share, numeric(1.)) {
        return Ok(share);
    }
    let curve = if is_back { back } else { args.field("curve") };
    let easing = easing_of(ports, curve)?;
    Ok(six(as_number(easing::eased(easing, share)?)))
}
fn extreme(values: Js, largest: bool) -> Js {
    let start = if largest {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };
    numeric(entries(values).map(as_number).fold(start, |a, b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else if a == b {
            // Math.max and Math.min order the two zeros.
            if a.is_sign_negative() == largest {
                b
            } else {
                a
            }
        } else if (a > b) == largest {
            a
        } else {
            b
        }
    }))
}
fn combined(ports: Js, does: Js, values: Js, args: Js) -> Outcome {
    let (one, other) = (at(values, 0), at(values, 1));
    Ok(match string_value(js_string(does)).as_str() {
        // The first of two when they are apart, else the one it goes on with.
        "current" => {
            if equal(one, other) {
                other
            } else {
                one
            }
        }
        "same" => one,
        "reversed" => six(play_flip(as_number(one))),
        "mean" if is_number(one) && is_number(other) => {
            numeric(play_mean(as_number(one), as_number(other)))
        }
        "mean" => six(as_number(add(one, other)) / 2.),
        "largest" => extreme(values, true),
        "smallest" => extreme(values, false),
        "curved" => curved(ports, one, args)?,
        "tweened" => {
            let (begin, end) = (args.field("begin"), args.field("end"));
            if absent(begin) || absent(end) {
                return Err(missing(text(choices::NO_ENDS)));
            }
            choices::tween(begin, end, one)?
        }
        _ => return Err(type_error("does[rule.does] is not a function")),
    })
}
/// The value of such an object at the moment on show.
pub(super) fn value(ports: Js, rules: Js, v: Js) -> Outcome {
    if !is_animation(rules, v)? {
        return Ok(v);
    }
    let rule = rule_for(rules, v);
    if has(rule, text("is")) {
        return Ok(rule.field("is"));
    }
    let args = or(arguments(v), fresh());
    let given = args.field("value");
    if !absent(given) {
        return value(ports, rules, given);
    }
    let parents = array();
    for name in entries(or(rule.field("from"), array())) {
        let parent = own_of(args, name);
        if !absent(parent) {
            append(parents, parent)
        }
    }
    if length(parents) == 0 {
        return Err(missing(joined(&[
            text("What value the "),
            last_name(name_of(v)),
            text(" has at the moment on show is not known"),
        ])));
    }
    let values = array();
    for parent in entries(parents) {
        append(values, value(ports, rules, parent)?)
    }
    combined(ports, rule.field("does"), values, args)
}
/// The widget with the values that its animations have. One without a value
/// stays as it is, so that the argument is reported.
pub(super) fn widget(ports: Js, rules: Js, widget: Js) -> Outcome {
    let args = or(member(widget, "arguments")?, fresh());
    let given: Vec<_> = args.fields().map(|key| (key, get(args, key))).collect();
    let mut moves = false;
    if truth(rules) {
        for &(_, v) in &given {
            if is_animation(rules, v)? {
                moves = true;
                break;
            }
        }
    }
    if !moves {
        return Ok(widget);
    }
    let out = fresh();
    for (key, v) in given {
        let shown = match value(ports, rules, v) {
            Err(failed) if is_missing(failed) => v,
            Err(failed) => return Err(failed),
            Ok(shown) => shown,
        };
        define(out, key, shown)
    }
    Ok(spread(widget, object([("arguments", out)])))
}
