//! Opt-in reference capture on an already booted simulator, and offline
//! measurement of its saved screenshots. Never used by the viewer.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod capture;
mod measure;
mod picture;
mod places;
mod record;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const SCHEMES: [&str; 2] = ["light", "dark"];
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}
fn main() -> Result {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("capture") => capture::run(&root(), &args[1..]),
        Some("measure") if args.len() == 1 => measure::run(&root()),
        _ => Err("usage: ios-panels measure | capture [--only id,id] [--built] [--missing]".into()),
    }
}
