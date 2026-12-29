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
        let control_of = || single(port("control"), item);
        let part = rule.yes("item") && !truth(control_of()?);
        let same = part && equal(single(kind, item)?, rule.field("item"));
        let chosen = truth(pair(select.field("is"), item, numeric(f64::from(i)))?);
        let control = !part && chosen && truth(control_of()?);
        let node = !part && chosen && !control && is_object(item) && is_string(item.field("type"));
        let observed = object([
            ("part", boolean(part)),
            ("same", boolean(same)),
            ("control", boolean(control)),
            ("node", boolean(node)),
            ("chosen", boolean(chosen)),
        ]);
        let mark = pair(port("plan"), text("mark"), observed)?;
        let state = |name: &str, key: &str| -> Outcome {
            let original = item.field(name);
            let states = pair(
                port("concat"),
                fallback(original.field(key), array),
                list(&[on]),
            )?;
            Ok(write(item, name, write(original, key, states)))
        };
        match string_value(mark).as_str() {
            "wrap" => triple(
                port("partOf"),
                item,
                rule.field("item"),
                if chosen { list(&[on]) } else { array() },
            ),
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
