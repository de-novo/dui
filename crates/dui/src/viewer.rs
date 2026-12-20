//! Embedded loopback HTTP server for `apps/canvas` (`dui open`).

use crate::{Reply, archive, audit, comments, diff, failure, sqlite_store::SqliteStore};
use dui_core::storage::{RunFilter, RunRepository};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, OnceLock},
    thread,
    time::Duration,
};

mod execution;
mod hot_reload;
mod responsive;

mod canvas_assets {
    include!(concat!(env!("OUT_DIR"), "/canvas_assets.rs"));
}

#[derive(Clone)]
struct ArchiveEntry {
    root: PathBuf,
    run: Value,
}

struct ViewerState {
    responsive_sessions: BTreeSet<String>,
    live_project: Option<PathBuf>,
    cli_paths: Vec<PathBuf>,
    extra_saved_paths: BTreeSet<PathBuf>,
    diff_overlay_dirs: BTreeMap<String, PathBuf>,
    run_roots: BTreeMap<String, PathBuf>,
    default_run_key: Option<String>,
    archive_images: BTreeMap<String, Arc<BTreeSet<String>>>,
    archive_graphs: BTreeMap<String, Arc<ArchiveGraph>>,
    audit_cache: BTreeMap<String, Value>,
    hot_sessions: HotSessions,
    execution_enabled: bool,
    execution_assets: tempfile::TempDir,
}

