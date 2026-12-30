//! Read observations without copying nodes or resolving tokens outside the
//! measured theme. A run spans all its matching segments, including gaps.
use super::*;
#[path = "../gtk/paint.rs"]
mod paint;
use paint::Paint;

/// Asks the measurements. What an argument leaves out has a default.
pub(super) fn call(facts: Js, key: &str, args: &[Js]) -> Outcome {
    let arg = |i: usize, default: &dyn Fn() -> Js| match args.get(i) {
        Some(&given) if given != NONE => given,
        _ => default(),
    };
    let none = || NONE;
    let first = || numeric(0.);
    let light = || text("light");
    let (id, name) = (arg(0, &none), arg(1, &none));
    match key {
        "case" => case(facts, id),
        "size" => Ok(strict_get(
            strict_get(case(facts, id)?, text("geometry")),
            text("frame"),
        )),
        "label" => {
            let parts = strict_get(case(facts, id)?, text("parts"));
            Ok(strict_get(
                strict_get(parts, text("labels")),
                arg(1, &first),
            ))
        }
        "probe" => probe(facts, id, name, arg(2, &light)),
        "paint" => painted(facts, id, name, arg(2, &none), arg(3, &none)),
        "shows" => shown(facts, id, name, arg(2, &none)).map(boolean),
        "node" => node(facts, id, name, arg(2, &first)),
        "view" => Ok(strict_get(
            node(facts, id, name, arg(2, &first))?,
            text("frame"),
        )),
        "drawable" => Ok(strict_get(
            strict_get(node(facts, id, name, first())?, text("drawables")),
            arg(2, &none),
        )),
        "elevation" => {
            let nodes = strict_get(case(facts, id)?.field("parts"), text("nodes"));
            Ok(fallback(
                strict_get(at(nodes, 0), text("elevation")),
                || numeric(0.),
            ))
        }
        "corner" => {
            let seen = probe(facts, id, arg(1, &|| text("radius")), light())?;
            Ok(numeric(whole(as_number(seen))))
        }
        "run" => run(facts, id, name, arg(2, &none), arg(3, &light)),
        "opacity" => opacity(facts, id, name),
        "textColor" => text_color(facts, id, name, arg(2, &first)),
        _ => unreachable!("the measurements answer no {key}"),
    }
}
fn case(facts: Js, id: Js) -> Outcome {
    let found = get(facts.field("cases"), id);
    if truth(found) {
        Ok(found)
    } else {
        fail(&format!("no measured case {}", string_value(id)))
    }
}
fn probe(facts: Js, id: Js, name: Js, scheme: Js) -> Outcome {
    let scene = strict_get(case(facts, id)?.field("scenes"), scheme);
    let (name, scheme) = (string_value(name), string_value(scheme));
    let found = name
        .split('.')
        .fold(scene.field("measured"), |value, key| value.field(key));
    if found == NONE {
        let id = string_value(id);
        return fail(&format!("{id} has no {name} in {scheme}"));
    }
    Ok(found)
}
fn channels(color: Js) -> Paint {
    // The host refuses a missing color.
    strict_get(color, text("length"));
    if is_string(color) {
        paint::channels(&string_value(color))
    } else {
        [1.; 4]
    }
}
fn shown(facts: Js, color: Js, seen: Js, scheme: Js) -> Result<bool, Js> {
    let want = paint::resolve(&string_value(color), |base| {
        let Some(token) = base.strip_prefix('$') else {
            return Ok(paint::channels(base));
        };
        let value = facts.field("colors").field(token);
        if !truth(value) {
            return Err(failure("Error", text(&format!("no color {base}"))));
        }
        Ok(channels(get(value, scheme)))
    })?;
    Ok(paint::shows(want, channels(seen)))
}
/// `color`, when the pictures show it, on the `ground` that lies under it if it says one.
fn painted(facts: Js, id: Js, name: Js, color: Js, ground: Js) -> Outcome {
    let want = if ground == NONE {
        color
    } else {
        text(&format!(
            "{} over {}",
            string_value(color),
            string_value(ground)
        ))
    };
    for scheme in ["light", "dark"] {
        let seen = probe(facts, id, name, text(scheme))?;
        if !shown(facts, want, seen, text(scheme))? {
            return fail(&format!(
                "{} shows {} at {} in {scheme}, not {}",
                string_value(id),
                string_value(seen),
                string_value(name),
                string_value(color)
            ));
        }
    }
    Ok(color)
}
pub(super) fn node(facts: Js, id: Js, name: Js, index: Js) -> Outcome {
    let nodes = strict_get(case(facts, id)?.field("parts"), text("nodes"));
    let found = array();
    for entry in entries(nodes) {
        if equal(strict_get(entry, text("name")), name) {
            append(found, entry)
        }
    }
    let place = as_number(index);
    let last = f64::from(length(found));
    Ok(get(
        found,
        numeric(if place < 0. { last + place } else { place }),
    ))
}
fn opacity(facts: Js, id: Js, name: Js) -> Outcome {
    let alpha = slice(probe(facts, id, name, text("light"))?, 7., f64::INFINITY);
    let byte = if truth(alpha) {
        hexadecimal(&string_value(alpha))
    } else {
        255.
    };
    Ok(numeric(byte / 255.))
}
fn text_color(facts: Js, id: Js, color: Js, index: Js) -> Outcome {
    for scheme in ["light", "dark"] {
        let scene = strict_get(case(facts, id)?.field("scenes"), text(scheme));
        let seen = strict_get(strict_get(scene, text("colors")), index);
        if !shown(facts, color, seen, text(scheme))? {
            return fail(&format!(
                "{} draws its text in {} in {scheme}, not {}",
                string_value(id),
                string_value(seen),
                string_value(color)
            ));
        }
    }
    Ok(color)
}
fn run(facts: Js, id: Js, name: Js, color: Js, scheme: Js) -> Outcome {
    let samples = probe(facts, id, name, scheme)?;
    let parts = array();
    for part in entries(samples) {
        let paint = writing::taken(part, 2)?;
        if shown(facts, color, paint, scheme)? {
            append(parts, part)
        }
    }
    if length(parts) == 0 {
        return fail(&format!(
            "{} has no run of {} in {}",
            string_value(id),
            string_value(color),
            string_value(name)
        ));
    }
    let start = at(at(parts, 0), 0);
    let last = at(parts, length(parts) - 1);
    let span = as_number(add(at(last, 0), at(last, 1))) - as_number(start);
    Ok(object([
        ("start", start),
        ("length", numeric(span)),
        ("parts", parts),
    ]))
}
pub(super) fn whole(value: f64) -> f64 {
    let lower = value.floor();
    if value - lower >= 0.5 {
        (lower + 1.).copysign(value)
    } else {
        lower
    }
}
