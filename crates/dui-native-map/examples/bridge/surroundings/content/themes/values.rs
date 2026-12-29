//! Refer to live values by position across a single planner call. Explicit
//! undefined entries must still occupy a key in the returned arguments.
use super::*;
fn reference(refs: Js, value: Js) -> Js {
    let id = numeric(f64::from(length(refs)));
    append(refs, value);
    object([
        ("id", id),
        ("absent", boolean(absent(value))),
        ("word", if is_string(value) { value } else { NONE }),
    ])
}
fn hold(refs: Js, args: Js) -> Js {
    let out = fresh();
    if !absent(args) {
        for key in entries(keys(args)) {
            define(out, key, reference(refs, get(args, key)))
        }
    }
    out
}
fn restore(refs: Js, plan: Js) -> Js {
    let out = fresh();
    for key in entries(keys(plan)) {
        let row = get(plan, key);
        let index = row.field("id");
        define(
            out,
            key,
            if index == NONE {
                row.field("usual")
            } else {
                get(refs, index)
            },
        )
    }
    out
}
pub(super) fn data(value: Js, outer: Js, root: Js, defaults: Js) -> Outcome {
    let refs = array();
    let plan = pair(
        port("resolve"),
        text("part"),
        object([
            ("as", root.field("as")),
            ("node", reference(refs, value)),
            ("said", hold(refs, value.field("arguments"))),
            ("outer", hold(refs, outer)),
            ("merge", boolean(copies(value))),
            ("defaults", defaults),
        ]),
    )?;
    Ok(restore(refs, plan))
}
fn facts(rule: Js, theme: Js) -> Js {
    let inside = rule.field("inside");
    if !truth(inside) || !truth(theme) {
        return theme;
    }
    let item = get(theme, inside);
    if node(item) {
        fallback(item.field("arguments"), fresh)
    } else {
        fresh()
    }
}
fn part_at(scope: Js, name: Js) -> Js {
    fallback(get(scope.field("parts"), name), || {
        given(scope.field("theme"), name).field("arguments")
    })
}
pub(super) fn part(rules: Js, key: Js, args: Js, scope: Js, merge: bool) -> Outcome {
    let rule = get(rules.field("parts"), key);
    let inside = rule.field("inside");
    let gives = rule.field("gives");
    let names = if truth(inside) {
        list(&[inside])
    } else {
        gives
    };
    let data = given(args, text("data"));
    let (said, removed) = if node(data) {
        (data.field("arguments"), list(&[text("data")]))
    } else {
        let said = fresh();
        for k in entries(names) {
            if own(args, k) {
                define(said, k, get(args, k))
            }
        }
        (said, names)
    };
    let theme = if merge {
        let refs = array();
        let plan = pair(
            port("resolve"),
            text("part"),
            object([
                ("merge", boolean(true)),
                ("said", hold(refs, said)),
                ("outer", hold(refs, part_at(scope, key))),
            ]),
        )?;
        restore(refs, plan)
    } else {
        said
    };
    let parts = spread(scope.field("parts"), keyed(key, theme));
    let unknown = unread(text("data"), facts(rule, theme), array(), gives, fresh())?;
    Ok(object([
        ("args", without(args, removed)),
        ("scope", write(scope, "parts", parts)),
        ("unknown", unknown),
    ]))
}
pub(super) fn apply(rules: Js, rule: Js, args: Js, scope: Js) -> Outcome {
    let refs = array();
    let part = rule.field("part");
    let names = if part == NONE {
        array()
    } else {
        flat_one(list(&[part]))
    };
    let parts = mapped(names, |_, name| {
        let p = get(rules.field("parts"), name);
        let near = hold(refs, facts(p, part_at(scope, name)));
        let far = hold(
            refs,
            facts(p, given(scope.field("theme"), name).field("arguments")),
        );
        Ok(object([
            ("gives", p.field("gives")),
            ("near", near),
            ("far", far),
        ]))
    })?;
    let key = rule.field("holds");
    let holder = if truth(key) { given(args, key) } else { NONE };
    let plan = pair(
        port("resolve"),
        text("take"),
        object([
            ("rule", rule),
            ("args", hold(refs, args)),
            ("parts", parts),
            ("theme", hold(refs, scope.field("theme"))),
            ("beside", hold(refs, scope.field("beside").field("theme"))),
            (
                "holder",
                if node(holder) {
                    hold(refs, holder.field("arguments"))
                } else {
                    NONE
                },
            ),
        ]),
    )?;
    if !truth(plan) {
        return Ok(args);
    }
    let out = restore(refs, plan);
    Ok(if node(holder) {
        spread(args, keyed(key, write(holder, "arguments", out)))
    } else {
        out
    })
}
