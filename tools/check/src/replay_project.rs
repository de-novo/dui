//! Opt-in project verification. The product does not call this harness.
//! The frozen case file names the actions to compare, never a coverage denominator.
mod capture;
mod compare;
mod proof;
mod saves;
mod screen;
mod view;
use super::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const SPEC: &str = "fixtures/state-replay/projects.json";
const COMPONENT: &str = "index.html#document";
pub(super) const USAGE: &str =
    "replay-project (--reference PROJECT NEW_DIRECTORY | --check DIRECTORY)";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    version: u32,
    viewports: [[u32; 2]; 2],
    environment: Value,
    layout_tolerance_css_px: f64,
    catalog_web_font: Value,
    dashboard: Dashboard,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Dashboard {
    fixture: String,
    revision: String,
    lock_sha256: String,
    package_manager: String,
    offline_sheet: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Case {
    id: String,
    project: String,
    session: String,
    actions: Vec<String>,
    outcomes: Vec<String>,
    text: Vec<String>,
}

impl Case {
    fn key(&self, [width, height]: [u32; 2]) -> String {
        format!("web.replay.project.{}.{width}x{height}", self.id)
    }

    fn labels(&self) -> [&'static str; 3] {
        if self.tabs() {
            ["overview", "analytics", "reports"]
        } else {
            ["query", "submit", "retry"]
        }
    }

    fn tabs(&self) -> bool {
        self.project == "dashboard"
    }

    fn selected_visit(&self) -> usize {
        if self.tabs() { 1 } else { 4 }
    }

    fn transitions(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|s| matches!(s.as_str(), "changed" | "unchanged"))
            .count()
    }

    fn validate(&self) -> Result {
        let known = matches!(
            (
                self.id.as_str(),
                self.project.as_str(),
                self.session.as_str()
            ),
            ("sample", "catalog", "sample")
                | ("guest", "catalog", "guest")
                | ("tabs", "dashboard", "guest")
        );
        if !known
            || self.actions.is_empty()
            || self.actions.len() > 16
            || self.outcomes.len() != self.actions.len()
            || self.text.len() != self.transitions() + 1
            || self.text.iter().any(String::is_empty)
            || self.outcomes.iter().enumerate().any(|(index, outcome)| {
                if index < self.transitions() {
                    !matches!(outcome.as_str(), "changed" | "unchanged")
                } else {
                    outcome != "disabled" || index + 1 != self.actions.len()
                }
            })
        {
            return Err(format!("inconsistent replay project case {}", self.id).into());
        }
        Ok(())
    }
}

fn bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(format!("oversize evidence {}", path.display()).into());
    }
    Ok(bytes)
}

fn read(path: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&bounded(
        path.as_ref(),
        96 * 1024 * 1024,
    )?)?)
}

fn digest(path: impl AsRef<Path>) -> Result<String> {
    let mut hash = Sha256::new();
    let mut input = fs::File::open(path)?;
    let mut block = [0_u8; 65536];
    loop {
        let n = input.read(&mut block)?;
        if n == 0 {
            break;
        }
        hash.update(&block[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn write(path: impl AsRef<Path>, value: &Value) -> Result {
    Ok(fs::write(path, serde_json::to_vec_pretty(value)?)?)
}

fn list<'a>(value: &'a Value, name: &str) -> Result<&'a [Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("missing {name}").into())
}

fn manifest() -> Result<Manifest> {
    let data: Manifest = serde_json::from_value(read(SPEC)?)?;
    let pinned = read("scripts/showcase-projects.json")?;
    let source = list(&pinned["projects"], "pinned projects")?
        .iter()
        .find(|x| x["key"] == data.dashboard.fixture)
        .ok_or("unknown project")?;
    if data.version != 1
        || data.viewports != [[390, 844], [1440, 920]]
        || data.layout_tolerance_css_px != 2.0
        || data.catalog_web_font["property"] != "fontFamily"
        || data.catalog_web_font["text"] != "system-ui"
        || data.catalog_web_font["unrenderable"] != true
        || data.catalog_web_font["reason"]
            .as_str()
            .is_none_or(str::is_empty)
        || data.dashboard.revision != source["commit"]
        || data.dashboard.lock_sha256.len() != 64
        || data.dashboard.offline_sheet["sha256"]
            .as_str()
            .is_none_or(|s| s.len() != 64)
        || data.cases.len() != 3
    {
        return Err("invalid replay reference environment or project revision".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for case in &data.cases {
        case.validate()?;
        if !ids.insert(&case.id) {
            return Err("duplicate project case".into());
        }
    }
    Ok(data)
}

pub(super) fn matrix() -> Result<Value> {
    let spec = manifest()?;
    let mut rows = vec![];
    for case in &spec.cases {
        for viewport in spec.viewports {
            rows.push(json!({
                "caseId":case.key(viewport), "viewport":viewport, "session":case.session,
                "actions":case.actions, "expected":case.outcomes, "status":"unverified",
            }));
        }
    }
    Ok(json!({
        "fixture":SPEC,"fixtureSha256":digest(SPEC)?, "revision":spec.dashboard.revision,
        "command":"cargo run --locked -p dui-check -- replay-project --reference PROJECT NEW_DIRECTORY",
        "rows":rows
    }))
}

pub(super) fn run(args: &[String]) -> Result {
    let spec = manifest()?;
    let (directory, record) = match args {
        [flag, input, destination] if flag == "--reference" => {
            let dest = PathBuf::from(destination);
            let project = Path::new(input).canonicalize()?;
            capture::validate(&spec, &project)?;
            fs::create_dir(&dest)?;
            let dir = dest.canonicalize()?;
            capture::record(&spec, &project, &dir)?;
            (dir, true)
        }
        [flag, directory] if flag == "--check" => (Path::new(directory).canonicalize()?, false),
        _ => return Err(format!("usage: dui-check {USAGE}").into()),
    };
    let report = compare::report(&spec, &directory)?;
    let path = directory.join("project-replay.json");
    if record {
        write(&path, &report)?;
    }
    for row in list(&report["results"], "replay results")? {
        if row["matched"] != true {
            eprintln!(
                "{}: {}",
                row["caseId"].as_str().unwrap_or("unknown case"),
                row["error"]
                    .as_str()
                    .unwrap_or("transition, accessibility, layout or viewer comparison failed")
            );
        }
    }
    if !record && read(&path)? != report {
        return Err("saved report differs from the current observations".into());
    }
    println!(
        "{}",
        json!({"report":path,"compared":report["compared"],"failed":report["failed"]})
    );
    if report["failed"] != 0 {
        return Err("project replay comparison failed".into());
    }
    Ok(())
}
