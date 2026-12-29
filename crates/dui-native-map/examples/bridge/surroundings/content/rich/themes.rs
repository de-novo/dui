//! Widget arguments override surrounding icon facts by their last member.
use super::*;
fn own_key(v: Js, k: Js) -> Js {
    if truth(v) && own(v, k) {
        get(v, k)
    } else {
        NONE
    }
}
fn last(fact: Js) -> Js {
    text(
        string_value(fact.field("path"))
            .rsplit('.')
            .next()
            .unwrap_or_default(),
    )
}
fn colored(facts: Js) -> bool {
    entries(facts).any(|f| equal(last(f), text("color")) && !absent(f.field("value")))
}
fn omit(v: Js, k: &[Js]) -> Outcome {
    builtins::without(v, list(k))
}
fn written(args: Js, rules: Js, location: Js) -> Js {
    let out = array();
    let data = rules.field("data");
    for key in args.fields() {
        let value = get(args, key);
        if equal(key, text("child")) || absent(value) {
            continue;
        }
        let fact = object([
            ("platform", rules.field("platform")),
            ("path", field_name(data, ".", key)),
            ("value", value),
        ]);
        if includes(rules.field("lengths"), key) {
            set(fact, text("unit"), text("dp"))
        }
        set(
            fact,
            text("from"),
            object([
                ("syntax", text("inline")),
                ("text", data),
                ("location", location),
            ]),
        );
        append(out, fact)
    }
    out
}
fn facts(theme: Js, rules: Js, location: Js) -> Outcome {
    let args = theme.field("arguments");
    let given = spread(
        omit(args, &[text("data")])?,
        args.field("data").field("arguments"),
    );
    let facts = array();
    extend_array(facts, theme.field("facts"));
    extend_array(facts, written(given, rules, location));
    Ok(facts)
}
fn lookup(node: Js, table: Js, name_of: Js) -> Outcome {
    Ok(own_key(table, pair(name_of, node.field("type"), table)?))
}
fn inside(rules: Js, node: Js, around: Js, ctx: Js) -> Outcome {
    if !truth(rules) {
        return Ok(NONE);
    }
    let name_of = ctx.field("nameOf");
    let location = ctx.field("location");
    let root = lookup(node, rules.field("roots"), name_of)?;
    if truth(root) {
        return Ok(object([
            ("look", root),
            (
                "facts",
                facts(node.field("theme").field("icons"), rules, location)?,
            ),
        ]));
    }
    let theme = lookup(node, rules.field("themes"), name_of)?;
    if truth(theme) {
        let items = facts(node.field("iconTheme"), rules, location)?;
        let result = array();
        if theme.yes("merges") {
            extend_array(result, around.field("facts"));
            extend_array(result, items);
            return Ok(write(around, "facts", result));
        }
        if !colored(items) {
            extend_array(
                result,
                written(object([("color", theme.field("color"))]), rules, location),
            )
        }
        extend_array(result, items);
        return Ok(object([("facts", result)]));
    }
    let control = ctx.field("control");
    let slot = ctx.field("slot");
    let key = if truth(control) {
        field_name(control.field("look"), "/", control.field("kind"))
    } else {
        control
    };
    let places = fallback(lookup(node, rules.field("classes"), name_of)?, || {
        own_key(rules.field("controls"), key)
    });
    if !equal(places, boolean(true)) && (absent(places) || !includes(places, slot)) {
        return Ok(around);
    }
    let rule = own_key(own_key(rules.field("slots"), key), slot);
    let facts = array();
    for f in entries(around.field("facts")) {
        if !matches!(string_value(last(f)).as_str(), "color" | "size") {
            append(facts, f)
        }
    }
    if truth(rule) {
        extend_array(
            facts,
            actions::call(
                "flutter.icons",
                &[rule, rules.field("data"), node.field("facts"), location],
            )?,
        )
    }
    Ok(object([("facts", facts)]))
}
fn apply(rules: Js, node: Js, around: Js, name_of: Js) -> Outcome {
    let unchanged = || Ok(object([("node", node)]));
    if !truth(rules) || !truth(around) {
        return unchanged();
    }
    let args = fallback(node.field("arguments"), fresh);
    if truth(lookup(node, rules.field("themes"), name_of)?) {
        let out = omit(node, &[text("facts"), text("arguments")])?;
        set(
            out,
            text("iconTheme"),
            object([
                ("facts", node.field("facts")),
                ("arguments", omit(args, &[text("child")])?),
            ]),
        );
        if args.field("child") != NONE {
            set(
                out,
                text("arguments"),
                object([("child", args.field("child"))]),
            )
        }
        return Ok(object([("node", out)]));
    }
    if !truth(lookup(node, rules.field("icons"), name_of)?) {
        return unchanged();
    }
    let said = fresh();
    let own_facts = fallback(node.field("facts"), array);
    for (_, fact) in populated(own_facts) {
        if !absent(fact.field("value")) {
            define(said, last(fact), boolean(true))
        }
    }
    for name in args.fields() {
        if !absent(get(args, name)) {
            define(said, name, boolean(true))
        }
    }
    let facts = array();
    for (_, fact) in populated(around.field("facts")) {
        if !own(said, last(fact)) {
            append(facts, fact)
        }
    }
    let look = if own(said, text("color")) || colored(facts) {
        NONE
    } else {
        around.field("look")
    };
    let node = if length(facts) > 0 {
        extend_array(facts, own_facts);
        write(node, "facts", facts)
    } else {
        node
    };
    Ok(object([("node", node), ("look", look)]))
}
pub(super) fn read(name: &str, rules: Js, node: Js, ctx: Js) -> Outcome {
    match name {
        "usualIcons" => {
            let look = rules.field("usual");
            Ok(if truth(look) {
                object([("look", look), ("facts", array())])
            } else {
                look
            })
        }
        "iconsInside" => inside(rules, node, ctx.field("around"), ctx.field("context")),
        _ => apply(rules, node, ctx.field("around"), ctx.field("nameOf")),
    }
}
