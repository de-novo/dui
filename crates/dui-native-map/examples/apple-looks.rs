//! Writes the looks of the Apple toolkits, rules/controls/*.v1.json, from what their reference hosts
//! recorded in rules/controls/measured.
//!
//!   cargo run -p dui-native-map --example apple-looks -- uikit            compare with the recorded table
//!   cargo run -p dui-native-map --example apple-looks -- uikit --write    write the table
//!   … -- appkit [--write]                                                 the same for AppKit
//!   … -- uikit --mac                                                      print the values of Mac Catalyst
//!
//! On a Mac with Xcode, `tints appkit` and `tints uikit` draw the cases of the hosts in an app with a
//! tint of its own and compare the colors that change with measured/*-tints.v1.json. `--write`
//! records them, `--host HOST` takes a host (for UIKit that of Mac Catalyst) that is built already,
//! and for AppKit `--reuse` the first color as it was drawn last. The pictures of the first color
//! stay in target/*-seeded, where `gpui-pictures platform --seed #2e7d32` reads them.
use dui_native_map::foundation::fact::FactValue as F;
use std::{env, fs, path::PathBuf, process::ExitCode};

#[path = "look/appkit/mod.rs"]
mod appkit;
#[path = "look/builders/mod.rs"]
mod builders;
#[path = "look/flat.rs"]
mod flat;
#[path = "look/hosts.rs"]
mod hosts;
#[path = "look/inactive.rs"]
mod inactive;
#[path = "look/indented.rs"]
mod indented;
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
#[path = "look/tint.rs"]
mod tint;
#[path = "look/tints.rs"]
mod tints;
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
fn record_tints(look: &str, options: &[&str]) -> Result<String, String> {
    let (mut write, mut reuse, mut host) = (false, false, None);
    let mut left = options.iter();
    while let Some(option) = left.next() {
        match *option {
            "--write" => write = true,
            "--reuse" if look == "appkit" => reuse = true,
            "--host" => host = Some(*left.next().ok_or("--host names no host")?),
            option => return Err(format!("unknown options: {option}")),
        }
    }
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let mac = hosts::Mac {
        run: &hosts::run,
        scripts: &format!("{root}scripts/platforms/"),
        target: &format!("{root}target/"),
    };
    let made = match look {
        "appkit" => tints::appkit(mac, &measured("appkit")?, host, reuse)?,
        "uikit" => tints::uikit(mac, &uikit_files()?, host)?,
        _ => return Err("name a look: appkit or uikit".to_owned()),
    };
    let text = indented::document(&made)?;
    let path = folder().join(format!("measured/{look}-tints.v1.json"));
    if write {
        fs::write(&path, text).map_err(|error| error.to_string())?;
        return Ok(format!("wrote {} cases\n", made.at("cases").pairs().len()));
    }
    match text == read(path)? {
        true => Ok(format!("{look} tints: same as recorded\n")),
        false => Err(format!("{look} tints: differ from the recorded file")),
    }
}
fn run(args: &[&str]) -> Result<String, String> {
    match args {
        ["uikit", "--mac"] => written::json(&uikit::table_of_mac(&uikit_files()?)?),
        ["uikit", options @ ..] => recorded("uikit", &uikit::table(&uikit_files()?)?, options),
        ["appkit", options @ ..] => {
            recorded("appkit", &appkit::table(&measured("appkit")?)?, options)
        }
        ["tints", look, options @ ..] => record_tints(look, options),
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
    for options in [&["uikit", "--reuse"][..], &["appkit", "--host"], &["gtk"]] {
        assert!(run(&[&["tints"], options].concat()).is_err(), "{options:?}");
    }
    for look in ["appkit", "uikit"] {
        let file = format!("measured/{look}-tints");
        let tints = measured(&format!("{look}-tints")).and_then(|tints| indented::document(&tints));
        assert!(
            tints == read(folder().join(format!("{file}.v1.json"))),
            "{look}"
        );
    }
}