impl Drop for ViewerState {
    fn drop(&mut self) {
        for dir in self.diff_overlay_dirs.values() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn sha256_hex(input: &str) -> String {
    format!("{:x}", Sha256::digest(input.as_bytes()))
}

fn read_optional_json(path: &Path) -> Option<Value> {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

fn execution_asset(root: &Path, name: &str) -> Option<(Vec<u8>, &'static str)> {
    if !crate::snapshot_assets::is_asset_name(name) {
        return None;
    }
    let media = crate::snapshot_assets::media_type(name)?;
    let root = root.canonicalize().ok()?;
    let path = root.join(name).canonicalize().ok()?;
    if path.parent() != Some(root.as_path()) || !path.is_file() {
        return None;
    }
    fs::read(path).ok().map(|bytes| (bytes, media))
}

fn resolve_project_path(meta: Option<&Value>) -> Option<PathBuf> {
    let meta = meta?;
    let base = meta["worktree"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| meta["projectRoot"].as_str().filter(|s| !s.is_empty()))?;
    let app = meta["app"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(".");
    let full = Path::new(base).join(app);
    if full.exists() {
        return Some(full);
    }
    if let Some(root) = meta["projectRoot"].as_str().filter(|s| *s != base) {
        let fallback = Path::new(root).join(app);
        if fallback.exists() {
            return Some(fallback);
        }
    }
    None
}

fn list_subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let s = name.to_string_lossy();
            (!s.starts_with('.') && e.file_type().ok().is_some_and(|t| t.is_dir()))
                .then(|| e.path())
        })
        .collect()
}

fn list_archives(state: &ViewerState) -> Vec<ArchiveEntry> {
    let mut paths: Vec<PathBuf> = state.cli_paths.clone();
    paths.extend(state.extra_saved_paths.iter().cloned());

    if state.cli_paths.is_empty()
        && let Ok(home) = archive::home_dir()
    {
        if let Ok((store, _)) = SqliteStore::open(&home)
            && let Ok(summaries) = store.list_runs(&RunFilter::default())
        {
            for summary in summaries {
                let run_dir = home
                    .join("projects")
                    .join(summary.run.project_id().as_str())
                    .join("runs")
                    .join(summary.run.id().as_str());
                if run_dir.join("graph.json").is_file() {
                    paths.push(run_dir);
                }
            }
        }
        // Include any unindexed disk run directories not yet present in SQLite.
        let mut discovered = Vec::new();
        for project in list_subdirs(&home.join("projects")) {
            for run in list_subdirs(&project.join("runs")) {
                if run.join("graph.json").is_file() {
                    discovered.push(run);
                }
            }
        }
        discovered.sort_by(|a, b| {
            let an = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let bn = b.file_name().and_then(|n| n.to_str()).unwrap_or("");
            bn.cmp(an)
        });
        paths.extend(discovered);
    }

    let mut seen = BTreeSet::new();
    let mut unique = Vec::new();
    for path in paths {
        if let Ok(canon) = path.canonicalize()
            && seen.insert(canon.clone())
        {
            unique.push(canon);
        }
    }

    let dui_projects = archive::home_dir().ok().map(|h| h.join("projects"));

    unique
        .into_iter()
        .map(|root| {
            let meta = read_optional_json(&root.join("snapshot.json"));
            let root_str = root.to_string_lossy();
            let key = sha256_hex(&root_str);

            let project_record = dui_projects.as_deref().and_then(|projects_root| {
                let runs_dir = root.parent()?;
                let proj_dir = runs_dir.parent()?;
                let proj_name = proj_dir.file_name()?.to_str()?;
                let expected = projects_root.join(proj_name).join("runs");
                let same_id = meta
                    .as_ref()
                    .and_then(|m| m["projectId"].as_str())
                    .is_some_and(|id| id == proj_name);
                if runs_dir == expected && same_id {
                    read_optional_json(&proj_dir.join("project.json"))
                } else {
                    None
                }
            });

            let project_path = resolve_project_path(meta.as_ref());
            let project_id = meta
                .as_ref()
                .and_then(|m| m["projectId"].as_str())
                .unwrap_or(&key)
                .to_owned();
            let project_name = project_record
                .as_ref()
                .and_then(|r| r["name"].as_str())
                .or_else(|| meta.as_ref().and_then(|m| m["projectName"].as_str()))
                .or_else(|| {
                    meta.as_ref()
                        .and_then(|m| m["projectRoot"].as_str())
                        .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
                })
                .or_else(|| root.file_name().and_then(|n| n.to_str()))
                .unwrap_or("Unnamed project")
                .to_owned();
            let branch = meta
                .as_ref()
                .and_then(|m| m["branch"].as_str())
                .map(str::to_owned);
            let version = meta
                .as_ref()
                .and_then(|m| m["id"].as_str())
                .or_else(|| root.file_name().and_then(|n| n.to_str()))
                .unwrap_or("")
                .to_owned();

            let run = json!({
                "key": key,
                "projectId": project_id,
                "project": project_name,
                "branch": branch,
                "version": version,
                "liveAvailable": project_path.is_some(),
                "responsiveAvailable": responsive::available(state, project_path.as_deref(), &root),
            });
            ArchiveEntry { root, run }
        })
        .collect()
}

fn read_png_dimensions(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut file = fs::File::open(path).ok()?;
    let mut header = [0u8; 24];
    file.read_exact(&mut header).ok()?;
    if &header[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let width = u32::from_be_bytes([header[16], header[17], header[18], header[19]]);
    let height = u32::from_be_bytes([header[20], header[21], header[22], header[23]]);
    (width > 0 && height > 0).then_some((width, height))
}

enum ArchiveGraph {
    Static(Vec<u8>),
    SourcePreviews(Value),
}

impl ArchiveGraph {
    fn response(&self) -> serde_json::Result<Cow<'_, [u8]>> {
        match self {
            Self::Static(bytes) => Ok(Cow::Borrowed(bytes)),
            Self::SourcePreviews(saved) => {
                let mut graph = saved.clone();
                crate::native_map::previews::check_local_sources(&mut graph);
                serde_json::to_vec(&graph).map(Cow::Owned)
            }
        }
    }
}

fn open_archive(root: &Path) -> Result<(ArchiveGraph, BTreeSet<String>), String> {
    let mut graph: Value =
        serde_json::from_slice(&fs::read(root.join("graph.json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let mut report = read_optional_json(&root.join("report.json"));

    // How each snapshot lays out at the screen's other captured widths (#323), by its capture.
    let mut reflow: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for pair in report
        .as_ref()
        .and_then(|r| r["htmlReflow"]["pairs"].as_array())
        .into_iter()
        .flatten()
    {
        if let (Some(to), Some(mismatch)) = (pair["to"].as_u64(), pair["mismatch"].as_f64()) {
            let key = json!([
                pair["path"],
                pair["state"],
                pair["scenario"],
                pair["locale"],
                pair["from"]
            ]);
            reflow
                .entry(key.to_string())
                .or_default()
                .push(json!({"width": to, "mismatch": mismatch}));
        }
    }
    // Take ownership of the observations before building the response. Only
    // legacy runs need a copy, since their overview also stays in the graph.
    let captures = report
        .as_mut()
        .and_then(|r| r.get_mut("cells"))
        .and_then(Value::as_array_mut)
        .map(std::mem::take);
    drop(report);
    let captures =
        captures.unwrap_or_else(|| graph["overview"].as_array().cloned().unwrap_or_default());
    let mut cells = Vec::with_capacity(captures.len());
    let mut images = BTreeSet::new();
    let mut dims_cache: BTreeMap<String, Option<(u32, u32)>> = BTreeMap::new();
    let mut png_dims = |img: &str| -> Option<(u32, u32)> {
        if let Some(cached) = dims_cache.get(img) {
            return *cached;
        }
        let found = read_png_dimensions(&root.join(img));
        dims_cache.insert(img.to_owned(), found);
        found
    };
    for mut item in captures {
        let mut cell = json!({
            "path": item["path"],
            "width": item["width"],
            "image": item["image"],
            "status": item["status"],
            "reason": item["reason"],
            "state": item["state"],
            "scenario": item["scenario"],
        });
        if let Some(loc) = item.get("locale").filter(|v| v.is_string()) {
            cell["locale"] = loc.clone();
        }
        if let Some(audit) = item.get_mut("localeAudit").filter(|v| v.is_object()) {
            cell["localeAudit"] = audit.take();
        }
        if let Some(observation) = item.get_mut("observation") {
            if let Some(evidence) = observation.get_mut("screenEvidence") {
                cell["screenEvidence"] = evidence.take();
            }
            if let Some(tree) = observation.get_mut("renderTree").filter(|v| v.is_array()) {
                cell["renderTree"] = tree.take();
            }
        }
        if let Some(path) = item["observation"]["redirectedTo"].as_str() {
            cell["redirectedTo"] = json!(path);
        }
        if let Some(img) = item["image"].as_str()
            && is_safe_png_name(img)
        {
            images.insert(img.to_owned());
            if let Some((iw, ih)) = png_dims(img) {
                cell["imageWidth"] = json!(iw);
                cell["imageHeight"] = json!(ih);
            }
            // The small copy map cards draw while they are small on screen (#350).
            let thumbnail = dui_app::thumbnail::name(img);
            if root.join(&thumbnail).is_file() {
                images.insert(thumbnail.clone());
                cell["thumbnail"] = json!(thumbnail);
            }
        }
        // The HTML copy of the capture (docs/en/web-viewer.md#html-cards).
        let snapshot = &item["observation"]["htmlSnapshot"];
        if let Some(file) = snapshot["file"].as_str()
            && is_safe_snapshot_name(file)
            && root.join(file).is_file()
        {
            images.insert(file.to_owned());
            // Fonts and images the snapshot shares with others of the run.
            for asset in snapshot["assets"].as_array().into_iter().flatten() {
                if let Some(name) = asset.as_str()
                    && crate::snapshot_assets::is_asset_name(name)
                {
                    images.insert(name.to_owned());
                }
            }
            cell["snapshot"] = json!({
                "file": file,
                "fidelity": snapshot["fidelity"],
                "omitted": snapshot["omitted"].as_array().map_or(0, Vec::len),
            });
            let key = json!([
                item["path"],
                item["state"],
                item["scenario"],
                item["locale"],
                item["width"]
            ]);
            if let Some(pairs) = reflow.get(&key.to_string()) {
                cell["snapshot"]["reflow"] = json!(pairs);
            }
        }
        cells.push(cell);
    }
    // Overview entries are the map cards; they get the snapshot of the capture with their image.
    let snapshots: BTreeMap<String, Value> = cells
        .iter()
        .filter_map(|c| Some((c["image"].as_str()?.to_owned(), c.get("snapshot")?.clone())))
        .collect();
    if let Some(overview) = graph["overview"].as_array_mut() {
        for item in overview {
            if let Some(snapshot) = item["image"].as_str().and_then(|img| snapshots.get(img)) {
                item["snapshot"] = snapshot.clone();
            }
            if let Some(img) = item["image"].as_str().map(str::to_owned)
                && is_safe_png_name(&img)
            {
                images.insert(img.clone());
                if let Some((iw, ih)) = png_dims(&img) {
                    item["imageWidth"] = json!(iw);
                    item["imageHeight"] = json!(ih);
                }
                let thumbnail = dui_app::thumbnail::name(&img);
                if root.join(&thumbnail).is_file() {
                    images.insert(thumbnail.clone());
                    item["thumbnail"] = json!(thumbnail);
                }
            }
        }
    }
    if let Some(obj) = graph.as_object_mut() {
        obj.insert("cells".into(), Value::Array(cells));
        if root.join("source-model.json").is_file() {
            obj.insert("sourceModel".into(), json!("source-model.json"));
            images.insert("source-model.json".into());
            if root.join(crate::expanded_archive::ARCHIVE_FILE).is_file() {
                obj.insert(
                    "expandedModel".into(),
                    json!(crate::expanded_archive::ARCHIVE_FILE),
                );
                images.insert(crate::expanded_archive::ARCHIVE_FILE.into());
            }
            // Fonts and other local media share the same flat, content-addressed
            // manifest. No model tree is needed to discover these files.
            for entry in fs::read_dir(root).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if crate::snapshot_assets::is_asset_name(&name) && entry.path().is_file() {
                    images.insert(name);
                }
            }
            if root.join(crate::source_inputs::ARCHIVE_FILE).is_file() {
                obj.insert(
                    "sourceInputs".into(),
                    json!(crate::source_inputs::ARCHIVE_FILE),
                );
                images.insert(crate::source_inputs::ARCHIVE_FILE.into());
            }
        }
    }
    let body = if graph["nodes"].as_array().is_some_and(|nodes| {
        nodes
            .iter()
            .any(|n| n["sourcePreview"]["status"] == "ready")
    }) {
        ArchiveGraph::SourcePreviews(graph)
    } else {
        ArchiveGraph::Static(serde_json::to_vec(&graph).map_err(|e| e.to_string())?)
    };
    Ok((body, images))
}

fn is_safe_png_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && name.ends_with(".png")
}

fn is_safe_snapshot_name(name: &str) -> bool {
    name.strip_suffix(".html")
        .and_then(|stem| stem.split_once('-'))
        .is_some_and(|(hash, width)| {
            hash.len() == 64
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
                && !width.is_empty()
                && width.bytes().all(|b| b.is_ascii_digit())
        })
}

fn is_valid_overlay_name(name: &str) -> bool {
    name.len() == 25
        && name.ends_with("-diff.png")
        && name[..16].bytes().all(|b| b.is_ascii_hexdigit())
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_query(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(percent_decode(k), percent_decode(v));
    }
    map
}

fn is_same_origin(headers: &BTreeMap<String, String>) -> bool {
    let Some(origin) = headers.get("origin") else {
        return true;
    };
    let Some(host) = headers.get("host") else {
        return false;
    };
    origin == &format!("http://{host}")
}

fn send_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    cache_control: &str,
    body: &[u8],
) {
    send_response_with(stream, status, content_type, cache_control, "", body);
}

/// The policy an HTML snapshot is served with: no scripts, only inline styles, images and fonts
/// from `data:` or the run's shared assets on this server, and a sandbox even when opened
/// directly. The sandbox makes the document's origin opaque, so the server is named explicitly.
fn snapshot_policy(host: &str) -> String {
    format!(
        "Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src data: http://{host}/archive/; font-src data: http://{host}/archive/; sandbox\r\nX-Content-Type-Options: nosniff\r\n"
    )
}

/// Resolve the snapshot's shared asset names against the run it belongs to.
fn with_asset_base(html: &[u8], run_key: &str) -> Vec<u8> {
    let base = format!(
        "<base href=\"/archive/r/{}/\">",
        percent_encode_segment(run_key)
    );
    let head = html
        .windows(6)
        .position(|w| w.eq_ignore_ascii_case(b"<head>"))
        .map_or(0, |at| at + 6);
    let mut out = Vec::with_capacity(html.len() + base.len());
    out.extend_from_slice(&html[..head]);
    out.extend_from_slice(base.as_bytes());
    out.extend_from_slice(&html[head..]);
    out
}

fn percent_encode_segment(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn send_response_with(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    cache_control: &str,
    extra_headers: &str,
    body: &[u8],
) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: {cache_control}\r\n{extra_headers}Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn send_json(stream: &mut TcpStream, status: u16, body: &impl serde::Serialize) {
    let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
    send_response(
        stream,
        status,
        "application/json; charset=utf-8",
        "no-store",
        &bytes,
    );
}

type SessionResult = Result<hot_reload::HotSession, (u16, &'static str)>;
type SessionSlot = Arc<OnceLock<SessionResult>>;

#[derive(Default)]
struct HotSessions(BTreeMap<String, SessionSlot>);

impl HotSessions {
    fn reserve(&mut self, key: &str) -> SessionSlot {
        Arc::clone(self.0.entry(key.to_owned()).or_default())
    }

    fn discard_failed(&mut self, key: &str, failed: &SessionSlot) {
        // A late waiter must not evict a retry that already replaced its slot.
        if self
            .0
            .get(key)
            .is_some_and(|slot| Arc::ptr_eq(slot, failed))
        {
            self.0.remove(key);
        }
    }
}

fn start_hot_session(root: &Path) -> SessionResult {
    let mut archive_model = {
        let text = fs::read_to_string(root.join("source-model.json"))
            .map_err(|_| (404, "source-model-unavailable"))?;
        dui_core::source_model::SourceModel::from_json(&text)
            .map_err(|_| (500, "invalid-archived-source-model"))?
    };
    let archive_inputs = read_optional_json(&root.join(crate::source_inputs::ARCHIVE_FILE));
    crate::document_ancestry::verify_archived_proofs(
        &mut archive_model,
        root,
        archive_inputs.as_ref(),
    );
    let mut graph = read_optional_json(&root.join("graph.json")).unwrap_or_else(|| json!({}));
    let report = read_optional_json(&root.join("report.json")).unwrap_or_else(|| json!({}));
    let meta = read_optional_json(&root.join("snapshot.json"));
    let project = resolve_project_path(meta.as_ref()).ok_or((404, "project-unavailable"))?;
    let declared_entry = graph["sourceEntry"]
        .as_str()
        .or_else(|| report["sourceEntry"].as_str())
        .map(PathBuf::from);
    let inferred_entry = if crate::vue::is_vue_project(&project) {
        Some(PathBuf::new())
    } else {
        declared_entry.or_else(|| {
            let files: BTreeSet<&str> = archive_model
                .screens
                .iter()
                .map(|screen| screen.location.file.as_str())
                .collect();
            if let [file] = files.iter().copied().collect::<Vec<_>>().as_slice() {
                Some(PathBuf::from(file))
            } else {
                crate::tsx_map::entry(&project)
                    .ok()
                    .flatten()
                    .and_then(|entry| {
                        crate::tsx_map::project_relative_entry(&project, &entry).map(PathBuf::from)
                    })
            }
        })
    };
    let declared_entries: Vec<PathBuf> = graph["sourceEntries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(PathBuf::from)
        .collect();
    let entries = if declared_entries.is_empty() {
        inferred_entry.clone().into_iter().collect::<Vec<_>>()
    } else {
        declared_entries
    };
    if entries.is_empty() {
        return Err((404, "source-entry-unavailable"));
    }
    let nodes = graph
        .get_mut("nodes")
        .and_then(Value::as_array_mut)
        .map(std::mem::take)
        .unwrap_or_default();
    let edges = graph
        .get_mut("edges")
        .and_then(Value::as_array_mut)
        .map(std::mem::take)
        .unwrap_or_default();
    let discovery = graph
        .get_mut("screenDiscovery")
        .map(Value::take)
        .unwrap_or_default();
    Ok(hot_reload::HotSession::start(
        project,
        entries,
        archive_model,
        nodes,
        edges,
        discovery,
        read_optional_json(&root.join("astro-source-state.json")),
    ))
}

fn handle_connection(mut stream: TcpStream, state: Arc<Mutex<ViewerState>>) {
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
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }

    let content_length: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if content_length > 65536 {
        send_json(
            &mut stream,
            413,
            &json!({"status":"error","reason":"request-too-large"}),
        );
        return;
    }
    let mut body_bytes = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body_bytes).is_err() {
        send_json(
            &mut stream,
            400,
            &json!({"status":"error","reason":"incomplete-body"}),
        );
        return;
    }

    let (raw_path, raw_query) = target.split_once('?').unwrap_or((target, ""));
    let path = percent_decode(raw_path);
    let query = parse_query(raw_query);

    if path == "/api/responsive" {
        let host = headers.get("host").map(String::as_str).unwrap_or_default();
        let loopback = stream.local_addr().is_ok_and(|addr| {
            host == addr.to_string() || host == format!("localhost:{}", addr.port())
        });
        if method != "POST"
            || !loopback
            || headers.get("origin") != Some(&format!("http://{host}"))
            || headers.get("content-type").map(String::as_str) != Some("application/json")
        {
            send_json(&mut stream, 403, &json!({"reason":"forbidden-origin"}));
            return;
        }
        let result = serde_json::from_slice(&body_bytes)
            .map_err(|_| failure(2, "invalid-json"))
            .and_then(|body| responsive::command(&state, &body));
        match result {
            Ok(body) => send_json(&mut stream, 200, &body),
            Err((code, body)) => send_json(&mut stream, if code == 2 { 400 } else { 500 }, &body),
        }
        return;
    }
    if path == "/api/source-model" || path == "/api/source-model/" {
        if !is_same_origin(&headers) {
            send_json(
                &mut stream,
                403,
                &json!({"status":"error","reason":"forbidden-origin"}),
            );
            return;
        }
        if method != "GET" {
            send_response(&mut stream, 405, "text/plain", "no-store", b"");
            return;
        }
        let requested_key = query.get("run").map(String::as_str);
        let resolved = {
            let Ok(mut guard) = state.lock() else {
                send_json(&mut stream, 500, &json!({"status":"error"}));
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
            send_json(
                &mut stream,
                404,
                &json!({"status":"error","reason":"run-not-found"}),
            );
            return;
        };
        let slot = {
            let Ok(mut guard) = state.lock() else {
                send_json(&mut stream, 500, &json!({"status":"error"}));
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
                send_json(
                    &mut stream,
                    *status,
                    &json!({"status":"error","reason":reason}),
                );
                return;
            }
        };
        let since = query
            .get("revision")
            .and_then(|value| value.parse::<u64>().ok());
        if query.get("execute").is_some_and(|value| value != "0") {
            let (execution_enabled, asset_root) = {
                let Ok(guard) = state.lock() else {
                    send_json(&mut stream, 500, &json!({"status":"error"}));
                    return;
                };
                (
                    guard.execution_enabled,
                    guard.execution_assets.path().to_path_buf(),
                )
            };
            let Some((current_revision, model, source_edit_ns)) = session.execution_snapshot()
            else {
                send_json(
                    &mut stream,
                    500,
                    &json!({"status":"error","reason":"watch-state-poisoned"}),
                );
                return;
            };
            let requested_revision = since.unwrap_or(current_revision);
            if requested_revision != current_revision {
                send_json(
                    &mut stream,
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
                send_json(
                    &mut stream,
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
                send_json(
                    &mut stream,
                    400,
                    &json!({"status":"error","reason":"missing-component"}),
                );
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
                send_json(
                    &mut stream,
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
                        send_json(
                            &mut stream,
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
            send_json(&mut stream, 200, &body);
            return;
        }
        let status_since = query
            .get("statusRevision")
            .and_then(|value| value.parse::<u64>().ok());
        let wait = query.get("wait").is_some_and(|value| value != "0");
        let body = session.response(since, status_since, wait);
        send_json(&mut stream, 200, &body);
        return;
    }

    if let Some(mut archive_name) = path.strip_prefix("/archive/") {
        // `/archive/r/<run>/<name>`: the run in the path, so a snapshot's relative asset names
        // resolve within its run.
        let mut path_key = None;
        if let Some(rest) = archive_name.strip_prefix("r/")
            && let Some((key, name)) = rest.split_once('/')
        {
            path_key = Some(key);
            archive_name = name;
        }
        if method != "GET" {
            send_response(&mut stream, 405, "text/plain", "no-store", b"");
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
                    send_json(&mut stream, 500, &json!({"status":"error"}));
                    return;
                }
            };
            let runs: Vec<Value> = archives.into_iter().map(|a| a.run).collect();
            send_json(&mut stream, 200, &Value::Array(runs));
            return;
        }

        struct ResolvedArchive {
            run_key: String,
            root: PathBuf,
            cached_graph: Option<Arc<ArchiveGraph>>,
            cached_images: Option<Arc<BTreeSet<String>>>,
        }
        let requested_key = path_key.or_else(|| query.get("run").map(String::as_str));
        // Fast O(1) lookup for cached run root + image manifest without holding the mutex during disk I/O.
        let resolved: Option<ResolvedArchive> = {
            let Ok(mut guard) = state.lock() else {
                send_json(&mut stream, 500, &json!({"status":"error"}));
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
                    let cached_graph = guard.archive_graphs.get(&run_key).cloned();
                    let cached_images = guard.archive_images.get(&run_key).cloned();
                    Some(ResolvedArchive {
                        run_key,
                        root,
                        cached_graph,
                        cached_images,
                    })
                }
                _ => None,
            }
        };

        let Some(ResolvedArchive {
            run_key,
            root,
            cached_graph,
            cached_images,
        }) = resolved
        else {
            send_response(&mut stream, 404, "text/plain", "no-store", b"");
            return;
        };
        let run_key_for_base = run_key.clone();

        let (graph, images) = match (cached_graph, cached_images) {
            (Some(g), Some(imgs)) => (g, imgs),
            _ => {
                let Ok((g, imgs)) = open_archive(&root) else {
                    send_response(&mut stream, 404, "text/plain", "no-store", b"");
                    return;
                };
                let g = Arc::new(g);
                let imgs = Arc::new(imgs);
                if let Ok(mut guard) = state.lock() {
                    guard.archive_graphs.insert(run_key.clone(), Arc::clone(&g));
                    guard.archive_images.insert(run_key, Arc::clone(&imgs));
                }
                (g, imgs)
            }
        };

        if archive_name == "graph.json" {
            let Ok(graph_bytes) = graph.response() else {
                send_response(&mut stream, 500, "text/plain", "no-store", b"");
                return;
            };
            send_response(
                &mut stream,
                200,
                "application/json; charset=utf-8",
                "no-store",
                &graph_bytes,
            );
            return;
        }
        if (archive_name == "source-model.json"
            || archive_name == crate::expanded_archive::ARCHIVE_FILE
            || archive_name == crate::source_inputs::ARCHIVE_FILE)
            && images.contains(archive_name)
            && let Ok(bytes) = fs::read(root.join(archive_name))
        {
            send_response(
                &mut stream,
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
                send_response_with(
                    &mut stream,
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
                send_response_with(
                    &mut stream,
                    200,
                    media,
                    "public, max-age=31536000, immutable",
                    "Access-Control-Allow-Origin: *\r\nX-Content-Type-Options: nosniff\r\n",
                    &bytes,
                );
            } else {
                send_response(
                    &mut stream,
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
            send_response_with(
                &mut stream,
                200,
                media,
                "public, max-age=31536000, immutable",
                "Access-Control-Allow-Origin: *\r\nX-Content-Type-Options: nosniff\r\n",
                &bytes,
            );
            return;
        }
        send_response(&mut stream, 404, "text/plain", "no-store", b"");
        return;
    }

    if path == "/api/audit" || path == "/api/audit/" {
        if !is_same_origin(&headers) {
            send_json(
                &mut stream,
                403,
                &json!({"status":"error","reason":"forbidden-origin"}),
            );
            return;
        }
        if method != "GET" {
            send_response(&mut stream, 405, "text/plain", "no-store", b"");
            return;
        }
        let run_key = query.get("run").map(String::as_str);
        let goal = query.get("goal").and_then(|g| g.parse::<f64>().ok());
        let (resolved_key, root, cached_audit) = {
            let Ok(mut guard) = state.lock() else {
                send_json(&mut stream, 500, &json!({"status":"error"}));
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
                send_json(
                    &mut stream,
                    404,
                    &json!({"status":"error","reason":"run-not-found"}),
                );
                return;
            };
            let Some(r) = root_opt else {
                send_json(
                    &mut stream,
                    404,
                    &json!({"status":"error","reason":"run-not-found"}),
                );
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
            send_json(&mut stream, 200, &reply);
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
                send_json(&mut stream, 200, &reply);
            }
            Err((code, err)) => {
                send_json(&mut stream, if code == 2 { 400 } else { 500 }, &err);
            }
        }
        return;
    }

    if path == "/api/comments" || path == "/api/comments/" {
        if !is_same_origin(&headers) {
            send_json(
                &mut stream,
                403,
                &json!({"status":"error","reason":"forbidden-origin"}),
            );
            return;
        }
        if method == "GET" {
            let mut args = serde_json::Map::new();
            if let Some(pid) = query.get("projectId").filter(|s| !s.is_empty()) {
                args.insert("projectId".into(), json!(pid));
            }
            if let Some(run_key) = query.get("run").filter(|s| !s.is_empty())
                && let Ok(guard) = state.lock()
                && let Some(entry) = list_archives(&guard)
                    .into_iter()
                    .find(|a| a.run["key"].as_str() == Some(run_key.as_str()))
            {
                args.insert("run".into(), json!(entry.root.display().to_string()));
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
                Ok(reply) => send_json(&mut stream, 200, &reply),
                Err((code, err)) => {
                    send_json(&mut stream, if code == 2 { 400 } else { 500 }, &err);
                }
            }
            return;
        }
        if method != "POST" {
            send_response(&mut stream, 405, "text/plain", "no-store", b"");
            return;
        }
        let Ok(mut body) = serde_json::from_slice::<Value>(&body_bytes) else {
            send_json(
                &mut stream,
                400,
                &json!({"status":"error","reason":"invalid-json"}),
            );
            return;
        };
        if !body.is_object() {
            send_json(
                &mut stream,
                400,
                &json!({"status":"error","reason":"invalid-json"}),
            );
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
                    send_json(
                        &mut stream,
                        404,
                        &json!({"status":"error","reason":"run-not-found"}),
                    );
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
                    send_json(&mut stream, 200, &reply);
                }
                Err((code, err)) => {
                    send_json(&mut stream, if code == 2 { 400 } else { 500 }, &err);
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
                    send_json(&mut stream, 200, &reply);
                }
                Err((code, err)) => {
                    send_json(&mut stream, if code == 2 { 400 } else { 500 }, &err);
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
                    send_json(&mut stream, 200, &reply);
                }
                Err((code, err)) => {
                    send_json(&mut stream, if code == 2 { 400 } else { 500 }, &err);
                }
            }
            return;
        }
        send_json(
            &mut stream,
            400,
            &json!({"status":"error","reason":"unknown-operation"}),
        );
        return;
    }

    if path == "/api/diff" || path == "/api/diff/" || path == "/api/diff/overlay" {
        if !is_same_origin(&headers) {
            send_json(
                &mut stream,
                403,
                &json!({"status":"error","reason":"forbidden-origin"}),
            );
            return;
        }
        if method != "GET" {
            send_response(&mut stream, 405, "text/plain", "no-store", b"");
            return;
        }
        let Some(before_key) = query.get("before").filter(|s| !s.is_empty()) else {
            send_json(
                &mut stream,
                400,
                &json!({"status":"error","reason":"missing-before-or-after"}),
            );
            return;
        };
        let Some(after_key) = query.get("after").filter(|s| !s.is_empty()) else {
            send_json(
                &mut stream,
                400,
                &json!({"status":"error","reason":"missing-before-or-after"}),
            );
            return;
        };
        let pair_key = format!("{before_key}:{after_key}");

        if path == "/api/diff/overlay" {
            let Some(file) = query.get("file").filter(|f| is_valid_overlay_name(f)) else {
                send_response(&mut stream, 404, "text/plain", "no-store", b"");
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
                send_response(&mut stream, 200, "image/png", "no-store", &png);
                return;
            }
            send_response(&mut stream, 404, "text/plain", "no-store", b"");
            return;
        }

        let (before_root, after_root, overlay_dir) = {
            let Ok(mut guard) = state.lock() else {
                send_json(&mut stream, 500, &json!({"status":"error"}));
                return;
            };
            let archives = list_archives(&guard);
            let before = archives
                .iter()
                .find(|a| a.run["key"].as_str() == Some(before_key.as_str()))
                .map(|a| a.root.clone());
            let after = archives
                .iter()
                .find(|a| a.run["key"].as_str() == Some(after_key.as_str()))
                .map(|a| a.root.clone());
            let (Some(b), Some(a)) = (before, after) else {
                send_json(
                    &mut stream,
                    404,
                    &json!({"status":"error","reason":"run-not-found"}),
                );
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
                send_json(
                    &mut stream,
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
                send_json(&mut stream, if code == 2 { 400 } else { 500 }, &err);
            }
        }
        return;
    }

    if method != "GET" {
        send_response(&mut stream, 405, "text/plain", "no-store", b"");
        return;
    }

    if let Some((bytes, mime)) = canvas_assets::asset(&path) {
        let cache = if path.starts_with("/assets/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-store"
        };
        send_response(&mut stream, 200, mime, cache, bytes);
        return;
    }

    if !path.contains('.')
        && let Some((bytes, mime)) = canvas_assets::asset("/")
    {
        send_response(&mut stream, 200, mime, "no-store", bytes);
        return;
    }

    send_response(&mut stream, 404, "text/plain", "no-store", b"Not Found");
}

pub fn serve(
    run_dirs: Vec<PathBuf>,
    port: u16,
    open_browser: bool,
    execution_enabled: bool,
) -> Reply {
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

    let state = Arc::new(Mutex::new(ViewerState {
        responsive_sessions: BTreeSet::new(),
        live_project: std::env::current_dir()
            .ok()
            .and_then(|p| p.canonicalize().ok()),
        cli_paths: run_dirs,
        extra_saved_paths: BTreeSet::new(),
        diff_overlay_dirs: BTreeMap::new(),
        run_roots: BTreeMap::new(),
        default_run_key: None,
        archive_images: BTreeMap::new(),
        archive_graphs: BTreeMap::new(),
        audit_cache: BTreeMap::new(),
        hot_sessions: HotSessions::default(),
        execution_enabled,
        execution_assets,
    }));

    for incoming in listener.incoming() {
        let Ok(stream) = incoming else {
            continue;
        };
        let state = Arc::clone(&state);
        thread::spawn(move || handle_connection(stream, state));
    }

    Ok(json!({ "url": url }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_session_requests_share_one_attempt_and_late_errors_cannot_evict_retries() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let mut sessions = HotSessions::default();
        let first = sessions.reserve("first");
        let other = sessions.reserve("other");
        let starts = AtomicUsize::new(0);
        thread::scope(|scope| {
            for _ in 0..5 {
                let slot = sessions.reserve("first");
                let starts = &starts;
                scope.spawn(move || {
                    let result = slot.get_or_init(|| {
                        starts.fetch_add(1, Ordering::SeqCst);
                        Err((404, "source-model-unavailable"))
                    });
                    assert!(matches!(result, Err((404, "source-model-unavailable"))));
                });
            }
        });
        assert_eq!(starts.load(Ordering::SeqCst), 1);
        assert!(other.get().is_none());
        sessions.discard_failed("first", &first);
        let retry = sessions.reserve("first");
        assert!(retry.get().is_none());
        sessions.discard_failed("first", &first);
        assert!(Arc::ptr_eq(&sessions.reserve("first"), &retry));
        assert!(Arc::ptr_eq(&sessions.reserve("other"), &other));
    }

    #[test]
    fn session_start_preserves_missing_and_invalid_model_errors() {
        let dir = tempfile::tempdir().expect("archive");
        assert!(matches!(
            start_hot_session(dir.path()),
            Err((404, "source-model-unavailable"))
        ));
        fs::write(dir.path().join("source-model.json"), b"{}").expect("invalid archive");
        assert!(matches!(
            start_hot_session(dir.path()),
            Err((500, "invalid-archived-source-model"))
        ));
    }

    #[test]
    fn source_archive_exposes_only_present_flat_media_without_loading_the_model() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let font = format!("asset-{}.woff2", "a".repeat(64));
        let image = format!("asset-{}.png", "b".repeat(64));
        let missing = format!("asset-{}.woff2", "c".repeat(64));
        fs::write(root.join("graph.json"), b"{}").expect("graph");
        for name in [&font[..], &image, "private.woff2", "asset-bad.png"] {
            fs::write(root.join(name), b"data").expect("asset");
        }
        let model = json!({"documentStyle": {"fontFaces": [{"sources": [
            {"asset": font}, {"asset": missing}, {"asset": "private.woff2"}
        ]}]}});
        fs::write(root.join("source-model.json"), model.to_string()).expect("model");
        let (graph, assets) = open_archive(root).expect("open");
        let graph: Value = serde_json::from_slice(&graph.response().expect("body")).expect("json");
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert!(graph.get("expandedModel").is_none());
        assert_eq!(
            assets,
            BTreeSet::from([font.clone(), image.clone(), "source-model.json".into()])
        );

        fs::write(
            root.join(crate::expanded_archive::ARCHIVE_FILE),
            model.to_string(),
        )
        .expect("expanded model");
        let (graph_with_expanded, assets_with_expanded) =
            open_archive(root).expect("open with expanded model");
        let graph_with_expanded: Value =
            serde_json::from_slice(&graph_with_expanded.response().expect("expanded body"))
                .expect("expanded json");
        assert_eq!(graph_with_expanded["sourceModel"], "source-model.json");
        assert_eq!(
            graph_with_expanded["expandedModel"],
            crate::expanded_archive::ARCHIVE_FILE
        );
        assert_eq!(
            assets_with_expanded,
            BTreeSet::from([
                font,
                image,
                "source-model.json".into(),
                crate::expanded_archive::ARCHIVE_FILE.into(),
            ])
        );
    }

    #[test]
    fn archive_projects_report_trees_and_preserves_snapshot_evidence() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let file = format!("{}-390.html", "a".repeat(64));
        let font = format!("asset-{}.woff2", "b".repeat(64));
        fs::write(root.join(&file), "<p>content</p>").expect("snapshot");
        fs::write(root.join(&font), b"font").expect("font");
        fs::write(
            root.join("graph.json"),
            br#"{"overview":[{"image":"first.png"}]}"#,
        )
        .expect("graph");
        let tree: Vec<_> = (0..1024).map(|i| json!({"tag":"div", "id":i})).collect();
        let report = json!({
            "cells": [
                {
                    "path":"/home", "width":390, "locale":"ko", "image":"first.png",
                    "localeAudit":{"matched":true},
                    "observation":{
                        "renderTree":tree, "screenEvidence":{"ready":true},
                        "redirectedTo":"/next",
                        "htmlSnapshot":{"file":file, "assets":[font], "fidelity":"full", "omitted":[]},
                        "ignored":"internal"
                    }
                },
                {"path":"/empty", "observation":{"renderTree":[]}},
                {"path":"/invalid", "observation":{"renderTree":false}}
            ],
            "htmlReflow":{"pairs":[{"path":"/home", "locale":"ko", "from":390, "to":1440, "mismatch":0.25}]}
        });
        fs::write(root.join("report.json"), report.to_string()).expect("report");
        let (body, images) = open_archive(root).expect("open archive");
        let graph: Value =
            serde_json::from_slice(&body.response().expect("response")).expect("graph");
        let first = &graph["cells"][0];
        assert_eq!(first["renderTree"], Value::Array(tree));
        assert_eq!(first["screenEvidence"], json!({"ready":true}));
        assert_eq!(first["localeAudit"], json!({"matched":true}));
        assert_eq!(first["redirectedTo"], "/next");
        assert!(first.get("observation").is_none());
        assert_eq!(graph["cells"][1]["renderTree"], json!([]));
        assert!(graph["cells"][2].get("renderTree").is_none());
        assert_eq!(first["snapshot"], graph["overview"][0]["snapshot"]);
        assert_eq!(
            first["snapshot"]["reflow"],
            json!([{"width":1440,"mismatch":0.25}])
        );
        assert_eq!(images, BTreeSet::from(["first.png".into(), file, font]));
    }

    #[test]
    fn archive_keeps_legacy_overview_intact_and_respects_empty_report_cells() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let overview = json!([{"path":"/old", "observation":{"renderTree":[{"tag":"main"}]}}]);
        fs::write(
            root.join("graph.json"),
            json!({"overview":overview}).to_string(),
        )
        .expect("graph");
        let read_graph = || {
            let (body, _) = open_archive(root).expect("open archive");
            serde_json::from_slice::<Value>(&body.response().expect("response")).expect("graph")
        };
        let legacy = read_graph();
        assert_eq!(legacy["overview"], overview);
        assert_eq!(
            legacy["cells"][0]["renderTree"],
            overview[0]["observation"]["renderTree"]
        );
        fs::write(root.join("report.json"), br#"{"cells":null}"#).expect("missing cells");
        assert_eq!(read_graph(), legacy);
        fs::write(root.join("report.json"), br#"{"cells":[]}"#).expect("empty cells");
        let empty = read_graph();
        assert_eq!(empty["overview"], overview);
        assert_eq!(empty["cells"], json!([]));
    }

    #[test]
    fn snapshots_resolve_assets_within_their_run() {
        let html = br#"<!DOCTYPE html><html><HEAD><style>@font-face{src:url("asset-a.woff2")}</style></HEAD></html>"#;
        let served = String::from_utf8(with_asset_base(html, "main/a b")).unwrap_or_default();
        assert!(
            served.starts_with(
                r#"<!DOCTYPE html><html><HEAD><base href="/archive/r/main%2Fa%20b/"><style>"#
            ),
            "{served}"
        );
        let headless = with_asset_base(b"<p>x</p>", "k");
        assert!(headless.starts_with(br#"<base href="/archive/r/k/"><p>"#));
        assert!(
            snapshot_policy("127.0.0.1:4000")
                .contains("font-src data: http://127.0.0.1:4000/archive/;")
        );
    }

    #[test]
    fn execution_assets_are_flat_content_addressed_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let name = format!("asset-{}.png", "0".repeat(64));
        fs::write(dir.path().join(&name), b"png-bytes").expect("asset");
        assert_eq!(
            execution_asset(dir.path(), &name),
            Some((b"png-bytes".to_vec(), "image/png"))
        );
        assert!(execution_asset(dir.path(), "missing.png").is_none());
        assert!(execution_asset(dir.path(), "../asset.png").is_none());
    }
}
