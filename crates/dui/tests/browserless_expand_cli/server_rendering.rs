//! Pages that a built server renders before the client runs.

use crate::expanded::{expanded_root, expanded_text, find_element_by_tag};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

pub(crate) fn write_next_shell_fixture(root: &Path) {
    let project = root.join("next-project");
    fs::create_dir_all(&project).expect("next project");
    fs::write(
        project.join("server-entry.cjs"),
        r#"exports.handler = (req, res) => {
  res.statusCode = 200;
  res.setHeader('content-type', 'text/html; charset=utf-8');
  res.end('<!doctype html><html lang="en"><head><title>Next fixture</title></head><body><main><h1>Server rendered dynamic</h1></main><script src="/_next/static/chunks/app.js" async=""></script><script>self.__next_f=self.__next_f||[];self.__next_f.push([1,"boot"])</script></body></html>');
};
"#,
    )
    .expect("server entry");
    let model_dir = root.join("next-model");
    let view = model_dir.join("browserless-next");
    fs::create_dir_all(view.join("_next/static/chunks")).expect("next chunks");
    fs::create_dir_all(view.join("shells")).expect("next shells");
    fs::write(
        view.join("_next/static/chunks/app.js"),
        r#"const main = document.querySelector('main');
main.setAttribute('data-hydrated', 'yes');
const span = document.createElement('span');
span.id = 'hydrated-proof';
span.textContent = 'Hydrated shell';
main.appendChild(span);
"#,
    )
    .expect("next client chunk");
    fs::write(
        view.join("shells/index.html"),
        r#"<!doctype html><html lang="en"><head><title>Next fixture</title></head><body><main><h1>Server rendered</h1></main><script src="/_next/static/chunks/app.js" async=""></script><script>self.__next_f=self.__next_f||[];self.__next_f.push([1,"boot"])</script></body></html>"#,
    )
    .expect("next shell");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dui-expand/tests/fixtures/obora-shaped-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(fixture).expect("source model fixture"))
            .expect("model json");
    model["screens"] = serde_json::json!([
        {
            "id":"route:/",
            "name":"Home",
            "route":"/",
            "component":"src/routes/login.tsx#LoginCard",
            "origin":"syntax",
            "location":{"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1}
        },
        {
            "id":"route:/users/[id]",
            "name":"User",
            "route":"/users/[id]",
            "component":"src/routes/login.tsx#LoginPage",
            "origin":"syntax",
            "location":{"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1}
        }
    ]);
    fs::create_dir_all(&model_dir).expect("model dir");
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot");
    fs::write(
        root.join("next-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "execution": {
                    "artifactRoot": "browserless-next",
                    "classicScripts": "document-order",
                    "routeShells": {
                        "/": {"html":"browserless-next/shells/index.html","routeShell":true},
                        "/users/[id]": {
                            "reason":"route /users/[id]: no prerendered HTML document was emitted at .next/server/app/users/[id].html",
                            "server": {
                                "buildOutput": ".",
                                "entry": "server-entry.cjs",
                                "dependencyRoots": [],
                                "route": "/users/[id]",
                                "contract": {"export":"handler","construct":"direct","invoke":"node"},
                                "matcher": {
                                    "page": "/users/[id]",
                                    "regex": "^/users/([^/]+?)(?:/)?$",
                                    "namedRegex": "^/users/(?<nxtPid>[^/]+?)(?:/)?$",
                                    "routeKeys": {"nxtPid":"nxtPid"}
                                }
                            }
                        }
                    }
                }
            }}
        }))
        .expect("inputs json"),
    )
    .expect("next inputs");
}

fn next_expand(root: &Path, component: &str, out: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(root.join("next-model/source-model.json"))
        .arg("--component")
        .arg(component)
        .arg("--inputs")
        .arg(root.join("next-inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
        .arg("--execute");
    command
}

fn run_next_expand(root: &Path, component: &str, out: &Path) -> Value {
    let output = next_expand(root, component, out)
        .output()
        .expect("dui expand runs");
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        serde_json::json!({
            "status":"not-json",
            "stderr":String::from_utf8_lossy(&output.stderr)
        })
    })
}

#[cfg(unix)]
#[test]
fn killing_expand_ends_a_busy_server_renderer() {
    let directory = tempfile::tempdir().expect("fixture");
    check_busy_renderer_exit(directory.path(), directory.path());
}

