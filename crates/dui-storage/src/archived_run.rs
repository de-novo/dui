//! Owns reading one archived run directory into model records.

use super::query::db_err;
use dui_core::{
    model::{
        ApiResponseEvidence, BlobId, Cell, CellId, CellStatus, Commit, Edge, EdgeEndpoint,
        Evidence, EvidenceId, ImageBlob, Project, ProjectId, Run, RunAggregate, RunEnvironment,
        RunId, RunKind, Screen, ScreenId, ScreenOrigin, State, StateId, Width, Worktree,
    },
    storage::StoreResult,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

/// A run directory of which only `snapshot.json` has been read.
pub(crate) struct ArchivedRunDir<'a> {
    dir: &'a Path,
    snapshot: Value,
    run_id: RunId,
}

/// Every record an archived run brings into the store.
pub(crate) struct ArchivedRun {
    pub(crate) project: Project,
    pub(crate) worktree: Worktree,
    pub(crate) commit: Commit,
    pub(crate) images: Vec<(ImageBlob, Vec<u8>)>,
    pub(crate) evidence: Vec<Evidence>,
    pub(crate) aggregate: RunAggregate,
}

impl<'a> ArchivedRunDir<'a> {
    pub(crate) fn open(dir: &'a Path) -> StoreResult<Self> {
        let snapshot = read_document(&dir.join("snapshot.json"))?;
        let run_id = snapshot["id"]
            .as_str()
            .or_else(|| dir.file_name().and_then(|n| n.to_str()))
            .unwrap_or("run");
        let run_id = RunId::parse(run_id).map_err(db_err)?;
        Ok(Self {
            dir,
            snapshot,
            run_id,
        })
    }

    pub(crate) fn run_id(&self) -> &RunId {
        &self.run_id
    }

    pub(crate) fn read(&self) -> StoreResult<ArchivedRun> {
        let report = read_document(&self.dir.join("report.json"))?;
        let graph = read_document(&self.dir.join("graph.json"))
            .unwrap_or_else(|_| json!({"nodes": [], "edges": []}));

        let project = self.project()?;
        let worktree = self.worktree(&project)?;
        let commit = Commit::new(
            project.id().clone(),
            self.snapshot["commit"].as_str().map(str::to_owned),
            self.snapshot["dirty"].as_bool().unwrap_or(false),
            None,
        );
        let run = self.run(&report, &worktree, &commit)?;

        let mut screens = ArchivedScreens::from_graph(&graph)?;
        let mut captures = Captures::default();
        for raw in items(&report["cells"]) {
            let screen = screens.for_cell(raw, &report)?;
            captures.add(self, &report, raw, &screen)?;
        }
        let edges = linked_screens(&self.run_id, &graph, &screens);
        let aggregate = RunAggregate::publish(
            run,
            screens.into_all(),
            captures.states.into_values().collect(),
            captures.cells,
            edges,
        )
        .map_err(db_err)?;
        Ok(ArchivedRun {
            project,
            worktree,
            commit,
            images: captures.images,
            evidence: captures.evidence,
            aggregate,
        })
    }

    fn project_root(&self) -> &str {
        self.snapshot["projectRoot"].as_str().unwrap_or("/project")
    }

