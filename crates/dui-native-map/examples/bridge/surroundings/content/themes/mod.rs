//! Apply inherited themes without serializing the application's callbacks,
//! widget leaves, or explicitly omitted values.
use super::*;
mod scope;
mod values;
fn member(v: Js, k: Js) -> Js {
    if truth(v) && own(v, k) {
        get(v, k)
    } else {
        NONE
    }
}
fn given(v: Js, k: Js) -> Js {
    fallback(member(v, k), || NONE)
}
fn node(v: Js) -> bool {
    is_object(v) && is_string(v.field("type"))
}
fn copies(v: Js) -> bool {
    string_value(v.field("type")).ends_with(".copyWith")
}
fn without(v: Js, names: Js) -> Js {
    let out = fresh();
    for k in entries(keys(v)) {
        if !includes(names, k) {
            define(out, k, get(v, k))
        }
    }
    out
}
fn unchanged(args: Js, scope: Js) -> Js {
    object([("args", args), ("scope", scope)])
}
fn unread(name: Js, theme: Js, read: Js, known: Js, extra: Js) -> Outcome {
    let facts = fresh();
    let usual = extra.field("usual");
    if absent(theme) {
        let message = "Cannot convert undefined or null to object";
        return Err(builtins::failure("TypeError", message));
    }
    for k in entries(keys(theme)) {
        let flag = if truth(usual) {
            boolean(equal(member(usual, k), get(theme, k)))
        } else {
            usual
        };
        define(facts, k, object([("usual", flag)]))
    }
    actions::resolved(
        text("unread"),
        object([
            ("name", name),
            ("theme", facts),
            ("read", read),
            ("known", known),
            ("as", extra.field("as")),
            ("argument", extra.field("argument")),
            ("unread", extra.field("unread")),
            ("taken", extra.field("taken")),
        ]),
    )
}
fn name_of(context: Js, kind: Js, rules: Js) -> Outcome {
    let name = context.field("nameOf");
    if absent(name) {
        Ok(kind)
    } else {
        Ok(fallback(pair(name, kind, rules)?, || kind))
    }
}
fn entered(rules: Js, context: Js, kind: Js, args: Js, outer: Js) -> Outcome {
    let roots = rules.field("roots");
    let root = member(roots, name_of(context, kind, roots)?);
    if truth(root) {
        return scope::enter(rules, root, args, outer);
    }
    let by = rules.field("byPart");
    let name = name_of(context, kind, by)?;
    let label = string_value(name);
    let plain = label.strip_suffix(".merge");
    let key = member(by, plain.map_or(name, text));
    if truth(key) {
        values::part(rules, key, args, outer, plain.is_some())
    } else {
        Ok(unchanged(args, outer))
    }
}
fn paired(looks: Js) -> Outcome {
    let scheme = at(looks, 0).field("scheme");
    let uniform = entries(looks).all(|one| equal(one.field("scheme"), scheme));
    Ok(object([
        ("colors", actions::call("themes.pairs", &[looks])?),
        ("scheme", if uniform { scheme } else { NONE }),
    ]))
}
fn decorate(out: Js, scope: Js, look: Js) -> Outcome {
    let looks = fallback(scope.field("looks"), array);
    let beside = scope.field("beside");
    if length(looks) == 0 && !truth(beside) {
        return Ok(out);
    }
    let icons = given(scope.field("theme"), text("iconTheme"));
    let theme = paired(looks)?;
    if truth(icons) {
        set(theme, text("icons"), icons)
    }
    if truth(beside) {
        set(
            theme,
            text("beside"),
            spread(object([("look", look)]), paired(beside.field("looks"))?),
        )
    }
    set(out, text("theme"), theme);
    Ok(out)
}
fn visit(rules: Js, context: Js, original: Js, outer: Js, path: &mut Vec<Js>) -> Outcome {
    if path.iter().any(|&v| equal(original, v)) {
        return Err(builtins::cycle());
    }
    path.push(original);
    let source = actions::call(
        "flutter.adapted",
        &[rules.field("adaptive"), original, outer.field("theme")],
    )?;
    let kind = fallback(source.field("type"), || text(""));
    let compose = context.field("compose");
    let composed = if absent(compose) {
        NONE
    } else {
        single(compose, source)?
    };
    let args = fallback(composed, || fallback(source.field("arguments"), fresh));
    let entered = entered(rules, context, kind, args, outer)?;
    let scope = entered.field("scope");
    let args = entered.field("args");
    let types = rules.field("types");
    let rule = member(types, name_of(context, kind, types)?);
    let all = if truth(rule) {
        values::apply(rules, rule, args, scope)?
    } else {
        args
    };
    let out = decorate(copy(source), scope, context.field("colors").field("look"))?;
    if source.yes("arguments") || length(keys(all)) > 0 {
        let output = fresh();
        for key in entries(keys(all)) {
            define(
                output,
                key,
                inside(rules, context, get(all, key), scope, path)?,
            )
        }
        set(out, text("arguments"), output)
    }
    for k in ["children", "content"] {
        if source.yes(k) {
            set(
                out,
                text(k),
                inside(rules, context, source.field(k), scope, path)?,
            )
        }
    }
    let unknown = entered.field("unknown");
    if truth(unknown) && length(unknown) > 0 {
        let errors = array();
        extend_array(errors, fallback(source.field("unread"), array));
        extend_array(errors, unknown);
        set(out, text("unread"), errors)
    }
    path.pop();
    Ok(out)
}
fn inside(rules: Js, context: Js, v: Js, scope: Js, path: &mut Vec<Js>) -> Outcome {
    if is_array(v) {
        if path.iter().any(|&old| equal(old, v)) {
            return Err(builtins::cycle());
        }
        path.push(v);
        let out = mapped(v, |_, item| inside(rules, context, item, scope, path));
        path.pop();
        out
    } else if node(v) || v.yes("control") {
        visit(rules, context, v, scope, path)
    } else {
        Ok(v)
    }
}
/// The widget tree with the values that its themes give it.
pub(super) fn themed(root: Js, rules: Js, context: Js) -> Outcome {
    let rules = copy(rules);
    for k in ["roots", "parts", "types"] {
        if rules.field(k) == NONE {
            set(rules, text(k), fresh())
        }
    }
    if !own(rules, text("colors")) {
        set(rules, text("colors"), context.field("colors"))
    }
    let defaults = fallback(rules.field("defaults"), fresh);
    let parts = rules.field("parts");
    let known = keys(parts);
    extend_array(known, fallback(rules.field("everywhere"), array));
    extend_array(known, keys(defaults));
    for k in entries(keys(defaults)) {
        append(known, get(defaults, k).field("by"))
    }
    let taken = array();
    let types = rules.field("types");
    for k in entries(keys(types)) {
        let beside = fallback(get(types, k).field("beside"), fresh);
        for name in entries(keys(beside)) {
            append(taken, get(beside, name))
        }
    }
    let by = fresh();
    for key in entries(keys(parts)) {
        define(by, get(parts, key).field("by"), key)
    }
    set(rules, text("byPart"), by);
    set(rules, text("known"), known);
    set(rules, text("taken"), taken);
    visit(
        rules,
        context,
        root,
        object([("theme", NONE), ("parts", fresh())]),
        &mut Vec::new(),
    )
}
