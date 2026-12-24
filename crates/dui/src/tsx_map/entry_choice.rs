//! Owns choosing the entry of a project, or saying why it is ambiguous.

use super::{
    bootstrap::bootstrap_entries,
    metadata::package_metadata_entries,
    project_files::{canonical_tsx_in_project, collect_project_tsx_files},
};
use crate::replay::io;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn conventional_candidates(root: &Path) -> Result<BTreeMap<String, PathBuf>, (u8, Value)> {
    let mut candidates = BTreeMap::new();
    for directory in [root.join("src"), root.to_path_buf()] {
        if !directory.is_dir() {
            continue;
        }
        for file in fs::read_dir(directory).map_err(io)? {
            let path = file.map_err(io)?.path();
            if let Some((rel, canonical)) = canonical_tsx_in_project(root, &path, true) {
                candidates.insert(rel, canonical);
            }
        }
    }
    Ok(candidates)
}

fn entry_selection_error(headline: &str, candidates: &[String]) -> (u8, Value) {
    let preview: Vec<&str> = candidates.iter().take(8).map(String::as_str).collect();
    let suffix = if candidates.len() > preview.len() {
        format!(", ... (+{} more)", candidates.len() - preview.len())
    } else {
        String::new()
    };
    let example = candidates
        .first()
        .map(|first| format!(", e.g. --entry {first}"))
        .unwrap_or_default();
    let reason = format!(
        "{headline} ({}{suffix}); select one with --entry <path>{example}",
        preview.join(", ")
    );
    (
        2,
        json!({
            "status": "error",
            "reason": reason,
            "candidates": candidates,
        }),
    )
}

/// Resolve a statically provable TSX application entry before falling back to a web host:
/// 1. Explicit project metadata (HTML `<script src>`, `package.json` fields, or primary bundler scripts).
/// 2. Supported DOM mount bootstrap evidence in project `.tsx` files.
/// 3. Conventional top-level `App.tsx` or a sole top-level TSX module under `src/` or project root.
///
/// Ambiguous candidate sets return an actionable `--entry` diagnostic (exit code 2).
pub(crate) fn entry(project: &Path) -> Result<Option<PathBuf>, (u8, Value)> {
    let root = project.canonicalize().map_err(io)?;

    let metadata = package_metadata_entries(&root);
    if metadata.len() == 1 {
        return Ok(metadata.into_values().next());
    }
    if metadata.len() > 1 {
        let keys: Vec<String> = metadata.into_keys().collect();
        return Err(entry_selection_error(
            "multiple TSX entry candidates declared in project metadata",
            &keys,
        ));
    }

    let bootstrap = bootstrap_entries(&root)?;
    if bootstrap.len() == 1 {
        return Ok(bootstrap.into_values().next());
    }
    if bootstrap.len() > 1 {
        let keys: Vec<String> = bootstrap.into_keys().collect();
        return Err(entry_selection_error(
            "multiple TSX bootstrap entry candidates",
            &keys,
        ));
    }

    let conventional = conventional_candidates(&root)?;
    let app: Vec<(&String, &PathBuf)> = conventional
        .iter()
        .filter(|(_, p)| p.file_name().is_some_and(|name| name == "App.tsx"))
        .collect();
    match (app.as_slice(), conventional.len()) {
        ([(_, path)], _) => Ok(Some((*path).clone())),
        (many @ [_, _, ..], _) => {
            let keys: Vec<String> = many.iter().map(|(k, _)| (*k).clone()).collect();
            Err(entry_selection_error(
                "multiple TSX entry candidates",
                &keys,
            ))
        }
        ([], 1) => Ok(conventional.into_values().next()),
        ([], 0) => Ok(None),
        ([], _) => {
            let keys: Vec<String> = conventional.into_keys().collect();
            Err(entry_selection_error(
                "multiple TSX entry candidates",
                &keys,
            ))
        }
    }
}

