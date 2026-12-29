//! Replay the planned cases of every application and report what each one showed.
//! Read-only: every input is digested before and after.
use crate::{
    Result,
    assess::{Context, assess, mount},
    cache::{self, Snapshot},
    files::{self, absolute, hash, hash_file, input_evidence, join, parent, read, selected_inputs},
    json::{self, Json, obj, sorted},
    plan::{self, Case, instances, mounted_root},
    replay::{Environment, Request},
    summary::summarize,
};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

pub type Execute<'a> = &'a (dyn Fn(&Request) -> Result<Json> + Sync);

#[derive(Clone, Copy, Default)]
pub struct Options<'a> {
    /// Apply this only to execution. Discovery, same-origin link checks and model
    /// inventories still need the complete set of paths.
    pub selected: Option<&'a (dyn Fn(&Json) -> bool + Sync)>,
    pub app: Option<&'a str>,
    pub route: Option<&'a str>,
    pub jobs: Option<usize>,
    pub reuse: Option<&'a Path>,
    pub plan_only: bool,
    /// The CLI under test. Defaults to `DUI_BIN`, then this checkout's debug build.
    pub binary: Option<&'a Path>,
}

fn binary(options: &Options) -> Result<PathBuf> {
    if let Some(path) = options.binary {
        return absolute(path);
    }
    match env::var_os("DUI_BIN") {
        Some(path) => absolute(path),
        None => Ok(join(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../target/debug/dui",
        )),
    }
}

/// Reuse is opt-in, and only for a trusted, local report. The checksum detects accidental
/// edits. It is not a signature or authorization to load outside data. The CLI resolves
/// its sandbox worker's Node through `PATH`, so bind that too.
fn tool_identity(binary: &Path) -> Option<String> {
    let path = env::var_os("PATH")?;
    let node = env::split_paths(&path)
        .map(|dir| dir.join("node"))
        .find(|path| path.is_file())?;
    tools(&[binary, &node, &env::current_exe().ok()?])
}

pub fn tools(files: &[&Path]) -> Option<String> {
    let mut identity: Vec<Json> = vec![
        env::consts::OS.into(),
        env::consts::ARCH.into(),
        env::var("RUST_MIN_STACK").ok().into(),
    ];
    for file in files {
        identity.push(hash_file(file).ok()?.into());
    }
    Some(hash(Json::Arr(identity).text()))
}

/// Everything beside the model that a replay reads.
fn sidecars(archive: &Path) -> Result<String> {
    let mut paths = Vec::new();
    for (name, _) in files::list(archive)? {
        if name.starts_with("asset-") || name == "snapshot.json" {
            paths.push(archive.join(name));
        }
    }
    let snapshot = archive.join("snapshot.json");
    if snapshot.exists() {
        let metadata = read(&snapshot)?;
        if let Some(root) = metadata["projectRoot"]
            .str()
            .filter(|root| !root.is_empty())
        {
            let app = join(Path::new(root), metadata["app"].str().unwrap_or_default());
            let manifest = app.join("dui.json");
            if manifest.exists() {
                paths.push(manifest);
            }
        }
    }
    let mut identity = Vec::new();
    for path in paths {
        let name = path.to_string_lossy().into_owned();
        identity.push(Json::Arr(vec![name.into(), hash_file(&path)?.into()]));
    }
    Ok(hash(Json::Arr(identity).text()))
}

/// The checksum of a row, which it stores next to its evidence key.
pub fn checksum(key: &str, row: &Json) -> String {
    hash(Json::Arr(vec![key.into(), row.clone()]).text())
}

/// A saved row without its evidence fields.
pub fn payload(row: &Json) -> Json {
    let mut payload = obj! {};
    for (key, value) in row.entries() {
        if !["evidenceKey", "checksum", "reused"].contains(&key.as_str()) {
            payload.set(key.as_str(), value);
        }
    }
    payload
}

