//! Embedded loopback HTTP server for the GPUI viewer (`dui open`).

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

mod gpui_web_assets {
    include!(concat!(env!("OUT_DIR"), "/gpui_web_assets.rs"));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preference {
    Gpui,
    Canvas,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ViewerAssets {
    EmbeddedGpui,
    Directory(PathBuf),
}

fn mime_for(path: &str) -> &'static str {
    const TYPES: &[(&str, &str)] = &include!(concat!(env!("OUT_DIR"), "/viewer_mime.rs"));
    path.rsplit_once('.')
        .and_then(|(_, ext)| TYPES.iter().find(|(suffix, _)| *suffix == ext))
        .map_or("application/octet-stream", |(_, mime)| *mime)
}

fn web_file(root: &Path, name: &str) -> Option<PathBuf> {
    if name.contains('\\') || name.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return None;
    }
    let file = root.join(name).canonicalize().ok()?;
    (file.starts_with(root) && file.is_file()).then_some(file)
}

impl ViewerAssets {
    fn discover(preference: Preference) -> Result<Self, String> {
        let configured = std::env::var_os("DUI_GPUI_WEB_DIR")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        let executable = std::env::current_exe().ok();
        let bin = executable.as_deref().and_then(Path::parent);
        let adjacent = bin.map(|dir| dir.join("gpui-web"));
        // Never pick up executable JavaScript from the project being inspected.
        let dev = bin
            .and_then(Path::parent)
            .filter(|target| target.ends_with("target"))
            .and_then(Path::parent)
            .filter(|root| root.join(".git").exists())
            .map(|root| root.join("adapters/render-gpui/target/web"));
        Self::select(
            preference,
            [configured, adjacent, dev].into_iter().flatten(),
            gpui_web_assets::asset("/index.html").is_some(),
        )
    }

    fn select(
        preference: Preference,
        directories: impl Iterator<Item = PathBuf>,
        embedded_gpui: bool,
    ) -> Result<Self, String> {
        match preference {
            Preference::Canvas => {
                if embedded_gpui {
                    Err(
                        "Canvas viewer is not embedded in this build; the React Canvas viewer (apps/canvas) was removed and this binary embeds only the GPUI WebAssembly viewer. Omit --viewer canvas or use --viewer gpui."
                            .to_owned(),
                    )
                } else {
                    Err(
                        "Canvas viewer is not embedded in this build; the React Canvas viewer (apps/canvas) was removed. Point DUI_GPUI_WEB_DIR to a built GPUI WebAssembly viewer bundle and use --viewer gpui."
                            .to_owned(),
                    )
                }
            }
            Preference::Gpui => {
                for dir in directories.filter_map(|p| p.canonicalize().ok()) {
                    if web_file(&dir, "index.html").is_some()
                        && fs::read_dir(&dir).into_iter().flatten().flatten().any(|e| {
                            let name = e.file_name();
                            let name = name.to_string_lossy();
                            name.ends_with(".wasm") && web_file(&dir, &name).is_some()
                        })
                    {
                        return Ok(Self::Directory(dir));
                    }
                }
                if embedded_gpui {
                    Ok(Self::EmbeddedGpui)
                } else {
                    Err(
                        "No viewer assets are available in this build. Point DUI_GPUI_WEB_DIR to a built GPUI WebAssembly bundle, or rebuild with DUI_EMBED_GPUI_WASM=1."
                            .to_owned(),
                    )
                }
            }
        }
    }

    fn asset(&self, path: &str) -> Option<(Cow<'static, [u8]>, &'static str)> {
        let path = if path == "/" { "/index.html" } else { path };
        let bytes = match self {
            Self::EmbeddedGpui => Cow::Borrowed(gpui_web_assets::asset(path)?),
            Self::Directory(root) => {
                Cow::Owned(fs::read(web_file(root, path.strip_prefix('/')?)?).ok()?)
            }
        };
        Some((bytes, mime_for(path)))
    }
}

#[derive(Clone)]
struct ArchiveEntry {
    root: PathBuf,
    run: Value,
    report_time: Option<u64>,
}

struct ViewerState {
    responsive_sessions: BTreeSet<String>,
    live_project: Option<PathBuf>,
    cli_paths: Vec<PathBuf>,
    extra_saved_paths: BTreeSet<PathBuf>,
    diff_overlay_dirs: BTreeMap<String, PathBuf>,
    run_roots: BTreeMap<String, PathBuf>,
    default_run_key: Option<String>,
    archives: BTreeMap<String, Arc<OpenedArchive>>,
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

