//! Flutter route facts and bar assembly. Preserve explicit argument order,
// title identity and callback receiver across nested Rust control requests.
use super::*;
fn named(rules: Js, kind: Js, name_of: Js) -> Outcome {
    Ok(lookup(rules, callback(name_of, &[kind, rules])?))
}
fn top(pages: Js, rules: Js, name_of: Js) -> Outcome {
    let count = length(pages);
    let mut previous = builtins::nil();
    if count > 1 {
        let below = at(pages, count - 2);
        if named(rules.field("routes"), below.field("type"), name_of)?.yes("isTitled") {
            let title = below.field("arguments").field("title");
            if truth(title) {
                previous = title
            }
        }
    }
    let page = at(pages, count - 1);
    let known = object([("canPop", boolean(count > 1)), ("previousTitle", previous)]);
    Ok(spread(
        page,
        object([("arguments", spread(known, page.field("arguments")))]),
    ))
}
pub(in super::super) fn route(rules: Js, node: Js, name_of: Js) -> Outcome {
    if !truth(rules) {
        return Ok(node);
    }
    let kind = node.field("type");
    let args = node.field("arguments");
    let key = named(rules.field("stacks"), kind, name_of)?;
    let pages = lookup(args, key);
    if is_array(pages) && length(pages) > 0 && items(pages).all(valid_node) {
        let children = list(&[top(pages, rules, name_of)?]);
        extend(children, or(node.field("children"), array()));
        return Ok(spread(
            node,
            object([("arguments", omit(args, &[key])), ("children", children)]),
        ));
    }
    let route = named(rules.field("routes"), kind, name_of)?;
    let env = copy(node.field("environment"));
    if truth(route) {
        let facts =
            object(["canPop", "isFirst", "fullscreenDialog"].map(|key| (key, args.field(key))));
        put(facts, "route", route);
        let flags = plan("route", facts)?;
        let data = object(
            [
                "isPage",
                "isTitled",
                "canPop",
                "title",
                "previousTitle",
                "isDialog",
            ]
            .map(|key| {
                (
                    key,
                    if matches!(key, "title" | "previousTitle") {
                        args.field(key)
                    } else {
                        flags.field(key)
                    },
                )
            }),
        );
        put(env, "route", data);
        if route.yes("isSheet") {
            put(env, "isInSheet", boolean(true))
        }
        let rest = omit(
            args,
            &[
                "canPop",
                "isFirst",
                "title",
                "previousTitle",
                "fullscreenDialog",
            ]
            .map(text),
        );
        return Ok(spread(
            node,
            object([("arguments", rest), ("environment", env)]),
        ));
    }
    let mut resting = false;
    for name in items(rules.field("resting")) {
        let names = fresh();
        set(names, name, boolean(true));
        if equal(callback(name_of, &[kind, names])?, name) {
            resting = true;
            break;
        }
    }
    if resting {
        put(env, "isResting", boolean(true))
    } else {
        let drawers = named(rules.field("scaffolds"), kind, name_of)?;
        if !truth(drawers) {
            return Ok(node);
        }
        let has = fresh();
        for key in drawers.fields() {
            set(has, key, boolean(!absent(lookup(args, get(drawers, key)))))
        }
        put(env, "drawers", has)
    }
    Ok(spread(node, object([("environment", env)])))
}
fn keep(values: Js, v: Js) -> Js {
    if absent(v) || equal(v, boolean(true)) || equal(v, boolean(false)) {
        return v;
    }
    let index = numeric(f64::from(length(values)));
    append(values, v);
    object([("ref", index)])
}
fn read(values: Js, v: Js, bar: Js, node: Js) -> Outcome {
    if v.yes("cancel") {
        let cancel = bar.field("cancel");
        let child = said(node.field("speaker"), cancel.field("word"))?;
        return Ok(object([
            ("type", cancel.field("type")),
            ("gives", object([("variant", cancel.field("variant"))])),
            ("arguments", object([("child", child)])),
        ]));
    }
    Ok(if v.field("ref") == NONE {
        v
    } else {
        get(values, v.field("ref"))
    })
}
pub(in super::super) fn bar(rules: Js, node: Js, name_of: Js) -> Outcome {
    let kind = node.field("type");
    let bar = named(rules.field("bars"), kind, name_of)?;
    if !truth(bar) {
        return Ok(node);
    }
    let env = node.field("environment");
    let args = or(node.field("arguments"), fresh());
    let drawers = env.field("drawers");
    let route = env.field("route");
    let refs = array();
    let route = if truth(route) {
        let can = route.field("canPop");
        object([
            (
                "canPop",
                if can == NONE {
                    NONE
                } else {
                    boolean(truth(can))
                },
            ),
            ("isDialog", boolean(route.yes("isDialog"))),
            ("isPage", boolean(route.yes("isPage"))),
            ("isTitled", boolean(route.yes("isTitled"))),
            ("title", keep(refs, route.field("title"))),
            ("previousTitle", keep(refs, route.field("previousTitle"))),
        ])
    } else {
        route
    };
    let input = fresh();
    for key in args.fields() {
        set(input, key, or(keep(refs, get(args, key)), builtins::nil()))
    }
    let reply = plan(
        "bar",
        object([
            ("type", kind),
            ("bar", bar),
            ("orientation", js_string(env.field("orientation"))),
            ("resting", boolean(env.yes("isResting"))),
            ("sheet", boolean(env.yes("isInSheet"))),
            ("drawer", boolean(drawers.yes("drawer"))),
            ("endDrawer", boolean(drawers.yes("endDrawer"))),
            ("actions", boolean(args.field("actions").yes("length"))),
            (
                "askedTitle",
                boolean(truth(get(args, get(bar.field("title"), numeric(1.))))),
            ),
            ("route", route),
            ("args", input),
        ]),
    )?;
    let numbers = spread(node.field("gives").field("numbers"), reply.field("numbers"));
    let unknown = if node.yes("unknown") {
        node.field("unknown")
    } else {
        reply.field("unknown")
    };
    let given = fresh();
    let proposed = reply.field("arguments");
    for key in proposed.fields() {
        let v = get(proposed, key);
        if !null(v) || get(args, key) != NONE {
            set(given, key, read(refs, v, bar, node)?)
        }
    }
    let out = copy(node);
    if reply.yes("type") {
        put(out, "type", reply.field("type"))
    }
    if truth(unknown) {
        put(out, "unknown", unknown)
    }
    if numbers.fields().next().is_some() {
        put(
            out,
            "gives",
            spread(node.field("gives"), object([("numbers", numbers)])),
        )
    }
    put(out, "arguments", given);
    Ok(out)
}
