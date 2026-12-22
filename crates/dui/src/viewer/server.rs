//! Accepts connections and answers each request.

use super::{
    assets::{Preference, ViewerAssets},
    execution,
    http::{Responder, accepts_gzip, is_same_origin, parse_query, percent_decode},
    opened_archive::{OpenedArchive, is_safe_snapshot_name, open_archive, parse_render_tree_index},
    responsive,
    run_list::{is_run_key, list_archives, review_api, review_root, run_manifest, sha256_hex},
    sessions::start_hot_session,
    snapshots::{execution_asset, snapshot_policy, with_asset_base},
    state::{ViewerState, new_state},
};
use crate::{Reply, audit, comments, diff, failure};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

fn is_valid_overlay_name(name: &str) -> bool {
    name.len() == 25
        && name.ends_with("-diff.png")
        && name[..16].bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn handle_connection(
    mut stream: TcpStream,
    state: Arc<Mutex<ViewerState>>,
    assets: ViewerAssets,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.trim().is_empty() {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else {
        return;
    };
    let Some(target) = parts.next() else {
        return;
    };

    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            let key = name.trim().to_ascii_lowercase();
            let val = value.trim();
            if key == "accept-encoding" {
                headers
                    .entry(key)
                    .and_modify(|existing: &mut String| {
                        if !existing.is_empty() && !val.is_empty() {
                            existing.push_str(", ");
                        }
                        existing.push_str(val);
                    })
                    .or_insert_with(|| val.to_owned());
            } else {
                headers.insert(key, val.to_owned());
            }
        }
    }

    let local_addr = stream.local_addr().ok();
    let mut http = Responder {
        stream: &mut stream,
        accept_gzip: accepts_gzip(&headers),
    };

    let content_length: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if content_length > 65536 {
        http.json(413, &json!({"status":"error","reason":"request-too-large"}));
        return;
    }
    let mut body_bytes = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body_bytes).is_err() {
        http.json(400, &json!({"status":"error","reason":"incomplete-body"}));
        return;
    }

    let (raw_path, raw_query) = target.split_once('?').unwrap_or((target, ""));
    let path = percent_decode(raw_path);
    let query = parse_query(raw_query);

    if path == "/api/responsive" {
        let host = headers.get("host").map(String::as_str).unwrap_or_default();
        let loopback = local_addr.is_some_and(|addr| {
            host == addr.to_string() || host == format!("localhost:{}", addr.port())
        });
        if method != "POST"
            || !loopback
            || headers.get("origin") != Some(&format!("http://{host}"))
            || headers.get("content-type").map(String::as_str) != Some("application/json")
        {
            http.json(403, &json!({"reason":"forbidden-origin"}));
            return;
        }
        let result = serde_json::from_slice(&body_bytes)
            .map_err(|_| failure(2, "invalid-json"))
            .and_then(|body| responsive::command(&state, &body));
        match result {
            Ok(body) => http.json(200, &body),
            Err((code, body)) => http.json(if code == 2 { 400 } else { 500 }, &body),
        }
        return;
    }
    if path == "/api/source-model" || path == "/api/source-model/" {
        if !is_same_origin(&headers) {
            http.json(403, &json!({"status":"error","reason":"forbidden-origin"}));
            return;
        }
        if method != "GET" {
            http.send(405, "text/plain", "no-store", b"");
            return;
        }
        let requested_key = query.get("run").map(String::as_str);
        let resolved = {
            let Ok(mut guard) = state.lock() else {
                http.json(500, &json!({"status":"error"}));
                return;
            };
            let mut key = requested_key
                .map(str::to_owned)
                .or_else(|| guard.default_run_key.clone());
            let mut root = key
                .as_deref()
                .and_then(|key| guard.run_roots.get(key).cloned());
            if root.is_none() {
                let listed = list_archives(&guard);
                guard.default_run_key = listed
                    .first()
                    .and_then(|archive| archive.run["key"].as_str())
                    .map(str::to_owned);
                for archive in &listed {
                    if let Some(key) = archive.run["key"].as_str() {
                        guard.run_roots.insert(key.to_owned(), archive.root.clone());
                    }
                }
                let picked = match requested_key {
                    None => listed.first(),
                    Some(key) => listed
                        .iter()
                        .find(|archive| archive.run["key"].as_str() == Some(key)),
                };
                if let Some(archive) = picked {
                    key = archive.run["key"].as_str().map(str::to_owned);
                    root = Some(archive.root.clone());
                }
            }
            key.zip(root)
        };
        let Some((run_key, root)) = resolved else {
            http.json(404, &json!({"status":"error","reason":"run-not-found"}));
            return;
        };
        let slot = {
            let Ok(mut guard) = state.lock() else {
                http.json(500, &json!({"status":"error"}));
                return;
            };
            guard.hot_sessions.reserve(&run_key)
        };
        // Parse and validate once, outside the server lock. A simultaneous poll
        // and the first execution requests all wait for the same watcher.
        let session = match slot.get_or_init(|| start_hot_session(&root)) {
            Ok(session) => session,
            Err((status, reason)) => {
                if let Ok(mut guard) = state.lock() {
                    guard.hot_sessions.discard_failed(&run_key, &slot);
                }
                http.json(*status, &json!({"status":"error","reason":reason}));
                return;
            }
        };
        let since = query
            .get("revision")
            .and_then(|value| value.parse::<u64>().ok());
        if query.get("execute").is_some_and(|value| value != "0") {
            let (execution_enabled, asset_root) = {
                let Ok(guard) = state.lock() else {
                    http.json(500, &json!({"status":"error"}));
                    return;
                };
                (
                    guard.execution_enabled,
                    guard.execution_assets.path().to_path_buf(),
                )
            };
            let Some((current_revision, model, source_edit_ns)) = session.execution_snapshot()
            else {
                http.json(
                    500,
                    &json!({"status":"error","reason":"watch-state-poisoned"}),
                );
                return;
            };
            let requested_revision = since.unwrap_or(current_revision);
            if requested_revision != current_revision {
                http.json(
                    200,
                    &json!({
                        "status":"ok",
                        "execution":{
                            "status":"stale",
                            "result":"static",
                            "reason":"source-model-revision-changed",
                            "modelRevision":current_revision,
                        }
                    }),
                );
                return;
            }
            if !execution_enabled {
                http.json(
                    200,
                    &json!({
                        "status":"ok",
                        "execution":{
                            "status":"disabled",
                            "result":"static",
                            "reason":"execution-disabled-by-no-execute",
                            "modelRevision":current_revision,
                        }
                    }),
                );
                return;
            }
            let Some(component) = query.get("component").filter(|value| !value.is_empty()) else {
                http.json(400, &json!({"status":"error","reason":"missing-component"}));
                return;
            };
            let route = query
                .get("route")
                .filter(|value| !value.is_empty())
                .cloned();
            let Some(width) = query
                .get("width")
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|width| width.is_finite() && *width > 0.0)
            else {
                http.json(
                    400,
                    &json!({"status":"error","reason":"missing-or-invalid-width"}),
                );
                return;
            };
            let height = query
                .get("height")
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|height| height.is_finite() && *height > 0.0);
            let state_name = query
                .get("state")
                .filter(|value| !value.is_empty())
                .cloned();
            let time = match query.get("time") {
                Some(value) if !value.is_empty() && value != "settle" => {
                    let Ok(time_ms) = value.parse::<u64>() else {
                        http.json(
                            400,
                            &json!({"status":"error","reason":"missing-or-invalid-time"}),
                        );
                        return;
                    };
                    crate::browserless_expand::ExecuteTimeSelection::TimeMs(time_ms)
                }
                Some(value) if value == "settle" => {
                    crate::browserless_expand::ExecuteTimeSelection::Settle
                }
                _ => crate::browserless_expand::ExecuteTimeSelection::Combined,
            };
            let body = session
                .execution_service()
                .request(execution::ExecutionWork {
                    background: query.get("background").is_some_and(|value| value == "1"),
                    archive_root: root,
                    asset_root,
                    model,
                    revision: current_revision,
                    source_edit_ns,
                    host_language: crate::os_language::preferred_language(),
                    inputs_hash: None,
                    component: component.clone(),
                    route,
                    state: state_name,
                    time,
                    width,
                    height,
                });
            http.json(200, &body);
            return;
        }
        let status_since = query
            .get("statusRevision")
            .and_then(|value| value.parse::<u64>().ok());
        let wait = query.get("wait").is_some_and(|value| value != "0");
        let body = session.response(since, status_since, wait);
        http.json(200, &body);
        return;
    }

    if let Some(mut archive_name) = path.strip_prefix("/archive/") {
        // Pages-style members and legacy /archive/r/<run>/<name> snapshots.
        if method == "GET"
            && let Some(api) = review_api(archive_name)
        {
            http.send_with(
                307,
                "text/plain",
                "no-store",
                &format!("Location: {api}\r\n"),
                b"",
            );
            return;
        }
        let mut path_key = None;
        if let Some((key, name)) = archive_name
            .strip_prefix("r/")
            .unwrap_or(archive_name)
            .split_once('/')
            && is_run_key(key)
        {
            path_key = Some(key);
            archive_name = name;
        }
        if method != "GET" {
            http.send(405, "text/plain", "no-store", b"");
            return;
        }
        if archive_name == "runs.json" {
            let archives = match state.lock() {
                Ok(mut guard) => {
                    let listed = list_archives(&guard);
                    guard.default_run_key = listed
                        .first()
                        .and_then(|a| a.run["key"].as_str())
                        .map(str::to_owned);
                    for a in &listed {
                        if let Some(k) = a.run["key"].as_str() {
                            guard.run_roots.insert(k.to_owned(), a.root.clone());
                        }
                    }
                    listed
                }
                Err(_) => {
                    http.json(500, &json!({"status":"error"}));
                    return;
                }
            };
            let runs = run_manifest(archives);
            http.json(200, &Value::Array(runs));
            return;
        }

        struct ResolvedArchive {
            run_key: String,
            root: PathBuf,
            cached: Option<Arc<OpenedArchive>>,
        }
        let requested_key = path_key.or_else(|| query.get("run").map(String::as_str));
        // Fast O(1) lookup for cached run root + image manifest without holding the mutex during disk I/O.
        let resolved: Option<ResolvedArchive> = {
            let Ok(mut guard) = state.lock() else {
                http.json(500, &json!({"status":"error"}));
                return;
            };
            let key_opt = match requested_key {
                Some(k) => Some(k.to_owned()),
                None => guard.default_run_key.clone(),
            };
            let mut root_opt = key_opt
                .as_deref()
                .and_then(|k| guard.run_roots.get(k).cloned());
            let mut final_key = key_opt;
            if root_opt.is_none() {
                let listed = list_archives(&guard);
                guard.default_run_key = listed
                    .first()
                    .and_then(|a| a.run["key"].as_str())
                    .map(str::to_owned);
                for a in &listed {
                    if let Some(k) = a.run["key"].as_str() {
                        guard.run_roots.insert(k.to_owned(), a.root.clone());
                    }
                }
                let picked = match requested_key {
                    None => listed.first(),
                    Some(k) => listed.iter().find(|a| a.run["key"].as_str() == Some(k)),
                };
                if let Some(entry) = picked
                    && let Some(k) = entry.run["key"].as_str()
                {
                    final_key = Some(k.to_owned());
                    root_opt = Some(entry.root.clone());
                }
            }
            match (final_key, root_opt) {
                (Some(run_key), Some(root)) => {
                    let cached = guard.archives.get(&run_key).cloned();
                    Some(ResolvedArchive {
                        run_key,
                        root,
                        cached,
                    })
                }
                _ => None,
            }
        };

        let Some(ResolvedArchive {
            run_key,
            root,
            cached,
        }) = resolved
        else {
            http.send(404, "text/plain", "no-store", b"");
            return;
        };
        let run_key_for_base = run_key.clone();

        let opened = match cached {
            Some(archive) => archive,
            None => {
                let Ok(archive) = open_archive(&root) else {
                    http.send(404, "text/plain", "no-store", b"");
                    return;
                };
                let archive = Arc::new(archive);
                if let Ok(mut guard) = state.lock() {
                    guard.archives.insert(run_key, Arc::clone(&archive));
                }
                archive
            }
        };
        let graph = &opened.graph;
        let images = &opened.images;

        if archive_name == "graph.json" {
            let Ok(graph_bytes) = graph.response() else {
                http.send(500, "text/plain", "no-store", b"");
                return;
            };
            http.send(
                200,
                "application/json; charset=utf-8",
                "no-store",
                &graph_bytes,
            );
            return;
        }
        if let Some(index) = parse_render_tree_index(archive_name) {
            let cache = if requested_key.is_some() {
                "public, max-age=31536000, immutable"
            } else {
                "no-store"
            };
            if let Some(tree_bytes) = opened.render_trees.get(&index) {
                http.send(200, "application/json; charset=utf-8", cache, tree_bytes);
            } else if opened.split_trees.contains(&index)
                && let Ok(root) = root.canonicalize()
                && let Ok(path) = root.join(archive_name).canonicalize()
                && path == root.join(archive_name)
                && let Ok(tree_bytes) = fs::read(path)
            {
                http.send(200, "application/json; charset=utf-8", cache, &tree_bytes);
            } else {
                http.send(404, "text/plain", "no-store", b"");
            }
            return;
        }
        if (archive_name == "source-model.json"
            || archive_name == crate::expanded_archive::ARCHIVE_FILE
            || archive_name == crate::source_inputs::ARCHIVE_FILE)
            && images.contains(archive_name)
            && let Ok(bytes) = fs::read(root.join(archive_name))
        {
            http.send(
                200,
                "application/json; charset=utf-8",
                "public, max-age=31536000, immutable",
                &bytes,
            );
            return;
        }
        if images.contains(archive_name)
            && let Ok(img_path) = root.join(archive_name).canonicalize()
            && img_path.parent() == Some(root.as_path())
            && let Ok(bytes) = fs::read(&img_path)
        {
            // Saved archive files are content-immutable per run directory.
            if is_safe_snapshot_name(archive_name) {
                let host = headers.get("host").map(String::as_str).unwrap_or_default();
                http.send_with(
                    200,
                    "text/html; charset=utf-8",
                    "public, max-age=31536000, immutable",
                    &snapshot_policy(host),
                    &with_asset_base(&bytes, &run_key_for_base),
                );
            } else if let Some(media) = crate::snapshot_assets::media_type(archive_name)
                .filter(|_| crate::snapshot_assets::is_asset_name(archive_name))
            {
                // Fonts load in CORS mode from the sandboxed (opaque-origin) snapshot.
                http.send_with(
                    200,
                    media,
                    "public, max-age=31536000, immutable",
                    "Access-Control-Allow-Origin: *\r\nX-Content-Type-Options: nosniff\r\n",
                    &bytes,
                );
            } else {
                http.send(
                    200,
                    "image/png",
                    "public, max-age=31536000, immutable",
                    &bytes,
                );
            }
            return;
        }
        let execution_root = state
            .lock()
            .ok()
            .map(|guard| guard.execution_assets.path().to_path_buf());
        if let Some((bytes, media)) = execution_root
            .as_deref()
            .and_then(|root| execution_asset(root, archive_name))
        {
            http.send_with(
                200,
                media,
                "public, max-age=31536000, immutable",
                "Access-Control-Allow-Origin: *\r\nX-Content-Type-Options: nosniff\r\n",
                &bytes,
            );
            return;
        }
        http.send(404, "text/plain", "no-store", b"");
        return;
    }

    if path == "/api/audit" || path == "/api/audit/" {
        if !is_same_origin(&headers) {
            http.json(403, &json!({"status":"error","reason":"forbidden-origin"}));
            return;
        }
        if method != "GET" {
            http.send(405, "text/plain", "no-store", b"");
            return;
        }
        let run_key = query.get("run").map(String::as_str);
        let goal = query.get("goal").and_then(|g| g.parse::<f64>().ok());
        let (resolved_key, root, cached_audit) = {
            let Ok(mut guard) = state.lock() else {
                http.json(500, &json!({"status":"error"}));
                return;
            };
            let requested = run_key.filter(|s| !s.is_empty());
            let mut key_opt = requested
                .map(str::to_owned)
                .or_else(|| guard.default_run_key.clone());
            let mut root_opt = key_opt
                .as_deref()
                .and_then(|k| guard.run_roots.get(k).cloned());
            if root_opt.is_none() {
                let listed = list_archives(&guard);
                guard.default_run_key = listed
                    .first()
                    .and_then(|a| a.run["key"].as_str())
                    .map(str::to_owned);
                for a in &listed {
                    if let Some(k) = a.run["key"].as_str() {
                        guard.run_roots.insert(k.to_owned(), a.root.clone());
                    }
                }
                let picked = match requested {
                    None => listed.first(),
                    Some(k) => listed.iter().find(|a| a.run["key"].as_str() == Some(k)),
                };
                if let Some(entry) = picked
                    && let Some(k) = entry.run["key"].as_str()
                {
                    key_opt = Some(k.to_owned());
                    root_opt = Some(entry.root.clone());
                }
            }
            let Some(k) = key_opt else {
                http.json(404, &json!({"status":"error","reason":"run-not-found"}));
                return;
            };
            let Some(r) = root_opt else {
                http.json(404, &json!({"status":"error","reason":"run-not-found"}));
                return;
            };
            let cache_k = format!(
                "{k}:{}",
                goal.map_or("default".to_owned(), |g| format!("{g:.2}"))
            );
            let cached = guard.audit_cache.get(&cache_k).cloned();
            (k, r, cached)
        };
        if let Some(reply) = cached_audit {
            http.json(200, &reply);
            return;
        }
        match audit::audit_run(&root, goal) {
            Ok(mut reply) => {
                if let Some(obj) = reply.as_object_mut() {
                    obj.remove("run");
                    obj.insert("runKey".into(), json!(resolved_key));
                }
                let cache_k = format!(
                    "{resolved_key}:{}",
                    goal.map_or("default".to_owned(), |g| format!("{g:.2}"))
                );
                if let Ok(mut guard) = state.lock() {
                    guard.audit_cache.insert(cache_k, reply.clone());
                }
                http.json(200, &reply);
            }
            Err((code, err)) => {
                http.json(if code == 2 { 400 } else { 500 }, &err);
            }
        }
        return;
    }

    if path == "/api/comments" || path == "/api/comments/" {
        if !is_same_origin(&headers) {
            http.json(403, &json!({"status":"error","reason":"forbidden-origin"}));
            return;
        }
        if method == "GET" {
            let mut args = serde_json::Map::new();
            if let Some(pid) = query.get("projectId").filter(|s| !s.is_empty()) {
                args.insert("projectId".into(), json!(pid));
            }
            if let Some(run_key) = query.get("run").filter(|s| !s.is_empty()) {
                let Some(root) = state
                    .lock()
                    .ok()
                    .and_then(|guard| review_root(&guard, run_key))
                else {
                    http.json(404, &json!({"status":"error","reason":"run-not-found"}));
                    return;
                };
                args.insert("run".into(), json!(root));
            }
            if let Some(status) = query.get("status").filter(|s| !s.is_empty()) {
                args.insert("status".into(), json!(status));
            }
            if let Some(screen_path) = query.get("path").filter(|s| !s.is_empty()) {
                args.insert("path".into(), json!(screen_path));
            }
            if let Some(w) = query.get("width").and_then(|s| s.parse::<u64>().ok()) {
                args.insert("width".into(), json!(w));
            }
            match comments::list(&Value::Object(args)) {
                Ok(reply) => http.json(200, &reply),
                Err((code, err)) => {
                    http.json(if code == 2 { 400 } else { 500 }, &err);
                }
            }
            return;
        }
        if method != "POST" {
            http.send(405, "text/plain", "no-store", b"");
            return;
        }
        let Ok(mut body) = serde_json::from_slice::<Value>(&body_bytes) else {
            http.json(400, &json!({"status":"error","reason":"invalid-json"}));
            return;
        };
        if !body.is_object() {
            http.json(400, &json!({"status":"error","reason":"invalid-json"}));
            return;
        }
        let op = body["op"].as_str().unwrap_or("").to_owned();
        if op == "add" {
            if let Some(run_key) = body["run"].as_str().filter(|s| !s.is_empty()) {
                let archive = state
                    .lock()
                    .ok()
                    .map(|g| list_archives(&g))
                    .and_then(|list| {
                        list.into_iter()
                            .find(|a| a.run["key"].as_str() == Some(run_key))
                    });
                let Some(entry) = archive else {
                    http.json(404, &json!({"status":"error","reason":"run-not-found"}));
                    return;
                };
                if let Some(obj) = body.as_object_mut() {
                    obj.insert("run".into(), json!(entry.root.display().to_string()));
                }
            }
            match comments::add(&body) {
                Ok(reply) => {
                    if let Ok(mut guard) = state.lock() {
                        guard.audit_cache.clear();
                    }
                    http.json(200, &reply);
                }
                Err((code, err)) => {
                    http.json(if code == 2 { 400 } else { 500 }, &err);
                }
            }
            return;
        }
        if op == "resolve" {
            match comments::resolve(&body) {
                Ok(reply) => {
                    if let Ok(mut guard) = state.lock() {
                        guard.audit_cache.clear();
                    }
                    http.json(200, &reply);
                }
                Err((code, err)) => {
                    http.json(if code == 2 { 400 } else { 500 }, &err);
                }
            }
            return;
        }
        if op == "reopen" {
            match comments::reopen(&body) {
                Ok(reply) => {
                    if let Ok(mut guard) = state.lock() {
                        guard.audit_cache.clear();
                    }
                    http.json(200, &reply);
                }
                Err((code, err)) => {
                    http.json(if code == 2 { 400 } else { 500 }, &err);
                }
            }
            return;
        }
        http.json(400, &json!({"status":"error","reason":"unknown-operation"}));
        return;
    }

    if path == "/api/diff" || path == "/api/diff/" || path == "/api/diff/overlay" {
        if !is_same_origin(&headers) {
            http.json(403, &json!({"status":"error","reason":"forbidden-origin"}));
            return;
        }
        if method != "GET" {
            http.send(405, "text/plain", "no-store", b"");
            return;
        }
        let Some(before_key) = query.get("before").filter(|s| !s.is_empty()) else {
            http.json(
                400,
                &json!({"status":"error","reason":"missing-before-or-after"}),
            );
            return;
        };
        let Some(after_key) = query.get("after").filter(|s| !s.is_empty()) else {
            http.json(
                400,
                &json!({"status":"error","reason":"missing-before-or-after"}),
            );
            return;
        };
        let pair_key = format!("{before_key}:{after_key}");

        if path == "/api/diff/overlay" {
            let Some(file) = query.get("file").filter(|f| is_valid_overlay_name(f)) else {
                http.send(404, "text/plain", "no-store", b"");
                return;
            };
            let dir = state
                .lock()
                .ok()
                .and_then(|g| g.diff_overlay_dirs.get(&pair_key).cloned());
            if let Some(dir) = dir
                && let Ok(dir_canon) = dir.canonicalize()
                && let Ok(target) = dir.join(file).canonicalize()
                && target.parent() == Some(dir_canon.as_path())
                && let Ok(png) = fs::read(&target)
            {
                http.send(200, "image/png", "no-store", &png);
                return;
            }
            http.send(404, "text/plain", "no-store", b"");
            return;
        }

        let (before_root, after_root, overlay_dir) = {
            let Ok(mut guard) = state.lock() else {
                http.json(500, &json!({"status":"error"}));
                return;
            };
            let before = review_root(&guard, before_key);
            let after = review_root(&guard, after_key);
            let (Some(b), Some(a)) = (before, after) else {
                http.json(404, &json!({"status":"error","reason":"run-not-found"}));
                return;
            };
            let dir = guard
                .diff_overlay_dirs
                .entry(pair_key)
                .or_insert_with(|| {
                    std::env::temp_dir().join(format!(
                        "dui-viewer-diff-{}",
                        &sha256_hex(&format!("{}:{}", b.display(), a.display()))[..16]
                    ))
                })
                .clone();
            (b, a, dir)
        };

        let include_pixels =
            !matches!(query.get("pixels").map(String::as_str), Some("0" | "false"));
        let overlay_target = include_pixels.then_some(overlay_dir.as_path());
        match diff::compare_with_options(&before_root, &after_root, overlay_target, include_pixels)
        {
            Ok(parsed) => {
                http.json(
                    200,
                    &json!({
                        "beforeRunKey": before_key,
                        "afterRunKey": after_key,
                        "summary": parsed["summary"],
                        "screens": parsed["screens"],
                    }),
                );
            }
            Err((code, err)) => {
                http.json(if code == 2 { 400 } else { 500 }, &err);
            }
        }
        return;
    }

    if method != "GET" {
        http.send(405, "text/plain", "no-store", b"");
        return;
    }

    if let Some((bytes, mime)) = assets.asset(&path) {
        http.send(200, mime, "no-store", &bytes);
        return;
    }

    http.send(404, "text/plain", "no-store", b"Not Found");
}

