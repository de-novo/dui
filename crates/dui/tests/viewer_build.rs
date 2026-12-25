//! Run with both the default features and `-p dui --no-default-features`.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Command, Stdio},
};

fn cli(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dui"));
    cmd.current_dir(root)
        .env("HOME", root.join("home"))
        .env("DUI_OFFLINE", "1");
    cmd
}

fn rpc(root: &Path, method: &str, params: Value) -> Value {
    let mut child = cli(root)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("MCP server");
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    writeln!(child.stdin.take().expect("stdin"), "{request}").expect("send request");
    let output = child.wait_with_output().expect("MCP reply");
    assert!(output.status.success());
    serde_json::from_slice(&output.stdout).expect("JSON-RPC reply")
}

#[test]
fn version_help_and_tool_discovery_match_the_build() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    let editing = cfg!(feature = "source-edit");
    let version = cli(root).arg("--version").output().expect("version");
    let info: Value = serde_json::from_slice(&version.stdout).expect("version JSON");
    assert_eq!(
        info.get("sourceEdit"),
        (!editing).then_some(&Value::Bool(false))
    );
    let help = cli(root).arg("--help").output().expect("help");
    let help = String::from_utf8(help.stdout).expect("help text");
    assert!(help.contains("dui map"));
    assert_eq!(help.contains("source-edit"), editing);
    assert_eq!(help.contains("apply tagged source updates"), editing);
    let list = rpc(root, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools");
    let has = |name: &str| tools.iter().any(|tool| tool["name"] == name);
    assert!(has("map") && has("live") && has("inspect"));
    assert_eq!(has("source_edit"), editing);
}

#[cfg(not(feature = "source-edit"))]
#[test]
fn viewer_rejects_cli_and_mcp_edits_and_preserves_mapping() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    let file = root.join("App.tsx");
    let source = "export function App() { return <main>Ready</main> }";
    std::fs::write(&file, source).expect("entry");
    for op in ["preview", "apply"] {
        let request = json!({"op": op, "project": ".", "entry": "App.tsx", "before": "Ready", "after": "Complete"});
        let result = cli(root)
            .args(["source-edit", &request.to_string()])
            .output()
            .expect("CLI");
        assert_eq!(result.status.code(), Some(2));
        let body: Value = serde_json::from_slice(&result.stdout).expect("reply");
        assert_eq!(body["reason"], "unknown command");
        let result = rpc(
            root,
            "tools/call",
            json!({"name": "source_edit", "arguments": request}),
        );
        assert_eq!(result["error"]["code"], -32602);
        assert_eq!(result["error"]["message"], "unknown tool");
    }
    assert!(!root.join("home").exists());
    let result = cli(root)
        .args(["map", ".", "--entry", "App.tsx"])
        .output()
        .expect("map");
    assert!(result.status.success(), "{result:?}");
    let map: Value = serde_json::from_slice(&result.stdout).expect("map JSON");
    assert_eq!(map.get("browser"), Some(&Value::Null));
    let archive = Path::new(map["output"].as_str().expect("archive path"));
    assert!(archive.join("source-model.json").is_file());
    assert_eq!(std::fs::read_to_string(file).expect("entry"), source);
}

#[cfg(not(feature = "source-edit"))]
#[test]
fn viewer_cannot_install_an_editable_build_via_update() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    let result = cli(root)
        .args(["update", "--repo", ".", "--tag", "v1.0.0"])
        .output()
        .expect("update");
    assert_eq!(result.status.code(), Some(2));
    let body: Value = serde_json::from_slice(&result.stdout).expect("reply");
    assert!(
        body["reason"]
            .as_str()
            .expect("reason")
            .contains("DUI_VIEWER_ONLY=1")
    );
}

fn http_get(url: &str, path: &str) -> String {
    let host = url
        .strip_prefix("http://")
        .expect("loopback http viewer url");
    let mut stream = TcpStream::connect(host).expect("connect viewer");
    write!(stream, "GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").expect("send GET");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read response");
    response
}

