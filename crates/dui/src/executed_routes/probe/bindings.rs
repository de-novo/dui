//! Stage the generated Rust bridge. Only ESM linkage and the dynamic import
//! expression belong to the project host. Both Vite passes run in one module.
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Deserialize)]
struct Compiled<'a> {
    glue: String,
    wasm: &'a str,
}

const ARTIFACT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../adapters/vite/route-bridge/compiled.json"
));

const VITE_MODULE_RESOLUTION: &str =
    include_str!(concat!(env!("OUT_DIR"), "/vite/module-resolution.mjs"));

const HOST: &str = r#"import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import process from 'node:process';
import { resolveViteEntry } from './module-resolution.mjs';
import { buildProbe } from './bridge.mjs';
await buildProbe({execFileSync, readFileSync, writeFileSync, createRequire, join, resolve,
    pathToFileURL, resolveViteEntry, importModule: id => import(id), scratch: import.meta.dirname}, process);
"#;

/// Node loads this before anything of the project, also in its child processes and workers. Only
/// JavaScript can refresh the named exports of a built-in module.
const GUARD: &str = r#"import fs from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { keepWrites } from './bridge.mjs';
keepWrites({fs, path, fileURLToPath, tmpdir}, process.env.DUI_PROJECT, import.meta.dirname);
syncBuiltinESMExports();
"#;

pub(super) fn stage(directory: &Path) -> Result<(), String> {
    let Compiled { mut glue, wasm } = serde_json::from_str(ARTIFACT).map_err(|e| e.to_string())?;
    // Initialize synchronously, without a browser, fetch or filesystem import
    // in the application's confined built graph.
    glue.push_str(&format!(
        "\ninitSync({{module: Uint8Array.fromBase64({})}});\n",
        serde_json::json!(wasm)
    ));
    for (name, source) in [
        ("module-resolution.mjs", VITE_MODULE_RESOLUTION),
        ("bridge.mjs", glue.as_str()),
        ("build-probe.mjs", HOST),
        ("guard.mjs", GUARD),
        (
            "route-bindings.mjs",
            "import { install } from './bridge.mjs';\nexport * from './bridge.mjs';\ninstall();\n",
        ),
    ] {
        fs::write(directory.join(name), source).map_err(|e| format!("writing {name}: {e}"))?;
    }
    Ok(())
}
