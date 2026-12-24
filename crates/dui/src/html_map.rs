//! A renderer that starts no browser, for maps without capture (docs/en/web-viewer.md#shared-screen-maps,
//! AGENTS.md#never). A visit reads the HTML the app's server sends and the links in it; nothing is
//! drawn and no script runs, so the cell stays `not-rendered`.

use crate::{Reply, analysis, archive, failure, ports::Renderer, replay::io};
use serde_json::{Value, json};
use std::{
    any::Any,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    path::Path,
    time::Duration,
};

/// What the server is: started on the first visit and kept for the run. `None` means the app has
/// no HTML of its own to read (a Vite app's links come from its router).
pub(crate) type Start<'a> = Box<dyn FnMut() -> Result<Option<(u16, Box<dyn Any>)>, String> + 'a>;

pub(crate) struct HtmlLinks<'a> {
    start: Start<'a>,
    /// The server's port, and what keeps it running.
    host: Option<Option<(u16, Box<dyn Any>)>>,
}

impl<'a> HtmlLinks<'a> {
    pub(crate) fn new(start: Start<'a>) -> Self {
        Self { start, host: None }
    }

    /// Whether a manifest asks for a map without capture.
    pub(crate) fn wanted(manifest: &Path) -> bool {
        std::fs::read(manifest)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|spec| spec["capture"] == false)
    }
}

impl Renderer for HtmlLinks<'_> {
    fn plans_without_heavy_runtime(&self) -> bool {
        true
    }

    fn capture(
        &mut self,
        spec: &Value,
        _input: &Value,
        _width: u32,
        _image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let started = std::time::Instant::now();
        if self.host.is_none() {
            self.host = Some((self.start)()?);
        }
        let path = spec["path"].as_str().unwrap_or("/");
        let Some(Some((port, _))) = &self.host else {
            return Ok(
                json!({"ready": true, "path": path, "links": [], "renderer": "html",
                "timing": {"totalMs": 0}}),
            );
        };
        let (reached, html) = fetch(*port, path)?;
        let origin = format!("http://127.0.0.1:{port}");
        let page = dui_core::html_links::read(&html, &reached, &origin);
        let mut observation = json!({
            "ready": true,
            "path": reached,
            "links": page.links,
            "renderer": "html",
            "timing": {"totalMs": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)},
        });
        if let Some(title) = page.title {
            observation["title"] = json!(title);
        }
        if reached != path {
            observation["redirectedTo"] = json!(reached);
        }
        Ok(observation)
    }
}

/// The HTML that the local server at `port` answers for `path`.
pub(crate) fn page(port: u16, path: &str) -> Result<String, Box<dyn std::error::Error>> {
    fetch(port, path).map(|(_, html)| html)
}

/// `GET path` on the loopback server at `port`, following same-origin redirects: the path the
/// page was served at and its HTML.
fn fetch(port: u16, path: &str) -> Result<(String, String), Box<dyn std::error::Error>> {
    let mut path = path.to_owned();
    for _ in 0..5 {
        let (status, headers, body) = get(port, &path)?;
        if (300..400).contains(&status)
            && let Some(location) = header(&headers, "location")
        {
            let origin = format!("http://127.0.0.1:{port}");
            let localhost = format!("http://localhost:{port}");
            let next = location
                .strip_prefix(&origin)
                .or_else(|| location.strip_prefix(&localhost))
                .unwrap_or(location);
            if !next.starts_with('/') {
                return Err(format!("{path} redirects to another origin: {location}").into());
            }
            path = next.to_owned();
            continue;
        }
        if status >= 400 {
            return Err(format!("{path} answered {status}").into());
        }
        return Ok((path, String::from_utf8_lossy(&body).into_owned()));
    }
    Err(format!("{path} redirects more than five times").into())
}

fn header<'h>(headers: &'h [(String, String)], name: &str) -> Option<&'h str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

type Headers = Vec<(String, String)>;
type Response = (u16, Headers, Vec<u8>);