#[test]
fn open_reads_an_exported_web_app_without_git_or_starting_its_scripts() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    let web = root.join("viewer");
    std::fs::create_dir(&web).expect("viewer");
    std::fs::write(web.join("index.html"), "<!doctype html>").expect("viewer index");
    std::fs::write(web.join("app.wasm"), b"\0asm\x01\0\0\0").expect("wasm");
    let app = root.join("app");
    std::fs::create_dir_all(app.join("src")).expect("project");
    std::fs::write(app.join("package.json"), r#"{"devDependencies":{"vite":"*"},"scripts":{"dev":"touch launched","build":"touch launched"}}"#).expect("manifest");
    std::fs::write(
        app.join("vite.config.mjs"),
        r#"import {writeFileSync} from 'node:fs'; writeFileSync('launched', 'config')"#,
    )
    .expect("config");
    std::fs::write(
        app.join("src/App.tsx"),
        "export default function App(){return <main>Export</main>}",
    )
    .expect("entry");
    let mut viewer = cli(root)
        .current_dir(&app)
        .env("DUI_GPUI_WEB_DIR", &web)
        .args(["open", "--no-open"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("open");
    let mut line = String::new();
    BufReader::new(viewer.stdout.take().expect("stdout"))
        .read_line(&mut line)
        .expect("url");
    let response = http_get(line.trim(), "/archive/runs.json");
    let _ = viewer.kill();
    let _ = viewer.wait();
    let (_, body) = response.split_once("\r\n\r\n").expect("HTTP response");
    let runs: Value = serde_json::from_str(body).expect("runs");
    assert!(runs[0]["key"].is_string(), "{runs}");
    assert!(!app.join("launched").exists() && !app.join(".git").exists());
}

#[test]
fn open_viewer_selection_matches_embedded_assets() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    let has_gpui = env!("DUI_HAS_EMBEDDED_GPUI") == "1";

    let web = root.join("gpui-web");
    std::fs::create_dir_all(&web).expect("gpui web dir");
    std::fs::write(web.join("index.html"), "<!doctype html>gpui-dir").expect("index");
    std::fs::write(web.join("app.wasm"), b"\0asm\x01\0\0\0").expect("wasm");

    let mut gpui_server = cli(root)
        .env("DUI_GPUI_WEB_DIR", &web)
        .args(["open", "--viewer", "gpui", "--no-open"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn gpui viewer");
    let mut line = String::new();
    BufReader::new(gpui_server.stdout.take().expect("stdout"))
        .read_line(&mut line)
        .expect("read url");
    let url = line.trim();
    assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    let index = http_get(url, "/");
    assert!(
        index.starts_with("HTTP/1.1 200") && index.ends_with("<!doctype html>gpui-dir"),
        "{index}"
    );
    let wasm = http_get(url, "/app.wasm");
    assert!(
        wasm.starts_with("HTTP/1.1 200") && wasm.contains("Content-Type: application/wasm\r\n"),
        "{wasm}"
    );
    let _ = gpui_server.kill();
    let _ = gpui_server.wait();

    for (env_viewer, args) in [
        (None, vec!["open", "--viewer", "canvas", "--no-open"]),
        (Some("canvas"), vec!["open", "--no-open"]),
    ] {
        let mut cmd = cli(root);
        cmd.env_remove("DUI_GPUI_WEB_DIR");
        if let Some(value) = env_viewer {
            cmd.env("DUI_VIEWER", value);
        } else {
            cmd.env_remove("DUI_VIEWER");
        }
        let result = cmd.args(&args).output().expect("run dui open");
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        let body: Value = serde_json::from_slice(&result.stdout).expect("error JSON");
        let reason = body["reason"].as_str().expect("reason");
        assert!(reason.contains("Canvas viewer is not embedded"), "{reason}");
        if has_gpui {
            assert!(reason.contains("GPUI WebAssembly viewer"), "{reason}");
        }
    }

    if has_gpui {
        let mut embedded_server = cli(root)
            .env_remove("DUI_GPUI_WEB_DIR")
            .env_remove("DUI_VIEWER")
            .args(["open", "--no-open"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn embedded gpui viewer");
        let mut embedded_line = String::new();
        BufReader::new(embedded_server.stdout.take().expect("stdout"))
            .read_line(&mut embedded_line)
            .expect("read embedded url");
        let embedded_url = embedded_line.trim();
        assert!(
            embedded_url.starts_with("http://127.0.0.1:"),
            "{embedded_url}"
        );
        let root_resp = http_get(embedded_url, "/");
        assert!(root_resp.starts_with("HTTP/1.1 200"), "{root_resp}");
        let _ = embedded_server.kill();
        let _ = embedded_server.wait();
    }
}
