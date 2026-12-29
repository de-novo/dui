//! Only inspect the control when wrapping or marking a chosen item.
use super::*;
pub(super) fn mark(items: Js, select: Js, kind: Js) -> Outcome {
    if !truth(select) {
        return Ok(items);
    }
    let rule = select.field("rule");
    let on = if rule.field("on") == NONE {
        text("selected")
    } else {
        rule.field("on")
    };
    mapped(items, |i, item| {
        let control = |item: Js| truth(item.field("control"));
        let part = rule.yes("item") && !control(item);
        let same = part && equal(single(kind, item)?, rule.field("item"));
        let chosen = truth(pair(select.field("is"), item, numeric(f64::from(i)))?);
        let controlled = !part && chosen && control(item);
        let node =
            !part && chosen && !controlled && is_object(item) && is_string(item.field("type"));
        let observed = object([
            ("part", boolean(part)),
            ("same", boolean(same)),
            ("control", boolean(controlled)),
            ("node", boolean(node)),
            ("chosen", boolean(chosen)),
        ]);
        let mark = actions::plan(text("mark"), observed)?;
        let state = |name: &str, key: &str| -> Outcome {
            let original = item.field(name);
            let given = fallback(original.field(key), array);
            let states = prepared::joined(given, list(&[on]))?;
            Ok(write(item, name, write(original, key, states)))
        };
        match string_value(mark).as_str() {
            "wrap" => {
                let state = if chosen { list(&[on]) } else { array() };
                rich::apply("partOf", item, rule.field("item"), state)
            }
            "give" => state("gives", "states"),
            "control" => state("control", "state"),
            "argument" => {
                let args = spread(item.field("arguments"), rule.field("more"));
                define(
                    args,
                    rule.field("select"),
                    fallback(rule.field("to"), || boolean(true)),
                );
                Ok(write(item, "arguments", args))
            }
            _ => Ok(item),
        }
    })
}
