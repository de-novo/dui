//! Select SDK values recursively before the surrounding rules run. Preserve
//! omitted units and member order, including the two-key length shorthand.
use super::*;
fn node(v: Js) -> bool {
    is_object(v) && !is_array(v)
}
fn inner(v: Js) -> Js {
    if node(v) { v.unwrapped() } else { v }
}
fn missing(message: Js) -> Js {
    object([("problem", message)])
}
fn dimension(v: Js) -> bool {
    if !node(v) {
        return false;
    }
    let names = keys(v);
    length(names) == 2 && equal(at(names, 0), text("value")) && equal(at(names, 1), text("unit"))
}
fn read(around: Js, path: Js, reason: &str) -> Js {
    apply_pair(around, path, text(reason))
}
fn appearance(rule: Js, args: Js, around: Js, ports: Js) -> Js {
    let members = rule.field("members");
    let mut values = [NONE; 8];
    let serialized = array();
    for (i, v) in values.iter_mut().enumerate() {
        *v = inner(get(args, get(members, text(&format!("{i:03b}")))));
        append(serialized, apply_one(ports.field("serialize"), *v))
    }
    let table = apply_pair(ports.field("resolve"), text("appearance"), serialized);
    if !truth(table) {
        return missing(text("The color has no member for the light appearance"));
    }
    let depends = table.field("depends");
    let dark = truth(at(depends, 0))
        && equal(
            read(
                around,
                rule.field("brightness"),
                "whether the app is light or dark",
            ),
            text("dark"),
        );
    let contrast = truth(at(depends, 1))
        && equal(
            read(
                around,
                rule.field("contrast"),
                "whether the user asks for more contrast",
            ),
            boolean(true),
        );
    let raised = truth(at(depends, 2))
        && equal(
            read(
                around,
                rule.field("level"),
                "whether the element lies on a raised surface",
            ),
            text("elevated"),
        );
    let i = 4 * u32::from(dark) + 2 * u32::from(contrast) + u32::from(raised);
    wrap(get(list(&values), at(table.field("members"), i)))
}
fn select(rule: Js, name: Js, api: Js, args: Js, fact: Js, around: Js) -> Js {
    let ports = Js(4);
    if rule.is("by", "byAppearance") {
        return appearance(rule, args, around, ports);
    }
    if rule.is("by", "byShade") {
        let full = string_value(name);
        let prefix = full.trim_end_matches(|c: char| c.is_ascii_digit());
        // An invalid shade used to index a null RegExp match.
        let shade = if prefix.len() == full.len() {
            strict_get(Js(5), numeric(0.0))
        } else {
            text(&full[prefix.len()..])
        };
        let found = inner(get(inner(args.field("swatch")), shade));
        if found == NONE {
            return missing(add(text("The swatch has no shade "), shade));
        }
        return wrap(found);
    }
    if rule.is("by", "byAnimation") {
        let rules = apply_one(ports.field("changeRules"), text("flutter")).field("animations");
        return wrap(apply_pair(
            ports.field("stoppedValue"),
            rules,
            object([("api", api), ("args", args)]),
        ));
    }
    if rule.is("by", "bySystem") {
        return wrap(read(around, api, "the colors of the system"));
    }
    if rule.is("by", "lightness") {
        let color = args.field("color").unwrapped();
        let tone = args.field("lStar").unwrapped();
        if !is_array(color) || !finite(tone) {
            return missing(text("The value does not give the color and its lightness"));
        }
        return wrap(apply_pair(
            ports.field("androidValue"),
            text("lightness"),
            object([("color", color), ("tone", tone)]),
        ));
    }
    let input = object([
        ("rule", rule),
        ("name", name),
        ("api", api),
        ("args", args),
        ("path", fact.field("path")),
        ("fact", fact),
        ("around", around),
    ]);
    wrap(apply_one(
        get(ports.field("choices"), rule.field("by")),
        input,
    ))
}
fn pick(v: Js, fact: Js) -> Result<Js, Js> {
    if is_array(v) {
        let out = array();
        resize(out, length(v));
        for i in 0..length(v) {
            let key = numeric(f64::from(i));
            if has(v, key) {
                set(out, key, pick(at(v, i), fact)?)
            }
        }
        return Ok(out);
    }
    if !node(v) {
        return Ok(v);
    }
    let platform = fact.field("platform");
    let api = v.field("api");
    let (group, name) = if is_string(api) {
        let full = string_value(api);
        let group = full.rsplit_once('.').map_or_else(
            || {
                full.char_indices()
                    .next_back()
                    .map_or("", |(i, _)| &full[..i])
            },
            |(g, _)| g,
        );
        (text(group), last_name(api))
    } else {
        (NONE, NONE)
    };
    let mut rule = get(apply_one(Js(2), platform), api);
    if rule == NONE || null(rule) {
        rule = get(apply_one(Js(2), platform), group)
    }
    if truth(rule) && (!rule.yes("only") || own(rule.field("only"), name)) {
        let args = v.field("args");
        let args = if args == NONE || null(args) {
            fresh()
        } else {
            args
        };
        let result = select(rule, name, api, args, fact, apply_one(Js(3), platform));
        if result.yes("problem") {
            return Err(result);
        }
        return pick(result.field("value"), fact);
    }
    let out = fresh();
    for key in v.fields() {
        define(out, key, pick(get(v, key), fact)?)
    }
    let value = out.field("value");
    Ok(
        if is_string(v.field("value").field("api")) && dimension(value) {
            value
        } else {
            out
        },
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_pick() -> u32 {
    let fact = Js(1);
    if !is_object(fact.field("value")) {
        return wrap(fact).0;
    }
    match pick(fact.field("value"), fact) {
        Ok(v) => wrap(spread(fact, if dimension(v) { v } else { wrap(v) })).0,
        Err(problem) => problem.0,
    }
}
