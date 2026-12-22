use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let worker = root.join("adapters/browserless-execute/worker.mjs");
    let esbuild = root.join("node_modules/esbuild/bin/esbuild");
    println!("cargo:rerun-if-changed={}", worker.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/document-scripts.mjs")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/popover.mjs")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/remote-rules.mjs")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("rules/served-content-types.v1.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("rules/browser-window-apis.v1.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("rules/webidl-accessors.v1.json").display()
    );
    println!("cargo:rerun-if-changed={}", esbuild.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("node_modules/jsdom/LICENSE.txt").display()
    );
    assert!(
        esbuild.is_file(),
        "Install the project's browserless runtime dependencies with npm ci"
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/canvas-frame.mjs")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/clock.mjs")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/determinism.mjs")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/memory-checkpoint.mjs")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/font-urange.mjs")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute/script-effects.mjs")
            .display()
    );
    let bundled = out_dir.join("browserless-worker.js");
    let status = Command::new(&esbuild)
        .arg(&worker)
        .args([
            "--bundle",
            "--platform=node",
            "--format=esm",
            "--minify",
            "--external:canvas",
            "--banner:js=import { createRequire } from \"node:module\"; const require = createRequire(import.meta.url);",
        ])
        .arg(format!("--outfile={}", bundled.display()))
        .status()
        .expect("could not run esbuild for the browserless worker");
    assert!(status.success(), "browserless worker bundle failed");
    let license = fs::read_to_string(root.join("node_modules/jsdom/LICENSE.txt"))
        .expect("jsdom license text");
    let mut source = fs::read_to_string(&bundled).expect("bundled worker");
    source.push_str("\n/*\n");
    source.push_str(&license);
    source.push_str("\n*/\n");
    fs::write(&bundled, source).expect("write licensed browserless worker");

    let server_worker = root.join("adapters/browserless-execute/server-worker.mjs");
    println!("cargo:rerun-if-changed={}", server_worker.display());
    let server_bundled = out_dir.join("browserless-server-worker.js");
    let status = Command::new(&esbuild)
        .arg(&server_worker)
        .args([
            "--bundle",
            "--platform=node",
            "--format=esm",
            "--minify",
            "--banner:js=import { createRequire } from \"node:module\"; const require = createRequire(import.meta.url);",
        ])
        .arg(format!("--outfile={}", server_bundled.display()))
        .status()
        .expect("could not run esbuild for the browserless server worker");
    assert!(status.success(), "browserless server worker bundle failed");
}
