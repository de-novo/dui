//! Compose ranges and slices use UTF-16 indices, including split pairs.
use super::*;
fn styled(found: Js, value: Js, rule: Js, given: Js) -> Outcome {
    if !is_string(value) {
        return Ok(boolean(false));
    }
    let spans = fallback(get(given, rule.field("styled")), array);
    let children = found.field("children");
    if !is_array(spans) {
        return builtins::checked_method(spans, "map", &[], "value");
    }
    if length(spans) == 0 {
        append(children, value);
        return Ok(NONE);
    }
    let len = length(value);
    let mut bounds = vec![0, len];
    let mut ranges = Vec::new();
    for span in entries(spans) {
        let args = span.field("arguments");
        let facts = args.field("item").field("facts");
        let (start, end) = (args.field("start"), args.field("end"));
        if !is_array(facts)
            || ![start, end].into_iter().all(|v| {
                finite(v)
                    && as_number(v).fract() == 0.
                    && as_number(v) >= 0.
                    && as_number(v) <= f64::from(len)
            })
            || as_number(start) > as_number(end)
        {
            return Ok(boolean(false));
        }
        let (a, b) = (as_number(start) as u32, as_number(end) as u32);
        bounds.extend([a, b]);
        ranges.push((a, b, facts))
    }
    bounds.sort_unstable();
    bounds.dedup();
    for pair in bounds.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let facts = array();
        for &(start, end, items) in &ranges {
            if start <= a && end >= b {
                for (_, fact) in populated(items) {
                    append(facts, fact)
                }
            }
        }
        let part = slice(value, f64::from(a), f64::from(b));
        let child = if length(facts) == 0 {
            part
        } else {
            object([
                ("type", text("SpanStyle")),
                ("facts", facts),
                ("children", list(&[part])),
                (
                    "declares",
                    list(&[list(&[text("display"), text("inline")])]),
                ),
            ])
        };
        append(children, child)
    }
    Ok(NONE)
}
fn resource(value: Js) -> bool {
    if !is_string(value) {
        return false;
    }
    let name = string_value(value);
    let mut parts = name.rsplitn(3, '.');
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !parts.next().is_some_and(word) || !parts.next().is_some_and(word) {
        return true;
    }
    let Some(prefix) = parts.next() else {
        return true;
    };
    prefix != "R"
        && !prefix.strip_suffix(".R").is_some_and(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
        })
}
pub(super) fn act(name: &str, found: Js, value: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let given = context.field("given");
    let children = found.field("children");
    match name {
        "styled" => styled(found, value, rule, given),
        "piece" => {
            let names = rule.field("piece");
            let start = if length(names) > 0 {
                get(given, at(names, 0))
            } else {
                NONE
            };
            let start = if start == NONE { numeric(0.) } else { start };
            let end = if length(names) > 1 {
                get(given, at(names, 1))
            } else {
                NONE
            };
            let part = if is_string(value) {
                builtins::method(value, "slice", &[start, end])?
            } else if node(value) && equal(start, numeric(0.)) && end == NONE {
                value
            } else {
                return Ok(boolean(false));
            };
            append(children, part);
            Ok(NONE)
        }
        _ => {
            let values = flat_one(list(&[value]));
            if !entries(values).all(resource) {
                return Ok(boolean(false));
            }
            builtins::push(children, values)?;
            Ok(NONE)
        }
    }
}
