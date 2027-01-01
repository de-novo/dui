//! Check the committed Vite route bridge, or regenerate it with --write.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

#[path = "wasm_bindings/mod.rs"]
mod wasm_bindings;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use std::{env, error::Error, fs, path::Path, process::Command};
use wasm_bindings::{BINDGEN, RUSTC, generate, read, repository};

#[derive(Serialize)]
struct Bridge {
    rustc: &'static str,
    bindgen: &'static str,
    glue: String,
    wasm: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let (write, checks) = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => (false, false),
        [flag] if flag == "--write" => (true, false),
        [flag] if flag == "--test" => (false, true),
        _ => return Err("usage: route-bridge [--write | --test]".into()),
    };
    let source = repository()?.join("adapters/vite/route-bridge");
    let scratch = tempfile::tempdir()?;
    let features: &[&str] = if checks { &["checks"] } else { &[] };
    generate(
        &source,
        "dui_route_bridge",
        "bridge",
        features,
        scratch.path(),
    )?;
    if checks {
        return exercise(scratch.path());
    }
    let (glue, wasm) = read(scratch.path(), "bridge")?;
    let bridge = Bridge {
        rustc: RUSTC,
        bindgen: BINDGEN,
        glue,
        wasm: STANDARD.encode(wasm),
    };
    let generated = format!("{}\n", serde_json::to_string_pretty(&bridge)?);
    let file = source.join("compiled.json");
    if write {
        fs::write(file, generated)?;
    } else if fs::read_to_string(&file)? != generated {
        return Err(format!(
            "{} changed. Run cargo run --locked -p dui-check --example route-bridge -- --write",
            file.display()
        )
        .into());
    }
    Ok(())
}

// The script only crosses the ESM boundary. Cases and assertions run in the
// compiled Rust module. Each fresh realm owns one registration table.
fn exercise(dir: &Path) -> Result<(), Box<dyn Error>> {
    fs::write(dir.join("package.json"), r#"{"type":"module"}"#)?;
    fs::write(
        dir.join("run.js"),
        concat!(
            "import {readFileSync} from 'node:fs';\n",
            "import {initSync, install, checkProbe} from './bridge.js';\n",
            "initSync({module:readFileSync('bridge_bg.wasm')});\n",
            "install();\n",
            "await checkProbe(process.argv[2]);\n"
        ),
    )?;
    for case in [
        "array-50",
        "array-20000",
        "element-50",
        "element-20000",
        "navigation",
        "route-getter-throw",
        "sparse-route-siblings",
        "same-output",
        "changed-directory",
    ] {
        if !Command::new("node")
            .current_dir(dir)
            .args(["run.js", case])
            .status()?
            .success()
        {
            return Err(format!("route bridge check failed: {case}").into());
        }
        println!("ok {case}");
    }
    let failure = Command::new("node")
        .current_dir(dir)
        .args(["run.js", "pending-timer"])
        .output()?;
    if failure.status.code() != Some(1) || failure.stderr != b"fixture failure\n" {
        return Err(format!("build did not terminate with its diagnostic: {failure:?}").into());
    }
    println!("ok pending-timer");
    Ok(())
}
