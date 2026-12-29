//! Reference tables and provenance form part of the serialized design.
use super::*;
pub(super) fn design(older: bool, host: Js) -> Js {
    let (look, from, sources) = if older {
        (
            "android-material2",
            object([
                ("material3", text("material3")),
                ("newer", text("android-material")),
                ("compose", text("compose")),
                ("views", text("android-views")),
            ]),
            object([
                (
                    "measured",
                    text(
                        "rules/controls/measured/android-material2.v1.json (scripts/platforms/android-host --material --older: the library's own views, drawn by layoutlib)",
                    ),
                ),
                (
                    "drawn",
                    text(
                        "crates/dui-native-map/examples/bridge/surroundings/content/view_builders/material2: plain geometry at the places the host shows",
                    ),
                ),
                (
                    "resources",
                    text(
                        "The styles of Material Components for Android 1.14.0 (Apache-2.0): TextAppearance.MaterialComponents.Badge",
                    ),
                ),
            ]),
        )
    } else {
        (
            "android-material",
            object([
                ("material3", text("material3")),
                ("compose", text("compose")),
                ("views", text("android-views")),
            ]),
            object([
                (
                    "measured",
                    text(
                        "rules/controls/measured/android-material.v1.json (scripts/platforms/android-host --material: the library's own views, drawn by layoutlib)",
                    ),
                ),
                (
                    "drawn",
                    text(
                        "crates/dui-native-map/examples/bridge/surroundings/content/view_builders/material3: plain geometry at the places the host shows",
                    ),
                ),
            ]),
        )
    };
    let result = object([("look", text(look))]);
    if older {
        put(result, "name", text(", the design before Material 3"))
    }
    put(result, "from", from);
    put(result, "sources", sources);
    spread(result, host)
}
fn file(name: Js) -> Js {
    text(&format!(
        "../../rules/controls/{}.v1.json",
        string_value(name)
    ))
}
pub(super) fn read_table(name: Js) -> Outcome {
    single(port("parse"), single(port("readFile"), file(name))?)
}
fn built(design: Js) -> Outcome {
    let name = string_value(design.field("look"));
    let measured = read_table(text(&format!("measured/{name}")))?;
    table::build(design, measured)
}
pub(super) fn cli(design: Js, args: Js, framework: bool) -> Outcome {
    let look = if framework {
        text("android-views")
    } else {
        design.field("look")
    };
    // Framework views extend their own recorded table, including in write mode.
    let result = if framework {
        let measured = read_table(text("measured/android"))?;
        table::views(measured, read_table(look)?, design)?
    } else {
        built(design)?
    };
    let table = string_value(single(port("serialize"), result)?);
    let written = serde_json::from_str(&table)
        .map_err(|error| error.to_string())
        .and_then(|table| lines::json(&table));
    match written {
        Ok(written) => record(look, text(&written), args),
        Err(error) => fail(&error),
    }
}
/// Compares or writes the look of Compose. Its table is written with a line for each value.
pub(super) fn compose(args: Js) -> Outcome {
    let measured = read_table(text("measured/compose"))?;
    let result = compose::table(measured, read_table(text("material3"))?)?;
    let written = triple(port("serialize"), result, NONE, numeric(2.))?;
    record(text("compose"), written, args)
}
/// Writes a generated table, or says whether it is the recorded one.
fn record(look: Js, written: Js, args: Js) -> Outcome {
    let generated = add(written, text("\n"));
    let name = string_value(look);
    if includes(args, text("--write")) {
        pair(port("writeFile"), file(look), generated)?;
        single(
            port("log"),
            text(&format!("wrote rules/controls/{name}.v1.json")),
        )?;
    } else {
        let same = equal(generated, single(port("readFile"), file(look))?);
        let status = if same {
            "same as generated"
        } else {
            "differs from the measured file"
        };
        single(port("log"), text(&format!("{name} look: {status}")))?;
        single(port("exitCode"), numeric(if same { 0. } else { 1. }))?;
    }
    Ok(NONE)
}
