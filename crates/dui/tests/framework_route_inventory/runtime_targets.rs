//! The web targets of a runtime archive.

use super::fixture_dir;
use dui_core::source_model as m;
use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create target dir");
    for entry in fs::read_dir(src).expect("read source dir") {
        let entry = entry.expect("dir entry");
        let ty = entry.file_type().expect("file type");
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy fixture file");
        }
    }
}

pub(super) fn temp_fixture_copy(fixture_name: &str, prefix: &str) -> (tempfile::TempDir, PathBuf) {
    let fixture_parent =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/framework-route-inventory-tests");
    fs::create_dir_all(&fixture_parent).expect("fixture parent");
    let dir = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(&fixture_parent)
        .expect("temp fixture dir");
    let project = dir.path().join("project");
    copy_dir_recursive(&fixture_dir(fixture_name), &project);
    (dir, project)
}

fn map_with_args(project: &Path, home: &Path, extra_args: &[&str]) -> Output {
    let mut args = vec!["map", project.to_str().expect("utf8 path")];
    args.extend_from_slice(extra_args);
    Command::new(env!("CARGO_BIN_EXE_dui"))
        .args(&args)
        .env("HOME", home)
        .env("DUI_CHROMIUM", home.join("no-browser"))
        .output()
        .expect("run dui map")
}

fn parse_archive_from_output(output: &Output) -> (Value, m::SourceModel, Value) {
    let report: Value = serde_json::from_slice(&output.stdout).expect("report json");
    let artifact_dir = PathBuf::from(report["output"].as_str().expect("output directory"));
    let model: m::SourceModel = serde_json::from_slice(
        &fs::read(artifact_dir.join("source-model.json")).expect("source-model.json"),
    )
    .expect("parse source model");
    m::validate(&model).expect("source model validates");
    let graph: Value =
        serde_json::from_slice(&fs::read(artifact_dir.join("graph.json")).expect("graph.json"))
            .expect("graph json");
    (report, model, graph)
}

