//! Defer platform readers until exact constants have been considered.
use super::*;
pub(super) fn options(fact: Js) -> Js {
    let out = fresh();
    for name in [
        "siblings",
        "direction",
        "swapSides",
        "size",
        "owner",
        "container",
        "parent",
        "yAxis",
    ] {
        set(out, text(name), fact.field(name))
    }
    out
}
pub(super) fn value(
    kind: Js,
    v: Js,
    unit: Js,
    options: Js,
    selection: Js,
    observation: Js,
) -> Outcome {
    let binding = spread(
        selection,
        object([
            ("direction", options.field("direction")),
            ("swapSides", swapped(options)),
            ("yAxis", options.field("yAxis")),
        ]),
    );
    let args = [kind, v, unit, options, binding];
    if has_in("shapes", kind)? {
        return callback(port("shapeDeclaration"), &args);
    }
    if truth(observation) {
        return Ok(fallback(
            declare("write", spread(binding, observation), false)?,
            || NONE,
        ));
    }
    let request = spread(binding, object([("value", v), ("unit", unit)]));
    if matches!(
        string_value(kind).as_str(),
        "composeShadow" | "flutterShadows" | "cssShadows" | "attributedShadow"
    ) {
        return Ok(fallback(declare("write", request, true)?, || NONE));
    }
    let android = has_in("android", kind)?;
    let view = has_in("views", kind)?;
    if options.yes("values") || !(android || view) {
        set(
            request,
            text("invalid"),
            boolean(equal(kind, text("dashes")) && is_number(v) && !finite(v)),
        );
        if android || view {
            set(request, text("constantsOnly"), boolean(true))
        }
        let result = declare("write", request, false)?;
        if result.yes("skip") {
            return Ok(port("nothing"));
        }
        if !result.yes("delegate") {
            return Ok(fallback(result, || NONE));
        }
    }
    if android {
        return callback(port("convertAndroid"), &args);
    }
    if view {
        return callback(port("convertView"), &args);
    }
    if finite(v) {
        return single(port("fail"), add(text("Unknown conversion "), kind));
    }
    Ok(NONE)
}
pub(super) fn failed(input: Js, from: Js, details: Js) -> Outcome {
    let rows = declare(
        "rejected",
        spread(
            object([("input", input), ("text", from.field("text"))]),
            details,
        ),
        false,
    )?;
    for row in entries(rows) {
        if row.yes("style") {
            let style = row.field("style");
            set(style, text("from"), from);
            if from.field("text") == NONE {
                set(style.field("value"), text("text"), NONE)
            }
            if row.yes("default") {
                set(row, text("precedence"), numeric(f64::NEG_INFINITY))
            }
            pair(port("remove"), row, text("default"))?;
        } else {
            set(
                row,
                text("unresolvedStyle"),
                spread(from, row.field("unresolvedStyle")),
            )
        }
    }
    Ok(rows)
}
fn gap(v: Js, size: Js) -> Outcome {
    let result = pair(port("modelGap"), v, size)?;
    if absent(result) {
        pair(port("outlineGap"), v, size)
    } else {
        Ok(result)
    }
}
pub(super) fn one(fact: Js, consumed: Js) -> Outcome {
    let input = input(fact);
    let rule = rule(input)?;
    let from = fact.field("from");
    let v = fact.field("value");
    let unit = fact.field("unit");
    let options = options(fact);
    if fact.is("platform", "iOS") {
        set(options, text("yAxis"), text("down"))
    }
    if rule.yes("writes") {
        let given = spread(object([("value", v), ("unit", unit)]), options);
        let results = arguments::compound(rule, given)?;
        if !truth(results) {
            let sided = fact.field("direction") == NONE
                && truth(arguments::compound(
                    rule,
                    write(given, "direction", text("ltr")),
                )?);
            let details = if sided {
                object([("sided", boolean(true))])
            } else {
                object([("reason", gap(v, fact.field("size"))?)])
            };
            return failed(input, from, details);
        }
        if truth(consumed) {
            for r in entries(results) {
                if r.yes("component") {
                    pair(port("add"), consumed, r.field("component"))?;
                }
            }
        }
        let out = mapped(results, |_, r| {
            let style = r.field("style");
            set(style, text("from"), from);
            let row = object([
                ("style", style),
                ("precedence", r.field("precedence")),
                ("input", input),
            ]);
            if r.yes("default") {
                set(row, text("default"), boolean(true))
            }
            Ok(row)
        })?;
        let missing = results.field("missing");
        if length(missing) > 0 {
            extend_array(out, failed(input, from, object([("missing", missing)]))?)
        }
        return Ok(out);
    }
    let result = if truth(rule) && !rule.yes("part") {
        value(
            rule.field("kind"),
            v,
            unit,
            spread(rule, options),
            object([("input", input)]),
            NONE,
        )?
    } else {
        NONE
    };
    if equal(result, port("nothing")) {
        return Ok(array());
    }
    if !truth(result) {
        let reason = if truth(rule) {
            gap(v, fact.field("size"))?
        } else {
            NONE
        };
        return failed(input, from, object([("reason", reason)]));
    }
    let style = result.field("style");
    set(style, text("from"), from);
    Ok(list(&[object([
        ("style", style),
        ("precedence", result.field("precedence")),
        ("input", input),
    ])]))
}