pub fn serve(
    run_dirs: Vec<PathBuf>,
    preference: Preference,
    port: u16,
    open_browser: bool,
    execution_enabled: bool,
) -> Reply {
    let assets = ViewerAssets::discover(preference).map_err(|reason| failure(2, &reason))?;
    let execution_assets = tempfile::tempdir()
        .map_err(|e| failure(3, &format!("failed to create execution asset cache: {e}")))?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .map_err(|e| failure(3, &format!("failed to bind viewer port: {e}")))?;
    let actual_port = listener
        .local_addr()
        .map_err(|e| failure(3, &e.to_string()))?
        .port();
    let url = format!("http://127.0.0.1:{actual_port}");

    println!("{url}");
    let _ = std::io::stdout().flush();

    if open_browser {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let _ = Command::new(opener).arg(&url).spawn();
    }

    let state = Arc::new(Mutex::new(new_state(
        run_dirs,
        execution_enabled,
        execution_assets,
    )));
    for incoming in listener.incoming() {
        let Ok(stream) = incoming else {
            continue;
        };
        let state = Arc::clone(&state);
        let assets = assets.clone();
        thread::spawn(move || handle_connection(stream, state, assets));
    }

    Ok(json!({ "url": url }))
}

#[cfg(test)]
mod tests {
    use super::handle_connection;
    use crate::viewer::{
        assets::ViewerAssets,
        http::gzip_compress,
        opened_archive::open_archive,
        run_list::review_api,
        state::{ViewerState, new_state},
        test_support::{get, state},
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

    #[test]
    fn http_viewer_compresses_compressible_responses_and_serves_render_trees_on_demand() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let snapshot_name = format!("{}-1440.html", "c".repeat(64));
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
                        "renderTree": tree_0,
                        "htmlSnapshot": {
                            "file": snapshot_name,
                            "assets": [],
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
                        "renderTree": tree_1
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

        // 1. Uncompressed graph.json (no Accept-Encoding).
        let plain_graph = send_test_request(&state, "/archive/graph.json", &[]);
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

        // 2. Rejected gzip (Accept-Encoding: gzip;q=0) returns uncompressed body cleanly.
        let rejected_gzip = send_test_request(
            &state,
            "/archive/graph.json",
            &[("Accept-Encoding", "gzip;q=0")],
        );
        assert_eq!(rejected_gzip.status, 200);
        assert!(!rejected_gzip.headers.contains_key("content-encoding"));
        assert_eq!(rejected_gzip.body, plain_graph.body);

        // 3. Accepted gzip compresses JSON, sets headers, and decodes to exact plain JSON.
        let gzip_graph = send_test_request(
            &state,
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

        // 4. Initial graph omits inline renderTree, preserves linkAnchors, and shrinks drastically.
        let parsed_graph: Value = serde_json::from_slice(&plain_graph.body).expect("graph json");
        let cell0 = &parsed_graph["cells"][0];
        assert!(cell0.get("renderTree").is_none());
        assert_eq!(cell0["renderTreePath"], "render-trees/0.json");
        assert_eq!(cell0["renderTreeCount"], tree_0.len());
        assert_eq!(
            cell0["linkAnchors"],
            json!([{"href":"/pricing","rect":{"x":20.0,"y":12.0,"width":96.0,"height":32.0}}])
        );
        let inline_baseline = serde_json::to_vec(&json!({
            "nodes": graph_disk["nodes"],
            "edges": graph_disk["edges"],
            "cells": [
                {"path": "/", "width": 1440, "image": "shot.png", "status": "verified", "renderTree": tree_0},
                {"path": "/pricing", "width": 1440, "status": "verified", "renderTree": tree_1}
            ]
        }))
        .expect("baseline json");
        assert!(
            plain_graph.body.len() * 5 < inline_baseline.len(),
            "expected >80% reduction: plain={} baseline={}",
            plain_graph.body.len(),
            inline_baseline.len()
        );

        // 5. On-demand render-tree endpoint serves exact cell tree (gzipped & plain, all route forms).
        let tree0_gzip = send_test_request(
            &state,
            &format!("/archive/{run_key}/render-trees/0.json"),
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
            Value::Array(tree_0)
        );

        let tree1_plain = send_test_request(
            &state,
            &format!("/archive/r/{run_key}/render-trees/1.json"),
            &[("Accept-Encoding", "gzip")],
        );
        assert_eq!(tree1_plain.status, 200);
        // Small JSON payload (< GZIP_MIN_BYTES) stays uncompressed.
        assert!(!tree1_plain.headers.contains_key("content-encoding"));
        assert_eq!(
            serde_json::from_slice::<Value>(&tree1_plain.body).expect("tree 1"),
            Value::Array(tree_1)
        );

        // Out-of-range and malformed render-tree paths return 404.
        assert_eq!(
            send_test_request(&state, "/archive/render-trees/99.json", &[]).status,
            404
        );
        assert_eq!(
            send_test_request(&state, "/archive/render-trees/01.json", &[]).status,
            404
        );

        // 6. HTML snapshots are also gzipped when accepted and decode back to exact HTML.
        let snap_plain = send_test_request(&state, &format!("/archive/{snapshot_name}"), &[]);
        let snap_gzip = send_test_request(
            &state,
            &format!("/archive/{snapshot_name}"),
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

        // 7. Binary PNG assets are never gzipped.
        let png_res =
            send_test_request(&state, "/archive/shot.png", &[("Accept-Encoding", "gzip")]);
        assert_eq!(png_res.status, 200);
        assert!(!png_res.headers.contains_key("content-encoding"));
        assert!(!png_res.headers.contains_key("vary"));
        assert_eq!(png_res.body, png_bytes);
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
