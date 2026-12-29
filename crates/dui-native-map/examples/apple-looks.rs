//! Writes the looks of the Apple toolkits, rules/controls/*.v1.json, from what their reference hosts
//! recorded in rules/controls/measured.
//!
//!   cargo run -p dui-native-map --example apple-looks -- uikit            compare with the recorded table
//!   cargo run -p dui-native-map --example apple-looks -- uikit --write    write the table
//!   … -- appkit [--write]                                                 the same for AppKit
//!   … -- uikit --mac                                                      print the values of Mac Catalyst
use dui_native_map::foundation::fact::FactValue as F;
use std::{env, fs, path::PathBuf, process::ExitCode};

#[path = "look/appkit/mod.rs"]
mod appkit;
#[path = "look/builders/mod.rs"]
mod builders;
#[path = "look/inactive.rs"]
mod inactive;
#[path = "look/marks.rs"]
mod marks;
#[path = "look/measure.rs"]
mod measure;
#[path = "look/native/mod.rs"]
mod native;
#[path = "look/paint.rs"]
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
fn measured(file: &str) -> Result<F, String> {
    let source = read(folder().join(format!("measured/{file}.v1.json")))?;
    serde_json::from_str(&source).map_err(|error| format!("{file}: {error}"))
}
fn uikit_files() -> Result<F, String> {
    let files = uikit::MEASURED.map(|(name, file)| Ok((name.to_owned(), measured(file)?)));
    Ok(F::Record(files.into_iter().collect::<Result<_, String>>()?))
}
/// Compares a table with the recorded one, or writes it.
fn recorded(look: &str, table: &F, options: &[&str]) -> Result<String, String> {
    let path = folder().join(format!("{look}.v1.json"));
    let made = written::json(table)?;
    match options {
        ["--write"] => {
            fs::write(&path, made).map_err(|error| error.to_string())?;
            Ok(format!("wrote rules/controls/{look}.v1.json\n"))
        }
        [] if made == read(path)? => Ok(format!("{look} look: same as generated\n")),
        [] => Err(format!("{look} look: differs from the measured file")),
        _ => Err(format!("unknown options: {}", options.join(" "))),
    }
}
fn run(args: &[&str]) -> Result<String, String> {
    match args {
        ["uikit", "--mac"] => written::json(&uikit::table_of_mac(&uikit_files()?)?),
        ["uikit", options @ ..] => recorded("uikit", &uikit::table(&uikit_files()?)?, options),
        ["appkit", options @ ..] => {
            recorded("appkit", &appkit::table(&measured("appkit")?)?, options)
        }
        _ => Err("name a look: appkit or uikit".to_owned()),
    }
}

#[test]
fn the_recorded_looks_are_what_the_measured_files_give() {
    for look in ["appkit", "uikit"] {
        assert_eq!(
            run(&[look]),
            Ok(format!("{look} look: same as generated\n"))
        );
    }
    assert!(run(&["uikit", "--wrte"]).is_err_and(|error| error.contains("--wrte")));
    assert!(run(&[]).is_err());
}
