//! Runs one built React screen on the Rust DOM trial and on jsdom, and compares them.
//! See issue 2713. No product path uses the trial.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod compare;
#[path = "../../../../adapters/rust-dom-trial/dom/mod.rs"]
// Only its tests run here. The build compiles it to WebAssembly.
#[allow(dead_code)]
mod dom;
mod names;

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

/// The JavaScript entry with the flags of the shipped worker. The session and the output follow.
fn entry(node: &str, wasm: &Path, root: &str, url: &str) -> Command {
    let mut command = Command::new(node);
    command.args(["--experimental-vm-modules", "--battery-saver-mode"]);
    command.args(["--max-old-space-size=288", "--no-warnings"]);
    command.arg(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../adapters/rust-dom-trial/entry.mts"
    ));
    command
        .arg(wasm)
        .args([root, &format!("{root}/index.html"), url]);
    command
}

fn run(arguments: &[&str]) -> Result {
    match arguments {
        ["names"] => fs::write(names::FILE, names::names()?)?,
        ["build", out] => build(Path::new(out))?,
        ["compare", dui, home, map, root, wasm, component, click @ ..] => {
            let screen = compare::Screen { component, click: click.first().copied() };
            let paths = [dui, home, map, root, wasm].map(Path::new);
            let [dui, home, map, root, wasm] = paths;
            let found = compare::compare(dui, home, map, root, wasm, &screen)?;
            // One node more moves the number in the id of every later node.
            let (ids, others): (Vec<_>, Vec<_>) =
                found.iter().partition(|line| line.contains("/id: "));
            println!("{} node ids differ, and {} other places", ids.len(), others.len());
            others.iter().for_each(|line| println!("{line}"));
        }
        _ => return Err("usage: rust-dom names | build OUT.wasm | compare DUI HOME MAP ROOT WASM COMPONENT [CLICK]".into()),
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
