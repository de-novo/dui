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

    if env::var_os("CARGO_FEATURE_V8").is_some() {
        bundle_for_v8(&root, &esbuild, &worker, &out_dir, &license);
    }
}

/// Node's module names and the shim file that answers each in dui's V8 engine.
const NODE_SHIMS: &[(&str, &str)] = &[
    ("assert", "assert"),
    ("async_hooks", "async-hooks"),
    ("buffer", "buffer"),
    ("console", "console"),
    ("crypto", "crypto"),
    ("diagnostics_channel", "diagnostics-channel"),
    ("dns", "dns"),
    ("events", "events"),
    ("fs", "fs"),
    ("fs/promises", "fs-promises"),
    ("http", "http"),
    ("http2", "http2"),
    ("module", "module"),
    ("net", "net"),
    ("os", "os"),
    ("path", "path"),
    ("perf_hooks", "perf-hooks"),
    ("process", "process"),
    ("querystring", "querystring"),
    ("sqlite", "sqlite"),
    ("stream", "stream"),
    ("stream/web", "stream-web"),
    ("timers", "timers"),
    ("tls", "tls"),
    ("url", "url"),
    ("util", "util"),
    ("util/types", "util-types"),
    ("v8", "v8"),
    ("vm", "vm"),
    ("worker_threads", "worker-threads"),
    ("zlib", "zlib"),
];

/// The V8 engine's two files: the shims that set Node's globals, and the worker with every Node
/// module name answered by a shim. A Node name left in the worker fails the build.
fn bundle_for_v8(root: &Path, esbuild: &Path, worker: &Path, out_dir: &Path, license: &str) {
    let shims = root.join("adapters/v8-node-shims");
    println!("cargo:rerun-if-changed={}", shims.display());
    // The shims run once, before the worker, and register every module under `__duiNode`; the
    // worker's names read them from there, so that it shares their state (timers, process).
    let readers = out_dir.join("v8-node");
    fs::create_dir_all(&readers).expect("V8 shim readers folder");
    let mut aliases = Vec::new();
    for (name, file) in NODE_SHIMS {
        assert!(
            shims.join(format!("{file}.cts")).is_file(),
            "no V8 shim for node:{name}"
        );
        let reader = readers.join(format!("{file}.cjs"));
        fs::write(
            &reader,
            format!("module.exports = globalThis.__duiNode[{name:?}];\n"),
        )
        .expect("V8 shim reader");
        aliases.push(format!("--alias:node:{name}={}", reader.display()));
        aliases.push(format!("--alias:{name}={}", reader.display()));
    }
    let globals = out_dir.join("v8-node-shims.js");
    let status = Command::new(esbuild)
        .arg(shims.join("globals.cts"))
        .args([
            "--bundle",
            "--platform=neutral",
            "--format=iife",
            "--main-fields=main",
            "--minify-syntax",
        ])
        // The packages the shims bundle (readable-stream) share the shims' Buffer, events and process.
        .args(["buffer", "events", "process"].map(|name| {
            format!(
                "--alias:{name}={}",
                shims.join(format!("{name}.cts")).display()
            )
        }))
        .arg(format!("--outfile={}", globals.display()))
        .status()
        .expect("could not run esbuild for the V8 shims");
    assert!(status.success(), "the V8 shims bundle failed");

    let bundled = out_dir.join("browserless-worker-v8.js");
    // Not Node: packages with a Node build and a portable one (@exodus/bytes, lru-cache) give the
    // portable one, which needs no undocumented Buffer methods.
    let mut options: Vec<&str> = vec![
        "--external:canvas",
        "--platform=neutral",
        "--main-fields=main,module",
    ];
    options.extend(aliases.iter().map(String::as_str));
    bundle_with(esbuild, worker, &bundled, &options, false);
    let mut source = fs::read_to_string(&bundled).expect("bundled V8 worker");
    for leftover in ["from\"node:", "require(\"node:", "import(\"node:"] {
        assert!(
            !source.contains(leftover),
            "the V8 worker still imports a Node module ({leftover}...)"
        );
    }
    source.push_str("\n/*\n");
    source.push_str(license);
    source.push_str("\n*/\n");
    fs::write(&bundled, source).expect("write licensed V8 worker");
}

/// Bundles one worker with everything it imports into one file.
fn bundle(esbuild: &Path, worker: &Path, output: &Path, options: &[&str]) {
    bundle_with(esbuild, worker, output, options, true);
}

/// `node_require`: the bundle gets Node's `require` for the CommonJS parts; the V8 bundle has
/// none, since every module name is answered inside it.
fn bundle_with(esbuild: &Path, worker: &Path, output: &Path, options: &[&str], node_require: bool) {
    let mut command = Command::new(esbuild);
    command.arg(worker).args([
        "--bundle",
        "--format=esm",
        // Identifiers stay: applications see the names of the platform's classes, and a
        // process that need not rename them uses 20 MiB less.
        "--minify-whitespace",
        "--minify-syntax",
        // The name of the bundle in error stacks: its path differs in every execution.
        "--footer:js=//# sourceURL=dui-runtime",
    ]);
    if node_require {
        command.arg("--platform=node");
        command.arg("--banner:js=import { createRequire as requireFrom } from \"node:module\"; const require = requireFrom(import.meta.url);");
    }
    let status = command
        .args(options)
        .arg(format!("--outfile={}", output.display()))
        .status()
        .expect("could not run esbuild for a browserless worker");
    assert!(status.success(), "a browserless worker bundle failed");
}
