//! One recorded case: the facts of an element with those around it, or the calls of a drawing.
use super::*;
/// All facts share one origin, including across separate converter calls.
fn origin() -> Outcome {
    builtins::lasting("origin of the cases", || {
        let location = object([
            ("file", text("app")),
            ("line", numeric(1.)),
            ("column", numeric(1.)),
            ("start", numeric(0.)),
            ("end", numeric(1.)),
        ]);
        Ok(object([
            ("syntax", text("inline")),
            ("text", text("app")),
            ("location", location),
        ]))
    })
}
fn facts(entry: Js, key: &str, drawing: bool) -> Outcome {
    let rows = entry.field(key);
    if rows == NONE && key == "around" {
        return Ok(array());
    }
    if !is_array(rows) {
        let message = if absent(rows) {
            format!(
                "Cannot read properties of {} (reading 'map')",
                string_value(js_string(rows))
            )
        } else {
            format!("{key}.map is not a function")
        };
        return Err(builtins::failure("TypeError", &message));
    }
    mapped(rows, |_, row| {
        let row = if is_array(row) {
            row
        } else {
            builtins::parted(row, 3)?
        };
        let raw = object([
            ("platform", entry.field("platform")),
            ("path", at(row, 0)),
            ("value", at(row, 1)),
        ]);
        if drawing {
            return Ok(raw);
        }
        set(raw, text("from"), origin()?);
        Ok(spread(raw, at(row, 2)))
    })
}
fn project(value: Js, out: Js) -> Outcome {
    let item = fresh();
    for key in ["on", "state"] {
        if value.yes(key) {
            set(item, text(key), value.field(key))
        }
    }
    let style = mapped(value.field("style"), |_, v| {
        Ok(list(&[v.field("property"), v.field("value")]))
    })?;
    set(item, text("style"), style);
    let gaps = value.field("unresolvedStyle");
    if length(gaps) > 0 {
        set(
            item,
            text("open"),
            mapped(gaps, |_, v| Ok(v.field("reason")))?,
        )
    }
    if length(style) > 0 || length(gaps) > 0 {
        append(out, item)
    }
    Ok(out)
}
/// What the converter makes of a case, in the short form of the recorded ones.
pub(super) fn convert(entry: Js) -> Outcome {
    if entry.yes("size") {
        return drawing(entry);
    }
    let items = facts(entry, "facts", false)?;
    let around = facts(entry, "around", false)?;
    let model = converted(items, around)?;
    let out = project(model, array())?;
    for part in entries(fallback(model.field("parts"), array)) {
        project(part, out)?;
    }
    Ok(out)
}
fn reasons(value: Js, out: Js) {
    if !is_object(value) && !is_array(value) {
        return;
    }
    if value.is("op", "unsupported") {
        append(out, value.field("reason"));
        return;
    }
    for key in entries(keys(value)) {
        reasons(get(value, key), out)
    }
}
/// The drawing of a case with a size. It has the JSON form of the recorded ones, where -0 is 0.
fn drawing(entry: Js) -> Outcome {
    let rows = entry.field("facts");
    if equal(builtins::required(rows, "length")?, numeric(0.)) {
        return Ok(array());
    }
    // A missing list fails before conversion. A malformed call inside
    // the list instead supplies an unresolved drawing diagnostic.
    let result = facts(entry, "facts", true).and_then(|items| drawn(items, entry.field("size")));
    let commands = match result {
        Ok(value) => value.field("commands"),
        Err(failed) => {
            return Ok(list(&[object([
                ("commands", array()),
                ("open", list(&[builtins::message_of(failed)])),
            ])]));
        }
    };
    let item = object([("commands", commands)]);
    let open = array();
    reasons(commands, open);
    if length(open) > 0 {
        set(item, text("open"), open)
    }
    builtins::parse(builtins::serialize(list(&[item]))?)
}