pub fn saved_report(file: &Path) -> Result<Json> {
    let saved = read(file)?;
    if saved["version"].num() != Some(1.0) || saved["rows"].arr().is_none() {
        return Err("Expected viewer coverage v1".into());
    }
    Ok(saved)
}

fn previous_rows(file: Option<&Path>) -> Result<Vec<(String, Json)>> {
    let Some(file) = file else {
        return Ok(Vec::new());
    };
    let mut previous = Vec::new();
    for row in saved_report(file)?["rows"].items() {
        if let Some(key) = row["evidenceKey"].str()
            && row["execution"].is("executed")
        {
            let payload = payload(row);
            if row["checksum"].is(&checksum(key, &payload)) {
                previous.push((key.to_owned(), payload));
            }
        }
    }
    Ok(previous)
}

fn viewports(spec: &Json) -> Result<Vec<(u64, u64)>> {
    const INVALID: &str = "Expected unique positive viewport pairs";
    if spec["viewports"].is_none() {
        return Ok(vec![(390, 844), (1440, 920)]);
    }
    let mut sizes = Vec::new();
    for size in spec["viewports"].items() {
        let pair = match size.items() {
            [width, height] => width.count().zip(height.count()),
            _ => None,
        };
        match pair {
            Some(pair) if pair.0 > 0 && pair.1 > 0 && !sizes.contains(&pair) => sizes.push(pair),
            Some(_) | None => return Err(INVALID.into()),
        }
    }
    if sizes.is_empty() {
        return Err(INVALID.into());
    }
    Ok(sizes)
}

fn hashed(value: &Json) -> Json {
    value.str().map_or(Json::Null, |text| hash(text).into())
}

struct Inputs {
    archive: PathBuf,
    model: PathBuf,
    source: Json,
    root: PathBuf,
    inputs: Option<PathBuf>,
    chosen: Option<PathBuf>,
    cache_root: Option<PathBuf>,
    cache: Option<Snapshot>,
    build: Option<String>,
    model_hash: String,
    evidence: (Json, Json),
    sidecars: Option<String>,
}

impl Inputs {
    fn read(app: &Json, dir: &Path, map: &Path, report: &Json, tool: bool) -> Result<Self> {
        let cache_root = app["stylesheetCache"].str().map(|path| join(dir, path));
        let cache = cache_root.as_deref().map(cache::snapshot).transpose()?;
        let chosen = app["inputs"]
            .str()
            .map(|path| join(dir, path).canonicalize());
        let chosen = chosen.transpose()?;
        let output = report["output"].str().ok_or("Expected a map output")?;
        let archive = join(parent(map), output);
        let model = archive.join("source-model.json");
        let bytes = fs::read(&model).map_err(|error| files::named(&model, error))?;
        let inputs = selected_inputs(&model, chosen.as_deref());
        let root = match app["root"].str() {
            Some(root) => join(dir, root),
            None => archive.join("browserless-next"),
        };
        // A missing build is still a discovery result.
        let build = files::digest(&root).ok();
        if !app["build"].is_undef() && app["build"].str() != build.as_deref() {
            let id = app["id"].str().unwrap_or_default();
            return Err(format!("Build digest mismatch: {id}").into());
        }
        let sidecars = (tool && build.is_some())
            .then(|| sidecars(&archive))
            .transpose()?;
        Ok(Self {
            model_hash: hash(&bytes),
            source: json::parse(&bytes)?,
            evidence: input_evidence(inputs.as_deref())?,
            archive,
            model,
            root,
            inputs,
            chosen,
            cache_root,
            cache,
            build,
            sidecars,
        })
    }

    fn cache_hash(&self) -> Json {
        let hash = self.cache.as_ref().map(|cache| cache.hash.as_str());
        hash.map_or(Json::Null, Json::from)
    }

