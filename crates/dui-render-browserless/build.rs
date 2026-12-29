use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    // From the environment of the run, not compiled in: worktrees that share a target folder
    // share this program, and each has to bundle its own files.
    println!("cargo:rerun-if-env-changed=CARGO_MANIFEST_DIR");
    let manifest_dir = env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let root = Path::new(&manifest_dir).join("../..");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let worker = root.join("adapters/browserless-execute/worker.mjs");
    let esbuild = root.join("node_modules/esbuild/bin/esbuild");
    // The worker is split into modules; Cargo scans the whole folder for changes.
    println!(
        "cargo:rerun-if-changed={}",
        root.join("adapters/browserless-execute").display()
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
    let bundled = out_dir.join("browserless-worker.js");
    println!("cargo:rustc-check-cfg=cfg(rust_dom)");
    println!("cargo:rerun-if-env-changed=DUI_RUST_DOM");
    if env::var_os("DUI_RUST_DOM").is_some_and(|value| value == "1") {
        rust_dom(&root, &esbuild, &out_dir, &bundled);
        return bundle_server(&root, &esbuild, &out_dir);
    }
    bundle(&esbuild, &worker, &bundled, &["--external:canvas"]);
    let license = fs::read_to_string(root.join("node_modules/jsdom/LICENSE.txt"))
        .expect("jsdom license text");
    let mut source = fs::read_to_string(&bundled).expect("bundled worker");
    source.push_str("\n/*\n");
    source.push_str(&license);
    source.push_str("\n*/\n");
    fs::write(&bundled, source).expect("write licensed browserless worker");

    bundle_server(&root, &esbuild, &out_dir);
}

/// The document worker on the DOM in Rust, for developers who set `DUI_RUST_DOM=1`. No release
/// sets it. jsdom is not reachable from this bundle.
fn rust_dom(root: &Path, esbuild: &Path, out_dir: &Path, bundled: &Path) {
    println!("cargo:rustc-cfg=rust_dom");
    for folder in ["adapters/rust-dom", "crates/dui-dom", "crates/dui-core"] {
        println!("cargo:rerun-if-changed={}", root.join(folder).display());
    }
    let target = out_dir.join("rust-dom");
    let cargo = env::var_os("CARGO").expect("CARGO");
    let status = Command::new(cargo)
        .args(["rustc", "--locked", "--release", "--package", "dui-dom"])
        .args(["--lib", "--crate-type", "cdylib"])
        .args(["--target", "wasm32-unknown-unknown", "--target-dir"])
        .arg(&target)
        // The whole document of a page stays below 64 MiB.
        .args(["--", "-Clink-arg=--max-memory=67108864"])
        .current_dir(root)
        // Those of this build are for another target.
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTFLAGS")
        .status()
        .expect("could not run cargo for the DOM in Rust");
    assert!(status.success(), "the DOM in Rust did not compile");
    let wasm = target.join("wasm32-unknown-unknown/release/dui_dom.wasm");
    let wasm = format!("--alias:dui-dom.wasm={}", wasm.display());
    let worker = root.join("adapters/rust-dom/worker.mts");
    let none = "--alias:jsdom=./no-jsdom-in-this-worker";
    bundle(
        esbuild,
        &worker,
        bundled,
        &["--loader:.wasm=binary", &wasm, none],
    );
}

fn bundle_server(root: &Path, esbuild: &Path, out_dir: &Path) {
    let server_worker = root.join("adapters/browserless-execute/server-worker.mts");
    let server_bundled = out_dir.join("browserless-server-worker.js");
    bundle(esbuild, &server_worker, &server_bundled, &[]);
}

/// Bundles one worker with everything it imports into one file.
fn bundle(esbuild: &Path, worker: &Path, output: &Path, options: &[&str]) {
    let status = Command::new(esbuild)
        .arg(worker)
        .args([
            "--bundle",
            "--platform=node",
            "--format=esm",
            // Identifiers stay: applications see the names of the platform's classes, and a
            // process that need not rename them uses 20 MiB less.
            "--minify-whitespace",
            "--minify-syntax",
            "--banner:js=import { createRequire as requireFrom } from \"node:module\"; const require = requireFrom(import.meta.url);",
            // The name of the bundle in error stacks: its path differs in every execution.
            "--footer:js=//# sourceURL=dui-runtime",
        ])
        .args(options)
        .arg(format!("--outfile={}", output.display()))
        .status()
        .expect("could not run esbuild for a browserless worker");
    assert!(status.success(), "a browserless worker bundle failed");
}
