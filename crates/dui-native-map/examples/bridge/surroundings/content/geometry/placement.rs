//! Android layout parameters belong to the containing view. Preserve the
//! original source handles and declaration order across the live conversion.
use super::*;

fn last(view: Js, property: &str) -> Js {
    entries(view.field("style"))
        .rev()
        .find(|d| d.is("property", property))
        .map_or(NONE, |d| d.field("value"))
}

fn keyword(value: Js) -> Js {
    object([("kind", text("keyword")), ("value", value)])
}

fn unresolved(view: Js, from: Js, reason: &str) {
    append(
        view.field("unresolvedStyle"),
        write(from, "reason", text(reason)),
    )
}

// The grid already centers the margin box. Android offsets the centered
// frame by the entire margin difference, so apply only the missing half.
fn center(view: Js, from: Js, horizontal: bool, rtl: bool) {
    let (near, far, key) = if horizontal {
        (
            "marginStart",
            "marginEnd",
            if rtl { "right" } else { "left" },
        )
    } else {
        ("marginTop", "marginBottom", "top")
    };
    let (a, b) = (last(view, near), last(view, far));
    if !truth(a) && !truth(b) {
        return;
    }
    let unit = fallback(a, || b).field("unit");
    let amount = |v: Js| {
        if !truth(v) {
            0.
        } else if v.is("kind", "length")
            && equal(v.field("unit"), unit)
            && is_number(v.field("value"))
        {
            as_number(v.field("value"))
        } else {
            f64::NAN
        }
    };
    let by = (amount(a) - amount(b)) / 2.;
    if by == 0. {
        return;
    }
    let position = last(view, "position");
    if !by.is_finite()
        || !(equal(unit, text("dp")) || equal(unit, text("px")))
        || truth(last(view, key))
        || (truth(position) && !position.is("value", "relative"))
    {
        unresolved(
            view,
            from,
            "Centered layout gravity needs resolved opposite margins and a free offset",
        );
        return;
    }
    let push = |name: &str, value| {
        append(
            view.field("style"),
            object([("property", text(name)), ("from", from), ("value", value)]),
        )
    };
    if !truth(position) {
        push("position", keyword(text("relative")));
    }
    push(
        key,
        object([
            ("kind", text("length")),
            ("unit", unit),
            ("value", numeric(by)),
        ]),
    );
}

fn frame(view: Js, from: Js) -> bool {
    if truth(last(view, "display")) {
        return false;
    }
    let bounds = object([
        (
            "min",
            object([("value", numeric(0.)), ("unit", text("dp"))]),
        ),
        ("max", object([("fr", numeric(1.))])),
    ]);
    let track = object([("kind", text("tracks")), ("tracks", list(&[bounds]))]);
    for (name, value) in [
        ("display", keyword(text("grid"))),
        ("gridTemplateColumns", track),
        ("gridTemplateRows", track),
        ("alignItems", keyword(text("start"))),
        ("justifyItems", keyword(text("start"))),
    ] {
        append(
            view.field("style"),
            object([("property", text(name)), ("value", value), ("from", from)]),
        );
    }
    true
}

fn relative(children: &[(Js, Js)], direction: Js) -> Outcome {
    // A linked group has already been handled by the sibling pass, including
    // any unresolved target or margin. Never replace its diagnostic.
    for &(element, _) in children {
        for fact in entries(element.field("facts")) {
            if siblings::is_rule(slice(fact.field("path"), 7., f64::INFINITY))? {
                return Ok(NONE);
            }
        }
    }
    for &(element, view) in children {
        let from = lookup(element, "layout_width").field("from");
        if !truth(from) || truth(last(view, "edgeConstraint")) {
            continue;
        }
        let edges = siblings::constraint(array(), siblings::Reader::Element(element), direction)?;
        if truth(edges) {
            // The relative planner emits only edge names and numeric offsets.
            let quoted = text(&format!("\"{}\"", string_value(edges)));
            append(
                view.field("style"),
                object([
                    ("from", from),
                    ("property", text("edgeConstraint")),
                    ("value", keyword(quoted)),
                ]),
            );
        } else {
            unresolved(
                view,
                from,
                "Relative placement needs resolved margins and parent edges",
            );
        }
    }
    Ok(NONE)
}

pub(super) fn children(elements: Js, views: Js, sides: Js) -> Outcome {
    let mut groups = vec![Vec::new(); length(elements) as usize];
    let mut order = Vec::new();
    for (i, element) in populated(elements) {
        let parent = element.field("parent");
        if null(parent) {
            continue;
        }
        let index = as_number(parent) as u32;
        let group = &mut groups[index as usize];
        if group.is_empty() {
            order.push(index);
        }
        group.push((element, at(views, i)));
    }
    for i in order {
        let parent = at(elements, i);
        let direction = at(sides, i);
        let group = &groups[i as usize];
        if parent.is("tag", "RelativeLayout") {
            relative(group, direction)?;
            continue;
        }
        let stack = parent.is("tag", "FrameLayout");
        if stack {
            if group.len() == 1 && literal(group[0].0, "layout_gravity") == NONE {
                continue;
            }
            if !frame(at(views, i), parent.field("opening")) {
                continue;
            }
        } else if !parent.is("tag", "LinearLayout") {
            continue;
        }
        let rtl = equal(direction, text("rtl"));
        for &(element, view) in group {
            let from = element.field("opening");
            if stack {
                for name in ["gridColumnStart", "gridRowStart"] {
                    let value = object([("kind", text("number")), ("value", numeric(1.))]);
                    append(
                        view.field("style"),
                        object([("property", text(name)), ("value", value), ("from", from)]),
                    );
                }
                if last(view, "justifySelf").is("value", "center") {
                    center(view, from, true, rtl);
                }
            }
            if last(view, "alignSelf").is("value", "center") {
                center(
                    view,
                    from,
                    !stack && parent.field("literals").is("orientation", "vertical"),
                    rtl,
                );
            }
        }
    }
    Ok(NONE)
}

pub(super) fn clip(element: Js, view: Js, convert: Js) -> Outcome {
    if !["RelativeLayout", "FrameLayout", "LinearLayout"]
        .iter()
        .any(|tag| element.is("tag", tag))
        || lookup(element, "clipToPadding") != NONE
    {
        return Ok(NONE);
    }
    let mut padded = false;
    for d in entries(view.field("style")) {
        let name = string_value(d.field("property"));
        if matches!(
            name.as_str(),
            "overflowX"
                | "overflowY"
                | "overflowClipBox"
                | "initialScrollOffsetX"
                | "initialScrollOffsetY"
        ) {
            return Ok(NONE);
        }
        let value = d.field("value");
        padded |= name.starts_with("padding")
            && value.is("kind", "length")
            && is_number(value.field("value"))
            && as_number(value.field("value")) > 0.;
    }
    if padded {
        let fact = object([
            ("platform", text("Android")),
            ("owner", element.field("tag")),
            ("path", text("R.attr.clipToPadding")),
            ("value", boolean(true)),
            ("from", element.field("opening")),
        ]);
        let result = single(convert, list(&[fact]))?;
        for name in ["style", "unresolvedStyle"] {
            extend_array(view.field(name), result.field(name));
        }
    }
    Ok(NONE)
}