    fn unchanged(&self) -> Result<bool> {
        let Some(build) = &self.build else {
            return Ok(true);
        };
        let inputs = selected_inputs(&self.model, self.chosen.as_deref());
        Ok(files::digest(&self.root)? == *build
            && hash_file(&self.model)? == self.model_hash
            && match (&self.cache_root, &self.cache) {
                (Some(root), Some(cache)) => cache::snapshot(root)?.hash == cache.hash,
                _ => true,
            }
            && input_evidence(inputs.as_deref())? == self.evidence
            && match &self.sidecars {
                Some(before) => sidecars(&self.archive)? == *before,
                None => true,
            })
    }
}

fn project(app: &Json, report: &Json, inputs: &Inputs) -> Json {
    let source = &inputs.source;
    let components: Vec<Json> = source["components"]
        .items()
        .iter()
        .map(|component| {
            let slots: Vec<Json> = component["slots"]
                .items()
                .iter()
                .map(|slot| obj! { "id" => &slot["id"], "kind" => &slot["kind"] })
                .collect();
            obj! {
                "id" => &component["id"],
                "instances" => instances(&component["root"]),
                "slots" => slots,
            }
        })
        .collect();
    let inventory: Vec<Json> = source["screens"]
        .items()
        .iter()
        .map(|screen| {
            let component = source["components"]
                .items()
                .iter()
                .rfind(|component| component["id"] == screen["component"]);
            obj! {
                "screen" => &screen["id"],
                "route" => screen["route"].or(&screen["routeTemplate"]),
                "component" => &screen["component"],
                "source" => &screen["location"]["file"],
                "line" => &screen["location"]["line"],
                "instances" => instances(component.map_or(&Json::Undef, |found| &found["root"])),
            }
        })
        .collect();
    let version = if inputs.cache.is_some() { 2.0 } else { 1.0 };
    obj! {
        "app" => &app["id"],
        "revision" => &report["snapshot"]["commit"],
        "build" => inputs.build.as_deref().map_or(Json::Null, Json::from),
        "modelHash" => inputs.model_hash.as_str(),
        "inputEvidenceVersion" => version,
        "stylesheetCacheHash" => inputs.cache_hash(),
        "inputsHash" => &inputs.evidence.0,
        "inputAssetsHash" => &inputs.evidence.1,
        "originHash" => hashed(&app["origin"]),
        "assetPrefixHash" => hashed(&app["assetPrefix"]),
        "sitePrefixHash" => hashed(&app["sitePrefix"]),
        "inventory" => inventory,
        "components" => components,
    }
}

/// Everything besides the case itself that can change what a replay shows.
fn identity(
    app: &Json,
    report: &Json,
    inputs: &Inputs,
    paths: &BTreeSet<String>,
    tool: &str,
) -> String {
    let path = |path: &Path| path.to_string_lossy().into_owned();
    let expected = app["expect"]
        .entries()
        .iter()
        .map(|(route, _)| route.clone());
    hash(
        Json::Arr(vec![
            tool.into(),
            app["id"].clone(),
            report["snapshot"]["commit"].clone(),
            path(&inputs.model).into(),
            inputs.model_hash.as_str().into(),
            inputs.sidecars.as_deref().into(),
            path(&inputs.root).into(),
            app["root"].truthy().into(),
            inputs.inputs.as_deref().map(path).into(),
            inputs.evidence.0.clone(),
            inputs.evidence.1.clone(),
            inputs.cache_hash(),
            app["origin"].clone(),
            app["sitePrefix"].clone(),
            app["assetPrefix"].clone(),
            inputs.build.as_deref().into(),
            paths.iter().cloned().collect::<Vec<_>>().into(),
            sorted(expected).into(),
        ])
        .text(),
    )
}

struct Run<'a> {
    app: &'a Json,
    inputs: &'a Inputs,
    binary: &'a Path,
    identity: Option<String>,
    previous: &'a [(String, Json)],
    options: Options<'a>,
    execute: Execute<'a>,
    paths: &'a BTreeSet<String>,
    components: BTreeSet<&'a str>,
}

