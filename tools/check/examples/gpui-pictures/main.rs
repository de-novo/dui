//! Opt-in comparisons of the pictures GPUI draws.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod audit;
mod cells;
pub mod image;
mod jobs;
mod models;
mod platform;
mod unparsed;

use std::{env, error::Error, path::Path, process::ExitCode};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

fn main() -> Result<ExitCode> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        println!("gpui-pictures stripes RUNS HOST");
        println!("gpui-pictures corners RUNS HOST_DIR");
        println!("gpui-pictures text RUNS HOST [--draw-omissions] [--tool FILE]");
        println!("{}", platform::USAGE);
        println!("gpui-pictures platform --metric-lengths [--host NAME] [OPTIONS]");
        println!("gpui-pictures sizes MODELS");
        println!("{}", platform::VALUES_USAGE);
        println!("{}", platform::VECTORS_USAGE);
        println!("{}", cells::USAGE);
        println!("{}", cells::INHERIT_USAGE);
        println!("{}", unparsed::USAGE);
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "platform"
    {
        return platform::run(&repo, options);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "values"
    {
        platform::draw_values(&repo, options)?;
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "vectors"
    {
        return platform::vectors(&repo, options);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "cells"
    {
        cells::run(&repo, options)?;
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "inherit"
    {
        cells::inherit(&repo, options)?;
        return Ok(ExitCode::SUCCESS);
    }
    if args.len() == 1 && args[0] == "unparsed" {
        unparsed::run()?;
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, models] = args.as_slice()
        && mode == "sizes"
    {
        platform::sizes(&repo, Path::new(models))?;
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, runs, host, options @ ..] = args.as_slice()
        && matches!(mode.to_str(), Some("corners" | "stripes" | "text"))
    {
        return Ok(audit::run(mode, Path::new(runs), host, options));
    }
    Err("expected a mode, see gpui-pictures --help".into())
}
