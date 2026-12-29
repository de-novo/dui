//! Flutter route facts and bar assembly. Preserve explicit argument order,
// title identity and callback receiver across nested Rust control requests.
use super::*;
fn named(rules: Js, kind: Js) -> Js {
    lookup(rules, apply_pair(Js(4), kind, rules))
}
fn plan(kind: &str, data: Js) -> Js {
    apply_pair(Js(3).field("plan"), text(kind), data)
}
fn top(pages: Js, rules: Js) -> Js {
    let count = length(pages);
    let mut previous = Js(5);
    if count > 1 {
        let below = at(pages, count - 2);
        if named(rules.field("routes"), below.field("type")).yes("isTitled") {
            let title = below.field("arguments").field("title");
            if truth(title) {
                previous = title
            }
        }
    }
    let page = at(pages, count - 1);
    let known = object([("canPop", boolean(count > 1)), ("previousTitle", previous)]);
    spread(
        page,
        object([("arguments", spread(known, page.field("arguments")))]),
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn device_route() -> u32 {
    let (rules, node) = (Js(1), Js(2));
    if !truth(rules) {
        return node.0;
    }
    let kind = node.field("type");
    let args = node.field("arguments");
    let key = named(rules.field("stacks"), kind);
    let pages = lookup(args, key);
    if is_array(pages) && length(pages) > 0 && items(pages).all(valid_node) {
        let children = list(&[top(pages, rules)]);
        collection::extend(children, or(node.field("children"), array()));
        return spread(
            node,
            object([("arguments", omit(args, &[key])), ("children", children)]),
        )
        .0;
    }
    let route = named(rules.field("routes"), kind);
    let env = copy(node.field("environment"));
    if truth(route) {
        let facts =
            object(["canPop", "isFirst", "fullscreenDialog"].map(|key| (key, args.field(key))));
        put(facts, "route", route);
        let flags = plan("route", facts);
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
        return spread(node, object([("arguments", rest), ("environment", env)])).0;
    }
    if items(rules.field("resting")).any(|name| {
        let names = fresh();
        set(names, name, boolean(true));
        equal(apply_pair(Js(4), kind, names), name)
    }) {
        put(env, "isResting", boolean(true))
    } else {
        let drawers = named(rules.field("scaffolds"), kind);
        if !truth(drawers) {
            return node.0;
        }
        let has = fresh();
        for key in drawers.fields() {
            set(has, key, boolean(!absent(lookup(args, get(drawers, key)))))
        }
        put(env, "drawers", has)
    }
    spread(node, object([("environment", env)])).0
}
fn keep(values: Js, v: Js) -> Js {
    if absent(v) || equal(v, boolean(true)) || equal(v, boolean(false)) {
        return v;
    }
    let index = numeric(f64::from(length(values)));
    append(values, v);
    object([("ref", index)])
}
fn read(values: Js, v: Js, bar: Js, node: Js) -> Js {
    if v.yes("cancel") {
        let cancel = bar.field("cancel");
        let child = apply_pair(
            Js(3).field("say"),
            node.field("speaker"),
            cancel.field("word"),
        );
        return object([
            ("type", cancel.field("type")),
            ("gives", object([("variant", cancel.field("variant"))])),
            ("arguments", object([("child", child)])),
        ]);
    }
    if v.field("ref") == NONE {
        v
    } else {
        get(values, v.field("ref"))
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn device_bar() -> u32 {
    let (rules, node) = (Js(1), Js(2));
    let kind = node.field("type");
    let bar = named(rules.field("bars"), kind);
    if !truth(bar) {
        return node.0;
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
        set(input, key, or(keep(refs, get(args, key)), Js(5)))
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
    );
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
            set(given, key, read(refs, v, bar, node))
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
    out.0
}