    fn project(&self) -> StoreResult<Project> {
        let root = self.project_root();
        let id = match self.snapshot["projectId"].as_str() {
            Some(raw) => ProjectId::parse(raw).map_err(db_err)?,
            None => ProjectId::from_primary_root_bytes(root.as_bytes()),
        };
        let recorded = self
            .dir
            .parent()
            .and_then(Path::parent)
            .and_then(|project_dir| read_document(&project_dir.join("project.json")).ok());
        let name = recorded
            .as_ref()
            .and_then(|record| filled_text(&record["name"]))
            .or_else(|| filled_text(&self.snapshot["projectName"]))
            .or_else(|| {
                Path::new(root)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or("Unnamed project");
        Project::with_id(id, root, name).map_err(db_err)
    }

    fn worktree(&self, project: &Project) -> StoreResult<Worktree> {
        Worktree::new(
            project.id().clone(),
            self.snapshot["worktree"]
                .as_str()
                .unwrap_or(self.project_root()),
            self.snapshot["app"].as_str().unwrap_or_default(),
            filled_text(&self.snapshot["branch"]).map(|branch| branch.trim().to_owned()),
        )
        .map_err(db_err)
    }

    fn run(&self, report: &Value, worktree: &Worktree, commit: &Commit) -> StoreResult<Run> {
        Ok(Run::new(
            self.run_id.clone(),
            worktree.project_id().clone(),
            worktree.id().clone(),
            commit.id().clone(),
            run_kind(report)?,
            self.snapshot["timestampMs"].as_i64().unwrap_or(0),
            self.environment(report),
            texts(&report["sourceFiles"]),
        ))
    }

    fn environment(&self, report: &Value) -> RunEnvironment {
        let versions = report["versions"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, version)| Some((name.clone(), version.as_str()?.to_owned())))
            .collect();
        let language_source = report
            .get("languageSource")
            .cloned()
            .unwrap_or_else(|| json!("unknown"));
        RunEnvironment {
            os: report["os"].as_str().unwrap_or_default().to_owned(),
            compiler: report["compiler"].as_str().map(str::to_owned),
            renderer: report["browser"]["product"].as_str().map(str::to_owned),
            dui_version: self.snapshot["duiVersion"]
                .as_str()
                .unwrap_or(env!("CARGO_PKG_VERSION"))
                .to_owned(),
            versions,
            language: report["language"].as_str().map(str::to_owned),
            language_source: serde_json::from_value(language_source).ok(),
        }
    }
}

fn run_kind(report: &Value) -> StoreResult<RunKind> {
    let Some(live) = report.get("live").filter(|v| v.is_object()) else {
        return Ok(RunKind::Capture);
    };
    let source_cell = &live["sourceCell"];
    Ok(RunKind::LiveSave {
        source_run: RunId::parse(live["sourceRun"].as_str().unwrap_or("source")).map_err(db_err)?,
        source_state: StateId::parse(source_cell["state"].as_str().unwrap_or_default())
            .unwrap_or_else(|_| StateId::derive(&source_cell["state"])),
        source_width: width(&source_cell["width"])?,
        revision: live["revision"].as_u64().unwrap_or(0),
    })
}

/// The screens of a run: those the graph declares, and those only a cell names.
#[derive(Default)]
struct ArchivedScreens<'a> {
    native: BTreeMap<ScreenId, Screen>,
    by_path: BTreeMap<String, Screen>,
    /// Paths of the screens found in source, by graph node.
    source_paths: BTreeMap<&'a str, &'a str>,
}

impl<'a> ArchivedScreens<'a> {
    fn from_graph(graph: &'a Value) -> StoreResult<Self> {
        let mut screens = Self::default();
        let from_source = graph["screenDiscovery"]["kind"] == "tsx-source";
        for node in items(&graph["nodes"]).filter(|node| node["kind"] == "screen") {
            if let Some(source) = node.get("nativeSource") {
                screens.add_native(node, source)?;
            } else if from_source {
                screens.add_from_source(node)?;
            }
        }
        Ok(screens)
    }

    fn add_native(&mut self, node: &Value, source: &Value) -> StoreResult<()> {
        let declaration = serde_json::from_value(source.clone()).map_err(db_err)?;
        let path = required_text(&node["label"], "missing native route")?;
        let screen = Screen::new(path, ScreenOrigin::Native { declaration }).map_err(db_err)?;
        self.native.insert(screen.id().clone(), screen);
        Ok(())
    }

    fn add_from_source(&mut self, node: &'a Value) -> StoreResult<()> {
        let id = required_text(&node["id"], "missing source screen id")?;
        let path = required_text(&node["label"], "missing source screen label")?;
        let origin = if id.starts_with("route:") || id.starts_with("route-template:") {
            let file = required_text(&node["location"]["file"], "missing route location")?;
            ScreenOrigin::Router {
                file: file.to_owned(),
            }
        } else {
            ScreenOrigin::Entry
        };
        self.source_paths.insert(id, path);
        self.by_path
            .insert(path.to_owned(), Screen::new(path, origin).map_err(db_err)?);
        Ok(())
    }

