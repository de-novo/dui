//! Explicit two-stage export. Only `draw-models` consumes the expanded document to print it to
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
    collections::BTreeSet,
    env, fs,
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

/// What `draw-models` reports of a picture.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Drawing {
    boxes: Vec<DrawnBox>,
    /// The elements that `visibility` hides.
    hidden: BTreeSet<String>,
    placeholders: Vec<String>,
    unresolved_elements: usize,
    /// What the model says and the renderer cannot draw.
    unrenderable: Vec<Value>,
}

#[derive(Deserialize)]
struct DrawnBox {
    id: String,
    kind: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl DrawnBox {
    fn has_size(&self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }

    fn is_on_screen(&self, [width, height]: [u32; 2]) -> bool {
        self.has_size()
            && self.x < f64::from(width)
            && self.y < f64::from(height)
            && self.x + self.width > 0.0
            && self.y + self.height > 0.0
    }
}

/// `draw-models` draws the first component. Gives whether `component` had to be moved there, and
/// nothing if the model does not have it.
fn put_first(model: &mut Value, component: &str) -> Option<bool> {
    let components = model["components"].as_array_mut()?;
    let place = components.iter().position(|part| part["id"] == component)?;
    components.swap(0, place);
    Some(place > 0)
}

/// The ids of what this program puts into a picture. It is not part of the application.
const NOTE: &str = "dui-showcase-note";

/// Puts a dashed frame and a label over a screen that execution could not verify, so that its
/// picture does not read as what the application shows. Both are out of the flow of the page.
fn mark_unverified(root: &mut Value, reason: &str) -> Result {
    let location = root["location"].clone();
    let styles = |values: Value| -> Vec<Value> {
        let declare = |(property, value): (&String, &Value)| {
            let value = match value {
                Value::Number(length) => json!({"kind": "length", "value": length, "unit": "px"}),
                Value::String(word) if word.starts_with('#') => {
                    json!({"kind": "color", "value": word})
                }
                word => json!({"kind": "keyword", "value": word}),
            };
            let from = json!({"syntax": "inline", "text": property, "location": location});
            json!({"property": property, "value": value, "from": from})
        };
        values
            .as_object()
            .into_iter()
            .flatten()
            .map(declare)
            .collect()
    };
    let frame = json!({
        "position": "fixed", "top": 0, "right": 0, "bottom": 0, "left": 0,
        "boxSizing": "border-box", "visibility": "visible",
        "borderWidth": 2, "borderStyle": "dashed", "borderColor": "#737373",
    });
    let label = json!({
        "position": "absolute", "top": 0, "left": 0, "boxSizing": "border-box",
        "paddingTop": 1, "paddingEnd": 6, "paddingBottom": 1, "paddingStart": 6,
        "borderTopWidth": 0, "borderRightWidth": 1, "borderBottomWidth": 1, "borderLeftWidth": 0,
        "borderStyle": "dashed", "borderColor": "#737373",
        "color": "#262626", "background": "#f5f5f5",
        "fontFamily": "ui-monospace, monospace", "fontSize": 11, "lineHeight": 16.5,
        "fontStyle": "normal", "letterSpacing": 0, "textTransform": "none",
        "whiteSpace": "nowrap",
    });
    let mut frame = styles(frame);
    frame.push(json!({
        "property": "zIndex",
        "value": {"kind": "number", "value": i32::MAX},
        "from": {"syntax": "inline", "text": "zIndex", "location": location},
    }));
    let element = |id: String, style: Vec<Value>, child: Value| {
        json!({"kind": "element", "id": id, "tag": "div", "location": location,
            "style": style, "children": [child]})
    };
    let text = json!({
        "kind": "text",
        "id": format!("{NOTE}-text"),
        "location": location,
        "parts": [{"kind": "literal", "value": format!("unverified ({reason})")}],
    });
    let label = element(format!("{NOTE}-label"), styles(label), text);
    root["children"]
        .as_array_mut()
        .ok_or("The expanded model has no content")?
        .push(element(format!("{NOTE}-frame"), frame, label));
    Ok(())
}

/// What the elements of a model say about the picture, by id.
#[derive(Default)]
struct Contents<'a> {
    /// The canvases with a recorded frame, in document order.
    charts: Vec<&'a str>,
    /// Images without bytes and canvases without a frame. Their place stays empty.
    undrawn: BTreeSet<&'a str>,
    /// Definitions in a drawing, which never show in their own place (SVG 2 §5.4).
    definitions: BTreeSet<&'a str>,
}

/// The elements of a drawing that only define something for others.
const DEFINITIONS: [&str; 9] = [
    "clipPath",
    "defs",
    "filter",
    "linearGradient",
    "marker",
    "mask",
    "pattern",
    "radialGradient",
    "symbol",
];

impl<'a> Contents<'a> {
    fn of(node: &'a Value) -> Self {
        let mut found = Self::default();
        found.add(node, false);
        found
    }

