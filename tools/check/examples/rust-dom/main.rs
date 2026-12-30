//! Tools for the DOM in Rust (`crates/dui-dom`), which only a developer build of the document
//! worker uses.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod check;
mod compare;
mod names;
mod suites;

use std::{env, fs, path::Path, process::ExitCode};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn run(arguments: &[&str]) -> Result {
    match arguments {
        ["names"] => fs::write(names::FILE, names::names()?)?,
        ["compare", app] => print!("{}", compare::run(Path::new(app))?),
        ["check", folder] => check::run(Path::new(folder), false)?,
        ["check", "--write", folder] => check::run(Path::new(folder), true)?,
        ["suites", folder] => print!("{}", suites::run(Path::new(folder))?),
        ["count", jsdom, rust] => {
            let [jsdom, rust] = [jsdom, rust].map(fs::read_to_string);
            print!("{}", suites::table(&jsdom?, &rust?).0);
        }
        _ => {
            return Err(
                "usage: rust-dom names | compare APP_FOLDER | check [--write] LOG_FOLDER | suites LOG_FOLDER | count JSDOM_LOG RUST_LOG".into(),
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// The npm dependencies of the repository have jsdom.
#[test]
fn the_names_are_those_of_jsdom() {
    // Cargo runs the tests in the package's folder.
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    env::set_current_dir(root).expect("the repository");
    let written = fs::read_to_string(names::FILE).expect("the names");
    let now = names::names().expect("the npm dependencies");
    assert!(
        written == now,
        "run cargo run -p dui-check --example rust-dom -- names"
    );
}