    /// Finds the screen a cell shows. A path the graph does not declare becomes a new screen.
    fn for_cell(&mut self, cell: &Value, report: &Value) -> StoreResult<Screen> {
        let path = filled_text(&cell["path"]).unwrap_or("/");
        if !self.native.is_empty()
            && let Some(id) = cell["screenId"].as_str()
        {
            return self
                .native
                .get(&ScreenId::parse(id).map_err(db_err)?)
                .filter(|screen| screen.path() == path)
                .cloned()
                .ok_or_else(|| db_err("cell references an unknown native declaration"));
        }
        if let Some(existing) = self.by_path.get(path) {
            return Ok(existing.clone());
        }
        let origin = match report["screenDiscovery"]["sources"].get(path) {
            Some(Value::String(file)) => ScreenOrigin::Router { file: file.clone() },
            Some(source) if source["kind"] == "anchor" => ScreenOrigin::Anchor {
                from: source["from"].as_str().unwrap_or("/").to_owned(),
                selector: source["selector"].as_str().map(str::to_owned),
            },
            _ => ScreenOrigin::Entry,
        };
        let created = Screen::new(path, origin).map_err(db_err)?;
        self.by_path.insert(path.to_owned(), created.clone());
        Ok(created)
    }

    /// Resolves both ends of a graph edge, natively declared screens first.
    fn endpoints(&self, edge: &Value) -> Option<(ScreenId, ScreenId)> {
        let ends = (edge["source"].as_str(), edge["target"].as_str());
        let (Some(source), Some(target)) = ends else {
            return None;
        };
        let native = |id| {
            ScreenId::parse(id)
                .ok()
                .filter(|id| self.native.contains_key(id))
        };
        if let (Some(from), Some(to)) = (native(source), native(target)) {
            return Some((from, to));
        }
        Some((self.path_screen(source)?, self.path_screen(target)?))
    }

    fn path_screen(&self, node_id: &str) -> Option<ScreenId> {
        let path = self
            .source_paths
            .get(node_id)
            .copied()
            .or_else(|| node_id.strip_prefix("route:"))?;
        self.by_path
            .contains_key(path)
            .then(|| Screen::derive_id(path))
    }

    fn into_all(self) -> Vec<Screen> {
        self.by_path
            .into_values()
            .chain(self.native.into_values())
            .collect()
    }
}

/// What the cells of a report bring: states, cells, and the images and evidence behind them.
#[derive(Default)]
struct Captures {
    states: BTreeMap<StateId, State>,
    cells: Vec<Cell>,
    seen: BTreeSet<CellId>,
    evidence: Vec<Evidence>,
    images: Vec<(ImageBlob, Vec<u8>)>,
}

impl Captures {
    fn add(
        &mut self,
        archive: &ArchivedRunDir<'_>,
        report: &Value,
        raw: &Value,
        screen: &Screen,
    ) -> StoreResult<()> {
        let state = cell_state(raw, screen)?;
        let state_id = state.id().clone();
        self.states.entry(state_id.clone()).or_insert(state);
        let width = width(&raw["width"])?;
        let status = cell_status(raw)?;
        let image = if status.is_unrenderable() {
            None
        } else {
            self.add_image(archive.dir, raw)?
        };
        let evidence = self.add_evidence(report, raw);
        let cell = Cell::new(
            archive.run_id.clone(),
            screen.id().clone(),
            state_id,
            width,
            raw["locale"].as_str().map(str::to_owned),
            status,
            image,
            evidence,
            None,
        )
        .map_err(db_err)?;
        if self.seen.insert(cell.id().clone()) {
            self.cells.push(cell);
        }
        Ok(())
    }

