//! Page range, locale requests and empty row placeholders for the table.
use super::*;
fn count(v: Js) -> bool {
    finite(v) && as_number(v) >= 0. && as_number(v).fract() == 0.
}
fn label(value: f64) -> Js {
    js_string(numeric(value))
}
fn footer(found: Js, size: f64, total: f64, given: Js, speaker: Js) -> Outcome {
    let mut sizes = given.field("availableRowsPerPage");
    if absent(sizes) {
        sizes = list(&[numeric(10.), numeric(20.), numeric(50.), numeric(100.)])
    }
    if !is_array(sizes) {
        return Ok(boolean(false));
    }
    let slots = found.field("slots");
    let current = label(size);
    let mut widest = current;
    for index in 0..length(sizes) {
        if !own(sizes, numeric(f64::from(index))) {
            continue;
        }
        let n = at(sizes, index);
        if !count(n) {
            return Ok(boolean(false));
        }
        if as_number(n) <= total || as_number(n) == size {
            let shown = js_string(n);
            if string_value(shown).len() > string_value(widest).len() {
                widest = shown
            }
        }
    }
    set(slots, text("page-size"), list(&[current]));
    if !equal(widest, current) {
        set(slots, text("page-size-widest"), list(&[widest]))
    }
    let key = text("material.rowsPerPageTitle");
    let ask = |name: &str| builtins::checked_method(speaker, name, &[key], "speaker");
    if truth(ask("isKnown")?) {
        set(slots, text("page-size-label"), list(&[ask("say")?]))
    }
    Ok(NONE)
}
pub(super) fn apply(found: Js, value: Js, rule: Js, given: Js, context: Js) -> Outcome {
    let mut source = value.field("arguments");
    if absent(source) {
        source = value
    }
    let total = source.field("rowCount");
    let mut size = given.field("rowsPerPage");
    if size == NONE {
        size = numeric(10.)
    }
    let mut first = given.field("initialFirstRowIndex");
    if absent(first) {
        first = numeric(0.)
    }
    if ![total, size, first].into_iter().all(count) {
        return Ok(boolean(false));
    }
    let (total, size, first) = (as_number(total), as_number(size), as_number(first));
    if size == 0. || first % size != 0. || first > total {
        return Ok(boolean(false));
    }
    let guess = source.yes("isRowCountApproximate");
    let last = !guess && first + size >= total;
    let range = object([
        ("firstRow", label(first + 1.)),
        ("lastRow", label(if last { total } else { first + size })),
        ("rowCount", label(total)),
    ]);
    let speaker = context.field("speaker");
    let key = if guess {
        "material.pageRowsInfoTitleApproximate"
    } else {
        "material.pageRowsInfoTitle"
    };
    let words = builtins::checked_method(speaker, "say", &[text(key), range], "speaker")?;
    let mut shown = source.field("rows");
    if shown == NONE {
        shown = array()
    }
    if !is_array(shown) || f64::from(length(shown)) > size {
        return Ok(boolean(false));
    }
    let platform = context.field("platform");
    let details = object([
        ("platform", platform),
        ("rule", rule.field("pagedRows")),
        ("given", fresh()),
    ]);
    if equal(
        operation("tables.rows", &[found, shown, details])?,
        boolean(false),
    ) {
        return Ok(boolean(false));
    }
    let slots = found.field("slots");
    let mut content = slots.field("content");
    if absent(content) {
        content = array();
        set(slots, text("content"), content)
    }
    let empty = if equal(given.field("showEmptyRows"), boolean(false)) {
        0.
    } else {
        size - f64::from(length(shown))
    };
    let template = object([
        ("control", object([("kind", text("table-row"))])),
        ("content", array()),
        ("platform", platform),
    ]);
    operation("tables.fill", &[content, numeric(empty), template])?;
    set(slots, text("page-range"), list(&[words]));
    if !absent(given.field("onRowsPerPageChanged"))
        && equal(footer(found, size, total, given, speaker)?, boolean(false))
    {
        return Ok(boolean(false));
    }
    let numbers = found.field("numbers");
    for (k, active) in [
        ("lines-below", true),
        ("at-start", first == 0.),
        ("at-end", last),
        (
            "end-buttons",
            equal(given.field("showFirstLastButtons"), boolean(true)),
        ),
    ] {
        if active {
            set(numbers, text(k), numeric(1.))
        }
    }
    Ok(NONE)
}
