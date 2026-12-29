//! Runs the built screens of an app on the Rust DOM trial and on jsdom, and compares them.
//! See issue 2713. No product path uses the trial.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod compare;
#[path = "../../../../adapters/rust-dom-trial/dom/mod.rs"]
// Only its tests run here. The build compiles it to WebAssembly.
#[allow(dead_code)]
mod dom;
mod measure;
mod names;
mod profile;

pub(crate) use dui_core::html_parser;
use std::{
    env, fs,
    path::Path,
    process::{Command, ExitCode},
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Pages of 64 KiB: the whole Rust DOM of a page stays below 64 MiB.
const MEMORY: u32 = 64 << 20;

/// Compiles the DOM with the toolchain of the workspace.
fn build(out: &Path) -> Result {
    let status = Command::new("rustc")
        .args([
            "--edition=2024",
            "--crate-type=cdylib",
            "--crate-name=dui_dom_trial",
            "--target=wasm32-unknown-unknown",
            "-Copt-level=3",
            "-Cpanic=abort",
            "-Cstrip=symbols",
            "-Clto=fat",
            "-Ccodegen-units=1",
        ])
        .arg(format!("-Clink-arg=--max-memory={MEMORY}"))
        .arg("adapters/rust-dom-trial/lib.rs")
        .arg("-o")
        .arg(out)
        .status()?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| "the trial needs rustup target add wasm32-unknown-unknown".into())
}

/// Adds an entry with the flags of the shipped worker. The session and the output follow. The
/// trial's own entry, unless there is another script.
fn entry(node: &mut Command, script: Option<&Path>, wasm: &Path, root: &Path, url: &str) {
    let own = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../adapters/rust-dom-trial/entry.mts"
    );
    node.args(["--experimental-vm-modules", "--battery-saver-mode"]);
    node.args(["--max-old-space-size=288", "--no-warnings"]);
    node.arg(script.unwrap_or(Path::new(own))).arg(wasm);
    node.arg(root).arg(root.join("index.html")).arg(url);
}

fn run(arguments: &[&str]) -> Result {
    match arguments {
        ["names"] => fs::write(names::FILE, names::names()?)?,
        ["measure", app, dui, project, work, rounds @ ..] => {
            let mut apps = measure::APPS.iter();
            let app = apps.find(|other| other.name == *app).ok_or("no such app")?;
            let rounds = rounds.first().map_or(Ok(15), |rounds| rounds.parse())?;
            let [dui, project, work] = [dui, project, work].map(Path::new);
            measure::run(app, dui, project, work, rounds)?;
        }
        _ => return Err("usage: rust-dom names | measure APP DUI PROJECT WORK [ROUNDS]".into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    if let Some(done) = compare::stand_in() {
        return finish(done);
    }
    let arguments: Vec<_> = env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    finish(run(&arguments))
}
fn finish(done: Result) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