#[cfg(unix)]
#[test]
fn a_busy_server_renderer_can_use_home_through_a_symlinked_tmpdir() {
    let directory = tempfile::tempdir().expect("fixture");
    let links = tempfile::tempdir().expect("temporary directory aliases");
    let alias = links.path().join("tmp");
    std::os::unix::fs::symlink(directory.path(), &alias).expect("link temporary directory");
    check_busy_renderer_exit(directory.path(), &alias);
}

#[cfg(unix)]
fn check_busy_renderer_exit(root: &Path, tmpdir: &Path) {
    use std::{
        thread,
        time::{Duration, Instant},
    };

    write_next_shell_fixture(root);
    fs::write(
        root.join("next-project/server-entry.cjs"),
        r#"exports.handler = () => {
          require('node:fs').writeFileSync(process.env.HOME + '/entered', String(process.pid));
          for (;;) {}
        };"#,
    )
    .expect("busy entry");
    let mut expand = next_expand(
        root,
        "src/routes/login.tsx#LoginPage",
        &root.join("out.json"),
    )
    .env("TMPDIR", tmpdir)
    .spawn()
    .expect("expand");
    let start = Instant::now();
    let pid = loop {
        let entered = fs::read_dir(root)
            .expect("temporary root")
            .flatten()
            .filter(|d| d.file_name().to_string_lossy().starts_with("dui-"))
            .flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten())
            .find_map(|d| {
                fs::read_to_string(d.path().join("entered"))
                    .ok()?
                    .parse::<u32>()
                    .ok()
            });
        if let Some(pid) = entered {
            break pid.to_string();
        }
        assert!(
            expand.try_wait().expect("status").is_none(),
            "entry never ran"
        );
        if start.elapsed() > Duration::from_secs(30) {
            let _ = expand.kill();
            let _ = expand.wait();
            panic!("entry never ran");
        }
        thread::sleep(Duration::from_millis(10));
    };
    let running = || {
        let ps = Command::new("ps")
            .args(["-ww", "-p", &pid, "-o", "command="])
            .output()
            .expect("ps");
        let command = String::from_utf8_lossy(&ps.stdout);
        command.contains("server-worker.js")
            && command.contains(root.file_name().expect("name").to_str().expect("path"))
    };
    assert!(running());
    expand.kill().expect("kill expand");
    expand.wait().expect("reap expand");
    let killed = Instant::now();
    while running() {
        if killed.elapsed() >= Duration::from_secs(2) {
            let _ = Command::new("kill").args(["-KILL", &pid]).status();
            panic!("server worker {pid} still running two seconds after expand died");
        }
        thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn next_prerendered_shell_executes_and_dynamic_route_server_renders() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_next_shell_fixture(directory.path());
    let prerendered = directory.path().join("next-executed.json");
    let response = run_next_expand(
        directory.path(),
        "src/routes/login.tsx#LoginCard",
        &prerendered,
    );
    assert_eq!(response["status"], "ok", "{response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&prerendered).expect("expanded output");
    assert!(expanded.contains("Hydrated shell"));
    assert!(expanded.contains("data-hydrated"));

    let dynamic = directory.path().join("next-dynamic.json");
    let response = run_next_expand(directory.path(), "src/routes/login.tsx#LoginPage", &dynamic);
    assert_eq!(response["status"], "ok", "{response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&dynamic).expect("expanded output");
    assert!(expanded.contains("Server rendered dynamic"), "{expanded}");
    assert!(expanded.contains("Hydrated shell"), "{expanded}");
}

#[test]
fn dynamic_server_render_rejects_wrong_route_and_reports_missing_entry() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_next_shell_fixture(directory.path());
    let inputs_path = directory.path().join("next-inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&inputs_path).expect("inputs")).expect("inputs json");
    inputs["states"]["default"]["execution"]["routeShells"]["/users/[id]"]["server"]["matcher"]["regex"] =
        serde_json::json!("^/users/([^/]+?)/different(?:/)?$");
    inputs["states"]["default"]["execution"]["routeShells"]["/users/[id]"]["server"]["matcher"]["namedRegex"] =
        serde_json::json!("^/users/(?<nxtPid>[^/]+?)/different(?:/)?$");
    fs::write(
        &inputs_path,
        serde_json::to_vec(&inputs).expect("inputs json"),
    )
    .expect("inputs");
    let wrong = directory.path().join("next-wrong-route.json");
    let response = run_next_expand(directory.path(), "src/routes/login.tsx#LoginPage", &wrong);
    assert_eq!(response["status"], "ok");
    assert_eq!(response["execution"]["status"], "execution-failed");
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("execution-input-missing"), "{reason}");
    assert!(reason.contains("does not match"), "{reason}");

    let directory = tempfile::tempdir().expect("tempdir");
    write_next_shell_fixture(directory.path());
    fs::remove_file(directory.path().join("next-project/server-entry.cjs")).expect("remove entry");
    let missing = directory.path().join("next-missing-entry.json");
    let response = run_next_expand(directory.path(), "src/routes/login.tsx#LoginPage", &missing);
    assert_eq!(response["status"], "ok");
    assert_eq!(response["execution"]["status"], "execution-failed");
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("execution-input-missing"), "{reason}");
    assert!(reason.contains("built server entry is missing"), "{reason}");
}

