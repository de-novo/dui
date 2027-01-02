//! Accepts connections and answers each request.

use super::{
    api::answer,
    assets::{Preference, ViewerAssets},
    http::{accepts_gzip, read_body, read_request_head},
    live::LiveServer,
    state::{SharedState, ViewerState, new_state},
};
use crate::{Reply, failure};
use serde_json::json;
use std::{
    io::{BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use url::Url;

pub(super) fn handle_connection(mut stream: TcpStream, state: SharedState, assets: ViewerAssets) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let Ok(readable) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(readable);
    let Some(mut request) = read_request_head(&mut reader) else {
        return;
    };
    let body = request
        .require_local(stream.local_addr().ok())
        .and_then(|()| read_body(&mut reader, &request.headers));
    let response = match body {
        Ok(body) => {
            request.body = body;
            answer(&request, &state, &assets)
        }
        Err(refusal) => refusal,
    };
    response.write(&mut stream, accepts_gzip(&request.headers));
    // Each reply promises Connection: close. A worker started during accept
    // can keep a copy of the socket long after this handler returns.
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

/// What `dui open` and `dui serve` were asked for.
pub struct ViewerOptions {
    pub viewer: Preference,
    pub run_dirs: Vec<PathBuf>,
    pub port: u16,
    pub open_browser: bool,
    pub execution_enabled: bool,
    /// The origin of the developer's running local server.
    pub server: Option<Url>,
}

/// A viewer that has its port, and answers once it runs.
struct Listening {
    listener: TcpListener,
    state: SharedState,
    assets: ViewerAssets,
    url: String,
}

impl Listening {
    fn open(assets: ViewerAssets, port: u16, state: ViewerState) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .map_err(|e| format!("failed to bind viewer port: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        Ok(Self {
            listener,
            state: Arc::new(Mutex::new(state)),
            assets,
            url: format!("http://127.0.0.1:{port}"),
        })
    }

    fn run(self) {
        for incoming in self.listener.incoming() {
            let Ok(stream) = incoming else {
                continue;
            };
            let state = Arc::clone(&self.state);
            let assets = self.assets.clone();
            thread::spawn(move || handle_connection(stream, state, assets));
        }
    }
}

fn state_for(
    run_dirs: Vec<PathBuf>,
    execution_enabled: bool,
    server: Option<Url>,
) -> Result<ViewerState, String> {
    let execution_assets =
        tempfile::tempdir().map_err(|e| format!("failed to create execution asset cache: {e}"))?;
    let mut state = new_state(run_dirs, execution_enabled, execution_assets);
    state.live = server.map(LiveServer::new);
    Ok(state)
}

pub fn serve(options: ViewerOptions) -> Reply {
    let assets = ViewerAssets::discover(options.viewer).map_err(|reason| failure(2, &reason))?;
    let viewer = state_for(options.run_dirs, options.execution_enabled, options.server)
        .and_then(|state| Listening::open(assets, options.port, state))
        .map_err(|reason| failure(3, &reason))?;
    let url = viewer.url.clone();

    println!("{url}");
    let _ = std::io::stdout().flush();

    if options.open_browser {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let _ = Command::new(opener).arg(&url).spawn();
    }

    viewer.run();
    Ok(json!({ "url": url }))
}

/// Serves the selected run to the desktop viewer, with the developer's server when supplied.
pub fn follow_beside(
    run_dir: PathBuf,
    server: Option<Url>,
    home: Option<PathBuf>,
) -> Result<String, String> {
    let mut state = state_for(vec![run_dir], true, server)?;
    state.archive_home = home;
    let viewer = Listening::open(ViewerAssets::EmbeddedGpui, 0, state)?;
    let url = viewer.url.clone();
    thread::spawn(move || viewer.run());
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::handle_connection;
    use crate::viewer::{
        assets::ViewerAssets,
        http::gzip_compress,
        opened_archive::open_archive,
        run_list::review_api,
        state::{SharedState, ViewerState, new_state},
        test_support::{get, get_with_headers, request_with_headers, state},
    };
    use serde_json::{Value, json};
    use std::{
        collections::BTreeMap,
        fs,
        io::{Read, Write},
        net::{Ipv4Addr, TcpListener, TcpStream},
        path::{Path, PathBuf},
        sync::{Arc, Mutex},
        thread,
    };

    #[test]
    fn every_viewer_route_requires_a_local_request() {
        let empty = tempfile::tempdir().expect("empty archive");
        let state = state(vec![empty.path().to_owned()]);
        let assets = ViewerAssets::EmbeddedGpui;
        for path in [
            "/api/source-model",
            "/api/source-model/",
            "/api/audit",
            "/api/audit/",
            "/api/comments",
            "/api/comments/",
            "/api/diff",
            "/api/diff/",
            "/api/diff/overlay",
            "/api/glyph-fonts",
            "/api/responsive",
            "/api/live",
            "/api/live/model",
            "/archive/runs.json",
            "/archive/r/missing/file",
            "/",
            "/unknown.js",
        ] {
            let method = if path == "/api/responsive" {
                "POST"
            } else {
                "GET"
            };
            for (host, site) in [("other.example", "same-origin"), ("{addr}", "cross-site")] {
                let headers = format!(
                    "Host: {host}\r\nOrigin: http://{host}\r\nSec-Fetch-Site: {site}\r\nContent-Type: application/json\r\n"
                );
                let response = request_with_headers(&state, &assets, method, path, &headers);
                assert!(
                    response.starts_with("HTTP/1.1 403 "),
                    "{path} {headers}: {response}"
                );
            }
        }
        for headers in ["Host: {addr}\r\n", "Host: localhost:{port}\r\n"] {
            let response = get_with_headers(&state, &assets, "/archive/runs.json", headers);
            assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
        }
    }

    #[test]
    fn a_live_reply_ends_even_when_a_worker_keeps_a_copy_of_the_socket() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("listen");
        let address = listener.local_addr().expect("address");
        let mut client = TcpStream::connect(address).expect("connect");
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .expect("timeout");
        write!(
            client,
            "GET /archive/runs.json HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
        )
        .expect("request");
        let (stream, _) = listener.accept().expect("accept");
        let inherited = stream.try_clone().expect("worker socket");
        let dir = tempfile::tempdir().expect("archive");
        let viewer = state(vec![dir.path().join("missing-run")]);
        handle_connection(stream, viewer, ViewerAssets::EmbeddedGpui);
        let mut response = String::new();
        client.read_to_string(&mut response).expect("end of reply");
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert_eq!(response.split_once("\r\n\r\n").expect("body").1, "[]");
        drop(inherited);
    }

    #[test]
    fn gpui_runs_manifest_resolves_graph_models_and_review_members() {
        let dir = tempfile::tempdir().expect("dir");
        let paths = [("latest", "p", 3), ("other", "q", 2), ("first", "p", 1)].map(
            |(name, project, time)| {
                let run = dir.path().join(name);
                fs::create_dir(&run).expect("run");
                fs::write(
                    run.join("snapshot.json"),
                    json!({"projectId":project,"projectName":project,"timestampMs":time})
                        .to_string(),
                )
                .expect("snapshot");
                for file in [
                    "report.json",
                    "graph.json",
                    "source-model.json",
                    "expanded-model.json",
                ] {
                    fs::write(run.join(file), "{}").expect("member");
                }
                run
            },
        );
        let state = state(paths.into());
        let fetch = |path: &str| get(&state, &ViewerAssets::EmbeddedGpui, path);
        let json = |path: &str| -> Value {
            let response = fetch(path);
            assert!(response.starts_with("HTTP/1.1 200"), "{path}");
            serde_json::from_str(response.split_once("\r\n\r\n").expect("body").1).expect("json")
        };
        let runs = json("/archive/runs.json");
        assert_eq!(runs.as_array().expect("runs").len(), 3);
        let after = runs[0]["key"].as_str().expect("key");
        let before = runs[2]["key"].as_str().expect("baseline");
        assert_eq!(runs[0]["archive"], format!("{after}/graph.json"));
        assert_ne!(runs[0]["name"], runs[2]["name"]);
        assert_eq!(runs[0]["comments"], format!("{after}/comments.json"));
        assert_eq!(runs[0]["writableComments"], true);
        assert_eq!(runs[0]["diffWith"], json!([before]));
        assert!(runs[1]["diffWith"].is_null() && runs[2]["diffWith"].is_null());
        let graph = json(&format!("/archive/{after}/graph.json"));
        for (field, file) in [
            ("sourceModel", "source-model.json"),
            ("expandedModel", "expanded-model.json"),
        ] {
            assert_eq!(graph[field], file);
            assert_eq!(json(&format!("/archive/{after}/{file}")), json!({}));
        }
        assert!(
            fetch(&format!("/archive/{after}/comments.json"))
                .contains(&format!("Location: /api/comments?run={after}\r\n"))
        );
        assert!(
            fetch(&format!("/archive/diffs/{before}__{after}.json")).contains(&format!(
                "Location: /api/diff?before={before}&after={after}&pixels=0\r\n"
            ))
        );
        assert!(review_api("bad\r\nheader/comments.json").is_none());
    }

    struct TestResponse {
        status: u16,
        headers: BTreeMap<String, String>,
        body: Vec<u8>,
    }

    fn send_test_request(
        state: &Arc<Mutex<ViewerState>>,
        request_target: &str,
        extra_headers: &[(&str, &str)],
    ) -> TestResponse {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let state = Arc::clone(state);
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            handle_connection(stream, state, ViewerAssets::Directory(PathBuf::new()));
        });
        let mut client = TcpStream::connect(addr).expect("connect");
        let mut raw_req = format!("GET {request_target} HTTP/1.1\r\nHost: {addr}\r\n");
        for (name, value) in extra_headers {
            raw_req.push_str(&format!("{name}: {value}\r\n"));
        }
        raw_req.push_str("\r\n");
        client.write_all(raw_req.as_bytes()).expect("write request");
        let mut raw_res = Vec::new();
        client.read_to_end(&mut raw_res).expect("read response");
        server.join().expect("server thread");

        let split = raw_res
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("http header separator");
        let head = std::str::from_utf8(&raw_res[..split]).expect("utf8 headers");
        let body = raw_res[split + 4..].to_vec();
        let mut lines = head.split("\r\n");
        let status_line = lines.next().expect("status line");
        let status = status_line
            .split_whitespace()
            .nth(1)
            .expect("status code")
            .parse::<u16>()
            .expect("u16 status");
        let mut headers = BTreeMap::new();
        for line in lines {
            if let Some((name, value)) = line.split_once(':') {
                headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
            }
        }
        TestResponse {
            status,
            headers,
            body,
        }
    }

    fn gunzip(bytes: &[u8]) -> Vec<u8> {
        let mut decoder = flate2::read::GzDecoder::new(bytes);
        let mut out = Vec::new();
        decoder.read_to_end(&mut out).expect("valid gzip stream");
        out
    }

    #[test]
    fn tree_alias_tracks_default_and_only_serves_referenced_files() {
        let first = tempfile::tempdir().expect("first");
        let second = tempfile::tempdir().expect("second");
        let state = Arc::new(Mutex::new(new_state(
            vec![],
            false,
            tempfile::tempdir().expect("assets"),
        )));
        let first_key = "a".repeat(64);
        let second_key = "b".repeat(64);
        for (key, dir) in [(first_key.as_str(), &first), (second_key.as_str(), &second)] {
            let root = dir.path();
            fs::write(root.join("graph.json"), r#"{"cells":[{"renderTreePath":"render-trees/0.json"},{},{"renderTreePath":"render-trees/1.json"}]}"#).expect("graph");
            let trees = root.join("render-trees");
            fs::create_dir(&trees).expect("trees");
            let body = json!([key]).to_string();
            fs::write(trees.join("0.json"), &body).expect("tree");
            fs::write(trees.join("1.json"), "[]").expect("stale");
            {
                let mut guard = state.lock().expect("lock");
                guard.run_roots.insert(key.into(), root.to_owned());
                guard.default_run_key = Some(key.into());
            }
            let response = send_test_request(&state, "/archive/render-trees/0.json", &[]);
            assert_eq!(response.status, 200);
            assert_eq!(response.headers["cache-control"], "no-store");
            assert_eq!(response.body, body.as_bytes());
            assert_eq!(
                send_test_request(&state, "/archive/render-trees/1.json", &[]).status,
                404
            );
        }
        for prefix in ["/archive", "/archive/r"] {
            let path = format!("{prefix}/{first_key}/render-trees/0.json");
            let keyed = send_test_request(&state, &path, &[]);
            assert_eq!(keyed.status, 200);
            assert_eq!(
                keyed.headers["cache-control"],
                "public, max-age=31536000, immutable"
            );
            assert_eq!(keyed.body, json!([first_key]).to_string().as_bytes());
        }
        #[cfg(unix)]
        {
            let trees = second.path().join("render-trees");
            fs::rename(&trees, second.path().join("saved")).expect("move trees");
            std::os::unix::fs::symlink(first.path().join("render-trees"), trees).expect("link");
            assert_eq!(
                send_test_request(&state, "/archive/render-trees/0.json", &[]).status,
                404
            );
        }
    }

    /// A viewer of one run with two screens: a long and a short render tree, an HTML snapshot
    /// and a PNG.
    struct ArchiveViewer {
        _run: tempfile::TempDir,
        state: SharedState,
        run_key: String,
        graph: Value,
        tree_0: Vec<Value>,
        tree_1: Vec<Value>,
        snapshot_name: String,
        png_bytes: Vec<u8>,
    }

    fn archive_viewer() -> ArchiveViewer {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let snapshot_name = format!("{}-1440.html", "c".repeat(64));
        let font = format!("asset-{}.woff2", "a".repeat(64));
        let picture = format!("asset-{}.png", "d".repeat(64));
        fs::write(root.join(&picture), b"image").expect("snapshot picture");
        fs::write(root.join(&font), b"font").expect("snapshot font");
        let snapshot_html = format!(
            "<!doctype html><html><head><title>Snap</title></head><body>{}</body></html>",
            "<section><p>Repeated snapshot markup for compression.</p></section>".repeat(32)
        );
        fs::write(root.join(&snapshot_name), &snapshot_html).expect("snapshot html");
        let png_bytes = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0u8].repeat(120);
        fs::write(root.join("shot.png"), &png_bytes).expect("png");

        let mut tree_0: Vec<Value> = (0..64)
            .map(|i| {
                json!({
                    "id": format!("div#{i}"),
                    "tag": "div",
                    "text": format!("Card section number {i} with repeated layout properties"),
                    "rect": { "x": 16, "y": i * 24, "width": 320, "height": 20 },
                    "style": { "display": "flex", "color": "rgb(17, 24, 39)", "fontSize": "14px" }
                })
            })
            .collect();
        tree_0.push(json!({
            "id": "a#pricing",
            "tag": "a",
            "text": "Pricing",
            "rect": { "x": 20, "y": 12, "width": 96, "height": 32 },
            "attributes": { "href": "/pricing" },
            "style": { "display": "inline-flex" }
        }));
        let tree_1 = vec![json!({
            "id": "h1#title",
            "tag": "h1",
            "text": "Pricing plans",
            "rect": { "x": 24, "y": 40, "width": 400, "height": 48 },
            "style": { "fontSize": "32px" }
        })];

        let graph_disk = json!({
            "nodes": [
                {"id": "screen:/", "kind": "screen", "label": "/"},
                {"id": "screen:/pricing", "kind": "screen", "label": "/pricing"}
            ],
            "edges": [
                {"kind": "linksTo", "source": "screen:/", "target": "screen:/pricing"}
            ]
        });
        fs::write(root.join("graph.json"), graph_disk.to_string()).expect("graph");
        let report_disk = json!({
            "cells": [
                {
                    "path": "/",
                    "width": 1440,
                    "image": "shot.png",
                    "status": "verified",
                    "observation": {
                        "renderTree": &tree_0,
                        "htmlSnapshot": {
                            "file": &snapshot_name,
                            "assets": [font, picture],
                            "fidelity": "full",
                            "omitted": []
                        }
                    }
                },
                {
                    "path": "/pricing",
                    "width": 1440,
                    "status": "verified",
                    "observation": {
                        "renderTree": &tree_1
                    }
                }
            ]
        });
        fs::write(root.join("report.json"), report_disk.to_string()).expect("report");

        let exec_assets = tempfile::tempdir().expect("exec assets");
        let state = Arc::new(Mutex::new(new_state(
            vec![root.to_path_buf()],
            false,
            exec_assets,
        )));

        // Fetch runs.json to resolve the exact run key.
        let runs_res = send_test_request(&state, "/archive/runs.json", &[]);
        assert_eq!(runs_res.status, 200);
        let runs: Value = serde_json::from_slice(&runs_res.body).expect("runs json");
        let run_key = runs[0]["key"].as_str().expect("run key").to_owned();
        ArchiveViewer {
            _run: dir,
            state,
            run_key,
            graph: graph_disk,
            tree_0,
            tree_1,
            snapshot_name,
            png_bytes,
        }
    }

    #[test]
    fn http_viewer_compresses_the_graph_only_for_a_client_that_accepts_it() {
        let viewer = archive_viewer();
        // Uncompressed graph.json (no Accept-Encoding).
        let plain_graph = send_test_request(&viewer.state, "/archive/graph.json", &[]);
        assert_eq!(plain_graph.status, 200);
        assert!(!plain_graph.headers.contains_key("content-encoding"));
        assert_eq!(
            plain_graph.headers.get("vary").map(String::as_str),
            Some("Accept-Encoding")
        );
        assert_eq!(
            plain_graph
                .headers
                .get("content-length")
                .map(String::as_str),
            Some(plain_graph.body.len().to_string().as_str())
        );

        // Rejected gzip (Accept-Encoding: gzip;q=0) returns uncompressed body cleanly.
        let rejected_gzip = send_test_request(
            &viewer.state,
            "/archive/graph.json",
            &[("Accept-Encoding", "gzip;q=0")],
        );
        assert_eq!(rejected_gzip.status, 200);
        assert!(!rejected_gzip.headers.contains_key("content-encoding"));
        assert_eq!(rejected_gzip.body, plain_graph.body);

        // Accepted gzip compresses JSON, sets headers, and decodes to exact plain JSON.
        let gzip_graph = send_test_request(
            &viewer.state,
            "/archive/graph.json",
            &[("Accept-Encoding", "gzip, deflate, br")],
        );
        assert_eq!(gzip_graph.status, 200);
        assert_eq!(
            gzip_graph
                .headers
                .get("content-encoding")
                .map(String::as_str),
            Some("gzip")
        );
        assert_eq!(
            gzip_graph.headers.get("vary").map(String::as_str),
            Some("Accept-Encoding")
        );
        assert_eq!(
            gzip_graph.headers.get("content-length").map(String::as_str),
            Some(gzip_graph.body.len().to_string().as_str())
        );
        assert!(
            gzip_graph.body.len() < plain_graph.body.len(),
            "expected gzip body ({}) < plain body ({})",
            gzip_graph.body.len(),
            plain_graph.body.len()
        );
        assert_eq!(gunzip(&gzip_graph.body), plain_graph.body);
    }

    #[test]
    fn http_viewer_serves_render_trees_on_demand() {
        let viewer = archive_viewer();
        let plain_graph = send_test_request(&viewer.state, "/archive/graph.json", &[]);
        assert_eq!(plain_graph.status, 200);

        // Initial graph omits inline renderTree, preserves linkAnchors, and shrinks drastically.
        let parsed_graph: Value = serde_json::from_slice(&plain_graph.body).expect("graph json");
        let cell0 = &parsed_graph["cells"][0];
        assert!(cell0.get("renderTree").is_none());
        assert_eq!(cell0["renderTreePath"], "render-trees/0.json");
        assert_eq!(cell0["renderTreeCount"], viewer.tree_0.len());
        assert_eq!(
            cell0["linkAnchors"],
            json!([{"href":"/pricing","rect":{"x":20.0,"y":12.0,"width":96.0,"height":32.0}}])
        );
        let inline_baseline = serde_json::to_vec(&json!({
            "nodes": viewer.graph["nodes"],
            "edges": viewer.graph["edges"],
            "cells": [
                {"path": "/", "width": 1440, "image": "shot.png", "status": "verified", "renderTree": viewer.tree_0},
                {"path": "/pricing", "width": 1440, "status": "verified", "renderTree": viewer.tree_1}
            ]
        }))
        .expect("baseline json");
        assert!(
            plain_graph.body.len() * 5 < inline_baseline.len(),
            "expected >80% reduction: plain={} baseline={}",
            plain_graph.body.len(),
            inline_baseline.len()
        );

        // On-demand render-tree endpoint serves exact cell tree (gzipped & plain, all route forms).
        let tree0_gzip = send_test_request(
            &viewer.state,
            &format!("/archive/{}/render-trees/0.json", viewer.run_key),
            &[("Accept-Encoding", "gzip")],
        );
        assert_eq!(tree0_gzip.status, 200);
        assert_eq!(
            tree0_gzip
                .headers
                .get("content-encoding")
                .map(String::as_str),
            Some("gzip")
        );
        assert_eq!(
            tree0_gzip.headers.get("vary").map(String::as_str),
            Some("Accept-Encoding")
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&gunzip(&tree0_gzip.body)).expect("decoded tree 0"),
            Value::Array(viewer.tree_0)
        );

        let tree1_plain = send_test_request(
            &viewer.state,
            &format!("/archive/r/{}/render-trees/1.json", viewer.run_key),
            &[("Accept-Encoding", "gzip")],
        );
        assert_eq!(tree1_plain.status, 200);
        // Small JSON payload (< GZIP_MIN_BYTES) stays uncompressed.
        assert!(!tree1_plain.headers.contains_key("content-encoding"));
        assert_eq!(
            serde_json::from_slice::<Value>(&tree1_plain.body).expect("tree 1"),
            Value::Array(viewer.tree_1)
        );

        // Out-of-range and malformed render-tree paths return 404.
        assert_eq!(
            send_test_request(&viewer.state, "/archive/render-trees/99.json", &[]).status,
            404
        );
        assert_eq!(
            send_test_request(&viewer.state, "/archive/render-trees/01.json", &[]).status,
            404
        );
    }

    #[test]
    fn cross_site_links_open_only_the_viewer_document() {
        let dir = tempfile::tempdir().expect("viewer");
        fs::write(dir.path().join("index.html"), "viewer").expect("page");
        let assets = ViewerAssets::Directory(dir.path().canonicalize().expect("viewer root"));
        let state = state(vec![]);
        for (host, method, path, mode, dest, expected) in [
            ("{addr}", "GET", "/", "navigate", "document", 200),
            ("other.example", "GET", "/", "navigate", "document", 403),
            ("{addr}", "GET", "/", "navigate", "iframe", 403),
            ("{addr}", "GET", "/", "cors", "document", 403),
            ("{addr}", "POST", "/", "navigate", "document", 403),
            ("{addr}", "GET", "/api/live", "navigate", "document", 403),
            (
                "{addr}",
                "GET",
                "/archive/runs.json",
                "navigate",
                "document",
                403,
            ),
            (
                "{addr}",
                "GET",
                "/archive/asset-bad.png",
                "no-cors",
                "image",
                403,
            ),
        ] {
            let headers = format!(
                "Host: {host}\r\nSec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: {mode}\r\nSec-Fetch-Dest: {dest}\r\n"
            );
            let response = request_with_headers(&state, &assets, method, path, &headers);
            assert!(
                response.starts_with(&format!("HTTP/1.1 {expected} ")),
                "{path} {headers}: {response}"
            );
        }
    }

    #[test]
    fn snapshot_fonts_allow_opaque_origins_on_local_requests() {
        let viewer = archive_viewer();
        let font = format!("/archive/asset-{}.woff2", "a".repeat(64));
        let response = send_test_request(
            &viewer.state,
            &font,
            &[
                ("Origin", "null"),
                ("Sec-Fetch-Site", "cross-site"),
                ("Sec-Fetch-Mode", "cors"),
                ("Sec-Fetch-Dest", "font"),
            ],
        );
        assert_eq!(response.status, 200);
        assert_eq!(response.headers["access-control-allow-origin"], "*");
        assert_eq!(response.body, b"font");
        let picture = format!("/archive/r/{}/asset-{}.png", viewer.run_key, "d".repeat(64));
        let response = send_test_request(
            &viewer.state,
            &picture,
            &[
                ("Sec-Fetch-Site", "cross-site"),
                ("Sec-Fetch-Mode", "no-cors"),
                ("Sec-Fetch-Dest", "image"),
            ],
        );
        assert_eq!(response.status, 200);
        assert_eq!(response.body, b"image");
        for (method, host) in [("POST", "{addr}"), ("GET", "other.example")] {
            let headers =
                format!("Host: {host}\r\nSec-Fetch-Site: cross-site\r\nSec-Fetch-Dest: image\r\n");
            let response = request_with_headers(
                &viewer.state,
                &ViewerAssets::EmbeddedGpui,
                method,
                &picture,
                &headers,
            );
            assert!(response.starts_with("HTTP/1.1 403 "), "{response}");
        }
    }

    #[test]
    fn http_viewer_compresses_snapshots_and_leaves_pictures_as_they_are() {
        let viewer = archive_viewer();
        // HTML snapshots are also gzipped when accepted and decode back to exact HTML.
        let snap_plain = send_test_request(
            &viewer.state,
            &format!("/archive/{}", viewer.snapshot_name),
            &[],
        );
        let snap_gzip = send_test_request(
            &viewer.state,
            &format!("/archive/{}", viewer.snapshot_name),
            &[("Accept-Encoding", "gzip")],
        );
        assert_eq!(snap_plain.status, 200);
        assert_eq!(snap_gzip.status, 200);
        assert_eq!(
            snap_gzip
                .headers
                .get("content-encoding")
                .map(String::as_str),
            Some("gzip")
        );
        assert_eq!(gunzip(&snap_gzip.body), snap_plain.body);

        // Binary PNG assets are never gzipped.
        let png_res = send_test_request(
            &viewer.state,
            "/archive/shot.png",
            &[("Accept-Encoding", "gzip")],
        );
        assert_eq!(png_res.status, 200);
        assert!(!png_res.headers.contains_key("content-encoding"));
        assert!(!png_res.headers.contains_key("vary"));
        assert_eq!(png_res.body, viewer.png_bytes);
    }

    #[test]
    fn showcase_archive_without_report_offloads_inline_cell_render_trees() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root");
        for name in ["excalidraw", "hoppscotch"] {
            let root = repo_root.join("fixtures/showcase").join(name);
            let raw_bytes = fs::read(root.join("graph.json")).expect("fixture graph.json");
            let opened = open_archive(&root).expect("open showcase fixture");
            let served_plain = opened.graph.response().expect("served graph");
            let served_gzip = gzip_compress(&served_plain).expect("gzipped graph");
            let parsed: Value = serde_json::from_slice(&served_plain).expect("parsed graph");
            let cells = parsed["cells"].as_array().expect("cells");
            assert!(!cells.is_empty(), "{name} has cells");
            for (idx, cell) in cells.iter().enumerate() {
                assert!(cell.get("renderTree").is_none(), "{name} cell {idx}");
                assert_eq!(
                    cell["renderTreePath"],
                    format!("render-trees/{idx}.json"),
                    "{name} cell {idx}"
                );
                assert!(opened.render_trees.contains_key(&idx), "{name} tree {idx}");
            }
            assert!(
                served_plain.len() * 10 < raw_bytes.len(),
                "{name}: expected >90% plain reduction, got {} -> {}",
                raw_bytes.len(),
                served_plain.len()
            );
            assert!(
                served_gzip.len() < served_plain.len(),
                "{name}: expected gzip ({}) < plain ({})",
                served_gzip.len(),
                served_plain.len()
            );
            eprintln!(
                "[measure] fixture={name} inline={}B plain={}B ({:.1}% smaller) gzip={}B ({:.1}% smaller)",
                raw_bytes.len(),
                served_plain.len(),
                (1.0 - served_plain.len() as f64 / raw_bytes.len() as f64) * 100.0,
                served_gzip.len(),
                (1.0 - served_gzip.len() as f64 / raw_bytes.len() as f64) * 100.0,
            );
        }
    }
}