    fn add(&mut self, node: &'a Value, defines: bool) {
        match node {
            Value::Object(fields) => {
                let tag = node["tag"].as_str().unwrap_or_default();
                let defines = defines || DEFINITIONS.contains(&tag);
                if let Some(id) = node["id"].as_str() {
                    let status = &node["props"]["data-dui-canvas-status"]["value"];
                    let image = tag == "img" || node["role"] == "image";
                    let bytes = node["props"]["assetSrc"]["value"].as_str();
                    if tag == "canvas" && status == "recorded" {
                        self.charts.push(id);
                    }
                    if tag == "canvas" && status == "unrenderable"
                        || image && bytes.is_none_or(str::is_empty)
                    {
                        self.undrawn.insert(id);
                    }
                    if defines {
                        self.definitions.insert(id);
                    }
                }
                fields.values().for_each(|part| self.add(part, defines));
            }
            Value::Array(list) => list.iter().for_each(|part| self.add(part, defines)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
}

/// Requires exactly `count` recorded charts, each with a size, and the first one fully on screen.
fn check_charts(charts: &[&str], boxes: &[DrawnBox], count: u32, height: u32) -> Result {
    let places: Vec<_> = charts
        .iter()
        .filter_map(|id| boxes.iter().find(|b| b.id == *id && b.has_size()))
        .collect();
    ensure!(
        charts.len() == count as usize && places.len() == charts.len(),
        "Expected recorded Canvas 2D frames are missing"
    );
    ensure!(
        places
            .first()
            .is_some_and(|b| b.y >= 0.0 && b.y + b.height <= f64::from(height)),
        "The first chart is not fully on screen"
    );
    Ok(())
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
    unrenderable: usize,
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

/// The renderer that prints an expanded model to PNG: `DUI_DRAW_MODELS`, or the release build.
fn renderer() -> Result<PathBuf> {
    let binary = env::var_os("DUI_DRAW_MODELS")
        .filter(|s| !s.is_empty())
        .map_or_else(
            || repository().join("adapters/render-gpui/target/release/draw-models"),
            PathBuf::from,
        );
    Ok(std::path::absolute(binary)?)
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
        let mut model: Value = files::json(&expanded)?;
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
        let mut drawn_model = expanded;
        let Some(mut changed) = put_first(&mut model, component) else {
            eprintln!("The expanded model has no component {component}");
            return Ok(details.refused("empty-reconstruction"));
        };
        let unverified = (execution["verification"]["status"] == "unverified")
            .then(|| execution["verification"]["reason"].as_str())
            .flatten();
        if let Some(reason) = unverified {
            mark_unverified(&mut model["components"][0]["root"], reason)?;
            changed = true;
        }
        if changed {
            drawn_model = work.path().join("drawn.json");
            fs::write(&drawn_model, serde_json::to_vec(&model)?)?;
        }
        let list = work.path().join("list.txt");
        fs::write(
            &list,
            format!(
                "{}\t{}\t{width}\t{height}\n",
                drawn_model.display(),
                target.display()
            ),
        )?;
        let mut render = Command::new(renderer()?);
        tool(render.arg(&list).env("DUI_DRAW_BOXES", "1"), self.home)?;
        let mut report: Value = files::json(&work.path().join("dui.png.json"))?;
        if let Some(error) = report["error"].as_str() {
            return Err(format!("{}: {error}", spec.key).into());
        }
        let png = files::read(&target)?;
        ensure!(
            files::png_size(&png) == Some(size),
            "Unexpected output size"
        );
        if let Some(boxes) = report["boxes"].as_array_mut() {
            boxes.retain(|b| !b["id"].as_str().is_some_and(|id| id.starts_with(NOTE)));
        }
        let boxes = files::pretty(&report["boxes"])?;
        let mut drawing: Drawing = serde_json::from_value(report)?;
        drawing.boxes.retain(|b| b.kind == "element");
        let contents = Contents::of(&model["components"][0]);
        if let Some(count) = spec.chart_count {
            check_charts(&contents.charts, &drawing.boxes, count, size[1])?;
        }
        let is_seen = |b: &&DrawnBox| {
            b.is_on_screen(size)
                && !drawing.hidden.contains(&b.id)
                && !contents.undrawn.contains(&*b.id)
                && !contents.definitions.contains(&*b.id)
        };
        let drawn = Outcome {
            nodes: drawing.boxes.len(),
            visible: drawing.boxes.iter().filter(is_seen).count(),
            unresolved: drawing.unresolved_elements,
            unrenderable: drawing.unrenderable.len(),
            placeholders: drawing.placeholders.len() + contents.undrawn.len(),
            ..details
        };
        if drawn.visible < 2 {
            return Ok(drawn.refused("empty-reconstruction"));
        }
        fs::write(dir.join("boxes.json"), boxes)?;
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
    let renderer = renderer()?;
    let renderer = files::digest(&renderer)
        .map_err(|error| format!("Build draw-models first: {}: {error}", renderer.display()))?;
    Ok(json!({
        "duiVersion": version["version"],
        "rendererSha256": renderer,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn element(id: &str, place: [f64; 4]) -> DrawnBox {
        let [x, y, width, height] = place;
        DrawnBox {
            id: id.to_owned(),
            kind: "element".to_owned(),
            x,
            y,
            width,
            height,
        }
    }

    fn model(statuses: [&str; 2]) -> Value {
        let canvas = |id: &str, status: &str| {
            json!({
                "id": id,
                "tag": "canvas",
                "props": { "data-dui-canvas-status": { "kind": "literal", "value": status } },
            })
        };
        let [first, second] = statuses;
        json!({ "components": [{ "root": {
            "id": "page",
            "children": [canvas("a", first), { "id": "part", "children": [canvas("b", second)] }],
        }}]})
    }

    #[test]
    fn a_chart_that_is_missing_empty_or_cut_off_stops_the_reconstruction() {
        let recorded = model(["recorded", "recorded"]);
        let first = [0.0, 100.0, 300.0, 150.0];
        // The second chart may be below the screen.
        let second = [0.0, 2000.0, 300.0, 150.0];
        let check = |model: &Value, first, second, count| {
            check_charts(
                &Contents::of(&model["components"][0]).charts,
                &[element("a", first), element("b", second)],
                count,
                844,
            )
            .map_err(|error| error.to_string())
        };
        assert_eq!(check(&recorded, first, second, 2), Ok(()));
        let missing = Err("Expected recorded Canvas 2D frames are missing".to_owned());
        for count in [1, 3] {
            assert_eq!(check(&recorded, first, second, count), missing);
        }
        assert_eq!(check(&recorded, first, [0.0, 10.0, 0.0, 150.0], 2), missing);
        let failed = model(["recorded", "unrenderable"]);
        assert_eq!(check(&failed, first, second, 2), missing);
        for y in [-1.0, 700.0] {
            assert_eq!(
                check(&recorded, [0.0, y, 300.0, 150.0], second, 2),
                Err("The first chart is not fully on screen".to_owned())
            );
        }
    }

    #[test]
    fn the_component_of_the_route_is_drawn() {
        let mut model = json!({ "components": [{ "id": "other" }, { "id": "page" }] });
        assert_eq!(put_first(&mut model, "page"), Some(true));
        assert_eq!(model["components"][0]["id"], "page");
        assert_eq!(put_first(&mut model, "page"), Some(false));
        assert_eq!(put_first(&mut model, "none"), None);
    }

    #[test]
    fn an_unverified_screen_says_so_in_its_picture() {
        let mut root = json!({ "location": { "file": "a.html" }, "children": [{ "id": "app" }] });
        mark_unverified(&mut root, "layout-read-unknown").expect("a note");
        assert_eq!(root["children"][0], json!({ "id": "app" }));
        let frame = &root["children"][1];
        assert_eq!(frame["style"][0]["property"], "borderColor");
        assert_eq!(
            frame["children"][0]["children"][0]["parts"][0]["value"],
            "unverified (layout-read-unknown)"
        );
        assert!(mark_unverified(&mut json!({}), "any").is_err());

        // The model refuses a property it does not know, and then nothing is drawn.
        let known = include_str!("../../../../crates/dui-core/src/source_model/property.rs");
        let label = &frame["children"][0];
        for style in [frame, label].iter().flat_map(|node| {
            let styles = node["style"].as_array();
            styles.expect("styles")
        }) {
            let name = style["property"].as_str().expect("a name");
            let variant = format!("\n    {}{},", name[..1].to_uppercase(), &name[1..]);
            assert!(known.contains(&variant), "{name}");
        }
    }

    #[test]
    fn images_without_bytes_and_definitions_are_not_seen() {
        let image = |id: &str, props: Value| json!({ "id": id, "tag": "img", "props": props });
        let asset = |name: &str| json!({ "assetSrc": { "kind": "literal", "value": name } });
        let failed = model(["recorded", "unrenderable"]);
        let page = json!([
            failed,
            image("lazy", json!({ "src": { "kind": "literal", "value": "https://a.example" } })),
            image("empty", asset("")),
            image("loaded", asset("asset-1.png")),
            { "id": "svg", "tag": "svg", "children": [
                { "id": "defs", "tag": "defs", "children": [{ "id": "rect", "tag": "rect" }] },
                { "id": "path", "tag": "path" },
            ]},
        ]);
        let contents = Contents::of(&page);
        assert_eq!(contents.charts, ["a"]);
        assert_eq!(contents.undrawn, BTreeSet::from(["b", "empty", "lazy"]));
        assert_eq!(contents.definitions, BTreeSet::from(["defs", "rect"]));
    }

    #[test]
    fn a_box_counts_as_seen_only_with_a_size_on_the_screen() {
        for (place, seen) in [
            ([0.0, 0.0, 10.0, 10.0], true),
            ([-5.0, 840.0, 10.0, 10.0], true),
            ([390.0, 0.0, 10.0, 10.0], false),
            ([0.0, 844.0, 10.0, 10.0], false),
            ([-10.0, 0.0, 10.0, 10.0], false),
            ([0.0, 0.0, 10.0, 0.0], false),
        ] {
            assert_eq!(
                element("a", place).is_on_screen([390, 844]),
                seen,
                "{place:?}"
            );
        }
    }
}
