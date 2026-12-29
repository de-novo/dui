//! Repository-owned viewer checker. The product invokes this executable with JSON on stdin.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod content;
mod keyboard;
mod pages;
#[cfg(test)]
mod tests;

use serde_json::{Value, json};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const RULES: &[u8] = include_bytes!("../../../../scripts/lib/audit/rules.json");

fn check(input: &Value) -> Result<Value> {
    let tree = input["renderTree"]
        .as_array()
        .filter(|tree| !tree.is_empty())
        .ok_or("missing render tree")?;
    let mut findings = Vec::new();
    let mut unverified = Vec::new();
    content::audit(input, tree, &mut findings)?;
    keyboard::audit(input, tree, &mut findings, &mut unverified)?;
    Ok(json!({"findings":findings,"unverified":unverified}))
}

// Keep the checker and rules beside the manifest, inside the trusted directory.
// A symlink back to the build directory would violate the CLI's project boundary.
fn stage(dir: &Path) -> Result<PathBuf> {
    let name = format!("viewer-check{}", env::consts::EXE_SUFFIX);
    let source = env::current_exe()?;
    let _: Value = serde_json::from_slice(RULES)?;
    fs::create_dir(dir)?;
    let manifest = dir.join("dui.json");
    fs::copy(source, dir.join(&name))?;
    fs::write(dir.join("rules.json"), RULES)?;
    fs::write(
        &manifest,
        serde_json::to_vec_pretty(&json!({
            "designSpec":"./rules.json", "plugins":[format!("./{name}")]
        }))?,
    )?;
    Ok(manifest)
}

fn run() -> Result {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            let input = serde_json::from_reader(io::stdin().lock())?;
            serde_json::to_writer(io::stdout().lock(), &check(&input)?)?;
        }
        [flag, dir] if flag == "--stage" => println!("{}", stage(Path::new(dir))?.display()),
        [flag, site, port] if flag == "--pages" => {
            let port = port.to_str().ok_or("invalid loopback port")?.parse()?;
            let summary = pages::verify(Path::new(site), port)?;
            println!("{summary}");
        }
        _ => return Err("usage: viewer-check [--stage NEW_DIR | --pages SITE PORT]".into()),
    }
    Ok(())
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
