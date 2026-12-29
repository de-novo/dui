//! Ordinary themes, dark alternatives and the adjacent design's colors.
use super::*;
fn value_for(args: Js, key: Js, root: Js) -> Js {
    fallback(given(args, key), || {
        let usual = root.field("usual");
        if truth(usual) {
            object([("type", usual), ("arguments", fresh())])
        } else {
            NONE
        }
    })
}
fn color(rules: Js, method: &str, items: &[Js]) -> Outcome {
    let colors = rules.field("colors");
    builtins::apply(colors.field(method), colors, list(items))
}
fn beside(rules: Js, root: Js, args: Js, scope: Js) -> Outcome {
    let key = root.field("data");
    let v = value_for(args, key, root);
    if !node(v) {
        return Ok(unchanged(args, scope));
    }
    let outer = scope.field("beside");
    let theme = values::data(v, outer.field("theme"), NONE, NONE)?;
    let result = color(
        rules,
        "beside",
        &[
            theme,
            if copies(v) {
                outer.field("looks")
            } else {
                NONE
            },
        ],
    )?;
    let looks = result.field("looks");
    let unknown = unread(
        key,
        fallback(v.field("arguments"), fresh),
        result.field("read"),
        rules.field("taken"),
        fresh(),
    )?;
    let next = write(
        scope,
        "beside",
        object([("theme", theme), ("looks", looks)]),
    );
    if !scope.yes("isOwn") {
        set(
            next,
            text("looks"),
            color(rules, "outside", &[theme, looks])?,
        )
    }
    Ok(object([
        ("args", without(args, list(&[key]))),
        ("scope", next),
        ("unknown", unknown),
    ]))
}
pub(super) fn enter(rules: Js, root: Js, args: Js, scope: Js) -> Outcome {
    if root.yes("beside") {
        return beside(rules, root, args, scope);
    }
    let dark = root.field("dark");
    let mode = root.field("mode");
    let plan = actions::resolved(
        text("root"),
        object([
            ("root", root),
            ("mode", given(args, mode)),
            ("dark", boolean(node(given(args, dark)))),
        ]),
    )?;
    let name = plan.field("name");
    let v = value_for(args, name, root);
    if !node(v) {
        return Ok(unchanged(args, scope));
    }
    let read = |value: Js, around: Js| -> Result<(Js, Js), Js> {
        let theme = values::data(value, scope.field("theme"), root, rules.field("defaults"))?;
        let looks = array();
        if !absent(rules.field("colors")) {
            for (_, one) in populated(around) {
                let look = color(rules, "of", &[theme, value.field("type"), one])?;
                if truth(look) {
                    append(looks, look)
                }
            }
        }
        Ok((theme, looks))
    };
    let (theme, looks) = read(v, fallback(scope.field("looks"), || list(&[NONE])))?;
    let names = fallback(at(looks, 0).field("read"), array);
    let same = if plan.yes("other") {
        let (other, more) = read(get(args, dark), list(&[NONE]))?;
        let both = list(&[]);
        extend_array(both, names);
        extend_array(both, fallback(at(more, 0).field("read"), array));
        let same =
            crate::views::live::collection::deep_equal(without(theme, both), without(other, both));
        extend_array(looks, more);
        same
    } else {
        true
    };
    let mut brought = scope.field("beside");
    if absent(brought) && !absent(rules.field("colors")) {
        brought = color(rules, "inside", &[theme, looks])?
    }
    let rest = without(
        args,
        if same {
            list(&[root.field("data"), dark, mode])
        } else {
            list(&[name])
        },
    );
    let extra = object([
        ("as", root.field("as")),
        ("usual", fallback(rules.field("usual"), fresh)),
        ("taken", rules.field("taken")),
        ("argument", brought.field("argument")),
        ("unread", brought.field("unread")),
    ]);
    let unknown = unread(name, theme, names, rules.field("known"), extra)?;
    let next = spread(
        scope,
        object([
            ("theme", theme),
            ("looks", looks),
            ("isOwn", boolean(true)),
            ("beside", brought),
        ]),
    );
    Ok(object([
        ("args", rest),
        ("scope", next),
        ("unknown", unknown),
    ]))
}