/// Before a non-Vite project falls back to Vite host discovery and fails demanding Vite,
/// surface any project `.tsx` files with an actionable `--entry` diagnostic instead of guessing.
pub(crate) fn unproven_entry_diagnostic(
    project: &Path,
) -> Result<Option<(u8, Value)>, (u8, Value)> {
    let root = project.canonicalize().map_err(io)?;
    let tsx_files = collect_project_tsx_files(&root)?;
    if tsx_files.is_empty() {
        return Ok(None);
    }
    let keys: Vec<String> = tsx_files.into_keys().collect();
    Ok(Some(entry_selection_error(
        "no statically provable TSX application entry found",
        &keys,
    )))
}

#[cfg(test)]
mod tests {
    use super::entry;
    use crate::tsx_map::{
        project_files::project_relative_entry, projection::project_model, test_support::write_file,
    };
    use serde_json::json;
    use std::path::Path;

    fn rel_entry(project: &Path) -> Option<String> {
        entry(project)
            .expect("entry should succeed")
            .and_then(|path| project_relative_entry(project, &path))
    }

    #[test]
    fn resolves_package_metadata_and_bundler_scripts() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_file(
            dir.path(),
            "package.json",
            r#"{
              "private": true,
              "scripts": {
                "build": "./node_modules/typescript/bin/tsc -p ./js/ && node ./node_modules/browserify/bin/cmd ./js/app.js -o ./js/bundle.js",
                "start": "node ./serve.js"
              }
            }"#,
        );
        write_file(
            dir.path(),
            "index.html",
            r#"<script src="js/bundle.js"></script>"#,
        );
        write_file(dir.path(), "serve.js", "console.log('serve');");
        write_file(
            dir.path(),
            "js/tsconfig.json",
            r#"{"compilerOptions":{"jsx":"react"}}"#,
        );
        write_file(
            dir.path(),
            "js/app.tsx",
            "export function App(){return <main/>;}",
        );
        write_file(
            dir.path(),
            "js/footer.tsx",
            "export function Footer(){return <footer/>;}",
        );
        write_file(
            dir.path(),
            "js/todoItem.tsx",
            "export function Item(){return <li/>;}",
        );
        assert_eq!(rel_entry(dir.path()).as_deref(), Some("js/app.tsx"));

        // tsconfig outDir -> rootDir mapping even before build emits dist/app.js.
        let outdir = tempfile::tempdir().expect("tempdir");
        write_file(
            outdir.path(),
            "package.json",
            r#"{"scripts":{"build":"tsc && browserify -t [ babelify --presets [ react ] ] dist/app.js > dist/bundle.js"}}"#,
        );
        write_file(
            outdir.path(),
            "tsconfig.json",
            r#"{
              // JSONC comment and trailing comma
              "compilerOptions": {
                "rootDir": "client",
                "outDir": "dist",
              },
            }"#,
        );
        write_file(
            outdir.path(),
            "client/app.tsx",
            "export function App(){return <main/>;}",
        );
        write_file(
            outdir.path(),
            "client/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(rel_entry(outdir.path()).as_deref(), Some("client/app.tsx"));

        // Explicit package.json `source` field and esbuild / rollup / webpack scripts.
        let pkg_source = tempfile::tempdir().expect("tempdir");
        write_file(
            pkg_source.path(),
            "package.json",
            r#"{"source":"web/root.tsx"}"#,
        );
        write_file(
            pkg_source.path(),
            "web/root.tsx",
            "export function Root(){return <main/>;}",
        );
        write_file(
            pkg_source.path(),
            "web/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(
            rel_entry(pkg_source.path()).as_deref(),
            Some("web/root.tsx")
        );

        let esbuild = tempfile::tempdir().expect("tempdir");
        write_file(
            esbuild.path(),
            "package.json",
            r#"{"scripts":{"build":"NODE_ENV=production npx esbuild web/main.tsx --bundle --outfile=public/app.js"}}"#,
        );
        write_file(
            esbuild.path(),
            "web/main.tsx",
            "export function Main(){return <main/>;}",
        );
        write_file(
            esbuild.path(),
            "web/aux.tsx",
            "export function Aux(){return <aside/>;}",
        );
        assert_eq!(rel_entry(esbuild.path()).as_deref(), Some("web/main.tsx"));

        let rollup = tempfile::tempdir().expect("tempdir");
        write_file(
            rollup.path(),
            "package.json",
            r#"{"scripts":{"bundle":"rollup -i client/root.tsx -f es -o dist/bundle.js"}}"#,
        );
        write_file(
            rollup.path(),
            "client/root.tsx",
            "export function Root(){return <main/>;}",
        );
        write_file(
            rollup.path(),
            "client/extra.tsx",
            "export function Extra(){return <div/>;}",
        );
        assert_eq!(rel_entry(rollup.path()).as_deref(), Some("client/root.tsx"));

        let webpack = tempfile::tempdir().expect("tempdir");
        write_file(
            webpack.path(),
            "package.json",
            r#"{"scripts":{"build":"webpack build --mode production --entry ./ui/start.tsx -o dist"}}"#,
        );
        write_file(
            webpack.path(),
            "ui/start.tsx",
            "export function Start(){return <main/>;}",
        );
        write_file(
            webpack.path(),
            "ui/part.tsx",
            "export function Part(){return <div/>;}",
        );
        assert_eq!(rel_entry(webpack.path()).as_deref(), Some("ui/start.tsx"));

        let parcel = tempfile::tempdir().expect("tempdir");
        write_file(
            parcel.path(),
            "package.json",
            r#"{"scripts":{"build":"parcel build web/index.html --dist-dir dist"}}"#,
        );
        write_file(
            parcel.path(),
            "web/index.html",
            r#"<!doctype html><script type="module" src="./entry.tsx"></script>"#,
        );
        write_file(
            parcel.path(),
            "web/entry.tsx",
            "export function Entry(){return <main/>;}",
        );
        write_file(
            parcel.path(),
            "web/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(rel_entry(parcel.path()).as_deref(), Some("web/entry.tsx"));
    }

    #[test]
    fn resolves_html_script_module_and_ignores_comments_and_external_scripts() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_file(
            dir.path(),
            "index.html",
            r#"<!doctype html>
            <html><body>
              <!-- <script type="module" src="/client/commented.tsx"></script> -->
              <script src="https://cdn.example.com/lib.tsx"></script>
              <script src="node_modules/pkg/entry.tsx"></script>
              <script type="module" src="/client/entry.tsx?v=1"></script>
            </body></html>"#,
        );
        write_file(
            dir.path(),
            "client/entry.tsx",
            "export function Entry(){return <main/>;}",
        );
        write_file(
            dir.path(),
            "client/commented.tsx",
            "export function Fake(){return <div/>;}",
        );
        write_file(
            dir.path(),
            "node_modules/pkg/entry.tsx",
            "export function Vendor(){return <div/>;}",
        );
        assert_eq!(rel_entry(dir.path()).as_deref(), Some("client/entry.tsx"));

        let public_dir = tempfile::tempdir().expect("tempdir");
        write_file(
            public_dir.path(),
            "public/index.html",
            r#"<!doctype html><script type="module" src="/app/start.tsx"></script>"#,
        );
        write_file(
            public_dir.path(),
            "app/start.tsx",
            "export function Start(){return <main/>;}",
        );
        write_file(
            public_dir.path(),
            "app/part.tsx",
            "export function Part(){return <div/>;}",
        );
        assert_eq!(
            rel_entry(public_dir.path()).as_deref(),
            Some("app/start.tsx")
        );
    }

    #[test]
    fn resolves_supported_bootstrap_evidence_without_project_metadata() {
        let legacy = tempfile::tempdir().expect("tempdir");
        write_file(
            legacy.path(),
            "js/app.tsx",
            r#"import * as React from "react";
            import * as ReactDOM from "react-dom";
            class App extends React.Component { render() { return <main />; } }
            function render() { ReactDOM.render(<App />, document.body); }
            render();"#,
        );
        write_file(
            legacy.path(),
            "js/todoItem.tsx",
            r#"import * as ReactDOM from "react-dom";
            export function TodoItem() {
              const el = ReactDOM.findDOMNode(null);
              return <li>{String(el)}</li>;
            }"#,
        );
        write_file(
            legacy.path(),
            "js/footer.tsx",
            "export function Footer() { return <footer />; }",
        );
        assert_eq!(rel_entry(legacy.path()).as_deref(), Some("js/app.tsx"));

        let modern = tempfile::tempdir().expect("tempdir");
        write_file(
            modern.path(),
            "web/boot.tsx",
            r#"import { createRoot as makeRoot } from "react-dom/client";
            import { Page } from "./page";
            makeRoot(document.getElementById("root")!).render(<Page />);"#,
        );
        write_file(
            modern.path(),
            "web/page.tsx",
            "export function Page(){return <main/>;}",
        );
        assert_eq!(rel_entry(modern.path()).as_deref(), Some("web/boot.tsx"));

        let cjs = tempfile::tempdir().expect("tempdir");
        write_file(
            cjs.path(),
            "client/entry.tsx",
            r#"const ReactDOM = require("react-dom");
            ReactDOM.hydrate(<main />, document.body);"#,
        );
        write_file(
            cjs.path(),
            "client/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(rel_entry(cjs.path()).as_deref(), Some("client/entry.tsx"));

        let ts_import_eq = tempfile::tempdir().expect("tempdir");
        write_file(
            ts_import_eq.path(),
            "client/entry.tsx",
            r#"import ReactDOM = require("react-dom");
            ReactDOM.render(<main />, document.body);"#,
        );
        write_file(
            ts_import_eq.path(),
            "client/other.tsx",
            "export function Other(){return <div/>;}",
        );
        assert_eq!(
            rel_entry(ts_import_eq.path()).as_deref(),
            Some("client/entry.tsx")
        );

        let ambient = tempfile::tempdir().expect("tempdir");
        write_file(
            ambient.path(),
            "js/global_boot.tsx",
            r#"declare var ReactDOM: { render(el: unknown, target: unknown): void };
            ReactDOM.render(<main />, document.body);"#,
        );
        write_file(
            ambient.path(),
            "js/helper.tsx",
            "export function Helper(){return <div/>;}",
        );
        assert_eq!(
            rel_entry(ambient.path()).as_deref(),
            Some("js/global_boot.tsx")
        );

        let preact = tempfile::tempdir().expect("tempdir");
        write_file(
            preact.path(),
            "ui/main.tsx",
            r#"import { render } from "preact";
            render(<main />, document.body);"#,
        );
        write_file(
            preact.path(),
            "ui/card.tsx",
            "export function Card(){return <div/>;}",
        );
        assert_eq!(rel_entry(preact.path()).as_deref(), Some("ui/main.tsx"));
    }

    #[test]
    fn reports_actionable_entry_diagnostics_when_ambiguous() {
        // 1. Multiple bootstrap entries (even when index.html exists).
        let multi_boot = tempfile::tempdir().expect("tempdir");
        write_file(
            multi_boot.path(),
            "index.html",
            "<!doctype html><div id='root'></div>",
        );
        write_file(
            multi_boot.path(),
            "js/app.tsx",
            r#"import { createRoot } from "react-dom/client";
            createRoot(document.getElementById("root")!).render(<main/>);"#,
        );
        write_file(
            multi_boot.path(),
            "js/admin.tsx",
            r#"import * as ReactDOM from "react-dom";
            ReactDOM.render(<main/>, document.body);"#,
        );
        let (code, body) = entry(multi_boot.path()).expect_err("ambiguous bootstrap");
        assert_eq!(code, 2);
        assert_eq!(body["candidates"], json!(["js/admin.tsx", "js/app.tsx"]));
        let reason = body["reason"].as_str().expect("reason");
        assert!(reason.contains("--entry"));
        assert!(reason.contains("js/admin.tsx"));
        assert!(reason.contains("js/app.tsx"));

        // 2. Multiple metadata entries.
        let multi_meta = tempfile::tempdir().expect("tempdir");
        write_file(
            multi_meta.path(),
            "index.html",
            r#"<script type="module" src="/web/a.tsx"></script><script type="module" src="/web/b.tsx"></script>"#,
        );
        write_file(
            multi_meta.path(),
            "web/a.tsx",
            "export function A(){return <main/>;}",
        );
        write_file(
            multi_meta.path(),
            "web/b.tsx",
            "export function B(){return <main/>;}",
        );
        let (code, body) = entry(multi_meta.path()).expect_err("ambiguous metadata");
        assert_eq!(code, 2);
        assert_eq!(body["candidates"], json!(["web/a.tsx", "web/b.tsx"]));
        assert!(body["reason"].as_str().expect("reason").contains("--entry"));

        // 3. Multiple conventional top-level entries.
        let multi_conv = tempfile::tempdir().expect("tempdir");
        write_file(
            multi_conv.path(),
            "src/Home.tsx",
            "export function Home(){return <main/>;}",
        );
        write_file(
            multi_conv.path(),
            "src/Settings.tsx",
            "export function Settings(){return <main/>;}",
        );
        let (code, body) = entry(multi_conv.path()).expect_err("ambiguous conventional");
        assert_eq!(code, 2);
        assert_eq!(
            body["candidates"],
            json!(["src/Home.tsx", "src/Settings.tsx"])
        );
        assert!(body["reason"].as_str().expect("reason").contains("--entry"));
    }

    #[test]
    fn negative_controls_reject_unrelated_tsx_and_false_bootstrap_lookalikes() {
        let dir = tempfile::tempdir().expect("tempdir");
        write_file(dir.path(), "index.html", "<!doctype html><h1>Static</h1>");
        write_file(
            dir.path(),
            "package.json",
            r#"{"scripts":{"start":"node ./serve.js","test":"jest js/fake.tsx"}}"#,
        );
        write_file(dir.path(), "serve.js", "console.log('hi');");
        // Plain component in subdirectory without bootstrap or metadata.
        write_file(
            dir.path(),
            "docs/Snippet.tsx",
            "export function Snippet(){return <p>Hi</p>;}",
        );
        // ReactDOM non-mount APIs (findDOMNode, createPortal).
        write_file(
            dir.path(),
            "js/portal.tsx",
            r#"import * as ReactDOM from "react-dom";
            export function Portal() { return ReactDOM.createPortal(<div/>, document.body); }"#,
        );
        // Testing library render, not react-dom.
        write_file(
            dir.path(),
            "js/testing.tsx",
            r#"import { render } from "@testing-library/react";
            export function run() { render(<div/>); }"#,
        );
        // Commented-out and string-literal bootstrap.
        write_file(
            dir.path(),
            "js/commented.tsx",
            r#"// import * as ReactDOM from "react-dom";
            // ReactDOM.render(<div/>, document.body);
            export const doc = "createRoot(el).render(<App />)";"#,
        );
        // Type-only import.
        write_file(
            dir.path(),
            "js/types_only.tsx",
            r#"import type * as ReactDOM from "react-dom";
            export type R = typeof ReactDOM;"#,
        );
        // Shadowed local render function and parameter.
        write_file(
            dir.path(),
            "js/shadowed.tsx",
            r#"import { render } from "react-dom";
            export function run(render: (a: unknown, b: unknown) => void) {
              render(<div/>, document.body);
            }
            export function runLocal() {
              const render = (a: unknown, b: unknown) => [a, b];
              render(<div/>, document.body);
            }"#,
        );
        // Test and story files calling real createRoot must be excluded.
        write_file(
            dir.path(),
            "js/app.test.tsx",
            r#"import { createRoot } from "react-dom/client";
            createRoot(document.body).render(<div/>);"#,
        );
        write_file(
            dir.path(),
            "__tests__/boot.tsx",
            r#"import { createRoot } from "react-dom/client";
            createRoot(document.body).render(<div/>);"#,
        );
        write_file(
            dir.path(),
            "dist/app.tsx",
            r#"import { createRoot } from "react-dom/client";
            createRoot(document.body).render(<div/>);"#,
        );

        assert_eq!(rel_entry(dir.path()), None);

        // Same-stem `.ts` present next to `.js` prevents mis-resolving to `.tsx`.
        let ts_conflict = tempfile::tempdir().expect("tempdir");
        write_file(
            ts_conflict.path(),
            "package.json",
            r#"{"scripts":{"build":"browserify ./js/app.js -o ./js/bundle.js"}}"#,
        );
        write_file(ts_conflict.path(), "js/app.ts", "export const x = 1;");
        write_file(
            ts_conflict.path(),
            "js/app.tsx",
            "export function App(){return <main/>;}",
        );
        assert_eq!(rel_entry(ts_conflict.path()), None);
    }

    #[test]
    fn project_model_surfaces_bootstrap_mounted_screens_and_keeps_dynamic_unknown() {
        let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root");

        // 1. `fixtures/typed-api` with `--entry main.tsx` discovers `Shelf`.
        let typed_api = workspace_root.join("fixtures/typed-api");
        let typed_model =
            dui_lang_typescript::extract(&typed_api, Path::new("main.tsx")).expect("typed-api");
        let typed_proj = project_model(&typed_model);
        assert_eq!(typed_proj.discovery["declared"], 1);
        assert_eq!(typed_proj.nodes.len(), 1);
        assert_eq!(typed_proj.nodes[0]["name"], "Shelf");
        assert_eq!(typed_proj.nodes[0]["component"], "main.tsx#Shelf");

        // 2. Vite-style `src/main.tsx` mounting imported `<App />` inside `<StrictMode>`.
        let vite = tempfile::tempdir().expect("vite project");
        write_file(
            vite.path(),
            "index.html",
            r#"<!doctype html><html><body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body></html>"#,
        );
        write_file(
            vite.path(),
            "src/App.tsx",
            "export default function App() { return <main><h1>Hello</h1></main>; }",
        );
        write_file(
            vite.path(),
            "src/main.tsx",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App.tsx";
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
"#,
        );
        assert_eq!(rel_entry(vite.path()).as_deref(), Some("src/main.tsx"));
        let vite_model =
            dui_lang_typescript::extract(vite.path(), Path::new("src/main.tsx")).expect("vite");
        let vite_proj = project_model(&vite_model);
        assert_eq!(vite_proj.discovery["declared"], 1);
        assert_eq!(vite_proj.nodes.len(), 1);
        assert_eq!(vite_proj.nodes[0]["name"], "App");
        assert_eq!(vite_proj.nodes[0]["component"], "src/App.tsx#App");

        // 3. Dynamic mount stays unknown without inventing screens.
        let dynamic = tempfile::tempdir().expect("dynamic project");
        write_file(
            dynamic.path(),
            "src/App.tsx",
            "export default function App() { return <main><h1>Hello</h1></main>; }",
        );
        write_file(
            dynamic.path(),
            "src/main.tsx",
            r#"import { createRoot } from "react-dom/client";
declare function chooseRoot(): JSX.Element;
createRoot(document.getElementById("root")!).render(chooseRoot());
"#,
        );
        let dynamic_model = dui_lang_typescript::extract(dynamic.path(), Path::new("src/main.tsx"))
            .expect("dynamic");
        let dynamic_proj = project_model(&dynamic_model);
        assert_eq!(dynamic_proj.discovery["declared"], 0);
        assert!(dynamic_proj.nodes.is_empty());
    }
}
