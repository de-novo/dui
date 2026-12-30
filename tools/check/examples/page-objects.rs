//! Check the committed page objects of the browserless worker, or regenerate them with --write.
//! With --test, run pages against a build that can fail on purpose.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

#[path = "wasm_bindings/mod.rs"]
mod wasm_bindings;

use base64::{Engine, engine::general_purpose::STANDARD};
use std::{env, error::Error, fs, path::Path, process::Command};
use wasm_bindings::{BINDGEN, RUSTC, generate, read, repository};

const HEAD: &str =
    "// Generated from `src` by `page-objects`. Do not edit.\n/* oxlint-disable */\n";

fn main() -> Result<(), Box<dyn Error>> {
    let (write, checks) = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => (false, false),
        [flag] if flag == "--write" => (true, false),
        [flag] if flag == "--test" => (false, true),
        _ => return Err("usage: page-objects [--write | --test]".into()),
    };
    let source = repository()?.join("adapters/browserless-execute/page");
    let scratch = tempfile::tempdir()?;
    let features: &[&str] = if checks { &["checks"] } else { &[] };
    generate(
        &source,
        "dui_page_objects",
        "bindings",
        features,
        scratch.path(),
    )?;
    let (glue, wasm) = read(scratch.path(), "bindings")?;
    let module = serde_json::to_string_pretty(&serde_json::json!({
        "rustc": RUSTC, "bindgen": BINDGEN, "wasm": STANDARD.encode(wasm),
    }))?;
    let files = [
        ("bindings.js", format!("{HEAD}{glue}")),
        ("compiled.json", format!("{module}\n")),
    ];
    if checks {
        return exercise(scratch.path(), &files);
    }
    for (name, content) in files {
        let file = source.join(name);
        if write {
            fs::write(file, content)?;
        } else if fs::read_to_string(&file)? != content {
            return Err(format!(
                "{} changed. Run cargo run --locked -p dui-check --example page-objects -- --write",
                file.display()
            )
            .into());
        }
    }
    Ok(())
}

/// Runs pages in a copy of the worker with the build that can fail.
fn exercise(scratch: &Path, files: &[(&str, String)]) -> Result<(), Box<dyn Error>> {
    let repo = repository()?;
    for folder in ["adapters/browserless-execute", "rules"] {
        copy(&repo.join(folder), &scratch.join(folder))?;
    }
    std::os::unix::fs::symlink(repo.join("node_modules"), scratch.join("node_modules"))?;
    for (name, content) in files {
        let page = scratch.join("adapters/browserless-execute/page");
        fs::write(page.join(name), content)?;
    }
    let lost = "a call from the page did not come back";
    for (way, reason) in [
        ("panics", "a rule of ours failed"),
        ("borrowsTwice", "RefCell already borrowed"),
        ("traps", lost),
        ("overflows", lost),
        ("exhausts", lost),
    ] {
        // The page catches what it can, and must not go on with it.
        let script =
            format!("try {{ {way}(Function.prototype) }} catch {{}} document.title = 'on'");
        let report = run(scratch, &script)?;
        let failure = &report["failure"];
        let named = failure["error"]["message"]
            .as_str()
            .is_some_and(|text| text.contains(reason));
        if failure["code"] != "host-code-failed" || !named {
            return Err(format!("{way} ended with {failure}").into());
        }
        println!("ok {way}");
    }
    // A request whose handlers refer to it goes with the page's last use of it. The second page
    // holds each one in Rust, which shows that the count can see a leak.
    for (hold, alive) in [("", "0"), ("holds(request);", "500")] {
        let report = run(scratch, &COLLECT.replace("HOLD", hold))?;
        let html = report["html"].as_str().unwrap_or_default();
        if !html.contains(&format!("<title>{alive}</title>")) {
            return Err(format!("expected {alive} requests to stay: {html}").into());
        }
        println!("ok {alive} of 500 requests stay");
    }
    Ok(())
}

const COLLECT: &str = r#"
const host = fetch.constructor("return globalThis")();
const known = [];
const make = () => { for (let i = 0; i < 500; i++) {
  const request = new XMLHttpRequest();
  request.onload = request.upload.onload = () => request;
  request.open("GET", "data.json");
  request.responseType = "json";
  request.addEventListener("loadend", () => { request.response.request = request; });
  request.send();
  HOLD
  known.push(new host.WeakRef(request));
} };
make();
const collect = (turns) => setTimeout(() => {
  host.gc();
  if (turns) return collect(turns - 1);
  document.title = known.filter((request) => request.deref()).length;
}, 1);
collect(6);
"#;

fn run(scratch: &Path, script: &str) -> Result<serde_json::Value, Box<dyn Error>> {
    let site = tempfile::tempdir()?;
    let (html, out) = (site.path().join("index.html"), site.path().join("out.json"));
    let page = format!("<!doctype html><title></title><body><script>{script}</script></body>");
    fs::write(&html, page)?;
    fs::write(site.path().join("data.json"), "{}")?;
    let done = Command::new("node")
        .args(["--expose-gc", "--experimental-vm-modules"])
        .arg(scratch.join("adapters/browserless-execute/worker.mjs"))
        .arg("--document-scripts")
        .arg("--html")
        .arg(&html)
        .arg("--root")
        .arg(site.path())
        .arg("--out")
        .arg(&out)
        .output()?;
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).into());
    }
    Ok(serde_json::from_slice(&fs::read(out)?)?)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let path = entry?.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        if path.is_dir() {
            copy(&path, &to.join(name))?;
        } else {
            fs::copy(&path, to.join(name))?;
        }
    }
    Ok(())
}