    fn add_image(&mut self, dir: &Path, raw: &Value) -> StoreResult<Option<BlobId>> {
        let Some(name) = raw["image"].as_str() else {
            return Ok(None);
        };
        let Ok(bytes) = fs::read(dir.join(name)) else {
            return Ok(None);
        };
        let (width, height) = png_dimensions(&bytes);
        let blob = ImageBlob::from_bytes("image/png", &bytes, width, height).map_err(db_err)?;
        let id = blob.id().clone();
        self.images.push((blob, bytes));
        Ok(Some(id))
    }

    fn add_evidence(&mut self, report: &Value, raw: &Value) -> Option<EvidenceId> {
        let observation = &raw["observation"];
        observation.as_object()?;
        let responses = observation["responses"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(url, code)| Some((url.clone(), code.as_u64()? as u16)))
            .collect();
        let evidence = Evidence::new(
            observation["path"].as_str().map(str::to_owned),
            observation["width"].as_u64().map(|w| w as u32),
            observation["ready"].as_bool(),
            observation["settled"].as_bool(),
            entries(&observation["slots"]),
            BTreeMap::new(),
            texts(&observation["hits"]),
            texts(&observation["links"]),
            responses,
            items(&raw["checks"]).cloned().collect(),
            items(&report["live"]["edits"]).cloned().collect(),
        )
        .with_screen_evidence(observation.get("screenEvidence"))
        .with_api_responses(ApiResponseEvidence::parse_map(
            observation.get("apiResponses"),
        ));
        let id = evidence.id().clone();
        self.evidence.push(evidence);
        Some(id)
    }
}

fn cell_state(raw: &Value, screen: &Screen) -> StoreResult<State> {
    let screen_id = screen.id().clone();
    let scenario = filled_text(&raw["scenario"]).unwrap_or("default");
    let locale = raw["locale"].as_str().map(str::to_owned);
    let inputs = entries(&raw["input"]);
    let plan_index = raw["planIndex"].as_u64().unwrap_or(0) as u32;
    match raw["state"].as_str().and_then(|s| StateId::parse(s).ok()) {
        Some(id) => State::with_id(id, screen_id, scenario, locale, inputs, plan_index),
        None => State::new(screen_id, scenario, locale, inputs, plan_index),
    }
    .map_err(db_err)
}

fn cell_status(raw: &Value) -> StoreResult<CellStatus> {
    let status = raw["status"].as_str().unwrap_or("unverified");
    let reason = raw["reason"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| (status != "verified").then(|| "unknown".to_owned()));
    CellStatus::from_wire(status, reason).map_err(db_err)
}

fn linked_screens(run_id: &RunId, graph: &Value, screens: &ArchivedScreens<'_>) -> Vec<Edge> {
    let mut edges = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in items(&graph["edges"]).filter(|edge| edge["kind"] == "linksTo") {
        let Some((from, to)) = screens.endpoints(raw) else {
            continue;
        };
        // SQLite stores one extracted relation per pair. The archive keeps each trigger.
        if !seen.insert((from.clone(), to.clone())) {
            continue;
        }
        edges.push(Edge::discovered(
            run_id.clone(),
            EdgeEndpoint::Screen { screen_id: from },
            EdgeEndpoint::Screen { screen_id: to },
            raw["selector"].as_str().map(str::to_owned),
            items(&raw["observedWidths"])
                .filter_map(|px| Width::new(px.as_u64()? as u32).ok())
                .collect(),
        ));
    }
    edges
}

fn read_document(path: &Path) -> StoreResult<Value> {
    let bytes = fs::read(path).map_err(db_err)?;
    serde_json::from_slice(&bytes).map_err(db_err)
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn texts<C: FromIterator<String>>(value: &Value) -> C {
    items(value)
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn entries(value: &Value) -> BTreeMap<String, Value> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// A string with something other than white space in it.
fn filled_text(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.trim().is_empty())
}

fn required_text<'a>(value: &'a Value, missing: &str) -> StoreResult<&'a str> {
    value.as_str().ok_or_else(|| db_err(missing))
}

fn width(value: &Value) -> StoreResult<Width> {
    Width::new(value.as_u64().unwrap_or(1) as u32).map_err(db_err)
}

fn png_dimensions(bytes: &[u8]) -> (u32, u32) {
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        (w, h)
    } else {
        (0, 0)
    }
}
