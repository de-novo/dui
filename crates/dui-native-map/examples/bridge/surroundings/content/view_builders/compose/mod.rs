//! Compose entries are built on live Material objects. Preserve callback
//! results and the identities of frames, slot values and variant edits.
use super::*;
mod chips;
mod layers;

pub(super) fn bindings() -> Outcome {
    let out = fresh();
    bindings::expose(
        out,
        &[
            ("clone", "clone"),
            ("extend", "extend"),
            ("part", "compose-part"),
            ("answer", "compose-answer"),
            ("frame", "compose-frame"),
            ("styled", "compose-styled"),
            ("typeOf", "compose-type"),
            ("size", "compose-size"),
            ("described", "compose-described"),
            ("middle", "compose-middle"),
            ("withVariants", "compose-variants"),
            ("layer", "compose-layer"),
            ("followContent", "compose-follow"),
            ("stateLayers", "compose-layers"),
            ("pressedOpacity", "compose-pressed"),
            ("opacityOf", "compose-opacity"),
            ("layersOf", "compose-layers-of"),
            ("chip", "compose-chip"),
        ],
    )?;
    Ok(out)
}
fn measured(f: Js, id: Js, scheme: &str) -> Outcome {
    let case = get(f.field("cases"), id);
    let scene = if absent(case) {
        NONE
    } else {
        strict_get(case.field("scenes"), text(scheme))
    };
    let style = scene.field("measured").field("style");
    if !truth(style) {
        return fail(&format!(
            "no measured style of {} in {scheme}",
            string_value(id)
        ));
    }
    Ok(style)
}
fn answer(f: Js, id: Js, pick: impl Fn(Js) -> Outcome) -> Outcome {
    let light = pick(measured(f, id, "light")?)?;
    let dark = pick(measured(f, id, "dark")?)?;
    Ok(object([("light", light), ("dark", dark)]))
}
fn find(root: Js, name: Js) -> Js {
    if equal(strict_get(root, text("name")), name) {
        return root;
    }
    let mut found = NONE;
    let children = root.field("parts");
    if !absent(children) {
        // The original map visits later siblings even after a match.
        for child in entries(children) {
            let item = find(child, name);
            if !truth(found) {
                found = item
            }
        }
    }
    found
}
fn named(root: Js, name: Js) -> Outcome {
    let found = find(root, name);
    if !truth(found) {
        return fail(&format!("no part {}", string_value(name)));
    }
    Ok(found)
}
fn variants(base: Js, names: Js, reset: Js, parts: Js) -> Outcome {
    let entry = clone_value(base)?;
    put(entry, "source", text("measured"));
    let root = entry.field("root");
    let original = root.field("parts");
    if absent(original) {
        strict_get(original, text("map"));
    }
    let others = mapped(original, |_, item| {
        let only = list(&[add(text("!variant:"), names)]);
        let given = item.field("only");
        if !absent(given) {
            extend_array(only, given)
        }
        Ok(spread(item, object([("only", only)])))
    })?;
    extend_array(others, parts);
    put(root, "parts", others);
    let mut rules = root.field("when");
    if absent(rules) {
        rules = array();
        put(root, "when", rules)
    }
    append(rules, rule(list(&[add(text("variant:"), names)]), reset));
    Ok(entry)
}
fn styled(base: Js, input: Js) -> Outcome {
    let styles = base.field("text");
    for weight in [true, false] {
        for key in entries(keys(styles)) {
            let style = get(styles, key).field("style");
            let matches = |name: &str| equal(style.field(name), input.field(name));
            if matches("fontSize") && matches("lineHeight") && (!weight || matches("fontWeight")) {
                let changes = fresh();
                for name in ["fontWeight", "letterSpacing"] {
                    if !matches(name) {
                        put(changes, name, input.field(name))
                    }
                }
                return Ok(object([("type", key), ("style", changes)]));
            }
        }
    }
    fail(&format!(
        "no text style has {}/{}",
        string_value(input.field("fontSize")),
        string_value(input.field("lineHeight"))
    ))
}
fn middle(plus: Js) -> Js {
    let term = |value, unit| {
        object([
            ("kind", text("dimension")),
            ("value", value),
            ("unit", text(unit)),
        ])
    };
    let terms = list(&[term(numeric(50.), "percent"), term(plus, "dp")]);
    let sum = object([("kind", text("sum")), ("terms", terms)]);
    object([("kind", text("lengthExpression")), ("expression", sum)])
}
pub(super) fn apply(op: &str, a: Js, b: Js, c: Js, d: Js) -> Outcome {
    match op {
        "compose-part" => named(a, b),
        "compose-answer" | "compose-size" => {
            let pair = answer(a, b, |style| single(c, style))?;
            Ok(if op == "compose-size" {
                pair.field("light")
            } else {
                pair
            })
        }
        "compose-frame" => {
            let frame = get(get(a.field("cases"), b).field("parts").field("frames"), c);
            if truth(frame) {
                Ok(frame)
            } else {
                fail(&format!(
                    "no measured frame {} of {}",
                    string_value(c),
                    string_value(b)
                ))
            }
        }
        "compose-type" => {
            let parts = strict_get(get(b.field("cases"), c), text("parts"));
            let label = strict_get(strict_get(parts, text("labels")), numeric(0.));
            let style = styled(a, strict_get(label, text("text")))?;
            Ok(spread(object([("frame", label.field("frame"))]), style))
        }
        "compose-styled" => styled(a, b),
        "compose-described" => {
            let items = get(a.field("cases"), b).field("parts").field("described");
            if !absent(items) {
                for (i, item) in entries(items).enumerate() {
                    if truth(triple(c, item, numeric(i as f64), items)?) {
                        if truth(item) {
                            return Ok(item);
                        }
                        break;
                    }
                }
            }
            fail(&format!("{} describes no such part", string_value(b)))
        }
        "compose-middle" => Ok(middle(a)),
        "compose-variants" => variants(a, b, c, d),
        "compose-chip" => chips::build(a, b, c),
        _ => layers::apply(op, a, b, c, d),
    }
}