fn cell_paths(report: &Value) -> Vec<String> {
    let mut paths: Vec<String> = report["cells"]
        .as_array()
        .expect("cells array")
        .iter()
        .filter_map(|cell| cell["path"].as_str().map(str::to_owned))
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

/// A server that answers `/users` and every other path with a page that has no links.
struct RootOnlyServer {
    port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl RootOnlyServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind http");
        let port = listener.local_addr().expect("addr").port();
        listener.set_nonblocking(true).expect("nonblocking");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            while !stop_flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let mut buf = [0u8; 2048];
                        let n = stream.read(&mut buf).unwrap_or(0);
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let path = req
                            .lines()
                            .next()
                            .and_then(|line| line.split_whitespace().nth(1))
                            .unwrap_or("/");
                        let body = if path == "/users" {
                            "<!doctype html><html><body><h1>Live Users</h1></body></html>"
                        } else {
                            "<!doctype html><html><body><h1>Live Root No Links</h1></body></html>"
                        };
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(resp.as_bytes());
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            port,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for RootOnlyServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn assert_build_dir_reuses_the_inventory(project: &Path) {
    // 1. `--build-dir` plan-only (browserless): reuses SvelteKit route inventory.
    let home = tempfile::tempdir().expect("home");
    let out = map_with_args(project, home.path(), &["--build-dir", "dist"]);
    assert!(
        out.status.success(),
        "build-dir map failed: status={:?}\nstderr={}\nstdout={}",
        out.status,
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let (report, model, graph) = parse_archive_from_output(&out);
    assert_eq!(report["browser"], Value::Null);
    assert_eq!(cell_paths(&report), vec!["/", "/users"]);
    assert_eq!(report["screenDiscovery"]["mode"], "route-inventory+links");
    assert_eq!(
        report["screenDiscovery"]["kind"],
        "framework-route-inventory"
    );
    assert_eq!(
        report["screenDiscovery"]["sources"]["/users"]["kind"],
        "framework-route-inventory"
    );
    assert_eq!(
        report["screenDiscovery"]["routeTemplates"],
        serde_json::json!(["/users/[id]"])
    );
    assert_eq!(model.screens.len(), 3);
    assert!(
        graph["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .any(|node| node["id"] == "route:/users/[id]" && node["routeTemplate"] == "/users/[id]")
    );
    assert!(
        graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .any(|edge| {
                edge["kind"] == "linksTo"
                    && edge["source"] == "route:/"
                    && edge["target"] == "route:/users"
                    && edge["origin"] == "syntax"
                    && edge["location"]["file"] == "src/routes/(app)/+page.svelte"
            })
    );
    assert_eq!(
        report["screenDiscovery"]["unresolvedRelations"]
            .as_array()
            .expect("unresolved")
            .len(),
        1
    );
}

fn assert_url_reuses_the_inventory(project: &Path) {
    // 2. `--url` plan-only (browserless) against a server returning root-only HTML with no links.
    let server = RootOnlyServer::start();
    let url = format!("http://127.0.0.1:{}", server.port);
    let url_home = tempfile::tempdir().expect("url home");
    let url_out = map_with_args(project, url_home.path(), &["--url", &url]);
    drop(server);
    assert!(
        url_out.status.success(),
        "url map failed: status={:?}\nstderr={}\nstdout={}",
        url_out.status,
        String::from_utf8_lossy(&url_out.stderr),
        String::from_utf8_lossy(&url_out.stdout)
    );
    let (url_report, _url_model, url_graph) = parse_archive_from_output(&url_out);
    assert_eq!(url_report["browser"], Value::Null);
    assert_eq!(cell_paths(&url_report), vec!["/", "/users"]);
    assert_eq!(
        url_report["screenDiscovery"]["mode"],
        "route-inventory+links"
    );
    assert!(
        url_graph["edges"]
            .as_array()
            .expect("url edges")
            .iter()
            .any(|edge| {
                edge["kind"] == "linksTo"
                    && edge["source"] == "route:/"
                    && edge["target"] == "route:/users"
            })
    );
}

fn assert_capture_needs_a_browser(project: &Path) {
    // 3. Explicit `--build-dir dist --capture` without a Chromium binary fails cleanly at the
    //    environment preflight with `no-browser` instead of crashing on missing graph files.
    let cap_home = tempfile::tempdir().expect("capture home");
    let cap_out = map_with_args(
        project,
        cap_home.path(),
        &["--build-dir", "dist", "--capture"],
    );
    assert_eq!(
        cap_out.status.code(),
        Some(5),
        "expected unrenderable exit code 5 without browser, got {:?}\nstderr={}\nstdout={}",
        cap_out.status,
        String::from_utf8_lossy(&cap_out.stderr),
        String::from_utf8_lossy(&cap_out.stdout)
    );
    let cap_report: Value = serde_json::from_slice(&cap_out.stdout).expect("cap report json");
    assert_eq!(cap_report["status"], "unrenderable");
    assert_eq!(cap_report["reason"], "no-browser");
}

#[test]
fn sveltekit_runtime_web_targets_and_capture_reuse_route_inventory_instead_of_root_only_crawl() {
    let (_dir, project) = temp_fixture_copy("sveltekit", "sveltekit-runtime-");
    fs::write(
        project.join("src/routes/(app)/+page.svelte"),
        "<h1>Home</h1><a href=\"/users\">Users</a><a href={`/users/${id}`}>Dyn</a>\n",
    )
    .expect("write page");
    // Built static HTML intentionally omits all links on `/` so a root-only link crawl
    // would never discover `/users`.
    fs::create_dir_all(project.join("dist/users")).expect("dist users");
    fs::write(
        project.join("dist/index.html"),
        "<!doctype html><html><body><h1>Root Shell Only</h1></body></html>",
    )
    .expect("dist index");
    fs::write(
        project.join("dist/users/index.html"),
        "<!doctype html><html><body><h1>Users Built</h1></body></html>",
    )
    .expect("dist users index");

    assert_build_dir_reuses_the_inventory(&project);
    assert_url_reuses_the_inventory(&project);
    assert_capture_needs_a_browser(&project);

    // 4. Backward compatibility: removing generated `.svelte-kit` output does NOT break explicit `--build-dir`.
    fs::remove_dir_all(project.join(".svelte-kit")).expect("remove .svelte-kit");
    let compat_home = tempfile::tempdir().expect("compat home");
    let compat_out = map_with_args(&project, compat_home.path(), &["--build-dir", "dist"]);
    assert!(
        compat_out.status.success(),
        "explicit --build-dir remains backward compatible without build manifest: stderr={}",
        String::from_utf8_lossy(&compat_out.stderr)
    );
    let compat_report: Value =
        serde_json::from_slice(&compat_out.stdout).expect("compat report json");
    assert_eq!(cell_paths(&compat_report), vec!["/"]);
}

#[test]
fn angular_runtime_web_profiles_and_capture_reuse_route_inventory_and_preserve_dui_json() {
    let (_dir, project) = temp_fixture_copy("angular", "angular-runtime-");
    fs::write(
        project.join("src/app/dashboard.component.ts"),
        concat!(
            "function Component(_meta: Record<string, unknown>) {\n",
            "  return (target: unknown) => target;\n",
            "}\n",
            "@Component({ template: `<a routerLink=\"/library/list\">Library</a><a [routerLink]=\"['/library', id]\">Item</a>` })\n",
            "export class DashboardComponent {\n",
            "  id = '1';\n",
            "  router: { navigate: (commands: unknown[]) => void } = { navigate: () => {} };\n",
            "  jump() { this.router.navigate(['/library/list']); }\n",
            "}\n",
        ),
    )
    .expect("write dashboard");
    fs::create_dir_all(project.join("dist/dashboard")).expect("dist dashboard");
    fs::create_dir_all(project.join("dist/library/list")).expect("dist library list");
    fs::write(
        project.join("dist/index.html"),
        "<!doctype html><html><body><h1>Angular Root Shell</h1></body></html>",
    )
    .expect("dist index");
    fs::write(
        project.join("dist/dashboard/index.html"),
        "<!doctype html><html><body><h1>Dashboard</h1></body></html>",
    )
    .expect("dist dashboard");
    fs::write(
        project.join("dist/library/list/index.html"),
        "<!doctype html><html><body><h1>Library List</h1></body></html>",
    )
    .expect("dist library list");

    // 1. `--build-dir dist` (browserless): plans `/`, `/dashboard`, `/library/list`; no invented `/library/:id`.
    let home = tempfile::tempdir().expect("home");
    let out = map_with_args(&project, home.path(), &["--build-dir", "dist"]);
    assert!(
        out.status.success(),
        "angular build-dir failed: stderr={}\nstdout={}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let (report, model, graph) = parse_archive_from_output(&out);
    assert_eq!(report["browser"], Value::Null);
    assert_eq!(
        cell_paths(&report),
        vec!["/", "/dashboard", "/library/list"]
    );
    assert_eq!(report["screenDiscovery"]["mode"], "route-inventory+links");
    assert_eq!(
        report["screenDiscovery"]["routeTemplates"],
        serde_json::json!(["/library/:id"])
    );
    assert_eq!(model.screens.len(), 3);
    assert_eq!(model.redirect_edges.len(), 3);
    assert!(
        graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .any(|edge| {
                edge["kind"] == "linksTo"
                    && edge["source"] == "route:/dashboard"
                    && edge["target"] == "route:/library/list"
                    && edge["origin"] == "syntax"
            })
    );
    assert_eq!(
        graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .filter(|edge| edge["kind"] == "redirectsTo")
            .count(),
        3
    );

    // 2. Bare `--capture` without a runtime target fails explicitly instead of falling back to Vite.
    let no_target_home = tempfile::tempdir().expect("no target home");
    let no_target = map_with_args(&project, no_target_home.path(), &["--capture"]);
    assert!(!no_target.status.success());
    let no_target_body = String::from_utf8_lossy(&no_target.stdout);
    assert!(
        no_target_body.contains("runtime target") || no_target_body.contains("--url"),
        "expected actionable capture target error, got: {no_target_body}"
    );

    // 3. Explicit `dui.json` web host profile preserves custom entry path, widths, readySelector,
    //    and explicit scenario entries while merging Angular route inventory routes and attaching
    //    source-model + navigation evidence.
    fs::write(
        project.join("dui.json"),
        r#"{
  "host": "static",
  "root": "dist",
  "path": "/dashboard",
  "readySelector": "h1",
  "widths": [412],
  "scenarios": [
    { "path": "/dashboard?tab=overview" }
  ]
}"#,
    )
    .expect("write dui.json");
    let profile_home = tempfile::tempdir().expect("profile home");
    let profile_out = map_with_args(&project, profile_home.path(), &[]);
    assert!(
        profile_out.status.success(),
        "explicit dui.json map failed: stderr={}\nstdout={}",
        String::from_utf8_lossy(&profile_out.stderr),
        String::from_utf8_lossy(&profile_out.stdout)
    );
    let (profile_report, _profile_model, profile_graph) = parse_archive_from_output(&profile_out);
    assert_eq!(profile_report["browser"], Value::Null);
    assert_eq!(
        cell_paths(&profile_report),
        vec!["/dashboard", "/dashboard?tab=overview", "/library/list"]
    );
    let widths_for_library: Vec<u64> = profile_report["cells"]
        .as_array()
        .expect("cells")
        .iter()
        .filter(|cell| cell["path"] == "/library/list")
        .filter_map(|cell| cell["width"].as_u64())
        .collect();
    assert_eq!(widths_for_library, vec![412]);
    assert!(
        profile_graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .any(|edge| edge["kind"] == "linksTo" && edge["target"] == "route:/library/list")
    );

    // 4. Explicit `--capture` with `dui.json` web host profile without Chromium reports `no-browser`.
    let cap_home = tempfile::tempdir().expect("cap home");
    let cap_out = map_with_args(&project, cap_home.path(), &["--capture"]);
    assert_eq!(
        cap_out.status.code(),
        Some(5),
        "expected unrenderable exit code 5 without browser, got {:?}\nstderr={}\nstdout={}",
        cap_out.status,
        String::from_utf8_lossy(&cap_out.stderr),
        String::from_utf8_lossy(&cap_out.stdout)
    );
    let cap_report: Value = serde_json::from_slice(&cap_out.stdout).expect("cap report json");
    assert_eq!(cap_report["status"], "unrenderable");
    assert_eq!(cap_report["reason"], "no-browser");
}
