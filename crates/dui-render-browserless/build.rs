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
    // The client worker in three files: its entry, the entry of a worker that waits for its page
    // (host/waiting-worker.mts), and what both share: the DOM engine and its libraries.
    let client = out_dir.join("browserless-worker");
    let _ = fs::remove_dir_all(&client);
    let waiting = root.join("adapters/browserless-execute/host/waiting-worker.mts");
    bundle_split(&esbuild, &[&worker, &waiting], &client);
    let mut files: Vec<String> = fs::read_dir(&client)
        .expect("bundled client worker")
        .map(|entry| {
            entry
                .expect("bundle entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    files.sort();
    assert_eq!(
        files,
        ["runtime.js", "waiting-worker.js", "worker.js"],
        "the client worker bundle must be these three files"
    );
    let license = fs::read_to_string(root.join("node_modules/jsdom/LICENSE.txt"))
        .expect("jsdom license text");
    let runtime = client.join("runtime.js");
    let mut source = fs::read_to_string(&runtime).expect("bundled runtime");
    source.push_str("\n/*\n");
    source.push_str(&license);
    source.push_str("\n*/\n");
    fs::write(&runtime, source).expect("write licensed browserless runtime");

    let server_worker = root.join("adapters/browserless-execute/server-worker.mjs");
    let server_bundled = out_dir.join("browserless-server-worker.js");
    bundle(&esbuild, &server_worker, &server_bundled, &[]);
}

/// Bundles one worker with everything it imports into one file.
fn bundle(esbuild: &Path, worker: &Path, output: &Path, options: &[&str]) {
    let output = format!("--outfile={}", output.display());
    run_esbuild(esbuild, &[worker], &[options, &[output.as_str()]].concat());
}

/// Bundles the entries into `folder`, with what they share in `runtime.js`.
fn bundle_split(esbuild: &Path, entries: &[&Path], folder: &Path) {
    let folder = format!("--outdir={}", folder.display());
    run_esbuild(
        esbuild,
        entries,
        &[
            "--external:canvas",
            "--splitting",
            "--entry-names=[name]",
            "--chunk-names=runtime",
            folder.as_str(),
        ],
    );
}

fn run_esbuild(esbuild: &Path, entries: &[&Path], options: &[&str]) {
    let status = Command::new(esbuild)
        .args(entries)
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
        .status()
        .expect("could not run esbuild for a browserless worker");
    assert!(status.success(), "a browserless worker bundle failed");
}
