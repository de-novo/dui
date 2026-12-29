//! Record cases before measuring them. Preserve file order and the first
//! failure for each input across all cases that exercise it.
use super::*;
// Compare live objects before JSON transport can erase undefined fields
// or normalize negative zero. Preserve case overrides of the file platform.
pub(super) fn results(name: Js) -> Outcome {
    let file = pair(port("read"), port("fixtures"), name)?;
    let platform = file.field("platform");
    let defaults = object([("platform", platform)]);
    let cases = mapped(file.field("cases"), |_, entry| {
        let actual = convert(spread(defaults, entry))?;
        let matches = pair(port("same"), actual, entry.field("gives"))?;
        Ok(object([("entry", entry), ("matches", matches)]))
    })?;
    Ok(object([("platform", platform), ("cases", cases)]))
}

fn record(name: Js, file: Js) -> Outcome {
    let head = model::sans(file, "cases");
    let header = string_value(triple(port("serialize"), head, NONE, numeric(2.))?);
    let start = header.strip_suffix("\n}").unwrap_or_default();
    let mut lines = Vec::new();
    for entry in entries(file.field("cases")) {
        let result = convert(spread(head, entry))?;
        let line = spread(entry, object([("gives", result)]));
        lines.push(format!(
            "    {}",
            string_value(single(port("serialize"), line)?)
        ))
    }
    let data = format!("{start},\n  \"cases\": [\n{}\n  ]\n}}\n", lines.join(",\n"));
    triple(port("write"), port("fixtures"), name, text(&data))
}
pub(super) fn proofs(print: bool) -> Outcome {
    let found = callback(port("map"), &[])?;
    let order = fresh();
    for name in entries(catalog::proof_files()?) {
        let file = pair(port("read"), port("fixtures"), name)?;
        let platform = file.field("platform");
        for entry in entries(file.field("cases")) {
            let proves = entry.field("proves");
            for path in entries(keys(proves)) {
                let key = field_name(platform, "\t", get(proves, path));
                let reason = problem(spread(object([("platform", platform)]), entry), path)?;
                if !truth(pair(port("find"), found, key)?) {
                    triple(port("put"), found, key, reason)?;
                    if print {
                        define(order, key, reason)
                    }
                }
            }
        }
    }
    if print {
        let names = keys(order);
        let mut gaps = 0;
        for name in entries(names) {
            let reason = get(order, name);
            if truth(reason) {
                single(port("print"), field_name(name, "\t", reason))?;
                gaps += 1;
            }
        }
        single(
            port("print"),
            text(&format!("{} inputs, {gaps} not proven", length(names))),
        )?;
    }
    Ok(found)
}
pub(super) fn run(write: bool) -> Outcome {
    if write {
        for name in entries(catalog::proof_files()?) {
            record(name, pair(port("read"), port("fixtures"), name)?)?;
        }
    }
    proofs(true)
}
