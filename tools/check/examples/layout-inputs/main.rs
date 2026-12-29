//! Offline inputs for the list marker and text measurement comparisons.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use serde::Serialize;
use std::{env, fs, path::Path, process::ExitCode};
mod markers;
mod text;
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
fn pretty(value: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}
fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let name = args.next();
    let mut args: Vec<_> = args.collect();
    let result = match name.as_deref() {
        Some("markers") if args.is_empty() || args == ["--check"] => markers::generate(
            Path::new("crates/dui-layout/tests/fixtures/list-markers"),
            !args.is_empty(),
        ),
        Some("text")
            if let Some(i) = args.iter().position(|a| a == "--out")
                && args.get(i + 1).is_some_and(|s| !s.is_empty()) =>
        {
            let out = args.remove(i + 1);
            args.remove(i);
            text::generate(Path::new(&out), &args)
        }
        _ => {
            eprintln!(
                "usage: layout-inputs markers [--check] | text --out cases.json oracle.json..."
            );
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