fn write_layout_chain_fixture(root: &Path, script: &str) {
    let project = root.join("project");
    fs::create_dir_all(project.join("dist/assets")).expect("project assets");
    fs::write(project.join("dist/assets/index.js"), script).expect("client module");
    fs::write(
        project.join("dist/index.html"),
        r#"<!doctype html><html><head><title>layout-chain</title></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("client shell");
    let model_dir = root.join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let loc = serde_json::json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
    let source_model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-lang-typescript", "version": "0.2.0"},
        "files": [{"path": "src/app.tsx", "language": "typescript", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
        "screens": [{
            "id": "route:/workspace",
            "name": "WorkspacePage",
            "route": "/workspace",
            "component": "src/app.tsx#WorkspacePage",
            "layoutChain": ["src/app.tsx#RootLayout"],
            "origin": "syntax",
            "location": loc,
        }],
        "components": [
            {
                "id": "src/app.tsx#RootLayout",
                "name": "RootLayout",
                "location": loc,
                "root": {
                    "kind": "element",
                    "id": "src/app.tsx#RootLayout@0",
                    "tag": "div",
                    "children": [
                        {
                            "kind": "element",
                            "id": "src/app.tsx#RootLayout@0.0",
                            "tag": "header",
                            "children": [{
                                "kind": "text",
                                "id": "src/app.tsx#RootLayout@0.0.0",
                                "parts": [{"kind": "literal", "value": "Shell"}],
                                "location": loc,
                            }],
                            "location": loc,
                        },
                        {
                            "kind": "element",
                            "id": "src/app.tsx#RootLayout@0.1",
                            "tag": "RouteSlot",
                            "role": "routeOutlet",
                            "roleProvenance": {
                                "origin": "syntax",
                                "rule": "neutral-router-outlet",
                                "module": "neutral-router",
                                "symbol": "RouteSlot"
                            },
                            "module": "neutral-router",
                            "location": loc,
                        }
                    ],
                    "location": loc,
                }
            },
            {
                "id": "src/app.tsx#WorkspacePage",
                "name": "WorkspacePage",
                "location": loc,
                "root": {
                    "kind": "element",
                    "id": "src/app.tsx#WorkspacePage@0",
                    "tag": "section",
                    "children": [{
                        "kind": "text",
                        "id": "src/app.tsx#WorkspacePage@0.0",
                        "parts": [{"kind": "literal", "value": "Workspace Body"}],
                        "location": loc,
                    }],
                    "location": loc,
                }
            }
        ],
        "edges": [],
        "diagnostics": [],
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&source_model).expect("source model json"),
    )
    .expect("source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot");
}

#[test]
fn layout_chain_routed_screen_executes_and_validates_composed_tree() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_layout_chain_fixture(
        directory.path(),
        r#"
const mount = document.getElementById('root');
const shell = document.createElement('div');
const header = document.createElement('header');
header.textContent = 'Shell';
const section = document.createElement('section');
section.textContent = 'Executed Workspace';
shell.append(header, section);
mount.append(shell);
"#,
    );
    let out = directory.path().join("layout-chain-exec.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args([
            "expand",
            directory
                .path()
                .join("model/source-model.json")
                .to_str()
                .expect("model path"),
            "--component",
            "src/app.tsx#WorkspacePage",
            "--width",
            "1280",
            "--height",
            "800",
            "--out",
            out.to_str().expect("out path"),
            "--execute",
        ])
        .output()
        .expect("run dui expand");
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        output.status.success(),
        "expand failed: {} {stderr}",
        String::from_utf8_lossy(&output.stdout)
    );
    let response: Value = serde_json::from_slice(&output.stdout).expect("response json");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let root = expanded_root(&out, "src/app.tsx#WorkspacePage");
    assert!(find_element_by_tag(&root, "header").is_some());
    assert!(find_element_by_tag(&root, "section").is_some());
    assert!(expanded_text(&root).contains("Executed Workspace"));
}

