//! Describe the place a content rule or a control binding writes.
use super::*;
pub(super) fn drawn(binding: Js) -> bool {
    let table = get(port("tables"), binding.field("look"));
    let kind = binding.field("kind");
    truth(get(table.field("controls"), kind))
        || (table.yes("extends")
            && truth(get(
                get(port("tables"), table.field("extends")).field("controls"),
                kind,
            )))
}
pub(super) fn missing(binding: Js) -> Js {
    verdict(
        "needs-control",
        &format!("control {}", string_value(binding.field("kind"))),
        &format!(
            "the {} look has no description of it",
            string_value(binding.field("look"))
        ),
    )
}
pub(super) fn place(rule: Js) -> Option<String> {
    for (key, value) in [
        ("children", "child elements"),
        ("inline", "child elements"),
        ("image", "image source (`props.src`, role image)"),
        ("symbol", "`symbol`"),
        ("glyph", "`symbol` with the glyph of the application's font"),
        ("pick", "the one child that shows"),
        ("particles", "`particles`"),
        ("mesh", "`drawing`"),
    ] {
        if truth(member(rule, text(key))) {
            return Some(value.into());
        }
    }
    let tag = |s: &str, v: Js| Some(format!("{s} {}", string_value(js_string(v))));
    if rule.yes("number") || rule.yes("keyword") {
        return tag(
            "style",
            fallback(rule.field("number"), || rule.field("keyword")),
        );
    }
    for (k, s) in [
        ("wrap", "`symbol` in the icon slot"),
        ("spread", "the arguments of the widget"),
        ("chosen", "slot text of the chosen item"),
        ("rows", "slot content"),
        ("entries", "slot content"),
        ("select", "state selected of one item"),
        ("selectBy", "state selected of one item"),
    ] {
        if rule.yes(k) {
            return Some(s.into());
        }
    }
    if rule.yes("slot") {
        return tag("slot", rule.field("slot"));
    }
    if rule.yes("state") || rule.yes("equals") {
        return tag("state", fallback(rule.field("state"), || rule.field("is")));
    }
    if rule.yes("range") {
        return Some(format!(
            "number {}",
            joined(rule.field("range"), false, false)
        ));
    }
    if rule.yes("amount") {
        return tag("number", rule.field("amount"));
    }
    None
}
fn joined(values: Js, unique: bool, ignore_empty: bool) -> String {
    let mut seen = Vec::new();
    let mut output = Vec::new();
    for key in entries(keys(values)) {
        let v = get(values, key);
        if ignore_empty && !truth(v) || unique && seen.iter().any(|&old| equal(old, v)) {
            continue;
        }
        seen.push(v);
        output.push(if absent(v) {
            String::new()
        } else {
            string_value(js_string(v))
        })
    }
    output.join("/")
}
fn effect(mut v: Js, kind: Js) -> Option<String> {
    if v.yes("by") {
        v = if own(v, kind) {
            get(v, kind)
        } else {
            fallback(v.field("default"), || {
                entries(keys(v))
                    .map(|k| get(v, k))
                    .find(|&value| is_object(value) || null(value))
                    .unwrap_or(NONE)
            })
        }
    }
    if !truth(v) {
        return None;
    }
    if v.yes("slot") {
        return Some(format!("slot {}", string_value(v.field("slot"))));
    }
    let state = fallback(v.field("state"), || v.field("present"));
    if truth(state) {
        return Some(format!("state {}", string_value(state)));
    }
    if v.yes("states") {
        return Some(format!("state {}", joined(v.field("states"), true, false)));
    }
    let when = v.field("numberWhen");
    let named = if is_array(when) {
        at(when, 0)
    } else if truth(when) {
        text(&joined(when, true, true))
    } else {
        when
    };
    let number = fallback(v.field("number"), || {
        fallback(named, || {
            if v.yes("range") {
                text(&joined(v.field("range"), false, false))
            } else {
                NONE
            }
        })
    });
    if truth(number) {
        return Some(format!("number {}", string_value(js_string(number))));
    }
    if ["variant", "variantWhen", "kindWhen", "kind", "size"]
        .iter()
        .any(|k| v.yes(k))
    {
        return Some("variant".into());
    }
    own(v, text("action")).then(|| "slot actions".into())
}
pub(super) fn find(platform: Js, kind: Js, name: Js, any: bool) -> Outcome {
    let binding = if equal(platform, text("android")) {
        spread(
            pair(
                port("bindingFor"),
                platform,
                text("android.widget.TextView"),
            )?,
            object([("arguments", fresh()), ("kind", text("text-label"))]),
        )
    } else {
        pair(port("bindingFor"), platform, kind)?
    };
    let bound = binding.field("kind");
    let found = callback(port("contentRule"), &[platform, kind, name, bound])?;
    let child = equal(platform, text("flutter"))
        && (equal(name, text("child")) || equal(name, text("children")));
    let rule = if found.yes("exact") || truth(binding) || any || child {
        found.field("rule")
    } else {
        NONE
    };
    if rule.yes("only") {
        let labels = entries(rule.field("only"))
            .map(string_value)
            .collect::<Vec<_>>()
            .join(", ");
        return Ok(verdict(
            "needs-context",
            "",
            &format!("converted at {labels}; the model has no property for other values"),
        ));
    }
    if null(rule) {
        return Ok(verdict(
            "not-visual",
            "",
            "decides another argument, or has no effect on the settled picture",
        ));
    }
    if truth(binding) && !drawn(binding) {
        return Ok(missing(binding));
    }
    if truth(rule) && !rule.yes("as") {
        let prefix = if truth(binding) && rule.yes("slot") {
            format!("control {}: ", string_value(bound))
        } else {
            String::new()
        };
        return Ok(converted(
            &(prefix + &place(rule).unwrap_or_else(|| "the control".into())),
        ));
    }
    if !truth(binding) {
        return Ok(NONE);
    }
    let key = fallback(rule.field("as"), || name);
    let mut value = member(binding.field("arguments"), key);
    if value == NONE {
        value = member(binding.field("shared"), key)
    }
    if null(value) {
        return Ok(verdict(
            "not-visual",
            "",
            "without an effect on the settled picture",
        ));
    }
    Ok(effect(value, bound).map_or(NONE, |s| {
        converted(&format!("control {}: {s}", string_value(bound)))
    }))
}
