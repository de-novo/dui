//! Opt-in comparisons with Chrome. The default dui path never runs this tool.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod alignment;
mod audit;
mod determinism;
mod geometry;
mod js;
mod missing;
mod provenance;

use std::{env, io, process::ExitCode};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const USAGE: &str =
    "usage: cargo run --locked -p dui-check --example chrome-oracle -- audit|geometry ...";

fn run(args: &[String]) -> Result<ExitCode> {
    match args.split_first() {
        Some((command, rest)) if command == "geometry" => {
            geometry::run(rest, &mut io::stdout()).map(ExitCode::from)
        }
        Some((command, rest)) if command == "audit" => {
            audit::run(rest, &mut io::stdout()).map(ExitCode::from)
        }
        Some(_) | None => {
            eprintln!("{USAGE}");
            Ok(ExitCode::from(2))
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    run(&args).unwrap_or_else(|error| {
        eprintln!("{error}");
        ExitCode::FAILURE
    })
}
