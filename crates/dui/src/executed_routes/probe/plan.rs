//! Build literal imports and export bindings in Rust. Only live JS namespaces,
//! hooks and callbacks cross into the project's module graph.
use super::RouterCandidate;
use crate::stacks::RouteExecutionSpec;
use serde_json::{Value, json};
use std::path::Path;

const BRIDGE: &str = "import * as live from './route-bindings.mjs';\nimport * as probe from './route-bindings.mjs';\n";

fn load(binding: &str, path: Option<&Path>, label: &str) -> Result<String, String> {
    let Some(path) = path else {
        return Ok(format!("const {binding} = null;\n"));
    };
    let path = path
        .to_str()
        .ok_or("route probe path is not UTF-8")?
        .replace('\\', "/");
    Ok(format!(
        "const {binding} = await live.load(probe, {}, () => import({}));\n",
        json!(label),
        json!(path)
    ))
}

fn router_exports(spec: &RouteExecutionSpec, runtime: &Value) -> String {
    let mut links = format!(
        "{BRIDGE}import * as React from {};\nprobe.configureRouter({runtime});\nconst router = live.router(ns, React, probe);\n",
        json!(spec.runtime_package)
    );
    for name in [&spec.redirect_component, &spec.route_component] {
        if !name.is_empty() {
            let key = json!(name);
            links.push_str(&format!(
                "probe.registerLibraryComponent({key}, ns[{key}]);\n"
            ));
        }
    }
    // Capture at the application's ESM boundary. Inside Wasm, adapter
    // frames can exhaust the engine's trace before the project caller.
    let component = &spec.routes_component;
    let hook = &spec.routes_hook;
    links.push_str(&format!(
        "export function {component}(props) {{ return router.routes({}, props, new Error().stack); }}\n\
         export function {hook}(routes, location) {{ return router.hook({}, routes, location, new Error().stack); }}\n",
        json!(component),json!(hook)
    ));
    for (mode, names) in [
        ("path", &spec.path_router_components),
        ("hash", &spec.hash_router_components),
    ] {
        for name in names {
            links.push_str(&format!(
                "export function {name}(props) {{ return router.component({}, '{mode}', props); }}\n",
                json!(name)
            ));
        }
    }
    for name in &spec.factories {
        links.push_str(&format!(
            "export function {name}(...args) {{ return router.factory({}, args, new Error().stack); }}\n",
            json!(name)
        ));
    }
    links
}

pub(super) fn config(
    directory: &Path,
    entry: &Path,
    root_candidate: Option<&Path>,
    candidates: &[RouterCandidate],
) -> Result<Value, String> {
    let Some((stack, spec)) = crate::stacks::route_execution_stacks().next() else {
        return Err("no route-execution stack is declared in stacks.toml".into());
    };
    let runtime = json!({
        "pathFactories": spec.path_factories,
        "hashFactories": spec.hash_factories,
        "routeComponent": spec.route_component,
    });
    let mut imports = format!(
        "{BRIDGE}import * as React from {};\nimport {{ createRoot }} from {};\nprobe.configureRouter({runtime});\n",
        json!(spec.runtime_package),
        json!(spec.dom_client_package)
    );
    imports.push_str(&load("ApplicationEntry", Some(entry), "application-entry")?);
    imports.push_str(&load(
        "RootCandidate",
        root_candidate,
        "application-root-candidate",
    )?);
    let mut registrations = String::new();
    let mut calls = String::new();
    for (index, router) in candidates.iter().enumerate() {
        let binding = format!("Router{index}");
        imports.push_str(&load(&binding, Some(&router.absolute), &router.path)?);
        registrations.push_str(&format!(
            "probe.registerModule({}, {binding});\n",
            json!(router.path)
        ));
        for export in &router.invokes {
            calls.push_str(&format!(
                "await live.invoke(probe, {binding}, {}, {});\n",
                json!(export),
                json!(format!("{}#{export}", router.path))
            ));
        }
    }
    // The runtime retains the first owner of a shared component identity.
    imports.push_str(&registrations);
    calls.push_str(
        "await live.finish(probe, React, createRoot, ApplicationEntry, RootCandidate);\n",
    );
    let react = format!(
        "{BRIDGE}const {{ lazy, wrapped }} = live.react(ns, original, probe);\nexport {{ lazy, wrapped as default }};\n"
    );
    Ok(json!({
        "imports": imports,
        "calls": calls,
        "router":{
            "stackId":stack.id,
            "packages":stack.packages,
            "primaryPackage":spec.primary_package,
            "domSubpath":spec.dom_subpath,
            "runtimePackage":spec.runtime_package,
            "domClientPackage":spec.dom_client_package,
            "factories":spec.factories,
            "redirectComponent":spec.redirect_component,
            "wrapper":router_exports(spec, &runtime),
            "react":react,
        },
        "vite":{
            "appType":"custom",
            "cacheDir":directory.join("vite-cache"),
            "clearScreen":false,
            "logLevel":"silent",
            "define":{"process.env.NODE_ENV":"\"production\""},
            "build":{
                "target":"es2022",
                "outDir":directory.join("artifact"),
                "emptyOutDir":true,
                "copyPublicDir":false,
                "sourcemap":true,
                "minify":false,
                "reportCompressedSize":false,
                "lib":{"entry":directory.join("probe-entry.mjs"),"formats":["es"]},
                "rollupOptions":{"external":[],"output":{"preserveModules":false}}
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_imports_precede_routers_and_factory_names_keep_their_owner() {
        let root = Path::new("app");
        let candidate = |name: &str, calls: &[&str]| RouterCandidate {
            path: name.into(),
            absolute: root.join(name),
            invokes: calls.iter().copied().map(str::to_owned).collect(),
        };
        let files = [
            candidate("nested/first.tsx", &["one", "two"]),
            candidate("quoted'\".ts", &["one"]),
        ];
        let data = config(Path::new("scratch"), &root.join("app.tsx"), None, &files)
            .expect("route configuration");
        let imports = data["imports"].as_str().expect("imports");
        let mut rest = imports;
        for step in [
            "const ApplicationEntry = await live.load(",
            "const RootCandidate = null;",
            "const Router0 = await live.load(",
            "const Router1 = await live.load(",
            "probe.registerModule(\"nested/first.tsx\", Router0)",
            "probe.registerModule(\"quoted'\\\".ts\", Router1)",
        ] {
            rest = rest.split_once(step).expect("ordered binding").1;
        }
        assert_eq!(
            data["calls"],
            concat!(
                "await live.invoke(probe, Router0, \"one\", \"nested/first.tsx#one\");\n",
                "await live.invoke(probe, Router0, \"two\", \"nested/first.tsx#two\");\n",
                "await live.invoke(probe, Router1, \"one\", \"quoted'\\\".ts#one\");\n",
                "await live.finish(probe, React, createRoot, ApplicationEntry, RootCandidate);\n"
            )
        );
        assert_eq!(data["vite"]["build"]["sourcemap"], true);
    }
}
