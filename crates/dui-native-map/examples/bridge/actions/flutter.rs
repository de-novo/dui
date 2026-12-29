//! Flutter rules on live facts. Source indices keep a rule's changes attached
//! to the same facts, including two identical declarations.
use super::*;

fn ask(action: Js, value: Js) -> Outcome {
    wire(object([("flutter", action), ("value", value)]))
}
/// The live rules by name. A rule finds its own name in its scope.
fn rules() -> Outcome {
    let out = fresh();
    for name in dui_native_map::flutter::names().0 {
        define(
            out,
            text(name),
            builtins::bound("flutter.surroundings", &[]),
        )
    }
    Ok(out)
}
fn position(items: Js, item: Js) -> Js {
    let found = entries(items).position(|v| equal(v, item));
    numeric(found.map_or(-1., |i| i as f64))
}
fn surroundings(scope: Js) -> Outcome {
    let facts = scope.field("facts");
    let ids = mapped(scope.field("read"), |_, fact| Ok(position(facts, fact)))?;
    let change = ask(
        text("surroundings"),
        object([
            ("rule", scope.field("rule")),
            ("ids", ids),
            ("facts", facts),
            ("around", scope.field("environment")),
        ]),
    )?;
    // Keep replacements at their original positions, including interleaved
    // declarations. Unchanged entries retain their host object identity.
    let instead = change.field("instead");
    if truth(instead) {
        let rows = mapped(ids, |_, id| {
            let fact = get(facts, id);
            let next = fallback(get(instead, id), || fact);
            Ok(list(&[fact, list(&[next])]))
        })?;
        set(
            change,
            text("instead"),
            builtins::construct(builtins::global("Map"), &[rows])?,
        )
    }
    Ok(change)
}
fn content(action: Js, found: Js, value: Js, context: Js) -> Outcome {
    let facts = context.field("facts");
    let patch = ask(
        action,
        object([
            ("value", value),
            ("given", context.field("given")),
            ("rule", context.field("rule")),
            ("facts", facts),
            ("platform", context.field("platform")),
        ]),
    )?;
    if !truth(patch) {
        return Ok(no());
    }
    if patch.yes("bands") {
        set(found, text("bands"), patch.field("bands"))
    }
    assign(found.field("numbers"), patch.field("numbers"));
    extend(found.field("children"), patch.field("children"));
    if patch.yes("content") {
        let content = slot(found, text("content"));
        extend(content, patch.field("content"));
        for label in entries(patch.field("labels")) {
            let speaker = context.field("speaker");
            let word = said(speaker, label.field("key"))?;
            append(
                content,
                if label.yes("uppercase") {
                    builtins::method(word, "toUpperCase", &[])?
                } else {
                    word
                },
            )
        }
    }
    for index in entries(patch.field("handed")) {
        append(found.field("handed"), get(facts, index))
    }
    Ok(NONE)
}
fn adapted(rules: Js, node: Js, theme: Js) -> Outcome {
    let types = rules.field("types");
    if !truth(types) || !own(types, node.field("type")) {
        return Ok(node);
    }
    let value = object([("rules", rules), ("node", node), ("theme", theme)]);
    Ok(fallback(ask(text("adapt"), value)?, || node))
}
/// The source fact, moved to the member of its value that the control reads.
/// SDK identity, source ranges and member problems survive the split.
fn selected(facts: Js, choice: Js) -> Outcome {
    let source = get(facts, choice.field("index"));
    let problem = choice.field("problem");
    // The holder itself was rejected before any stateful value was selected.
    // A control must report that diagnostic even when the state is inactive.
    if truth(problem) {
        let own = source.field("problem");
        return Ok(spread(
            source,
            object([
                ("value", NONE),
                ("state", NONE),
                ("problem", fallback(own, || problem)),
            ]),
        ));
    }
    let path = choice.field("path");
    let moved = |argument: Js, value: Js| {
        spread(
            source,
            object([
                ("path", path),
                ("value", value),
                ("unit", argument.field("unit")),
                ("problem", argument.field("problem")),
            ]),
        )
    };
    let replacement = choice.field("replacement");
    if truth(replacement) {
        return Ok(moved(replacement, replacement.field("value")));
    }
    let names = choice.field("keys");
    if length(names) == 0 && equal(source.field("path"), path) {
        return Ok(source);
    }
    let mut argument = source;
    for key in entries(names) {
        argument = required(required(argument, text("value"))?, key)?
    }
    let mut value = required(argument, text("value"))?;
    let without = choice.field("without");
    if truth(without) {
        let rest = fresh();
        for key in value.fields() {
            if !equal(key, without) {
                define(rest, key, get(value, key))
            }
        }
        value = rest
    }
    Ok(moved(argument, value))
}
fn styles(node: Js, kind: Js) -> Outcome {
    let facts = node.field("facts");
    if !node.is("platform", "flutter") || !node.yes("type") || !truth(kind) || !facts.yes("length")
    {
        return Ok(node);
    }
    let args = node.field("arguments");
    let given = array();
    if !absent(args) {
        for key in args.fields() {
            if !absent(get(args, key)) {
                append(given, key)
            }
        }
    }
    let decoration = args.field("decoration");
    let label = ["label", "labelText"]
        .iter()
        .any(|name| !absent(decoration.field("arguments").field(name)));
    let picks = ask(
        text("controlStyles"),
        object([
            ("type", node.field("type")),
            ("kind", kind),
            ("hasIcon", boolean(!absent(args.field("icon")))),
            ("given", given),
            ("sizeStyle", args.field("sizeStyle")),
            ("hasLabel", boolean(label)),
            ("decorationRemoved", boolean(null(decoration))),
            ("facts", facts),
        ]),
    )?;
    if !truth(picks) {
        return Ok(node);
    }
    let mut out = copy(node);
    let more = picks.field("arguments");
    if length(keys(more)) > 0 {
        out = write(out, "arguments", spread(args, more))
    }
    let facts = mapped(picks.field("facts"), |_, choice| selected(facts, choice))?;
    Ok(write(out, "facts", facts))
}
pub(super) fn apply(op: &str, [a, b, c, d, _]: [Js; 5]) -> Outcome {
    match op {
        "rules" => rules(),
        "surroundings" => surroundings(a),
        "content" => content(a, b, c, d),
        "adapted" => adapted(a, b, c),
        "icons" => ask(
            text("icons"),
            object([("rule", a), ("data", b), ("facts", c), ("location", d)]),
        ),
        "wheels" if !truth(c) => Ok(object([("control", a), ("slots", b)])),
        "wheels" => {
            let value = object([("control", a), ("slots", b), ("bands", c)]);
            Ok(fallback(ask(text("wheels"), value)?, || NONE))
        }
        "styles" => styles(a, b),
        _ => Err(unknown(op)),
    }
}
