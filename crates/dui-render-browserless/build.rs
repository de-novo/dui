use std::{
    env,
    ffi::OsString,
    fs,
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
    let crates = [
        "crates/dui-dom",
        "crates/dui-core",
        "crates/dui-css",
        "rules",
    ];
    for folder in ["adapters/rust-dom"].into_iter().chain(crates) {
        println!("cargo:rerun-if-changed={}", root.join(folder).display());
    }
    require_wasm_tools();
    let target = out_dir.join("rust-dom");
    let cargo = env::var_os("CARGO").expect("CARGO");
    let status = Command::new(cargo)
        .args(["build", "--locked", "--profile", "document"])
        .args(["--features", "dom", "--target", WASM, "--target-dir"])
        .arg(&target)
        .current_dir(root.join("adapters/browserless-execute/page"))
        // Those of this build are for another target.
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTFLAGS")
        // Clippy's compiler would leave the code without optimization.
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .status()
        .expect("could not run cargo for the DOM in Rust");
    assert!(status.success(), "the DOM in Rust did not compile");
    let stage = out_dir.join("rust-dom-worker");
    let jsdom = stage_worker(root, &stage);
    let page = stage.join("adapters/browserless-execute/page");
    let status = Command::new("wasm-bindgen")
        // The bundler's form leaves the module to `objects.mts`, which also makes the document.
        .args(["--target", "bundler", "--no-typescript"])
        .args(["--remove-name-section", "--remove-producers-section"])
        .args(["--out-name", "bindings", "--out-dir"])
        .arg(&page)
        .arg(target.join(WASM).join("document/dui_page_objects.wasm"))
        .status()
        .expect("could not run wasm-bindgen");
    assert!(
        status.success(),
        "wasm-bindgen refused the module of the page"
    );
    let objects = stage.join("adapters/rust-dom/objects.mts");
    write(
        &stage.join("adapters/browserless-execute/host/page-objects.mts"),
        &format!(
            "import {{ usePageObjects }} from {:?};\n\
             import * as bindings from \"../page/bindings_bg.js\";\n\
             usePageObjects(bindings);\n\
             export * from \"../page/bindings_bg.js\";\n",
            objects.display().to_string()
        ),
    );
    let wasm = page.join("bindings_bg.wasm");
    let wasm = format!("--alias:dui-dom.wasm={}", wasm.display());
    let v8 = stage.join("adapters/rust-dom/engine/v8.mts");
    bundle(
        esbuild,
        &stage.join("adapters/browserless-execute/worker.mjs"),
        bundled,
        &[
            "--loader:.wasm=binary",
            &wasm,
            &format!("--alias:jsdom={}", jsdom.display()),
            &format!("--alias:node:v8={}", v8.display()),
        ],
    );
}

const WASM: &str = "wasm32-unknown-unknown";
/// Has to be the version of the crate in `adapters/browserless-execute/page/Cargo.toml`.
const BINDGEN: &str = "0.2.130";

/// Stops the build with one line when it cannot make the module.
fn require_wasm_tools() {
    let answer = |program: OsString, args: &[&str]| {
        let output = Command::new(program).args(args).output().ok()?;
        String::from_utf8(output.stdout).ok()
    };
    let rustc = env::var_os("RUSTC").expect("RUSTC");
    let has_target = answer(rustc, &["--print", "target-libdir", "--target", WASM])
        .is_some_and(|folder| Path::new(folder.trim()).is_dir());
    let has_bindgen = answer("wasm-bindgen".into(), &["--version"])
        .is_some_and(|version| version.trim() == format!("wasm-bindgen {BINDGEN}"));
    if !has_target || !has_bindgen {
        let state = |found| if found { "found" } else { "missing" };
        println!(
            "cargo::error=DUI_RUST_DOM=1 needs the Rust target {WASM} ({}: rustup target add {WASM}) \
             and wasm-bindgen {BINDGEN} ({}: cargo install --locked wasm-bindgen-cli --version {BINDGEN})",
            state(has_target),
            state(has_bindgen)
        );
        std::process::exit(1);
    }
}

