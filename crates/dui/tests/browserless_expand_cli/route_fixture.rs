//! Fixture projects with routes, sessions and requests.

use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) fn write_route_inventory_shell_fixture(
    root: &Path,
    angular_json: &str,
    shell_rel: Option<&str>,
    module_js: &str,
    routes_and_components: &[(&str, &str, &str)],
    base_href: &str,
) -> PathBuf {
    let project = root.join("project");
    fs::create_dir_all(project.join("src/app")).expect("src/app");
    fs::write(project.join("angular.json"), angular_json).expect("angular.json");
    if let Some(shell_rel) = shell_rel {
        let shell_path = project.join(shell_rel);
        let shell_dir = shell_path.parent().expect("shell parent");
        fs::create_dir_all(shell_dir).expect("shell dir");
        fs::write(shell_dir.join("setup.js"), "export const ready = true;\n").expect("setup.js");
        fs::write(shell_dir.join("main.js"), module_js).expect("main.js");
        fs::write(
            &shell_path,
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><base href="{base_href}"><title>Shell Fixture</title></head><body><app-root><div class="loading">Loading...</div></app-root><script type="module" src="setup.js"></script><script type="module" src="main.js"></script></body></html>"#
            ),
        )
        .expect("shell html");
    }
    let mut files = Vec::new();
    let mut screens = Vec::new();
    let mut components = Vec::new();
    for (route, file_rel, export_name) in routes_and_components {
        let file_path = project.join(file_rel);
        fs::create_dir_all(file_path.parent().expect("component dir")).expect("comp dir");
        fs::write(&file_path, format!("export class {export_name} {{}}\n"))
            .expect("component file");
        let loc =
            serde_json::json!({"file": file_rel, "line": 1, "column": 1, "start": 0, "end": 0});
        let comp_id = format!("{file_rel}#{export_name}");
        files.push(serde_json::json!({
            "path": file_rel,
            "language": "typescript",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "imports": []
        }));
        let is_template = route.contains(':') || route.contains('[');
        let mut screen = serde_json::json!({
            "id": format!("route:{route}"),
            "name": export_name,
            "component": comp_id,
            "origin": "syntax",
            "location": loc,
        });
        if is_template {
            screen["routeTemplate"] = serde_json::json!(route);
        } else {
            screen["route"] = serde_json::json!(route);
        }
        screens.push(screen);
        components.push(serde_json::json!({
            "id": comp_id,
            "name": export_name,
            "location": loc,
            "slots": [],
            "root": {
                "kind": "placeholder",
                "id": format!("{comp_id}@0"),
                "reason": "route inventory evidence",
                "subject": "unexpanded component",
                "location": loc
            }
        }));
    }
    let mut seen_files = std::collections::BTreeSet::new();
    files.retain(|file| {
        seen_files.insert(file["path"].as_str().expect("fixture file path").to_owned())
    });
    let mut seen_components = std::collections::BTreeSet::new();
    components.retain(|component| {
        seen_components.insert(
            component["id"]
                .as_str()
                .expect("fixture component id")
                .to_owned(),
        )
    });
    let model_dir = root.join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-route-inventory-angular", "version": "1"},
        "files": files,
        "screens": screens,
        "components": components,
        "diagnostics": []
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&model).expect("model json"),
    )
    .expect("source-model.json");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot.json");
    project
}

pub(crate) fn run_expand_screen(
    model_path: &Path,
    screen: &str,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    run_expand_screen_at(model_path, screen, out, (1440, 920), extra)
}

pub(crate) fn run_expand_screen_at(
    model_path: &Path,
    screen: &str,
    out: &Path,
    viewport: (u32, u32),
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(model_path)
        .arg("--screen")
        .arg(screen)
        .arg("--width")
        .arg(viewport.0.to_string())
        .arg("--height")
        .arg(viewport.1.to_string())
        .arg("--out")
        .arg(out)
        .args(extra);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({
                "status": "not-json",
                "stderr": String::from_utf8_lossy(&output.stderr)
            })
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

pub(crate) fn run_expand_component(
    model_path: &Path,
    component: &str,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(model_path)
        .arg("--component")
        .arg(component)
        .arg("--width")
        .arg("1440")
        .arg("--height")
        .arg("920")
        .arg("--out")
        .arg(out)
        .args(extra);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({
                "status": "not-json",
                "stderr": String::from_utf8_lossy(&output.stderr)
            })
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

pub(crate) fn writer_shape_value() -> Value {
    serde_json::json!({"kind":"object","fields":[
        {"name":"id","shape":{"kind":"string"}},
        {"name":"name","shape":{"kind":"string"}},
        {"name":"nick","optional":true,"shape":{"kind":"union","members":[
            {"kind":"string"},
            {"kind":"unknown","text":"undefined"}
        ]}}
    ]})
}

pub(crate) fn compiler_session_write(key: &str, shape: Value) -> Value {
    serde_json::json!({
        "id":"src/writer.ts#session-write.30",
        "mechanism":"localStorage",
        "key":key,
        "valueShape":shape,
        "origin":"compiler",
        "location":{"file":"src/writer.ts","line":4,"column":3,"start":30,"end":70},
    })
}

pub(crate) fn patch_session_writes(root: &Path, session_writes: Value) {
    let path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&path).expect("model bytes")).expect("model");
    model["sessionWrites"] = session_writes;
    fs::write(&path, serde_json::to_vec(&model).expect("model json")).expect("write model");
}

pub(crate) fn patch_session_model(root: &Path, session_reads: Value, fetch_reads: Value) {
    let path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&path).expect("model bytes")).expect("model");
    model["sessionReads"] = session_reads;
    model["fetchReads"] = fetch_reads;
    fs::write(&path, serde_json::to_vec(&model).expect("model json")).expect("write model");
}

pub(crate) fn compiler_session_read(key: Value, shape: Value) -> Value {
    serde_json::json!({
        "id":"src/gate.ts#session-read.10",
        "mechanism":"localStorage",
        "key":key,
        "consumerType":{"kind":"unknown"},
        "consumerShape":shape,
        "origin":"compiler",
        "location":{"file":"src/gate.ts","line":2,"column":3,"start":10,"end":40},
        "unresolved": if key.is_null() { Value::String("dynamic key".into()) } else { Value::Null },
    })
}

pub(crate) fn compiler_fetch_read(url: Value, shape: Value) -> Value {
    serde_json::json!({
        "id":"src/api.ts#fetch-read.20",
        "url":url,
        "responseShape":shape,
        "origin":"compiler",
        "location":{"file":"src/api.ts","line":4,"column":3,"start":20,"end":60},
    })
}

pub(crate) fn session_shape() -> Value {
    serde_json::json!({"kind":"object","fields":[
        {"name":"user","shape":{"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}},
        {"name":"roles","shape":{"kind":"array","item":{"kind":"string"}}}
    ]})
}

pub(crate) fn run_session_expand(root: &Path, out: &Path, report: &Path) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(root.join("model/source-model.json"))
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--inputs")
        .arg(root.join("inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
        .arg("--execute")
        .arg("--execution-report")
        .arg(report);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({"status":"not-json","stderr":String::from_utf8_lossy(&output.stderr)})
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}
