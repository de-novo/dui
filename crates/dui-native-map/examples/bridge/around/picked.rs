//! Select SDK values recursively before the surrounding rules run. Preserve
//! omitted units and member order, including the two-key length shorthand.
use super::*;
fn inner(v: Js) -> Js {
    if node(v) { v.unwrapped() } else { v }
}
fn unknown(message: &str) -> Outcome {
    Err(builtins::missing(text(message)))
}
fn dimension(v: Js) -> bool {
    if !node(v) {
        return false;
    }
    let names = keys(v);
    length(names) == 2 && equal(at(names, 0), text("value")) && equal(at(names, 1), text("unit"))
}
fn appearance(rule: Js, args: Js, around: Js) -> Outcome {
    let members = rule.field("members");
    let mut values = [NONE; 8];
    let serialized = array();
    for (i, v) in values.iter_mut().enumerate() {
        *v = inner(get(args, get(members, text(&format!("{i:03b}")))));
        append(serialized, builtins::serialize(*v)?)
    }
    let table = operation("plans.resolve", &[text("appearance"), serialized])?;
    if !truth(table) {
        return unknown("The color has no member for the light appearance");
    }
    let depends = table.field("depends");
    let holds =
        |place: u32, key: &str, reason: &str, wanted: Js| -> Result<bool, Js> {
            Ok(truth(at(depends, place))
                && equal(pair(around, rule.field(key), text(reason))?, wanted))
        };
    let dark = holds(
        0,
        "brightness",
        "whether the app is light or dark",
        text("dark"),
    )?;
    let contrast = holds(
        1,
        "contrast",
        "whether the user asks for more contrast",
        boolean(true),
    )?;
    let raised = holds(
        2,
        "level",
        "whether the element lies on a raised surface",
        text("elevated"),
    )?;
    let i = 4 * u32::from(dark) + 2 * u32::from(contrast) + u32::from(raised);
    Ok(get(list(&values), at(table.field("members"), i)))
}
fn select(from: Source, rule: Js, name: Js, api: Js, args: Js, around: Js) -> Outcome {
    match string_value(js_string(rule.field("by"))).as_str() {
        "byAppearance" => appearance(rule, args, around),
        "byShade" => {
            let full = string_value(name);
            let prefix = full.trim_end_matches(|c: char| c.is_ascii_digit());
            if prefix.len() == full.len() {
                return member(builtins::nil(), "0");
            }
            let shade = text(&full[prefix.len()..]);
            let found = inner(get(inner(args.field("swatch")), shade));
            if found == NONE {
                return Err(builtins::missing(add(
                    text("The swatch has no shade "),
                    shade,
                )));
            }
            Ok(found)
        }
        "byAnimation" => {
            let rules = operation("catalog.changes", &[text("flutter")])?.field("animations");
            let value = object([("api", api), ("args", args)]);
            operation("moments.stoppedValue", &[rules, value])
        }
        "bySystem" => pair(around, api, text("the colors of the system")),
        "lightness" => {
            let color = args.field("color").unwrapped();
            let tone = args.field("lStar").unwrapped();
            if !is_array(color) || !finite(tone) {
                return unknown("The value does not give the color and its lightness");
            }
            let value = object([("color", color), ("tone", tone)]);
            operation("readers.androidValue", &[text("lightness"), value])
        }
        by => {
            let input = object([
                ("rule", rule),
                ("name", name),
                ("api", api),
                ("args", args),
                ("path", from.fact.field("path")),
                ("fact", from.fact),
                ("around", around),
            ]);
            single(from.world.field("choices").field(by), input)
        }
    }
}
/// Where a value comes from: a fact, with the registry and the facts around it.
#[derive(Clone, Copy)]
struct Source {
    world: Js,
    around: Js,
    fact: Js,
}
fn pick(from: Source, v: Js) -> Outcome {
    if is_array(v) {
        return mapped(v, "value", "map", |_, item| pick(from, item));
    }
    if !node(v) {
        return Ok(v);
    }
    let platform = from.fact.field("platform");
    let values = surrounded::table(from.world, "values", platform);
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
    let mut rule = get(values, api);
    if rule == NONE || null(rule) {
        rule = get(values, group)
    }
    if truth(rule) && (!rule.yes("only") || own(rule.field("only"), name)) {
        let args = v.field("args");
        let args = if args == NONE || null(args) {
            fresh()
        } else {
            args
        };
        let around = surrounded::reader(from.world, platform, from.around);
        return pick(from, select(from, rule, name, api, args, around)?);
    }
    let out = fresh();
    for key in v.fields() {
        define(out, key, pick(from, get(v, key))?)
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
/// A fact with the values that the application would choose.
pub(super) fn chosen(world: Js, around: Js, fact: Js) -> Outcome {
    let value = fact.field("value");
    if !is_object(value) {
        return Ok(fact);
    }
    let from = Source {
        world,
        around,
        fact,
    };
    let v = pick(from, value)?;
    Ok(spread(fact, if dimension(v) { v } else { wrap(v) }))
}