#[test]
fn layout_chain_routed_screen_without_leaf_tag_falls_back_labelled() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_layout_chain_fixture(
        directory.path(),
        r#"
const mount = document.getElementById('root');
const shell = document.createElement('div');
const header = document.createElement('header');
header.textContent = 'Shell';
const redirected = document.createElement('main');
redirected.textContent = 'Redirected';
shell.append(header, redirected);
mount.append(shell);
"#,
    );
    let out = directory.path().join("layout-chain-fallback.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args([
            "expand",
            directory
                .path()
                .join("model/source-model.json")
                .to_str()
                .expect("model path"),
            "--component",
            "src/app.tsx#WorkspacePage",
            "--width",
            "1280",
            "--height",
            "800",
            "--out",
            out.to_str().expect("out path"),
            "--execute",
        ])
        .output()
        .expect("run dui expand");
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        output.status.success(),
        "expand failed: {} {stderr}",
        String::from_utf8_lossy(&output.stdout)
    );
    let response: Value = serde_json::from_slice(&output.stdout).expect("response json");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-proof-missing")),
        "{response}"
    );
    let root = expanded_root(&out, "src/app.tsx#WorkspacePage");
    assert!(find_element_by_tag(&root, "header").is_some());
    assert!(find_element_by_tag(&root, "section").is_some());
    assert!(expanded_text(&root).contains("Workspace Body"));
}

fn write_sveltekit_server_fixture(root: &Path, mode: &str) {
    let project = root.join("sveltekit-project");
    let output = project.join(".svelte-kit/output");
    fs::create_dir_all(output.join("server")).expect("server output");
    fs::create_dir_all(output.join("client")).expect("client output");
    let server = match mode {
        "wrong-route" => {
            r#"export function create_server() { return { async init() {}, async respond() { return new Response('missing', { status: 404, headers: { 'content-type': 'text/html' } }); } }; }"#
        }
        "confined" => {
            r#"import fs from 'node:fs';
import { createRequire } from 'node:module';
export function create_server() { return { async init() {}, async respond() { try { await import('node:net'); } catch {} const require = createRequire(import.meta.url); try { require('node:net'); } catch {} try { fs.writeFileSync(process.env.DUI_SENTINEL ?? '/tmp/dui-server-escape', 'escape'); } catch {} try { await fetch('https://example.invalid/api'); } catch {} return new Response('<!doctype html><html><body>partial</body></html>', { status: 200, headers: { 'content-type': 'text/html' } }); } }; }"#
        }
        _ => {
            r#"export function create_server(manifest) { return { async init() {}, async respond(request) { const path = new URL(request.url).pathname; if (path !== manifest.route) return new Response('missing', { status: 404, headers: { 'content-type': 'text/html' } }); const html = `<!doctype html><html lang="en"><head><title>server fixture</title></head><body><div style="display: contents"><main><h1>Server demo</h1></main></div><script>window.__boot={};\nimport('./entry.js').then((mod) => mod.boot());</script></body></html>`; return new Response(html, { status: 200, headers: { 'content-type': 'text/html', 'x-sveltekit-page': 'true' } }); } }; }"#
        }
    };
    let unseeded = match mode {
        "random" => {
            "import { createECDH } from 'node:crypto';\ncreateECDH('prime256v1').generateKeys();\n"
        }
        _ => "",
    };
    fs::write(
        output.join("server/index.js"),
        format!("{unseeded}{server}"),
    )
    .expect("server entry");
    let matcher_source = if mode == "wrong-route" {
        "\\/different\\/?"
    } else {
        "\\/demo\\/?"
    };
    fs::write(
        output.join("server/manifest.js"),
        format!(
            "export const manifest = {{ route: '/demo', routes: [{{ id: '/demo', pattern: /^{}$/, params: [] }}] }};",
            matcher_source
        ),
    )
    .expect("server manifest");
    fs::write(
        output.join("client/entry.js"),
        r#"export function boot() { const main = document.querySelector('main'); main.setAttribute('data-hydrated', 'yes'); const span = document.createElement('span'); span.id = 'server-hydrated'; span.textContent = 'Server hydration executed'; main.appendChild(span); }"#,
    )
    .expect("client entry");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dui-expand/tests/fixtures/obora-shaped-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(fixture).expect("source model fixture"))
            .expect("model json");
    model["screens"] = serde_json::json!([{
        "id":"route:/demo",
        "name":"Demo",
        "route":"/demo",
        "component":"src/routes/login.tsx#LoginCard",
        "origin":"syntax",
        "location":{"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1}
    }]);
    let model_dir = root.join(format!("sveltekit-model-{mode}"));
    fs::create_dir_all(&model_dir).expect("model dir");
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot");
    fs::write(
        model_dir.join("source-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "execution": {
                    "artifactRoot": ".svelte-kit/output/client",
                    "routeShells": {
                        "/demo": {
                            "reason":"route /demo: no prerendered HTML document was emitted by the SvelteKit build",
                            "server": {
                                "buildOutput": ".svelte-kit/output",
                                "entry": if mode == "missing-entry" { ".svelte-kit/output/server/absent.js" } else { ".svelte-kit/output/server/index.js" },
                                "dependencyRoots": ["node_modules"],
                                "route": "/demo",
                                "contract": {
                                    "export":"create_server",
                                    "construct":"factory",
                                    "invoke":"respond",
                                    "manifest": {"module":".svelte-kit/output/server/manifest.js","export":"manifest"},
                                    "initialize": true,
                                    "assetReader": true,
                                    "assetRoots": ["","client","server"]
                                },
                                "matcher": {
                                    "page": "/demo",
                                    "regex": if mode == "wrong-route" { "^\\/different\\/?$" } else { "^\\/demo\\/?$" },
                                    "params": []
                                }
                            }
                        }
                    }
                }
            }}
        }))
        .expect("inputs json"),
    )
    .expect("source inputs");
}