            let mut run = json!({
                "key": key,
                "archive": format!("{key}/graph.json"),
                "projectId": project_id,
                "project": project_name,
                "branch": branch,
                "version": version,
                "liveAvailable": project_path.is_some(),
                "responsiveAvailable": responsive::available(state, project_path.as_deref(), &root),
            });
            let mut report_time = None;
            if let Some(meta) = meta.filter(|m| m["projectId"].is_string()) {
                run["comments"] = json!(format!("{key}/comments.json"));
                // Static Pages manifests never carry this flag, so the GPUI viewer
                // only offers comment writes and live polling on this server.
                run["writableComments"] = json!(true);
                if root.join("report.json").is_file() {
                    report_time = meta["timestampMs"].as_u64();
                }
            }
            ArchiveEntry {
                root,
                run,
                report_time,
            }
        })
        .collect()
}

// Keep the requested order, using the preceding saved report in each
// project for the GPUI inspector's default comparison.
fn run_manifest(mut archives: Vec<ArchiveEntry>) -> Vec<Value> {
    let mut reports = BTreeMap::new();
    let mut names = BTreeMap::new();
    for (i, archive) in archives.iter().enumerate() {
        if let Some(name) = archive.run["project"].as_str() {
            names
                .entry(name.to_owned())
                .or_insert_with(Vec::new)
                .push(i);
        }
        if let Some(time) = archive.report_time
            && let Some(project) = archive.run["projectId"].as_str()
        {
            reports
                .entry(project.to_owned())
                .or_insert_with(Vec::new)
                .push((time, i));
        }
    }
    // The narrow project bar displays only the text before the separator.
    for (name, indices) in names {
        if indices.len() > 1 {
            for i in indices {
                archives[i].run["name"] = json!(format!("Run {} · {name}", i + 1));
            }
        }
    }
    for group in reports.values_mut() {
        group.sort();
        for [(_, before), (_, after)] in group.array_windows() {
            archives[*after].run["diffWith"] = json!([archives[*before].run["key"]]);
        }
    }
    archives.into_iter().map(|archive| archive.run).collect()
}

// GPUI loads review evidence for every listed run. Reuse the manifest's
// root index instead of rescanning all saved projects for each request.
fn review_root(state: &ViewerState, key: &str) -> Option<PathBuf> {
    state.run_roots.get(key).cloned().or_else(|| {
        list_archives(state)
            .into_iter()
            .find(|a| a.run["key"].as_str() == Some(key))
            .map(|a| a.root)
    })
}

fn is_run_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

