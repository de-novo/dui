//! Bind only recognized language arguments. Keep unsupported delegates
//! visible in the application input.
use super::*;
/// The arguments without one that is bound.
fn without(args: Js, taken: Js) -> Js {
    if absent(member(args, taken)) {
        return args;
    }
    let out = fresh();
    for key in args.fields() {
        if !equal(key, js_string(taken)) {
            define(out, key, get(args, key))
        }
    }
    out
}
pub(super) fn apply(node: Js, outer: Js, rules: Js) -> Outcome {
    let holder = member(rules.field("holders"), node.field("type"));
    if !truth(holder) {
        return Ok(node);
    }
    let original = node.field("arguments");
    let mut args = copy(original);
    let here = fresh();
    let supported = holder.field("supported");
    let list = if truth(supported) {
        flat_one(list(&[fallback(member(args, supported), || {
            holder.field("usual")
        })]))
    } else {
        supported
    };
    let locale = holder.field("locale");
    let selection = prepared(
        Text::Language,
        object([("wanted", member(args, locale)), ("supported", list)]),
    )?;
    if selection.field("locale") != NONE {
        args = without(args, locale);
        set(here, text("locale"), selection.field("locale"))
    }
    if truth(list) && selection.yes("valid") {
        args = without(args, supported);
    }
    let delegates = holder.field("delegates");
    let given = flat_one(super::list(&[fallback(member(args, delegates), array)]));
    let own_words = fresh();
    let mut any = false;
    let mut global = false;
    let mut valid = true;
    for delegate in entries(given) {
        if is_string(delegate) {
            global |= string_value(delegate).contains("Global");
            continue;
        }
        let kind = delegate.field("type");
        if !is_object(delegate)
            || !is_string(kind)
            || !string_value(kind).ends_with("Localizations")
        {
            valid = false;
            continue;
        }
        let name = string_value(kind).to_lowercase();
        let lib = entries(fallback(rules.field("libraries"), array))
            .find(|&v| name.contains(&string_value(v)));
        let Some(lib) = lib.filter(|&v| truth(v)) else {
            valid = false;
            continue;
        };
        any = true;
        let args = fallback(delegate.field("arguments"), fresh);
        for key in args.fields() {
            define(own_words, field_name(lib, ".", key), get(args, key))
        }
    }
    if any {
        set(here, text("words"), spread(outer.field("words"), own_words))
    }
    if global {
        set(here, text("isGlobal"), boolean(true))
    }
    if length(given) > 0 && valid {
        args = without(args, delegates);
    }
    if length(keys(here)) == 0 && length(keys(args)) == length(keys(fallback(original, fresh))) {
        return Ok(node);
    }
    Ok(spread(
        node,
        object([
            ("arguments", args),
            ("environment", spread(node.field("environment"), here)),
        ]),
    ))
}
pub(super) fn slots(slots: Js, control: Js, speaker: Js, rules: Js) -> Outcome {
    let rules = rules.field("slots");
    let usual = field_name(control.field("look"), "/", control.field("kind"));
    let variant = field_name(usual, ":", control.field("variant"));
    let out = copy(slots);
    let filled = array();
    for key in slots.fields() {
        if get(slots, key).yes("length") {
            append(filled, key)
        }
    }
    let plan = prepared(
        Text::WordSlots,
        object([
            ("usual", member(rules, usual)),
            ("variant", member(rules, variant)),
            ("filled", filled),
        ]),
    )?;
    for key in plan.fields() {
        let label = get(plan, key);
        let known = truth(triple(
            port("apply"),
            speaker.field("isKnown"),
            speaker,
            list(&[label]),
        )?);
        let word = triple(port("apply"), speaker.field("say"), speaker, list(&[label]))?;
        if known {
            set(out, key, list(&[word]))
        }
    }
    Ok(out)
}
pub(super) fn complete(state: Js, node: Js, library: Js) -> Outcome {
    let rules = state.field("rules").field("arguments");
    let mut active = Vec::new();
    let mut frames = Vec::new();
    let root = fresh();
    let result = text("result");
    frames.push((root, result, node, library, 0, NONE));
    while let Some((parent, key, item, lib, index, mut args)) = frames.pop() {
        let found = member(rules, item.field("type"));
        if !truth(found) {
            set(parent, key, item);
            continue;
        }
        if args == NONE {
            if active.iter().any(|&v| equal(v, item)) {
                let message = "Maximum call stack size exceeded";
                return Err(failure("RangeError", message));
            }
            active.push(item);
            args = copy(item.field("arguments"));
            set(parent, key, write(item, "arguments", args))
        }
        let names = keys(found);
        if index >= length(names) {
            active.pop();
            continue;
        }
        frames.push((parent, key, item, lib, index + 1, args));
        let name = at(names, index);
        let rule = get(found, name);
        let current = get(args, name);
        if rule.yes("inside") {
            if is_object(current) && is_string(current.field("type")) {
                frames.push((args, name, current, rule.field("inside"), 0, NONE))
            }
            continue;
        }
        let keys = list(&[rule.field("by")]);
        extend_array(keys, rule.field("unless"));
        extend_array(keys, rule.field("with"));
        let observed = fresh();
        for k in entries(keys) {
            define(observed, k, member(args, k))
        }
        let plan = prepared(
            Text::Word,
            object([
                ("rule", rule),
                ("args", observed),
                ("current", current),
                ("library", lib),
            ]),
        )?;
        if truth(plan) {
            let word = say(state, plan.field("label"), args)?;
            set(
                args,
                name,
                if plan.yes("upper") {
                    method(word, "toUpperCase", &[])?
                } else {
                    word
                },
            )
        }
    }
    Ok(get(root, result))
}
