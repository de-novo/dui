//! Writes the looks of Android, rules/controls/*.v1.json, from what the Android and the Compose
//! reference hosts recorded in rules/controls/measured: `android-views`, the framework's own views,
//! `android-material` and `android-material2`, the two designs of the Material library, and
//! `compose`, Jetpack Compose.
//!
//!   cargo run -p dui-native-map --example android-looks -- compose            compare with the recorded table
//!   cargo run -p dui-native-map --example android-looks -- compose --write    write the table
//!
//! `shapes FILE SOURCE` compares the named shapes of Material 3 in FILE, which the Compose host
//! wrote, with rules/input/material-shapes.v1.json and fixtures/compose-polygons.json. SOURCE names
//! the library, and `--write` records them. Use `shapes` alone to run ShapesKt with Gradle and JDK 21.
use dui_native_map::foundation::fact::FactValue as F;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[path = "../../../tools/check/examples/motion/host.rs"]
mod host;

#[path = "look/android/mod.rs"]
mod android;
#[path = "look/flat.rs"]
mod flat;
#[expect(dead_code, reason = "the other looks use the other steps")]
#[path = "look/indented.rs"]
mod indented;
#[path = "look/lines.rs"]
mod lines;

/// The named shapes, and the polygons that the converter's own calculation is tested against.
const SHAPES: [(&str, &[&str]); 2] = [
    (
        "rules/input/material-shapes.v1.json",
        &["shapes", "centers", "lists"],
    ),
    ("fixtures/compose-polygons.json", &["polygons"]),
];

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
fn path(file: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "../..", file].iter().collect()
}
fn read(file: &str) -> Result<String, String> {
    fs::read_to_string(path(file)).map_err(|error| format!("{file}: {error}"))
}
fn look_file(name: &str) -> String {
    format!("rules/controls/{name}.v1.json")
}
/// A recorded table, by its name in rules/controls.
fn parsed(name: &str) -> Result<F, String> {
    let file = look_file(name);
    serde_json::from_str(&read(&file)?).map_err(|error| format!("{file}: {error}"))
}
/// Whether a file has this text already. With `write` it gets it.
fn recorded(file: &str, made: &str, write: bool) -> Result<bool, String> {
    if write {
        fs::write(path(file), made).map_err(|error| format!("{file}: {error}"))?;
        return Ok(true);
    }
    Ok(read(file)? == made)
}
/// What a look is measured in, and the table that it starts from.
fn sources(look: &str) -> Result<(&str, &str), String> {
    match look {
        // The framework's views extend their own recorded table, also when it is written.
        "android-views" => Ok(("measured/android", look)),
        "android-material" => Ok(("measured/android-material", "material3")),
        "android-material2" => Ok(("measured/android-material2", "material3")),
        "compose" => Ok(("measured/compose", "material3")),
        _ => Err(
            "expected android-views, android-material, android-material2, compose or shapes"
                .to_owned(),
        ),
    }
}
/// The recorded form of a look.
fn document(look: &str) -> Result<String, String> {
    let (measured, known) = sources(look)?;
    let table = android::table(look, &parsed(measured)?, &parsed(known)?)?;
    let made = if look == "compose" {
        indented::json(&table, 2, |_| false)
    } else {
        lines::json(&table)
    };
    made.map(|made| made + "\n")
}
fn measure_shapes(write: bool) -> Result<String, String> {
    let root = path("");
    let out = root.join("target/compose-host/shapes.json");
    let source = if env::var_os("DUI_GRADLE").is_some() {
        host::compose(&root, "ShapesKt", &[&out])
    } else {
        host::compose_with(&root, "ShapesKt", &[&out], "gradle".into())
    }
    .map_err(|error| error.to_string())?;
    shapes(&out, &source, write)
}

fn shapes(file: &Path, source: &str, write: bool) -> Result<String, String> {
    let facts = fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let facts =
        serde_json::from_str(&facts).map_err(|error| format!("{}: {error}", file.display()))?;
    for (name, parts) in SHAPES {
        if !recorded(name, &android::shapes(&facts, source, parts)?, write)? {
            return Err(format!("the library answers something else than {name}"));
        }
    }
    let count = |name: &str| facts.at(name).pairs().len();
    let (shapes, polygons) = (count("shapes"), count("polygons"));
    Ok(format!("{shapes} shapes, {polygons} polygons"))
}
fn run(args: &[&str]) -> Result<String, String> {
    let (args, write) = match args {
        [args @ .., "--write"] => (args, true),
        args => (args, false),
    };
    match args {
        ["shapes"] => measure_shapes(write),
        ["shapes", file, source] => shapes(Path::new(file), source, write),
        [look] => match recorded(&look_file(look), &document(look)?, write)? {
            _ if write => Ok(format!("wrote {}", look_file(look))),
            true => Ok(format!("{look} look: same as generated")),
            false => Err(format!("{look} look: differs from the measured file")),
        },
        _ => Err("name one look, or shapes with its file and its source".to_owned()),
    }
}