/// One request, tried again when the server resets the connection.
fn get(port: u16, path: &str) -> Result<Response, Box<dyn std::error::Error>> {
    let mut attempt = 0;
    loop {
        match get_once(port, path) {
            Err(e)
                if attempt < 3
                    && e.downcast_ref::<std::io::Error>().is_some_and(|e| {
                        matches!(
                            e.kind(),
                            std::io::ErrorKind::ConnectionReset
                                | std::io::ErrorKind::ConnectionAborted
                        )
                    }) =>
            {
                attempt += 1;
            }
            result => return result,
        }
    }
}

/// Servers that listen on `localhost` may have only one of its two addresses.
fn connect(port: u16) -> std::io::Result<TcpStream> {
    TcpStream::connect(
        &[
            SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            SocketAddr::from((Ipv6Addr::LOCALHOST, port)),
        ][..],
    )
}

fn get_once(port: u16, path: &str) -> Result<Response, Box<dyn std::error::Error>> {
    let mut stream = connect(port)?;
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: text/html,*/*\r\nAccept-Encoding: identity\r\nUser-Agent: dui\r\nConnection: close\r\n\r\n"
    )?;
    // Read until the response is complete, not until the server closes: a server may keep the
    // connection open despite `Connection: close`.
    let mut raw = Vec::new();
    let mut buf = [0u8; 16 * 1024];
    // Where the body starts, the status and the headers, once the head has arrived.
    let mut parsed: Option<(usize, u16, Headers)> = None;
    loop {
        if parsed.is_none()
            && let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n")
        {
            let head = String::from_utf8_lossy(&raw[..split]).into_owned();
            let mut lines = head.split("\r\n");
            let status: u16 = lines
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|code| code.parse().ok())
                .ok_or("invalid HTTP status line")?;
            let headers: Vec<(String, String)> = lines
                .filter_map(|line| line.split_once(':'))
                .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
                .collect();
            parsed = Some((split + 4, status, headers));
        }
        if let Some((start, status, headers)) = &parsed {
            let body = &raw[*start..];
            let chunked = header(headers, "transfer-encoding")
                .is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
            let length = header(headers, "content-length").and_then(|v| v.parse::<usize>().ok());
            let complete = if chunked {
                body.ends_with(b"0\r\n\r\n")
            } else if let Some(length) = length {
                body.len() >= length
            } else {
                (100..200).contains(status) || *status == 204 || *status == 304
            };
            if complete {
                break;
            }
        }
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&buf[..n]);
    }
    let (start, status, headers) = parsed.ok_or("incomplete HTTP response")?;
    let mut body = raw[start..].to_vec();
    if header(&headers, "transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        body = dechunk(&body)?;
    } else if let Some(length) = header(&headers, "content-length").and_then(|v| v.parse().ok()) {
        body.truncate(length);
    }
    Ok((status, headers, body))
}

fn dechunk(mut body: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    loop {
        let line = body
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or("invalid chunk")?;
        let size_text = String::from_utf8_lossy(&body[..line]);
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("").trim(), 16)?;
        body = &body[line + 2..];
        if size == 0 {
            return Ok(out);
        }
        out.extend_from_slice(body.get(..size).ok_or("truncated chunk")?);
        body = body.get(size + 2..).unwrap_or_default();
    }
}

fn image_magic_matches(extension: &str, bytes: &[u8]) -> bool {
    match extension {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        "avif" => bytes
            .get(4..12)
            .is_some_and(|bytes| bytes.starts_with(b"ftypavif")),
        "svg" => {
            let start = bytes
                .iter()
                .position(|byte| !byte.is_ascii_whitespace())
                .unwrap_or(bytes.len());
            bytes[start..].starts_with(b"<svg") || bytes[start..].starts_with(b"<?xml")
        }
        _ => false,
    }
}

/// Copy bounded image assets produced by the reusable HTML extractor. The archive write re-reads
/// source bytes and re-checks length, digest, extension and magic instead of trusting metadata.
pub(crate) fn copy_media_assets(
    project: &Path,
    out: &Path,
    assets: &[dui_lang_html::MediaAsset],
) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    let mut total = 0u64;
    let mut copied = BTreeMap::new();
    for asset in assets {
        if copied.insert(asset.asset.clone(), ()).is_some() {
            continue;
        }
        let path = &asset.path;
        if path.is_empty()
            || path.starts_with('/')
            || path.contains('\\')
            || path
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
        {
            return Err(format!("unsafe image asset path in source model: {path}"));
        }
        let full = project
            .join(path)
            .canonicalize()
            .map_err(|e| format!("{path}: {e}"))?;
        if !full.starts_with(&project) || !full.is_file() {
            return Err(format!("image asset escapes the project: {path}"));
        }
        let data = fs::read(&full).map_err(|e| format!("{path}: {e}"))?;
        let extension = asset
            .asset
            .rsplit_once('.')
            .map(|(_, ext)| ext)
            .unwrap_or_default();
        if data.len() as u64 != asset.bytes
            || format!("{:x}", Sha256::digest(&data)) != asset.sha256
            || format!("asset-{}.{extension}", asset.sha256) != asset.asset
            || !image_magic_matches(extension, &data)
        {
            return Err(format!(
                "image asset does not match its source model metadata: {path}"
            ));
        }
        total += asset.bytes;
        if total > 32 * 1024 * 1024 {
            return Err("image assets exceed the bounded archive size".into());
        }
        fs::write(out.join(&asset.asset), &data).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn project_relative_entry(project: &Path, entry: &Path) -> Option<String> {
    let root = project.canonicalize().ok()?;
    let full = if entry.is_absolute() {
        entry.to_owned()
    } else {
        root.join(entry)
    };
    let full = full.canonicalize().ok()?;
    full.strip_prefix(root)
        .ok()?
        .to_str()
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}

/// Project a static HTML source model into viewer graph nodes, links and discovery metadata.
pub(crate) fn project_model(
    model: &dui_core::source_model::SourceModel,
) -> crate::tsx_map::SourceProjection {
    let nodes: Vec<_> = model
        .screens
        .iter()
        .map(|s| {
            json!({
                "id":s.id, "kind":"screen", "label":s.route.as_ref().unwrap_or(&s.name), "name":s.name,
                "component":s.component, "location":s.location
            })
        })
        .collect();
    let by_id: BTreeMap<_, _> = model.edges.iter().map(|e| (&e.id, e)).collect();
    let mut edges = Vec::new();
    let mut unresolved = Vec::new();
    for relation in model.screen_edges() {
        let edge = by_id[&relation.edge];
        match &edge.to {
            dui_core::source_model::EdgeTarget::Screen { screen } => edges.push(json!({
                "source":relation.from, "target":screen, "kind":"linksTo", "modelEdge":edge.id,
                "navigationKind":edge.kind, "origin":edge.origin, "location":edge.location
            })),
            _ => unresolved.push(relation),
        }
    }
    let discovery = json!({
        "kind":"html-source",
        "declared":nodes.len(),
        "resolvedRelations":edges.len(),
        "unresolvedRelations":unresolved,
        "limitations":[
            "Static HTML links are read breadth-first from literal same-project hrefs; script-only routes and runtime behavior are unknown.",
            "Native dialogs become overlay screens when their markup is declared. Invocation edges use explicit aria-controls, commandfor or popovertarget evidence.",
            "Stylesheet extraction is bounded to static selectors, width media conditions and supported value forms. Unsupported facts remain unresolved rather than guessed.",
        ],
        "diagnostics":model.diagnostics,
    });
    crate::tsx_map::SourceProjection {
        nodes,
        edges,
        discovery,
    }
}

/// Merge unique string limitations into `discovery["limitations"]` while preserving order.
pub(crate) fn merge_limitations(discovery: &mut Value, additions: &[String]) {
    let mut seen = BTreeSet::new();
    let mut merged = Vec::new();
    for existing in discovery["limitations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if seen.insert(existing.to_owned()) {
            merged.push(json!(existing));
        }
    }
    for note in additions {
        if seen.insert(note.clone()) {
            merged.push(json!(note));
        }
    }
    discovery["limitations"] = Value::Array(merged);
}

/// The discovery facts of the archive with those of the extraction.
fn merged_discovery(report: &Value, projected: &Value, extra_limitations: &[String]) -> Value {
    let mut discovery = report
        .get("screenDiscovery")
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    discovery["kind"] = json!("html-source");
    if discovery.get("mode").and_then(Value::as_str).is_none() {
        discovery["mode"] = json!("html-source");
    }
    for key in [
        "declared",
        "resolvedRelations",
        "unresolvedRelations",
        "diagnostics",
    ] {
        discovery[key] = projected[key].clone();
    }
    let projection_limits: Vec<String> = projected["limitations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    merge_limitations(&mut discovery, &projection_limits);
    merge_limitations(&mut discovery, extra_limitations);
    discovery
}

/// Puts the extracted facts on the planned nodes, and adds the screens the plan lacks.
fn merge_nodes(graph: &mut Value, projected: Vec<Value>) {
    let Some(nodes) = graph["nodes"].as_array_mut() else {
        return;
    };
    for projected in projected {
        let Some(id) = projected["id"].as_str() else {
            continue;
        };
        let Some(existing) = nodes
            .iter_mut()
            .find(|node| node["id"].as_str() == Some(id))
        else {
            nodes.push(projected);
            continue;
        };
        for key in ["name", "component", "location"] {
            if let Some(value) = projected.get(key) {
                existing[key] = value.clone();
            }
        }
    }
}

/// Adds the extracted links between screens of the graph. A planned link keeps its facts.
fn merge_edges(graph: &mut Value, projected: Vec<Value>) {
    let node_ids: BTreeSet<String> = graph["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| node["id"].as_str().map(str::to_owned))
        .collect();
    let Some(edges) = graph["edges"].as_array_mut() else {
        return;
    };
    for projected in projected {
        let (Some(source), Some(target)) =
            (projected["source"].as_str(), projected["target"].as_str())
        else {
            continue;
        };
        if source == target || !node_ids.contains(source) || !node_ids.contains(target) {
            continue;
        }
        let Some(existing) = edges.iter_mut().find(|edge| {
            edge["kind"] == "linksTo"
                && edge["source"].as_str() == Some(source)
                && edge["target"].as_str() == Some(target)
        }) else {
            edges.push(projected);
            continue;
        };
        for key in ["modelEdge", "navigationKind", "location", "origin"] {
            if existing.get(key).is_none()
                && let Some(value) = projected.get(key)
            {
                existing[key] = value.clone();
            }
        }
    }
}

/// Attach a static HTML extraction (`source-model.json`, bounded media assets, projected screen
/// metadata and reciprocal `linksTo` edges) onto a planned archive written in `out`.
pub(crate) fn integrate_extraction(
    project: &Path,
    entry: &Path,
    extraction: &dui_lang_html::Extraction,
    out: &Path,
    report: &mut Value,
    extra_limitations: &[String],
) -> Result<(), (u8, Value)> {
    let model = &extraction.model;
    analysis::store_serialized(&out.join("source-model.json"), &model)?;
    copy_media_assets(project, out, &extraction.assets).map_err(|e| failure(2, &e))?;
    crate::tsx_map::copy_font_assets(project, out, &extraction.model)
        .map_err(|e| failure(2, &e))?;

    let projection = project_model(model);
    let source_entry = project_relative_entry(project, entry);
    let discovery = merged_discovery(report, &projection.discovery, extra_limitations);

    let graph_path = out.join("graph.json");
    let mut graph: Value =
        serde_json::from_slice(&fs::read(&graph_path).map_err(io)?).map_err(io)?;
    merge_nodes(&mut graph, projection.nodes);
    merge_edges(&mut graph, projection.edges);
    graph["sourceModel"] = json!("source-model.json");
    if let Some(entry_rel) = &source_entry {
        graph["sourceEntry"] = json!(entry_rel);
    }
    graph["screenDiscovery"] = discovery.clone();

    report["sourceModel"] = json!("source-model.json");
    if let Some(entry_rel) = source_entry {
        report["sourceEntry"] = json!(entry_rel);
    }
    report["screenDiscovery"] = discovery;
    let mut source_files: BTreeSet<String> = report["sourceFiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    for file in &model.files {
        source_files.insert(file.path.clone());
    }
    report["sourceFiles"] = json!(source_files.into_iter().collect::<Vec<_>>());
    crate::expanded_archive::attach_to_archive(out, model, None, &mut graph, report)?;
    analysis::store(&graph_path, &graph)?;
    analysis::store(&out.join("report.json"), report)?;
    Ok(())
}

/// Publish a static HTML source model archive without starting a host or browser.
pub(crate) fn publish(project: &Path, entry: &Path) -> Reply {
    let extraction =
        dui_lang_html::extract_with_assets(project, entry).map_err(|e| failure(2, &e))?;
    publish_extraction(
        project,
        extraction,
        project_relative_entry(project, entry),
        None,
    )
}

#[derive(Clone, Copy)]
pub(crate) struct HtmlDirectory<'a> {
    pub path: &'a str,
    pub scope: dui_lang_html::DirectoryScope,
}

pub(crate) fn publish_directory(
    project: &Path,
    directory: &Path,
    scope: dui_lang_html::DirectoryScope,
) -> Reply {
    let project = project.canonicalize().map_err(io)?;
    let extraction = dui_lang_html::extract_directory_with_scope(&project, directory, scope)
        .map_err(|e| failure(2, &e))?;
    let directory = directory
        .to_str()
        .ok_or_else(|| failure(2, "expected UTF-8 HTML directory"))?;
    publish_extraction(
        &project,
        extraction,
        None,
        Some(HtmlDirectory {
            path: directory,
            scope,
        }),
    )
}

pub(crate) fn project_directory(
    model: &dui_core::source_model::SourceModel,
    directory: HtmlDirectory<'_>,
) -> crate::tsx_map::SourceProjection {
    let mut projection = project_model(model);
    projection.discovery["htmlDirectory"] = json!(directory.path);
    if directory.scope == dui_lang_html::DirectoryScope::Direct {
        projection.discovery["htmlDirectoryScope"] = json!("direct");
    }
    projection.discovery["limitations"][0] = json!(
        "Local file routes come from an explicit directory. Only literal links establish navigation. Deployed URLs and script-only transitions are unknown."
    );
    projection
}

fn publish_extraction(
    project: &Path,
    extraction: dui_lang_html::Extraction,
    source_entry: Option<String>,
    directory: Option<HtmlDirectory<'_>>,
) -> Reply {
    let model = extraction.model;
    let projection = match directory {
        Some(directory) => project_directory(&model, directory),
        None => project_model(&model),
    };
    let mut graph = json!({"nodes":projection.nodes,"edges":projection.edges,"cells":[],"overview":[],"screenDiscovery":projection.discovery,
         "sourceModel":"source-model.json","sourceEntry":source_entry});
    let mut report = json!({"screenDiscovery":projection.discovery,"sourceModel":"source-model.json","sourceEntry":source_entry,"browser":null,
        "sourceFiles":model.files.iter().map(|f| &f.path).collect::<Vec<_>>(),"cells":[],
        "coverage":crate::coverage::base(&[])});
    if directory.is_some() {
        let entries = model
            .files
            .iter()
            .filter(|f| matches!(f.language, dui_core::source_model::Language::Html))
            .map(|f| &f.path)
            .collect::<Vec<_>>();
        graph["sourceEntries"] = json!(entries);
        report["sourceEntries"] = json!(entries);
    }
    let (language, language_source) = crate::os_language::report_language();
    report["language"] = json!(language);
    report["languageSource"] = json!(language_source);
    archive::publish(archive::provenance(project)?, |out| {
        fs::create_dir_all(out).map_err(io)?;
        analysis::store_serialized(&out.join("source-model.json"), &model)?;
        copy_media_assets(project, out, &extraction.assets).map_err(|e| failure(2, &e))?;
        crate::tsx_map::copy_font_assets(project, out, &model).map_err(|e| failure(2, &e))?;
        crate::expanded_archive::attach_to_archive(out, &model, None, &mut graph, &mut report)?;
        analysis::store(&out.join("graph.json"), &graph)?;
        analysis::store(&out.join("report.json"), &report)?;
        Ok(report)
    })
}

#[cfg(test)]
mod tests;
