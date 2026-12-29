//! Validate the archived Apple SDK series and compare fresh renderer output.
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
macro_rules! require {
    ($condition:expr,$reason:expr) => {
        if !($condition) {
            return Err(($reason).to_string().into());
        }
    };
}
mod metrics;
mod pictures;
mod symbols;
#[cfg(test)]
mod tests;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn evidence(name: &str) -> PathBuf {
    root().join(".github/pr-evidence").join(name)
}
fn read(path: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn write(path: impl AsRef<Path>, value: &impl serde::Serialize) -> Result {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn main() -> Result {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (command, rest) = args.split_first().ok_or("expected Apple proof command")?;
    match command.as_str() {
        "metrics" => metrics::run(rest),
        "records" => symbols::archive(),
        "check-input" => symbols::check_input(),
        "plan" => symbols::plan(),
        "compare" => pictures::compare(Path::new(rest.first().ok_or("missing picture directory")?)),
        "digest" => {
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut std::io::stdin(), &mut data)?;
            print!("{}", pictures::digest(&data));
            Ok(())
        }
        _ => Err("unknown Apple proof command".into()),
    }
}