impl Run<'_> {
    fn active(&self, case: &Case) -> bool {
        self.options.app.is_none_or(|id| self.app["id"].is(id))
            && self
                .options
                .route
                .is_none_or(|route| case.job.route == route)
            && self.options.selected.is_none_or(|selected| {
                let mut row = obj! { "app" => &self.app["id"] };
                row.extend(case.job.json());
                row.set("state", case.job.state());
                selected(&row)
            })
    }

    fn case(&self, case: &Case, active: bool) -> Result<Json> {
        let (app, inputs) = (self.app, self.inputs);
        let mut case = case.clone();
        if case.blocked.is_none() && !self.components.contains(case.job.component.as_str()) {
            case.blocked = Some("missing-component");
        }
        if case.blocked.is_none() && inputs.build.is_none() {
            case.blocked = Some("missing-build");
        }
        let run = !self.options.plan_only && active && case.blocked.is_none();
        let key =
            self.identity.as_ref().filter(|_| run).map(|identity| {
                hash(Json::Arr(vec![identity.as_str().into(), case.json()]).text())
            });
        let saved = key
            .as_ref()
            .and_then(|key| self.previous.iter().rfind(|(known, _)| known == key));
        let raw = if run && saved.is_none() {
            Some((self.execute)(&Request {
                binary: self.binary,
                model: &inputs.model,
                job: &case.job,
                root: app["root"].truthy().then_some(inputs.root.as_path()),
                environment: Environment {
                    stylesheet_cache: inputs.cache.as_ref(),
                    origin: app["origin"].str(),
                    inputs: inputs.inputs.as_deref(),
                    asset_prefix: app["assetPrefix"].str(),
                    site_prefix: app["sitePrefix"].str(),
                },
            })?)
        } else {
            None
        };
        if let Some(raw) = raw.as_ref().filter(|raw| raw["status"].is("executed")) {
            let input = &raw["details"]["input"];
            let site = &app["sitePrefix"];
            if let Some(origin) = app["origin"].str() {
                let prefix = site.str().map(mount).unwrap_or_default();
                if !input["baseUrl"].is(&format!("{origin}{prefix}{}", case.job.route)) {
                    case.blocked = Some("origin-mismatch");
                }
            }
            if input["assetPrefix"] != *site.or(&app["assetPrefix"]) || input["sitePrefix"] != *site
            {
                case.blocked = Some("asset-prefix-mismatch");
            }
        }
        let row = match saved {
            Some((_, row)) => row.clone(),
            None => {
                let mut row = obj! {
                    "app" => &app["id"],
                    "build" => inputs.build.as_deref().map_or(Json::Null, Json::from),
                };
                row.extend(assess(
                    &case,
                    raw.as_ref(),
                    &Context {
                        paths: self.paths,
                        root: &inputs.root.to_string_lossy(),
                        app: Some(app),
                    },
                ));
                row
            }
        };
        let Some(key) = key.filter(|_| row["execution"].is("executed")) else {
            return Ok(row);
        };
        let checksum = checksum(&key, &row);
        let mut row = row;
        row.extend(obj! {
            "evidenceKey" => key,
            "checksum" => checksum,
            "reused" => saved.is_some(),
        });
        Ok(row)
    }

    /// Bounded workers. Rows keep the plan's order.
    fn all(&self, cases: &[Case], jobs: usize, selected: &AtomicUsize) -> Result<Vec<Json>> {
        let next = AtomicUsize::new(0);
        let rows = Mutex::new(vec![None; cases.len()]);
        let failure = Mutex::new(None);
        let fail = |error: crate::Error| {
            next.store(cases.len(), Ordering::Relaxed);
            let mut failure = failure.lock().unwrap_or_else(PoisonError::into_inner);
            failure.get_or_insert(error);
        };
        let work = || {
            while let Some((index, case)) = {
                let index = next.fetch_add(1, Ordering::Relaxed);
                cases.get(index).map(|case| (index, case))
            } {
                let active = self.active(case);
                selected.fetch_add(usize::from(active), Ordering::Relaxed);
                match self.case(case, active) {
                    Ok(row) => {
                        rows.lock().unwrap_or_else(PoisonError::into_inner)[index] = Some(row);
                    }
                    Err(error) => fail(error),
                }
            }
        };
        thread::scope(|scope| {
            for _ in 0..jobs {
                let worker = thread::Builder::new().stack_size(crate::STACK);
                if let Err(error) = worker.spawn_scoped(scope, work) {
                    fail(error.into());
                }
            }
        });
        if let Some(error) = failure.into_inner().unwrap_or_else(PoisonError::into_inner) {
            return Err(error);
        }
        let rows = rows.into_inner().unwrap_or_else(PoisonError::into_inner);
        Ok(rows.into_iter().flatten().collect())
    }
}

