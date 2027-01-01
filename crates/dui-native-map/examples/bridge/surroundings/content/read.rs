//! Carry the values of a widget through the ordered content writes of the catalog.
use super::*;

fn read(node: Js, pass: Js, mut plan: Js) -> Outcome {
    if equal(plan, NONE) {
        plan = actions::call("widgets.plan", &[node, pass])?
    }
    let platform = node.field("platform");
    let kind = node.field("kind");
    let rules = actions::call("catalog.rules", &[platform, node.field("type"), kind])?;
    let exact = fallback(rules.field("exact"), fresh);
    let given = fallback(node.field("arguments"), fresh);
    let facts = fallback(node.field("facts"), array);
    let found = object([
        ("children", array()),
        ("style", array()),
        ("unresolved", array()),
        ("rest", fresh()),
        ("slots", fresh()),
        ("states", array()),
        ("numbers", fresh()),
        ("calendar", fresh()),
        ("first", array()),
        ("uncalled", array()),
        ("missing", array()),
        ("replaced", builtins::new_set()?),
        ("handed", array()),
    ]);
    for entry in entries(plan.field("actions")) {
        let name = at(entry, 0);
        let rule = get(
            if truth(at(entry, 1)) {
                exact
            } else {
                rules.field("any")
            },
            name,
        );
        let mut value = get(given, name);
        if rule.yes("code") {
            value = readers::callbacks::returned(value);
            let count = get(given, rule.field("count"));
            if is_array(value) && finite(count) && as_number(count).fract() == 0. {
                value = slice(value, 0., as_number(count))
            }
        }
        if value == NONE {
            append(found.field("uncalled"), name)
        } else {
            let action = actions::action_of(rule).unwrap_or_default();
            let context = object([
                ("platform", platform),
                ("name", name),
                ("rule", rule),
                ("given", given),
                ("apple", node.field("apple")),
                ("speaker", node.field("speaker")),
                ("facts", facts),
                ("read", builtins::bound("content.readContent", &[])),
            ]);
            match actions::act(action, found, value, context) {
                Ok(answer) if !equal(answer, boolean(false)) => continue,
                Ok(_) => {}
                Err(failed) => {
                    append(found.field("missing"), builtins::reason_of(failed)?);
                    continue;
                }
            }
        }
        append(found.field("unresolved"), name)
    }
    let pick = found.field("pick");
    if pick != NONE {
        let selected = if null(pick) {
            array()
        } else {
            let next = add(pick, numeric(1.));
            builtins::cut(found.field("children"), pick, next)?
        };
        set(found, text("children"), selected)
    }
    let rest = fresh();
    for name in entries(plan.field("rest")) {
        define(rest, name, get(given, name))
    }
    set(found, text("rest"), rest);
    if exact.yes("$control") {
        set(found, text("control"), exact.field("$control"))
    }
    if !equal(pass, text("shared")) {
        let usual = fallback(exact.field("$style"), fresh);
        let rows = array();
        for key in usual.fields() {
            append(rows, list(&[key, get(usual, key)]))
        }
        builtins::put_first(found.field("style"), rows)?;
    }
    Ok(found)
}
/// Run an operation on the content of a control by its name.
pub(super) fn written(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "withContentColors" => colors::project(a, b, c),
        "asCall" => Ok(colors::as_call(a, b, c)),
        "withSelected" => selected::mark(a, b, c),
        "readContent" => read(a, fallback(b, || text("all")), c),
        "defaultContent" => Ok(fallback(
            actions::call("catalog.rules", &[a.field("platform"), a.field("type")])?
                .field("exact")
                .field("$content"),
            fresh,
        )),
        _ => prepared::run(text(op), a, b, c),
    }
}