// Keep the manifest parser's relative-only URL policy. Redirect only fixed
// archive shapes containing server-generated hex keys to the read APIs.
fn review_api(member: &str) -> Option<String> {
    if let Some(key) = member
        .strip_suffix("/comments.json")
        .filter(|key| is_run_key(key))
    {
        return Some(format!("/api/comments?run={key}"));
    }
    let (before, after) = member
        .strip_prefix("diffs/")?
        .strip_suffix(".json")?
        .split_once("__")?;
    (is_run_key(before) && is_run_key(after))
        .then(|| format!("/api/diff?before={before}&after={after}&pixels=0"))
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

struct OpenedArchive {
    graph: ArchiveGraph,
    images: BTreeSet<String>,
    split_trees: BTreeSet<usize>,
    render_trees: BTreeMap<usize, Vec<u8>>,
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

fn extract_link_anchors(tree: &[Value]) -> Vec<Value> {
    tree.iter()
        .filter_map(|node| {
            if !node["tag"]
                .as_str()
                .is_some_and(|tag| tag.eq_ignore_ascii_case("a"))
            {
                return None;
            }
            let href = node["attributes"]["href"]
                .as_str()
                .or_else(|| node["href"].as_str())
                .filter(|href| !href.is_empty())?;
            let rect = node.get("rect")?.as_object()?;
            let x = rect.get("x").and_then(Value::as_f64)?;
            let y = rect.get("y").and_then(Value::as_f64)?;
            let width = rect.get("width").and_then(Value::as_f64)?;
            let height = rect.get("height").and_then(Value::as_f64)?;
            if !x.is_finite()
                || !y.is_finite()
                || !width.is_finite()
                || !height.is_finite()
                || width <= 0.0
                || height <= 0.0
            {
                return None;
            }
            Some(json!({
                "href": href,
                "rect": { "x": x, "y": y, "width": width, "height": height },
            }))
        })
        .collect()
}

fn parse_render_tree_index(archive_name: &str) -> Option<usize> {
    let index = archive_name
        .strip_prefix("render-trees/")?
        .strip_suffix(".json")?;
    if index.is_empty()
        || !index.bytes().all(|b| b.is_ascii_digit())
        || (index.len() > 1 && index.starts_with('0'))
    {
        return None;
    }
    index.parse().ok()
}

fn open_archive(root: &Path) -> Result<OpenedArchive, String> {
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
    let captures = captures.unwrap_or_else(|| {
        graph
            .get("cells")
            .and_then(Value::as_array)
            .or_else(|| graph.get("overview").and_then(Value::as_array))
            .cloned()
            .unwrap_or_default()
    });
    let mut cells = Vec::with_capacity(captures.len());
    let mut images = BTreeSet::new();
    let mut split_trees = BTreeSet::new();
    let mut render_trees = BTreeMap::new();
    let mut dims_cache: BTreeMap<String, Option<(u32, u32)>> = BTreeMap::new();
    let mut png_dims = |img: &str| -> Option<(u32, u32)> {
        if let Some(cached) = dims_cache.get(img) {
            return *cached;
        }
        let found = read_png_dimensions(&root.join(img));
        dims_cache.insert(img.to_owned(), found);
        found
    };
    for (cell_index, mut item) in captures.into_iter().enumerate() {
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
        if let Some(observation) = item.get_mut("observation")
            && let Some(evidence) = observation.get_mut("screenEvidence")
        {
            cell["screenEvidence"] = evidence.take();
        }
        let raw_tree = item
            .get_mut("observation")
            .and_then(|obs| obs.get_mut("renderTree"))
            .filter(|v| v.is_array())
            .map(Value::take)
            .or_else(|| {
                item.get_mut("renderTree")
                    .filter(|v| v.is_array())
                    .map(Value::take)
            });
        if let Some(tree) = raw_tree {
            if let Some(nodes) = tree.as_array() {
                let anchors = extract_link_anchors(nodes);
                if !anchors.is_empty() {
                    cell["linkAnchors"] = Value::Array(anchors);
                }
                cell["renderTreePath"] = json!(format!("render-trees/{cell_index}.json"));
                cell["renderTreeCount"] = json!(nodes.len());
                render_trees.insert(
                    cell_index,
                    serde_json::to_vec(&tree).map_err(|e| e.to_string())?,
                );
            }
        } else if let Some(path) = item.get("renderTreePath").and_then(Value::as_str)
            && parse_render_tree_index(path) == Some(cell_index)
        {
            split_trees.insert(cell_index);
            cell["renderTreePath"] = json!(path);
            if let Some(count) = item.get("renderTreeCount").filter(|v| v.is_u64()) {
                cell["renderTreeCount"] = count.clone();
            }
        }
        if cell.get("linkAnchors").is_none()
            && let Some(anchors) = item.get_mut("linkAnchors").filter(|v| v.is_array())
        {
            cell["linkAnchors"] = anchors.take();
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
    Ok(OpenedArchive {
        graph: body,
        images,
        render_trees,
        split_trees,
    })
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

const GZIP_MIN_BYTES: usize = 512;

fn parse_q_value<'a>(params: impl Iterator<Item = &'a str>) -> Option<f64> {
    let mut weight = 1.0;
    for param in params {
        let Some((key, val)) = param.split_once('=') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("q") {
            let parsed = val.trim().parse::<f64>().ok()?;
            if !parsed.is_finite() || !(0.0..=1.0).contains(&parsed) {
                return None;
            }
            weight = parsed;
        }
    }
    Some(weight)
}

fn accepts_gzip(headers: &BTreeMap<String, String>) -> bool {
    let Some(header) = headers.get("accept-encoding") else {
        return false;
    };
    let mut gzip_q: Option<f64> = None;
    let mut wildcard_q: Option<f64> = None;
    for item in header.split(',') {
        let mut parts = item.split(';');
        let Some(coding) = parts.next().map(str::trim).filter(|c| !c.is_empty()) else {
            continue;
        };
        let q = parse_q_value(parts).unwrap_or(0.0);
        if coding.eq_ignore_ascii_case("gzip") || coding.eq_ignore_ascii_case("x-gzip") {
            gzip_q = Some(gzip_q.map_or(q, |prev| prev.max(q)));
        } else if coding == "*" {
            wildcard_q = Some(wildcard_q.map_or(q, |prev| prev.max(q)));
        }
    }
    gzip_q.or(wildcard_q).is_some_and(|q| q > 0.0)
}

fn is_compressible_content_type(content_type: &str) -> bool {
    let media = content_type
        .split(';')
        .next()
        .map(str::trim)
        .unwrap_or_default();
    media.eq_ignore_ascii_case("application/json")
        || media.eq_ignore_ascii_case("text/html")
        || media.eq_ignore_ascii_case("application/javascript")
        || media.eq_ignore_ascii_case("text/javascript")
        || media.eq_ignore_ascii_case("text/css")
        || media.eq_ignore_ascii_case("application/wasm")
        || media.eq_ignore_ascii_case("image/svg+xml")
}

fn gzip_compress(body: &[u8]) -> Option<Vec<u8>> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(body).ok()?;
    let compressed = encoder.finish().ok()?;
    (compressed.len() < body.len()).then_some(compressed)
}

struct Responder<'a> {
    stream: &'a mut TcpStream,
    accept_gzip: bool,
}

impl<'a> Responder<'a> {
    fn send(&mut self, status: u16, content_type: &str, cache_control: &str, body: &[u8]) {
        self.send_with(status, content_type, cache_control, "", body);
    }

    fn send_with(
        &mut self,
        status: u16,
        content_type: &str,
        cache_control: &str,
        extra_headers: &str,
        body: &[u8],
    ) {
        send_response_with(
            self.stream,
            self.accept_gzip,
            status,
            content_type,
            cache_control,
            extra_headers,
            body,
        );
    }

    fn json(&mut self, status: u16, body: &impl serde::Serialize) {
        let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
        self.send(
            status,
            "application/json; charset=utf-8",
            "no-store",
            &bytes,
        );
    }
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
    accept_gzip: bool,
    status: u16,
    content_type: &str,
    cache_control: &str,
    extra_headers: &str,
    body: &[u8],
) {
    let reason = match status {
        200 => "OK",
        307 => "Temporary Redirect",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    };
    let compressible = is_compressible_content_type(content_type) && body.len() >= GZIP_MIN_BYTES;
    let compressed = (compressible && accept_gzip)
        .then(|| gzip_compress(body))
        .flatten();
    let (encoding_headers, payload): (&str, &[u8]) = match compressed.as_deref() {
        Some(gz) => ("Content-Encoding: gzip\r\nVary: Accept-Encoding\r\n", gz),
        None if compressible => ("Vary: Accept-Encoding\r\n", body),
        None => ("", body),
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: {cache_control}\r\n{encoding_headers}{extra_headers}Connection: close\r\n\r\n",
        payload.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(payload);
    let _ = stream.flush();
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

fn handle_connection(mut stream: TcpStream, state: Arc<Mutex<ViewerState>>, assets: ViewerAssets) {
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

fn new_state(
    run_dirs: Vec<PathBuf>,
    execution_enabled: bool,
    execution_assets: tempfile::TempDir,
) -> ViewerState {
    ViewerState {
        responsive_sessions: BTreeSet::new(),
        live_project: std::env::current_dir()
            .ok()
            .and_then(|p| p.canonicalize().ok()),
        cli_paths: run_dirs,
        extra_saved_paths: BTreeSet::new(),
        diff_overlay_dirs: BTreeMap::new(),
        run_roots: BTreeMap::new(),
        default_run_key: None,
        archives: BTreeMap::new(),
        audit_cache: BTreeMap::new(),
        hot_sessions: HotSessions::default(),
        execution_enabled,
        execution_assets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(state: &Arc<Mutex<ViewerState>>, assets: &ViewerAssets, path: &str) -> String {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("listen");
        let mut client = TcpStream::connect(listener.local_addr().expect("addr")).expect("connect");
        write!(client, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").expect("request");
        let (server, _) = listener.accept().expect("accept");
        handle_connection(server, state.clone(), assets.clone());
        let mut response = String::new();
        client.read_to_string(&mut response).expect("response");
        response
    }

    fn state(paths: Vec<PathBuf>) -> Arc<Mutex<ViewerState>> {
        Arc::new(Mutex::new(new_state(
            paths,
            false,
            tempfile::tempdir().expect("cache"),
        )))
    }

    #[test]
    fn gpui_web_dir_serves_wasm_and_rejects_escapes() {
        let dir = tempfile::tempdir().expect("dir");
        let web = dir.path().join("web");
        fs::create_dir_all(web.join("snippets")).expect("web");
        fs::write(web.join("index.html"), "GPUI").expect("index");
        fs::write(web.join("app.wasm"), "module").expect("wasm");
        fs::write(web.join("snippets/bridge.js"), "bridge").expect("script");
        let outside = dir.path().join("private.js");
        fs::write(&outside, "private").expect("outside");
        std::os::unix::fs::symlink(&outside, web.join("link.js")).expect("link");
        let assets = ViewerAssets::select(Preference::Gpui, std::iter::once(web), false)
            .expect("select gpui dir");
        let state = state(vec![]);
        let index = get(&state, &assets, "/");
        assert!(index.contains("Cache-Control: no-store") && index.ends_with("GPUI"));
        let wasm = get(&state, &assets, "/app.wasm");
        assert!(wasm.contains("Content-Type: application/wasm\r\n") && wasm.ends_with("module"));
        assert!(get(&state, &assets, "/snippets/bridge.js").contains("application/javascript"));
        assert_eq!(mime_for("app.css"), "text/css; charset=utf-8");
        for path in [
            "/../private.js",
            "/%2e%2e%2fprivate.js",
            "/link.js",
            "//private.js",
            "/..%5cprivate.js",
        ] {
            assert!(
                get(&state, &assets, path).starts_with("HTTP/1.1 404"),
                "{path}"
            );
        }
    }

    #[test]
    fn gpui_selection_and_canvas_rejection() {
        let dir = tempfile::tempdir().expect("dir");
        let paths = || std::iter::once(dir.path().to_owned());
        fs::write(dir.path().join("index.html"), "incomplete").expect("index");
        assert_eq!(
            ViewerAssets::select(Preference::Gpui, paths(), true),
            Ok(ViewerAssets::EmbeddedGpui)
        );
        let missing_gpui = ViewerAssets::select(Preference::Gpui, paths(), false)
            .expect_err("missing all viewer assets must error");
        assert!(
            missing_gpui.contains("DUI_GPUI_WEB_DIR")
                && missing_gpui.contains("DUI_EMBED_GPUI_WASM=1"),
            "{missing_gpui}"
        );
        let missing_all = ViewerAssets::select(Preference::Gpui, std::iter::empty(), false)
            .expect_err("empty viewer assets must error");
        assert!(
            missing_all.contains("DUI_GPUI_WEB_DIR")
                && missing_all.contains("DUI_EMBED_GPUI_WASM=1"),
            "{missing_all}"
        );

        fs::write(dir.path().join("app.wasm"), "module").expect("wasm");
        assert!(ViewerAssets::discover(Preference::Canvas).is_err());

        let gpui_only_canvas = ViewerAssets::select(Preference::Canvas, paths(), true)
            .expect_err("canvas request on gpui-only build must error");
        assert!(
            gpui_only_canvas.contains("GPUI WebAssembly viewer")
                && gpui_only_canvas.contains("Canvas viewer is not embedded")
                && !gpui_only_canvas.contains("DUI_EMBED_CANVAS"),
            "{gpui_only_canvas}"
        );
        let no_assets_canvas = ViewerAssets::select(Preference::Canvas, std::iter::empty(), false)
            .expect_err("canvas request without embedded canvas must error");
        assert!(
            no_assets_canvas.contains("Canvas viewer is not embedded")
                && no_assets_canvas.contains("GPUI WebAssembly viewer")
                && !no_assets_canvas.contains("DUI_EMBED_CANVAS"),
            "{no_assets_canvas}"
        );
        assert_eq!(
            ViewerAssets::select(Preference::Gpui, paths(), false),
            Ok(ViewerAssets::Directory(
                dir.path().canonicalize().expect("canonical web dir")
            ))
        );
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
        let OpenedArchive {
            graph,
            images: assets,
            ..
        } = open_archive(root).expect("open");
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
        let OpenedArchive {
            graph: graph_with_expanded,
            images: assets_with_expanded,
            ..
        } = open_archive(root).expect("open with expanded model");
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
        let mut tree: Vec<_> = (0..1024).map(|i| json!({"tag":"div", "id":i})).collect();
        tree.push(json!({
            "tag": "a",
            "id": "nav-pricing",
            "attributes": { "href": "/pricing" },
            "rect": { "x": 16, "y": 24, "width": 88, "height": 32 }
        }));
        tree.push(json!({
            "tag": "a",
            "id": "zero-size",
            "attributes": { "href": "/hidden" },
            "rect": { "x": 0, "y": 0, "width": 0, "height": 20 }
        }));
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
        let OpenedArchive {
            graph: body,
            images,
            render_trees,
            ..
        } = open_archive(root).expect("open archive");
        let graph: Value =
            serde_json::from_slice(&body.response().expect("response")).expect("graph");
        let first = &graph["cells"][0];
        assert!(first.get("renderTree").is_none());
        assert_eq!(first["renderTreePath"], "render-trees/0.json");
        assert_eq!(first["renderTreeCount"], 1026);
        assert_eq!(
            first["linkAnchors"],
            json!([{"href":"/pricing","rect":{"x":16.0,"y":24.0,"width":88.0,"height":32.0}}])
        );
        assert_eq!(
            serde_json::from_slice::<Value>(render_trees.get(&0).expect("tree 0")).expect("json"),
            Value::Array(tree)
        );
        assert_eq!(first["screenEvidence"], json!({"ready":true}));
        assert_eq!(first["localeAudit"], json!({"matched":true}));
        assert_eq!(first["redirectedTo"], "/next");
        assert!(first.get("observation").is_none());
        assert!(graph["cells"][1].get("renderTree").is_none());
        assert_eq!(graph["cells"][1]["renderTreePath"], "render-trees/1.json");
        assert_eq!(graph["cells"][1]["renderTreeCount"], 0);
        assert_eq!(
            serde_json::from_slice::<Value>(render_trees.get(&1).expect("tree 1")).expect("json"),
            json!([])
        );
        assert!(graph["cells"][2].get("renderTree").is_none());
        assert!(graph["cells"][2].get("renderTreePath").is_none());
        assert!(!render_trees.contains_key(&2));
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
        let read_archive = || {
            let opened = open_archive(root).expect("open archive");
            let graph =
                serde_json::from_slice::<Value>(&opened.graph.response().expect("response"))
                    .expect("graph");
            (graph, opened.render_trees)
        };
        let (legacy, trees) = read_archive();
        assert_eq!(legacy["overview"], overview);
        assert!(legacy["cells"][0].get("renderTree").is_none());
        assert_eq!(legacy["cells"][0]["renderTreePath"], "render-trees/0.json");
        assert_eq!(legacy["cells"][0]["renderTreeCount"], 1);
        assert_eq!(
            serde_json::from_slice::<Value>(trees.get(&0).expect("legacy tree")).expect("json"),
            overview[0]["observation"]["renderTree"]
        );
        fs::write(root.join("report.json"), br#"{"cells":null}"#).expect("missing cells");
        assert_eq!(read_archive().0, legacy);
        fs::write(root.join("report.json"), br#"{"cells":[]}"#).expect("empty cells");
        let (empty, empty_trees) = read_archive();
        assert_eq!(empty["overview"], overview);
        assert_eq!(empty["cells"], json!([]));
        assert!(empty_trees.is_empty());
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
    fn accept_encoding_negotiation_handles_q_values_and_wildcards() {
        let check = |value: Option<&str>| {
            let mut headers = BTreeMap::new();
            if let Some(v) = value {
                headers.insert("accept-encoding".to_owned(), v.to_owned());
            }
            accepts_gzip(&headers)
        };
        assert!(!check(None));
        assert!(!check(Some("")));
        assert!(!check(Some("deflate, br")));
        assert!(check(Some("gzip")));
        assert!(check(Some("GZIP, deflate, br")));
        assert!(check(Some("x-gzip")));
        assert!(check(Some("br, gzip;q=0.5")));
        assert!(!check(Some("gzip;q=0")));
        assert!(!check(Some("gzip; q=0.000")));
        assert!(!check(Some("gzip;q=0, *;q=1")));
        assert!(check(Some("*")));
        assert!(check(Some("*;q=0.8")));
        assert!(!check(Some("*;q=0")));
        assert!(!check(Some("gzip;q=1.5")));
        assert!(!check(Some("gzip;q=abc")));
    }

    #[test]
    fn parse_render_tree_index_rejects_malformed_paths() {
        assert_eq!(parse_render_tree_index("render-trees/0.json"), Some(0));
        assert_eq!(parse_render_tree_index("render-trees/42.json"), Some(42));
        assert_eq!(parse_render_tree_index("render-trees/01.json"), None);
        assert_eq!(parse_render_tree_index("render-trees/-1.json"), None);
        assert_eq!(parse_render_tree_index("render-trees/.json"), None);
        assert_eq!(parse_render_tree_index("render-trees/0.txt"), None);
        assert_eq!(parse_render_tree_index("render-trees/../0.json"), None);
        assert_eq!(parse_render_tree_index("0.json"), None);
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
