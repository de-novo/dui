//! Keep diagnostic and TSV row order independent of object key sorting.
use super::*;
// Load once at module initialization, in the same order as the host.
// Retain the original objects for subsequent calls through the shared ports.
pub(super) fn install() -> Outcome {
    let read = |file: &str| single(port("read"), text(&format!("../../rules/{file}")));
    let inputs = read("input/motion-inputs.v1.json")?;
    if null(inputs) {
        return Err(single(
            port("typeError"),
            text("Cannot destructure property 'reasons' of 'read(...)' as it is null."),
        )?);
    }
    let field = |file: &str, key: &str| {
        let data = read(file)?;
        if null(data) {
            let message = format!("Cannot read properties of null (reading '{key}')");
            return Err(single(port("typeError"), text(&message))?);
        }
        Ok(data.field(key))
    };
    let gaps = field("input/motion.v1.json", "gaps")?;
    let bindings = field("controls/bindings.v1.json", "platforms")?;
    let tables = callback(port("lookTables"), &[])?;
    for (key, value) in [
        ("reasons", inputs.field("reasons")),
        ("moving", inputs.field("platforms")),
        ("gaps", gaps),
        ("bindings", bindings),
        ("tables", tables),
    ] {
        set(Js(5), text(key), value);
    }
    Ok(NONE)
}

// A malformed row aborts before writing. An unknown input still produces
// its TSV row and summary, then sets the process exit status.
pub(super) fn command(moving: bool) -> Outcome {
    let argv = port("process").field("argv");
    let source = single(port("readInput"), at(argv, 2))?;
    let report = run(source, moving)?;
    pair(port("write"), at(argv, 3), report.field("output"))?;
    let counts = report.field("counts");
    if moving {
        single(port("table"), counts)?;
    } else {
        single(port("print"), single(port("serialize"), counts)?)?;
    }
    if report.yes("failed") {
        set(port("process"), text("exitCode"), numeric(1.));
    }
    Ok(NONE)
}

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