/// The files of the worker that work inside jsdom. `adapters/rust-dom/replaced.mts` stands in for
/// them. All others run on both documents as they are.
const REPLACED: &[&str] = &[
    "dedicated/events.mts",
    "fonts/font-descriptors.mts",
    "host/attributes.mts",
    "host/email-input.mts",
    "host/form-data.mts",
    "host/frame-lifetime.mts",
    "host/frames.mjs",
    "host/media-ranges.mts",
    "host/observer-events.mts",
    "host/observers.mts",
    "host/range-input.mts",
    "popover.mts",
    "scripts/blob-mode.mts",
    "style/window-facts/color-schemes.mts",
    "style/window-facts/computed-styles.mts",
    "style/window-facts/match-media.mts",
    "style/window-facts/media-answers.mts",
    "time/focus-host.mts",
];
/// The files of jsdom that the other files import, and what answers in `adapters/rust-dom/engine`.
/// The bundler stops with the name of a file that is not here.
const ANSWERED: &[(&str, &str)] = &[
    ("generated/idl/utils", "utils"),
    ("jsdom/living/css/StyleSheetList-impl", "implementation"),
    ("jsdom/living/events/Event-impl", "implementation"),
    ("jsdom/living/helpers/custom-elements", "reactions"),
    ("jsdom/living/helpers/events", "events"),
    ("jsdom/living/navigator/Navigator-impl", "implementation"),
    ("jsdom/living/nodes/Document-impl", "implementation"),
    ("jsdom/living/nodes/HTMLInputElement-impl", "implementation"),
    ("jsdom/living/nodes/HTMLStyleElement-impl", "implementation"),
    ("jsdom/living/window/environment", "environment"),
];
const INTERFACES: &[&str] = &[
    "AbortController",
    "AbortSignal",
    "Blob",
    "DOMException",
    "Document",
    "Element",
    "ErrorEvent",
    "Event",
    "EventTarget",
    "File",
    "FormData",
    "HTMLElement",
    "MessageEvent",
    "PromiseRejectionEvent",
    "Text",
];

/// Copies the worker to a folder of its own, where other files stand in for some of it and for
/// jsdom. Answers the folder that is jsdom there.
fn stage_worker(root: &Path, stage: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(stage);
    for folder in ["adapters/browserless-execute", "adapters/rust-dom", "rules"] {
        copy(&root.join(folder), &stage.join(folder));
    }
    let own = stage.join("adapters/rust-dom");
    for path in REPLACED {
        let place = stage.join("adapters/browserless-execute").join(path);
        assert!(place.is_file(), "the worker has no {path}");
        let source = own.join("replaced.mts");
        write(
            &place,
            &format!("export * from {:?};\n", source.display().to_string()),
        );
    }
    let engine = |name: &str| format!("{:?}", own.join("engine").join(name).display().to_string());
    let jsdom = stage.join("jsdom");
    let entry = engine("entry.mts");
    write(
        &jsdom.join("index.js"),
        &format!("export * from {entry};\n"),
    );
    for (path, name) in ANSWERED {
        let from = engine(&format!("{name}.mts"));
        let text = format!("export * from {from};\nexport {{ default }} from {from};\n");
        write(&jsdom.join(format!("lib/{path}.js")), &text);
    }
    for name in INTERFACES {
        let from = engine("interfaces.mts");
        let text = format!("import {{ idl }} from {from};\nexport default idl({name:?});\n");
        write(&jsdom.join(format!("lib/generated/idl/{name}.js")), &text);
    }
    let errors = jsdom.join("lib/jsdom/living/helpers/runtime-script-errors.js");
    let from = engine("events.mts");
    write(
        &errors,
        &format!("export {{ reportException as default }} from {from};\n"),
    );
    jsdom
}
fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a folder")).expect("create a folder");
    fs::write(path, text).expect("write a file of the worker");
}
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create a folder");
    for entry in fs::read_dir(from).expect("a folder of the worker") {
        let path = entry.expect("a file of the worker").path();
        let to = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            copy(&path, &to);
        } else if path.extension().is_some_and(|kind| kind != "rs") {
            fs::copy(&path, to).expect("copy a file of the worker");
        }
    }
}

fn bundle_server(root: &Path, esbuild: &Path, out_dir: &Path) {
    let server_worker = root.join("adapters/browserless-execute/server-worker.mts");
    let server_bundled = out_dir.join("browserless-server-worker.js");
    bundle(esbuild, &server_worker, &server_bundled, &[]);
}

/// Bundles one worker with everything it imports into one file.
fn bundle(esbuild: &Path, worker: &Path, output: &Path, options: &[&str]) {
    let modules = esbuild
        .ancestors()
        .nth(3)
        .expect("the folder of the packages");
    let status = Command::new(esbuild)
        .env("NODE_PATH", modules)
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
