//! A surrounding fact is necessary only when deleting it opens a gap.
//! Compare the full result before testing individual omissions.
use super::*;
mod drawing;
mod recording;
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
        return Err(single(port("typeError"), text(&message))?);
    }
    mapped(rows, |_, row| {
        let row = if is_array(row) {
            row
        } else {
            single(port("tuple"), row)?
        };
        let raw = object([
            ("platform", entry.field("platform")),
            ("path", at(row, 0)),
            ("value", at(row, 1)),
        ]);
        if drawing {
            return Ok(raw);
        }
        set(raw, text("from"), port("from"));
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
pub(super) fn convert(entry: Js) -> Outcome {
    if entry.yes("size") {
        return drawing::calls(entry);
    }
    let items = facts(entry, "facts", false)?;
    let around = facts(entry, "around", false)?;
    let model = triple(
        port("convertElement"),
        items,
        NONE,
        object([("around", around)]),
    )?;
    let out = project(model, array())?;
    for part in entries(fallback(model.field("parts"), array)) {
        project(part, out)?;
    }
    Ok(out)
}
fn open(rows: Js) -> Js {
    for row in entries(rows) {
        let reasons = row.field("open");
        if truth(reasons) && length(reasons) > 0 {
            return at(reasons, 0);
        }
    }
    NONE
}
pub(super) fn problem(entry: Js, place: Js) -> Outcome {
    let whole = convert(entry)?;
    let reason = open(whole);
    if truth(reason) {
        return Ok(reason);
    }
    let path = string_value(place);
    let rest = effect::other(entry, &path, NONE)?;
    if rest == NONE {
        return Ok(text(&format!("the case has no {path}")));
    }
    if truth(pair(port("same"), convert(rest)?, whole)?) {
        return Ok(text("it changes nothing"));
    }
    for (i, fact) in entries(fallback(entry.field("around"), array)).enumerate() {
        let less = effect::other(entry, &format!("around/{i}"), NONE)?;
        if !truth(open(convert(less)?)) {
            return Ok(field_name(
                text("nothing is missing without "),
                "",
                at(fact, 0),
            ));
        }
    }
    Ok(NONE)
}
// All facts share one origin, including across separate converter calls.
fn install() -> Js {
    let location = object([
        ("file", text("app")),
        ("line", numeric(1.)),
        ("column", numeric(1.)),
        ("start", numeric(0.)),
        ("end", numeric(1.)),
    ]);
    let origin = object([
        ("syntax", text("inline")),
        ("text", text("app")),
        ("location", location),
    ]);
    set(Js(5), text("from"), origin);
    NONE
}

pub(super) fn dispatch(op: &str, a: Js, b: Js) -> Outcome {
    match op {
        "context-install" => Ok(install()),
        "context-results" => recording::results(a),
        "context-case" => convert(a),
        "context-problem" => problem(a, b),
        "context-files" => catalog::proof_files(),
        "context-read" => pair(port("read"), port("fixtures"), a),
        "context-map" => recording::proofs(false),
        "context-run" => recording::run(includes(port("argv"), text("--write"))),
        _ => Ok(NONE),
    }
}
