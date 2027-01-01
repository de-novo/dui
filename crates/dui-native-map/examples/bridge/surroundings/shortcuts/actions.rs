//! Apply shortcut labels to live control slots, preserving source nodes.
use super::*;
mod apps;
fn node(v: Js) -> bool {
    is_object(v) && is_string(v.field("type"))
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn push(found: Js, key: Js, item: Js) {
    let slots = found.field("slots");
    let mut out = get(slots, key);
    if absent(out) {
        out = array();
        set(slots, key, out)
    }
    append(out, item)
}
fn gesture(found: Js, value: Js, rule: Js, given: Js) -> Outcome {
    let raw = string_value(js_string(value));
    let last = raw.rsplit('.').next().unwrap_or_default();
    let name = last
        .strip_prefix("GTK_SHORTCUT_")
        .unwrap_or(last)
        .to_lowercase()
        .replace('_', "-");
    if name == "accelerator" {
        return Ok(NONE);
    }
    if !name.starts_with("gesture") {
        return Ok(boolean(false));
    }
    set(found.field("numbers"), text("gesture"), numeric(1.));
    if name == "gesture" {
        return Ok(NONE);
    }
    set(
        found,
        text("variant"),
        text(&name.chars().skip(8).collect::<String>()),
    );
    let subtitle = given.field("subtitle");
    let label = if absent(subtitle) {
        get(rule.field("gesture"), text(&name))
    } else {
        subtitle
    };
    if label == NONE {
        return Ok(boolean(false));
    }
    if subtitle == NONE {
        push(found, text("subtitle"), label)
    }
    Ok(NONE)
}
fn shown(found: Js, value: Js, rule: Js, given: Js) -> Js {
    let parts = flat_one(list(&[value]));
    if !entries(parts).all(node) {
        return boolean(false);
    }
    let key = rule.field("shownSection");
    let name = get(given, key);
    if let Some(part) =
        entries(parts).find(|part| absent(name) || equal(get(part.field("arguments"), key), name))
    {
        append(found.field("children"), part);
    } else if !absent(name) {
        return boolean(false);
    }
    if length(parts) > 1 {
        boolean(false)
    } else {
        NONE
    }
}
fn columns(found: Js, value: Js, rule: Js, given: Js) -> Js {
    let mut most = get(given, rule.field("keyColumns"));
    if absent(most) {
        most = rule.field("else")
    }
    if !is_array(value) || !entries(value).all(node) || !finite(most) {
        return boolean(false);
    }
    let mut columns = Vec::new();
    let mut left = 0.;
    for group in entries(value) {
        let rows = group.field("arguments").field("children");
        let count = if absent(rows) {
            0
        } else if is_array(rows) && entries(rows).all(node) {
            length(rows)
        } else {
            return boolean(false);
        };
        let lines = f64::from(count) + 1.;
        if columns.is_empty() || lines > left {
            columns.push(array());
            left = as_number(most)
        }
        if let Some(column) = columns.last() {
            append(*column, group)
        }
        left -= lines;
    }
    for &content in columns.iter().take(2) {
        let control = object([("kind", text("keyboard-shortcuts-column"))]);
        append(
            found.field("children"),
            object([("control", control), ("content", content)]),
        )
    }
    if columns.len() > 2 {
        boolean(false)
    } else {
        NONE
    }
}
/// Fill the control from the value that a rule of this name reads.
pub(in super::super) fn act(op: &str, found: Js, value: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let given = context.field("given");
    match op {
        "installed" => return Ok(apps::installed(found, value, rule, given)),
        "appButtons" => return apps::buttons(found, rule, given),
        "gesture" => return gesture(found, value, rule, given),
        "shownSection" => return Ok(shown(found, value, rule, given)),
        "keyColumns" => return Ok(columns(found, value, rule, given)),
        "keys" => {
            let keys = accelerator(value);
            if keys == NONE {
                return Ok(boolean(false));
            }
            for k in entries(keys) {
                push(found, rule.field("keys"), k)
            }
            let mut words = 0;
            for (i, k) in entries(keys).enumerate() {
                if string_value(k).chars().count() > 1 {
                    words += 1;
                    let key = if words == 1 {
                        text("word")
                    } else {
                        text(&format!("word-{words}"))
                    };
                    set(found.field("numbers"), key, numeric(i as f64))
                }
            }
        }
        "shortcut" => {
            let named = label("acceleratorOf", value, get(given, rule.field("shortcut")))?;
            let keys = accelerator(named);
            if keys == NONE {
                return Ok(boolean(false));
            }
            append(found.field("children"), joined_by(entries(keys), "+"))
        }
        "activator" => {
            let label = flutter(
                if null(value) { NONE } else { value },
                context.field("speaker"),
            )?;
            if label == NONE {
                return Ok(boolean(false));
            }
            push(found, rule.field("activator"), label)
        }
        "signs" => {
            let keys = label("keySigns", value, get(given, rule.field("signs")))?;
            if keys == NONE {
                return Ok(boolean(false));
            }
            for (i, name) in [(0, "shortcut"), (1, "shortcut-modifiers")] {
                let key = at(keys, i);
                if truth(key) {
                    push(found, text(name), key)
                }
            }
        }
        _ => return Ok(boolean(false)),
    }
    Ok(NONE)
}
