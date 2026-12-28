//! Verify or regenerate the import-free worker module. Ordinary builds use
//! the committed result and need neither rustup nor a Wasm compilation target.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{fs, path::Path, process::Command};

#[path = "worker_rules/bindings.rs"]
mod bindings;

#[path = "../../../adapters/browserless-execute/rules/dedicated.rs"]
pub mod dedicated;
#[path = "../../../adapters/browserless-execute/rules/document.rs"]
pub mod document;
#[path = "../../../adapters/browserless-execute/rules/font.rs"]
pub mod font;
#[path = "../../../adapters/browserless-execute/rules/image.rs"]
pub mod image;
#[path = "../../../adapters/browserless-execute/rules/intersection.rs"]
pub mod intersection;
#[path = "../../../adapters/browserless-execute/rules/messages.rs"]
pub mod messages;
#[path = "../../../adapters/browserless-execute/rules/params.rs"]
pub mod params;
#[path = "../../../adapters/browserless-execute/rules/protocol.rs"]
mod protocol;
#[path = "../../../adapters/browserless-execute/rules/reflection.rs"]
pub mod reflection;
#[path = "../../../adapters/browserless-execute/rules/script.rs"]
pub mod script;
#[path = "../../../adapters/browserless-execute/rules/utf16.rs"]
pub mod utf16;

const COMPILER: &str = "1.100.1";
const SOURCE: &str = "adapters/browserless-execute/rules";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let write = match args.as_slice() {
        [] => false,
        [flag] if flag == "--write" => true,
        _ => return Err("usage: worker-rules [--write]".into()),
    };
    let source = Path::new(SOURCE);
    let target = Path::new("target");
    fs::create_dir_all(target)?;
    let output = target
        .canonicalize()?
        .join(format!("dui-worker-rules-{}.wasm", std::process::id()));
    let status = Command::new("rustup")
        .current_dir(source)
        .args([
            "run",
            COMPILER,
            "rustc",
            "--edition=2024",
            "--crate-type=cdylib",
            "--crate-name=dui_worker_rules",
            "--target=wasm32-unknown-unknown",
            "-Copt-level=s",
            "-Cpanic=abort",
            "-Cstrip=symbols",
            "-Clto=fat",
            "-Ccodegen-units=1",
            "lib.rs",
            "-o",
        ])
        .arg(&output)
        .status()?;
    if !status.success() {
        return Err(format!("install the worker compiler with rustup toolchain install {COMPILER} --profile minimal --target wasm32-unknown-unknown").into());
    }
    let bytes = fs::read(&output)?;
    fs::remove_file(&output)?;
    let codes: std::collections::BTreeMap<_, _> = params::CODES.iter().copied().collect();
    let reflection: std::collections::BTreeMap<_, _> = reflection::CODES.iter().copied().collect();
    let document: std::collections::BTreeMap<_, _> = document::CODES.iter().copied().collect();
    let images: std::collections::BTreeMap<_, _> = image::CODES.iter().copied().collect();
    let workers: std::collections::BTreeMap<_, _> = dedicated::CODES.iter().copied().collect();
    let intersection: std::collections::BTreeMap<_, _> =
        intersection::CODES.iter().copied().collect();
    let messages: std::collections::BTreeMap<_, _> = messages::CODES.iter().copied().collect();
    let encoded = serde_json::json!({
        "rustc": COMPILER, "wasm": STANDARD.encode(&bytes), "params": codes,
        "reflection": reflection, "hiddenKeyword": reflection::KEYWORD,
        "workers": workers, "workerStatus": dedicated::STATUS,
        "document": document,
        "fontDescriptors": font::INITIAL,
        "images": images,
        "mutationFields": document::mutations::FIELDS,
        "scriptTypes": script::MODULES,
        "intersection": intersection,
        "messages": messages,
    });
    let generated = format!("{}\n", serde_json::to_string_pretty(&encoded)?);
    let types = bindings::bindings(source)?;
    for (name, content) in [("compiled.json", generated), ("exports.d.mts", types)] {
        let file = source.join(name);
        if write {
            fs::write(&file, content)?;
        } else if fs::read_to_string(&file)? != content {
            return Err(format!(
                "{name} changed. Run cargo run --locked -p dui-check --example worker-rules -- --write"
            ).into());
        }
    }
    println!(
        "{} bytes of WebAssembly and matching Rust exports",
        bytes.len()
    );
    Ok(())
}
