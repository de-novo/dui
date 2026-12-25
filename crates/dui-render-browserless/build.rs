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
    bundle(&esbuild, &worker, &bundled, &["--external:canvas"]);
    let license = fs::read_to_string(root.join("node_modules/jsdom/LICENSE.txt"))
        .expect("jsdom license text");
    let mut source = fs::read_to_string(&bundled).expect("bundled worker");
    source.push_str("\n/*\n");
    source.push_str(&license);
    source.push_str("\n*/\n");
    fs::write(&bundled, source).expect("write licensed browserless worker");

    let server_worker = root.join("adapters/browserless-execute/server-worker.mjs");
    let server_bundled = out_dir.join("browserless-server-worker.js");
    bundle(&esbuild, &server_worker, &server_bundled, &[]);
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