fn run_sveltekit_fixture(root: &Path, mode: &str, out: &Path) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(root.join(format!("sveltekit-model-{mode}/source-model.json")))
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
        .arg("--execute")
        .output()
        .expect("dui expand runs");
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        serde_json::json!({"status":"not-json","stderr":String::from_utf8_lossy(&output.stderr)})
    })
}

#[test]
fn sveltekit_server_output_renders_then_hydrates_in_browserless_execution() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_sveltekit_server_fixture(directory.path(), "positive");
    let out = directory.path().join("sveltekit-executed.json");
    let response = run_sveltekit_fixture(directory.path(), "positive", &out);
    assert_eq!(response["status"], "ok", "{response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{}",
        response["execution"]["reason"]
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("Server hydration executed"), "{expanded}");
    assert!(expanded.contains("data-hydrated"), "{expanded}");
}

#[test]
fn what_the_server_draws_at_random_leaves_the_screen_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_sveltekit_server_fixture(directory.path(), "random");
    let out = directory.path().join("random.json");
    let response = run_sveltekit_fixture(directory.path(), "random", &out);
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "random-values-unseeded"
    );
    let model: Value = serde_json::from_slice(&fs::read(&out).expect("output")).expect("model");
    assert_eq!(
        model["executedDocument"]["determinism"]["unseeded"],
        serde_json::json!(["generateKeys"])
    );
}

#[test]
fn sveltekit_server_wrong_route_and_missing_entry_are_never_accepted() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_sveltekit_server_fixture(directory.path(), "wrong-route");
    let out = directory.path().join("wrong-route.json");
    let response = run_sveltekit_fixture(directory.path(), "wrong-route", &out);
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("official built route")),
        "{}",
        response["execution"]["reason"]
    );

    write_sveltekit_server_fixture(directory.path(), "missing-entry");
    let out = directory.path().join("missing-entry.json");
    let response = run_sveltekit_fixture(directory.path(), "missing-entry", &out);
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("built server entry is missing")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn sveltekit_server_confinement_blocks_network_and_host_writes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_sveltekit_server_fixture(directory.path(), "confined");
    let sentinel = directory.path().join("host-write-sentinel");
    let out = directory.path().join("confined.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(
            directory
                .path()
                .join("sveltekit-model-confined/source-model.json"),
        )
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--out")
        .arg(&out)
        .arg("--execute")
        .env("DUI_SENTINEL", &sentinel)
        .output()
        .expect("dui expand runs");
    let response: Value = serde_json::from_slice(&output.stdout).expect("json response");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("no declared server resource answer")),
        "{}",
        response["execution"]["reason"]
    );
    assert!(
        !sentinel.exists(),
        "server output wrote outside its temp root"
    );
}
