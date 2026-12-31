//! File order and case order are observable in proof reports. Leave file
//! access and the final Map object to the Node caller.
use super::*;
fn files(folder: Js) -> Outcome {
    let names = single(port("list"), folder)?;
    let out = array();
    for name in entries(names) {
        if string_value(name).ends_with(".json") {
            append(out, name)
        }
    }
    single(port("sort"), out)
}
pub(super) fn proof_files() -> Outcome {
    files(port("fixtures"))
}
pub(super) fn tables() -> Outcome {
    let folder = port("controls");
    let out = fresh();
    for name in entries(single(port("list"), folder)?) {
        let s = string_value(name);
        if s.ends_with(".v1.json") && !s.starts_with("bindings") {
            let table = pair(port("read"), folder, name)?;
            define(out, table.field("look"), table)
        }
    }
    Ok(out)
}
pub(super) fn cases(name: Js) -> Outcome {
    let record = pair(port("read"), port("fixtures"), name)?;
    let cases = mapped(record.field("cases"), |_, entry| {
        Ok(spread(
            object([("platform", record.field("platform"))]),
            entry,
        ))
    })?;
    Ok(object([
        ("inventory", record.field("inventory")),
        ("cases", cases),
    ]))
}
pub(super) fn proven() -> Outcome {
    let by_key = fresh();
    for name in entries(proof_files()?) {
        let file = cases(name)?;
        for entry in entries(file.field("cases")) {
            let proves = entry.field("proves");
            for path in entries(keys(proves)) {
                for input in entries(get(proves, path)) {
                    let key = field_name(file.field("inventory"), "\t", input);
                    if !own(by_key, key) {
                        define(by_key, key, array())
                    }
                    append(get(by_key, key), list(&[entry, path]))
                }
            }
        }
    }
    let out = callback(port("map"), &[])?;
    for key in entries(keys(by_key)) {
        let places = get(by_key, key);
        let name = string_value(key);
        let (inventory, input) = name.split_once('\t').unwrap_or_default();
        let proof = labels::prove(places, text(input))?;
        triple(port("put"), out, key, proof)?;
        let first = at(at(places, 0), 0);
        let control = first.field("gives").field("control");
        let class = field_name(text(inventory), "\t", first.field("widget").field("type"));
        if proof.yes("where") && truth(control) && !own(by_key, class) {
            triple(
                port("put"),
                out,
                class,
                found(&format!("control {}", string_value(control.field("kind")))),
            )?;
        }
    }
    Ok(out)
}
fn line(v: Js) -> Result<String, Js> {
    Ok(string_value(single(port("serialize"), v)?))
}
fn written(file: Js) -> Result<String, Js> {
    let head = fresh();
    for k in entries(keys(file)) {
        if !equal(k, text("cases")) {
            define(head, k, get(file, k))
        }
    }
    let header = line(head)?;
    let body = header
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or_default();
    let mut rows = Vec::new();
    for entry in entries(file.field("cases")) {
        let mut fields = Vec::new();
        for k in ["widget", "proves", "instead", "gives"] {
            let v = entry.field(k);
            if v != NONE {
                fields.push(format!("      \"{k}\": {}", line(v)?))
            }
        }
        rows.push(format!("    {{\n{}\n    }}", fields.join(",\n")))
    }
    Ok(format!(
        "{{\n  {body},\n  \"cases\": [\n{}\n  ]\n}}\n",
        rows.join(",\n")
    ))
}
pub(super) fn run(write: bool) -> Outcome {
    let folder = port("fixtures");
    for name in entries(proof_files()?) {
        let file = pair(port("read"), folder, name)?;
        let rows = file.field("cases");
        let mut changes = 0;
        for row in entries(rows) {
            let next = shown::widget(file.field("platform"), row.field("widget"))?;
            if !truth(pair(port("same"), next, row.field("gives"))?) {
                changes += 1
            }
            set(row, text("gives"), next)
        }
        if write {
            triple(port("write"), folder, name, text(&written(file)?))?;
        }
        let action = if write {
            "written anew"
        } else {
            "give something else"
        };
        single(
            port("print"),
            text(&format!(
                "{}: {} cases, {changes} {action}",
                string_value(name),
                length(rows)
            )),
        )?;
    }
    Ok(NONE)
}
