//! Explicit two-stage export. Only `render-model` consumes the expanded document to print it to
//! PNG. This program never loads the source application in Chrome.
use crate::{
    Result, VIEWPORTS,
    args::Args,
    catalog::{self, Kind, Project},
    command, files,
    pack::{COLOR_SCHEME, LOCALE},
    prepare::{self, Build},
    reference::address,
    repository,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

#[derive(Deserialize)]
struct Screen {
    route: Option<String>,
    component: String,
}

#[derive(Deserialize)]
struct Component {
    #[serde(default)]
    slots: Vec<Value>,
}

#[derive(Deserialize)]
struct Model {
    screens: Vec<Screen>,
    components: Vec<Component>,
    files: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaintedBox {
    visible: bool,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    unresolved: Option<String>,
    #[serde(default)]
    renderer_placeholder: bool,
}

impl PaintedBox {
    fn is_unresolved(&self) -> bool {
        self.unresolved.as_ref().is_some_and(|s| !s.is_empty())
    }

    fn is_seen(&self, [width, height]: [u32; 2]) -> bool {
        self.visible
            && !self.renderer_placeholder
            && self.x < f64::from(width)
            && self.y < f64::from(height)
            && self.x + self.width > 0.0
            && self.y + self.height > 0.0
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct SourceCounts {
    source_components: usize,
    source_screens: usize,
    source_slots: usize,
    source_files: usize,
}

struct Mapped {
    model: PathBuf,
    screens: Vec<Screen>,
    source: SourceCounts,
}

/// What a reconstruction proves. The counts stay zero until something was drawn.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Outcome {
    status: &'static str,
    mode: &'static str,
    nodes: usize,
    visible: usize,
    placeholders: usize,
    unresolved: usize,
    unknown_layout_reads: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

impl Outcome {
    fn unavailable(reason: &str) -> Self {
        Self {
            status: "unrenderable",
            mode: "none",
            reason: Some(reason.to_owned()),
            ..Self::default()
        }
    }

    fn refused(self, reason: &str) -> Self {
        Self {
            status: "unrenderable",
            reason: Some(reason.to_owned()),
            ..self
        }
    }
}

/// The renderer that prints an expanded model to PNG.
fn renderer() -> PathBuf {
    repository().join("adapters/render-web/dist")
}

fn tool(command: &mut Command, home: &Path) -> Result<String> {
    command::output(
        command
            .env("HOME", home)
            .env("DUI_OFFLINE", "1")
            .env("RUST_MIN_STACK", "536870912"),
        Duration::from_secs(900),
        96 * 1024 * 1024,
    )
}

fn map(project: &Path, home: &Path) -> Result<Mapped> {
    let output = tool(Command::new(command::dui()?).arg("map").arg(project), home)?;
    let report: Value = serde_json::from_str(&output)?;
    ensure!(
        report.get("browser") == Some(&Value::Null),
        "Unexpected browser on the default map path"
    );
    let path = command::mapped(&report)?.join("source-model.json");
    let model: Model = files::json(&path)?;
    Ok(Mapped {
        source: SourceCounts {
            source_components: model.components.len(),
            source_screens: model.screens.len(),
            source_slots: model.components.iter().map(|c| c.slots.len()).sum(),
            source_files: model.files.len(),
        },
        screens: model.screens,
        model: path,
    })
}

fn is_plain_route(route: &str) -> bool {
    route.strip_prefix('/').is_some_and(|rest| {
        rest.split('/').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
    })
}

/// A single-document application may serve its built index at a route that has no framework
/// screen. Maps exactly the verified response at its requested path. The inventory index is only
/// an offline discovery link. It is never served, rendered or counted as part of the project, and
/// every asset comes from the real build.
fn served_document(
    spec: &Project,
    build: &Build,
    mapped: &Mapped,
    html: &Path,
    home: &Path,
) -> Result<Option<(Mapped, PathBuf)>> {
    let route = &spec.route;
    let [screen] = &mapped.screens[..] else {
        return Ok(None);
    };
    if spec.kind != Kind::Static
        || html != build.build_root.join("index.html")
        || !is_plain_route(route)
        || screen.route.as_deref() != Some("/")
        || screen.component != "index.html#document"
    {
        return Ok(None);
    }
    let inventory = home.join("documents");
    let directory = inventory.join(route.trim_start_matches('/'));
    let file = directory.join("index.html");
    fs::create_dir_all(&directory)?;
    fs::copy(html, &file)?;
    fs::write(
        inventory.join("index.html"),
        format!(
            r#"<!doctype html><html><head><title>Document index</title></head><body><a href="{route}/">{route}</a></body></html>"#
        ),
    )?;
    Ok(Some((map(&inventory, home)?, file)))
}

/// A server application records its own client root and route shell in the map.
fn check_route_shell(archive: &Path, route: &str, html: &Path) -> Result {
    let mismatch = "Mapped route shell does not match original HTML";
    let inputs: Value = files::json(&archive.join("source-inputs.json"))?;
    let state = inputs["defaultState"].as_str().ok_or(mismatch)?;
    let shell = &inputs["states"][state]["execution"]["routeShells"][route];
    let staged = archive
        .join(shell["html"].as_str().ok_or(mismatch)?)
        .canonicalize()?;
    ensure!(
        !matches!(shell["routeShell"], Value::Null | Value::Bool(false))
            && staged.starts_with(archive.canonicalize()?)
            && files::digest(&staged)? == files::digest(html)?,
        "{mismatch}"
    );
    Ok(())
}

/// Reads that the layout answered with an unknown length in the last round.
fn unknown_reads(execution: &Value) -> u64 {
    execution["evidence"]["layoutBridge"]["rounds"]
        .as_array()
        .and_then(|rounds| rounds.last())
        .and_then(|round| round["measurementReads"]["nonFiniteAnswers"]["count"].as_u64())
        .unwrap_or(0)
}

struct Screenshot<'a> {
    spec: &'a Project,
    build: &'a Build,
    mapped: &'a Mapped,
    html: &'a Path,
    home: &'a Path,
    served_document: bool,
}

impl Screenshot<'_> {
    fn draw(&self, dir: &Path, size: [u32; 2]) -> Result<Outcome> {
        let spec = self.spec;
        let [width, height] = size.map(|side| side.to_string());
        let url = address(spec)?;
        let route = url
            .fragment()
            .filter(|s| s.starts_with('/'))
            .unwrap_or_else(|| url.path());
        let screen = if self.served_document {
            format!("{route}/")
        } else {
            route.to_owned()
        };
        let mut matches = self
            .mapped
            .screens
            .iter()
            .filter(|s| s.route.as_deref() == Some(&screen));
        let component = match (matches.next(), matches.next()) {
            (Some(screen), None) => &screen.component,
            (Some(_), Some(_)) => return Ok(Outcome::unavailable("ambiguous-route")),
            (None, _) => return Ok(Outcome::unavailable("unmapped-route")),
        };
        let work = tempfile::Builder::new()
            .prefix("expand-")
            .tempdir_in(self.home)?;
        let expanded = work.path().join("expanded.json");
        let archive = self.mapped.model.parent().ok_or("Missing map directory")?;
        let mut expand = Command::new(command::dui()?);
        expand
            .arg("expand")
            .arg(&self.mapped.model)
            .args(["--component", component, "--width", &width])
            .args(["--height", &height, "--language", LOCALE])
            .args(["--media-env", "prefers-reduced-motion=reduce", "--execute"])
            .args(["--execute-route", route])
            .args(["--execute-base-url", url.as_str(), "--out"])
            .arg(&expanded);
        if spec.chart_count.is_some() {
            expand.arg("--execute-virtual-clock");
        }
        let inputs = archive.join("source-inputs.json");
        if inputs.exists() {
            expand.arg("--inputs").arg(inputs);
        }
        let root = match spec.kind {
            Kind::NextStart => {
                check_route_shell(archive, route, self.html)?;
                None
            }
            Kind::VitePreview => Some(self.build.build_root.join("client")),
            Kind::Static => Some(self.build.build_root.clone()),
        };
        if let Some(root) = root {
            expand
                .arg("--execute-root")
                .arg(root)
                .arg("--execute-html")
                .arg(self.html);
        }
        let report: Value = serde_json::from_str(&tool(&mut expand, self.home)?)?;
        let execution = &report["execution"];
        let model: Value = files::json(&expanded)?;
        let executed = execution["status"] == "executed";
        let details = Outcome {
            mode: if executed { "execute" } else { "static" },
            unknown_layout_reads: unknown_reads(execution),
            component: Some(component.clone()),
            model_sha256: Some(files::digest(&expanded)?),
            ..Outcome::default()
        };
        if self.served_document && !executed {
            return Ok(details.refused("document-execution-failed"));
        }
        if executed && model["executedDocument"]["url"] != url.as_str() {
            return Ok(details.refused("route-mismatch"));
        }
        if !executed && execution["status"] != "execution-failed" {
            return Ok(details.refused("execution-unavailable"));
        }
        if !executed {
            eprintln!("{} {width} {}", spec.key, execution["reason"]);
        }
        let target = work.path().join("dui.png");
        let boxes_file = work.path().join("boxes.json");
        let mut render = Command::new("node");
        render
            .arg(renderer().join("render-model.js"))
            .arg("--model")
            .arg(&expanded)
            .args(["--component", component, "--width", &width])
            .args(["--height", &height, "--media-color-scheme", COLOR_SCHEME]);
        if let Some(count) = spec.chart_count {
            render.args(["--require-charts", &count.to_string()]);
        }
        render
            .args(["--no-unresolved-labels", "--out"])
            .arg(&target)
            .arg("--boxes-out")
            .arg(&boxes_file);
        tool(&mut render, self.home)?;
        let png = files::read(&target)?;
        ensure!(
            files::png_size(&png) == Some(size),
            "Unexpected output size"
        );
        let boxes: Vec<PaintedBox> = files::json(&boxes_file)?;
        let drawn = Outcome {
            nodes: boxes.len(),
            visible: boxes.iter().filter(|b| b.is_seen(size)).count(),
            unresolved: boxes.iter().filter(|b| b.is_unresolved()).count(),
            placeholders: boxes.iter().filter(|b| b.renderer_placeholder).count(),
            ..details
        };
        if drawn.visible < 2 {
            return Ok(drawn.refused("empty-reconstruction"));
        }
        fs::copy(&boxes_file, dir.join("boxes.json"))?;
        fs::write(dir.join("dui.png"), &png)?;
        let reason = if executed {
            execution["verification"]["reason"].as_str()
        } else {
            Some("static-fallback")
        };
        Ok(Outcome {
            status: "rendered",
            image_sha256: Some(files::hex(&png)),
            reason: reason.map(str::to_owned),
            ..drawn
        })
    }
}

/// Keeps the document identity under the real served root. An identical copy outside the build
/// cannot establish that this is the mapped HTML entry.
fn entry(spec: &Project, build: &Build, reference: &Path) -> Result<PathBuf> {
    if spec.kind != Kind::Static {
        return Ok(reference.to_owned());
    }
    let url = address(spec)?;
    let route = url.path().trim_start_matches('/');
    let index = Path::new(route).join("index.html");
    let direct = format!("{route}.html");
    [
        Path::new(route),
        Path::new(&direct),
        &index,
        Path::new("index.html"),
    ]
    .into_iter()
    .map(|name| build.build_root.join(name))
    .find(|file| file.extension().is_some_and(|s| s == "html") && file.is_file())
    .ok_or_else(|| format!("Initial document mismatch: {}", spec.key).into())
}

fn reconstruct(
    spec: &Project,
    projects: &Path,
    reference: &Path,
    out: &Path,
    tools: &Value,
) -> Result {
    let key = &spec.key;
    ensure!(
        !spec.has_initial_storage(),
        "Unsupported initial state: {key}"
    );
    let build = prepare::verify(spec, &projects.join(key))?;
    let reference = std::path::absolute(reference)?.join(key);
    let original = reference.join("initial.html");
    let initial = files::digest(&original)?;
    let html = entry(spec, &build, &original)?;
    ensure!(
        files::digest(&html)? == initial,
        "Initial document mismatch: {key}"
    );
    let home = tempfile::Builder::new()
        .prefix("dui-reconstruct-")
        .tempdir()?;
    let project = map(&build.project_root, home.path())?;
    let document = served_document(spec, &build, &project, &html, home.path())?;
    let (mapped, html) = match &document {
        Some((mapped, html)) => (mapped, html),
        None => (&project, &html),
    };
    let screenshot = Screenshot {
        spec,
        build: &build,
        mapped,
        html,
        home: home.path(),
        served_document: document.is_some(),
    };
    for size in VIEWPORTS {
        let [width, height] = size;
        let mut base = json!({
            "key": key,
            "commit": spec.commit,
            "route": spec.route,
            "width": width,
            "height": height,
            "buildSha256": build.digest,
            "initialHtmlSha256": initial,
            "locale": LOCALE,
            "colorScheme": COLOR_SCHEME,
            "reducedMotion": true,
        });
        let captured: Value = files::json(&reference.join(width.to_string()).join("result.json"))?;
        ensure!(
            captured["status"] == "captured"
                && base
                    .as_object()
                    .into_iter()
                    .flatten()
                    .all(|(field, value)| captured[field] == *value),
            "Unmatched original document: {key}"
        );
        let dir = out.join(key).join(width.to_string());
        fs::create_dir_all(&dir)?;
        for name in ["result.json", "dui.png", "boxes.json"] {
            files::remove(&dir.join(name))?;
        }
        let outcome = screenshot.draw(&dir, size)?;
        let source =
            json!({"source": if document.is_some() { "served-document" } else { "project-map" }});
        let counts = serde_json::to_value(project.source)?;
        for part in [tools, &counts, &source, &serde_json::to_value(&outcome)?] {
            for (field, value) in part.as_object().into_iter().flatten() {
                base[field] = value.clone();
            }
        }
        fs::write(dir.join("result.json"), files::pretty(&base)?)?;
        println!(
            "{key} {width} {} {} {} {} {}",
            outcome.mode,
            outcome.status,
            outcome.reason.as_deref().unwrap_or(""),
            outcome.nodes,
            outcome.visible
        );
    }
    Ok(())
}

/// Identifies the CLI and the renderer that produced a result.
fn tools() -> Result<Value> {
    let version: Value = serde_json::from_str(&command::output(
        Command::new(command::dui()?).arg("--version"),
        Duration::from_secs(60),
        1024 * 1024,
    )?)?;
    let mut scripts = fs::read_dir(renderer())
        .map_err(|error| format!("Build adapters/render-web first: {error}"))?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<Vec<_>>>()?;
    scripts.retain(|path| path.extension().is_some_and(|s| s == "js"));
    scripts.sort();
    let digests = scripts
        .iter()
        .map(|path| {
            let name = path.file_name().and_then(|s| s.to_str());
            Ok([
                name.ok_or("Unsupported renderer file")?.to_owned(),
                files::digest(path)?,
            ])
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({
        "duiVersion": version["version"],
        "rendererSha256": files::hex(serde_json::to_vec(&digests)?),
    }))
}

pub(crate) fn run(args: &[String]) -> Result {
    let args = Args::parse(
        args,
        &["projects", "reference", "out", "only"],
        &["capture"],
    )?;
    ensure!(
        args.flag("capture") && args.rest.is_empty(),
        "{}",
        crate::USAGE
    );
    let (projects, reference, out) = (
        args.required("projects")?,
        args.required("reference")?,
        std::path::absolute(args.required("out")?)?,
    );
    let specs = catalog::select(catalog::comparisons()?, args.only())?;
    let tools = tools()?;
    for spec in &specs {
        reconstruct(
            spec,
            Path::new(projects),
            Path::new(reference),
            &out,
            &tools,
        )?;
    }
    Ok(())
}
