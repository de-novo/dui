//! Prepare, capture, compare and publish the pinned showcase applications.
//! Chrome only runs for the explicit captures. The viewer and `dui map` never call this program.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

macro_rules! ensure {
    ($check:expr, $($message:tt)+) => {{
        let satisfied = $check;
        if !satisfied {
            return Err(format!($($message)+).into());
        }
    }};
}

mod args;
mod canvas;
mod catalog;
mod chrome;
mod command;
mod determinism;
mod files;
#[path = "../../src/json_schema/mod.rs"]
mod json_schema;
mod overview;
mod pack;
mod pages;
mod pixels;
mod prepare;
mod reconstruct;
mod reference;
mod site;
#[cfg(test)]
mod tests;

use std::{env, path::PathBuf, process::ExitCode};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const USAGE: &str = "usage: showcase COMMAND
  prepare --root DIR (--verify-only | --checkout | --build | --rebuild) [PROJECT ...]
  reference --capture --projects DIR --out DIR [--only KEY,...]
  reconstruct --capture --projects DIR --reference DIR --out DIR [--only KEY,...]
  pack --projects DIR --input DIR --out DIR [--only KEY,...] [--accept-tracked-diff SHA256 ...]
  pack --check PROJECT DIR
  pack --install ARCHIVE [--only KEY,...] < runs.json
  canvas --capture --projects DIR --out DIR --only KEY,...
  canvas (--check | --install DESTINATION) PROJECT DIR
  pixels PNG [PNG]
  site [--check]
  stage DIR [--source-only]
  export-captured-model RUN DIR HOME
  demo
  verify [--layout-only | --pages-only] SITE";

/// The two reviewed screen sizes.
const VIEWPORTS: [[u32; 2]; 2] = [[390, 844], [1440, 920]];

fn repository() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn run() -> Result {
    let args: Vec<_> = env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        return Err(USAGE.into());
    };
    match command.as_str() {
        "prepare" => prepare::run(rest),
        "reference" => reference::run(rest),
        "reconstruct" => reconstruct::run(rest),
        "pack" => pack::run(rest),
        "canvas" => canvas::run(rest),
        "pixels" => pixels::run(rest),
        "site" => site::run(rest),
        "stage" => pages::stage::run(rest),
        "demo" => pages::build::run(rest),
        "verify" => pages::verify::run(rest),
        "export-captured-model" => pages::export::run(rest),
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