pub fn collect(file: &Path, options: Options, execute: Execute) -> Result<Json> {
    let spec = read(file)?;
    let dir = parent(file);
    let binary = binary(&options)?;
    let binary_hash = binary.exists().then(|| hash_file(&binary)).transpose()?;
    let jobs = options.jobs.unwrap_or(1);
    if !(1..=3).contains(&jobs) {
        return Err("Expected --jobs=1, 2 or 3".into());
    }
    let previous = previous_rows(options.reuse)?;
    let tool = tool_identity(&binary);
    let sizes = viewports(&spec)?;
    let apps = spec["apps"].items();
    let repeated =
        |(index, app): (usize, &Json)| apps[..index].iter().any(|other| other["id"] == app["id"]);
    if apps.is_empty() || apps.iter().enumerate().any(repeated) {
        return Err("Expected unique application IDs".into());
    }
    let (mut rows, mut projects) = (Vec::new(), Vec::new());
    let selected = AtomicUsize::new(0);
    for app in apps {
        plan::validate(app, &sizes)?;
        let id = app["id"].str().unwrap_or_default();
        let map = join(dir, app["map"].str().unwrap_or_default());
        let report = read(&map)?;
        let inputs = Inputs::read(app, dir, &map, &report, tool.is_some())?;
        let mapped = || -> Result<Option<PathBuf>> {
            app["sitePrefix"]
                .str()
                .map(|_| mounted_root(&inputs.archive, &inputs.root, id))
                .transpose()
        };
        let mounted = mapped()?;
        let source = &inputs.source;
        if source["screens"].arr().is_none() || source["components"].arr().is_none() {
            return Err(format!("Expected screens and components in the model: {id}").into());
        }
        let cases = plan::plan(
            app,
            source["screens"].items(),
            report["cells"].items(),
            &sizes,
        )?;
        let paths: BTreeSet<String> = cases
            .iter()
            .filter(|case| case.blocked.is_none())
            .map(|case| case.job.route.clone())
            .collect();
        projects.push(project(app, &report, &inputs));
        let identity = tool
            .as_deref()
            .filter(|_| inputs.build.is_some())
            .map(|tool| identity(app, &report, &inputs, &paths, tool));
        let run = Run {
            app,
            inputs: &inputs,
            binary: &binary,
            identity,
            previous: &previous,
            options,
            execute,
            paths: &paths,
            components: source["components"]
                .items()
                .iter()
                .filter_map(|component| component["id"].str())
                .collect(),
        };
        rows.extend(run.all(&cases, jobs, &selected)?);
        if mapped()? != mounted {
            return Err(format!("Site prefix root changed during replay: {id}").into());
        }
        if !inputs.unchanged()? {
            return Err(format!("Replay inputs changed during execution: {id}").into());
        }
    }
    if tool.is_some() && tool_identity(&binary) != tool {
        return Err("Replay tools changed during execution".into());
    }
    if selected.into_inner() == 0 {
        return Err("No matching viewer cases".into());
    }
    if binary_hash.is_some() && binary_hash != Some(hash_file(&binary)?) {
        return Err("Viewer binary changed during execution".into());
    }
    let summary = summarize(&rows, &projects);
    Ok(obj! {
        "version" => 1.0,
        "binaryHash" => binary_hash.map_or(Json::Null, Json::from),
        "projects" => projects,
        "rows" => rows,
        "summary" => summary,
    })
}
