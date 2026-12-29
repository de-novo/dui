//! Writes the looks of the Apple toolkits, rules/controls/*.v1.json, from what their reference hosts
//! recorded in rules/controls/measured.
//!
//!   cargo run -p dui-native-map --example apple-looks -- uikit            compare with the recorded table
//!   cargo run -p dui-native-map --example apple-looks -- uikit --write    write the table
//!   … -- uikit --mac                                                      print the values of Mac Catalyst
use dui_native_map::foundation::fact::FactValue as F;
use std::{env, fs, path::PathBuf, process::ExitCode};

#[path = "look/builders/mod.rs"]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the AppKit look is still written by appkit-look.mjs"
    )
)]
mod builders;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the AppKit look is still written by appkit-look.mjs"
    )
)]
#[path = "look/inactive.rs"]
mod inactive;
#[path = "look/marks.rs"]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the AppKit look is still written by appkit-look.mjs"
    )
)]
mod marks;
#[path = "look/measure.rs"]
mod measure;
#[path = "look/native/mod.rs"]
mod native;
#[path = "look/paint.rs"]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the AppKit look is still written by appkit-look.mjs"
    )
)]
mod paint;
#[path = "look/selection.rs"]
mod selection;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "only the scripts that draw with another tint compare two tables"
    )
)]
#[path = "look/tint.rs"]
mod tint;
#[path = "look/uikit/mod.rs"]
mod uikit;
#[path = "look/written.rs"]
mod written;
use measure::{Color, channels, hex, near, nearest, over, round};

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(message) => {
            print!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn folder() -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "../../rules/controls"]
        .iter()
        .collect()
}
fn read(path: PathBuf) -> Result<String, String> {
    fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
}
fn run(args: &[&str]) -> Result<String, String> {
    let ["uikit", options @ ..] = args else {
        return Err("name a look: uikit".to_owned());
    };
    let mut files = Vec::new();
    for (name, file) in uikit::MEASURED {
        let source = read(folder().join(format!("measured/{file}.v1.json")))?;
        let facts: F = serde_json::from_str(&source).map_err(|error| format!("{file}: {error}"))?;
        files.push((name.to_owned(), facts));
    }
    let files = F::Record(files);
    match options {
        ["--mac"] => written::json(&uikit::table_of_mac(&files)?),
        [] | ["--write"] => {
            let made = written::json(&uikit::table(&files)?)?;
            let path = folder().join("uikit.v1.json");
            if !options.is_empty() {
                fs::write(&path, made).map_err(|error| error.to_string())?;
                return Ok("wrote rules/controls/uikit.v1.json\n".to_owned());
            }
            if made != read(path)? {
                return Err("uikit look: differs from the measured file".to_owned());
            }
            Ok("uikit look: same as generated\n".to_owned())
        }
        _ => Err(format!("unknown options: {}", options.join(" "))),
    }
}

#[test]
fn the_recorded_looks_are_what_the_measured_files_give() {
    assert_eq!(
        run(&["uikit"]).as_deref(),
        Ok("uikit look: same as generated\n")
    );
    assert!(run(&["uikit", "--wrte"]).is_err_and(|error| error.contains("--wrte")));
    assert!(run(&[]).is_err());
}
