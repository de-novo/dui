//! Keep diagnostic and TSV row order independent of object key sorting.
use super::*;
fn increment(counts: Js, name: Js) {
    let old = member(counts, name);
    let n = if old == NONE { 1. } else { as_number(old) + 1. };
    define(counts, name, numeric(n))
}
pub(super) fn run(source: Js, moving: bool) -> Outcome {
    let rows = array();
    let mut known = std::collections::BTreeSet::new();
    let input = string_value(source);
    for line in input
        .trim_end_matches(|c: char| c == '\u{feff}' || c.is_whitespace() && c != '\u{85}')
        .split('\n')
    {
        let row = array();
        for cell in line.split('\t') {
            append(row, text(cell))
        }
        known.insert(format!(
            "{}{}",
            string_value(at(row, 0)),
            string_value(js_string(at(row, 1)))
        ));
        append(rows, row)
    }
    let records = if moving {
        rows
    } else {
        content::rows(rows, callback(port("proven"), &[])?)?
    };
    let counts = fresh();
    let mut output = String::new();
    let mut failed = false;
    for row in entries(records) {
        let p = at(row, 0);
        let path = at(row, 1);
        let platform = string_value(p);
        let key = string_value(js_string(path));
        let result = if moving {
            require_path(p, path, true)?;
            motion::resolve(p, &key)?
        } else {
            at(row, 2)
        };
        if !truth(result) {
            failed = true;
            single(
                port("error"),
                text(&format!("no verdict: {platform} {key}")),
            )?;
        }
        let status = fallback(result.field("verdict"), || text("none"));
        let place = string_value(fallback(result.field("where"), || text("")));
        let note = string_value(fallback(result.field("note"), || text("")));
        if moving {
            if equal(status, text("same-as"))
                && !place.contains(' ')
                && !known.contains(&format!("{platform}{place}"))
                && platform != "Compose"
            {
                single(
                    port("error"),
                    text(&format!("no such row: {platform} {place}")),
                )?;
            }
            if !own(counts, p) {
                define(counts, p, fresh())
            }
            increment(get(counts, p), status);
            failed |= equal(status, text("none"))
        } else {
            increment(counts, status)
        }
        let value = if moving || result.field("verdict") != NONE {
            string_value(status)
        } else {
            String::new()
        };
        let path = if path == NONE { "" } else { &key };
        output.push_str(&format!("{platform}\t{path}\t{value}\t{place}\t{note}\n"));
    }
    Ok(object([
        ("output", text(&output)),
        ("counts", counts),
        ("failed", boolean(failed)),
    ]))
}
