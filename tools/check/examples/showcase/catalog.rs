//! The reviewed application pins in `scripts/showcase-projects.json`.
use crate::{Result, files, repository};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    Static,
    VitePreview,
    NextStart,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ArchiveKind {
    StaticBuild,
    VitePreview,
    NextDev,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Archive {
    // The Pages build reads the kind. Parsing it here keeps an unknown one out of the catalog.
    #[allow(dead_code)]
    pub(crate) kind: ArchiveKind,
    pub(crate) max_routes: usize,
    pub(crate) model_routes: Option<Vec<String>>,
    pub(crate) start_path: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Project {
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) project: String,
    pub(crate) repo: String,
    pub(crate) commit: String,
    pub(crate) license: String,
    pub(crate) license_file: String,
    pub(crate) license_sha256: String,
    pub(crate) stack: String,
    pub(crate) subdir: String,
    pub(crate) kind: Kind,
    pub(crate) static_subdir: String,
    pub(crate) port: u16,
    pub(crate) route: String,
    pub(crate) chart_count: Option<u32>,
    pub(crate) local_storage: Option<BTreeMap<String, String>>,
    pub(crate) install: Vec<String>,
    pub(crate) build: Vec<Vec<String>>,
    #[serde(default)]
    pub(crate) build_env: BTreeMap<String, String>,
    pub(crate) canvas_sha256: Option<String>,
    pub(crate) archive: Option<Archive>,
}

fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// A path below the checkout, or the checkout itself as `.`.
pub(crate) fn is_relative(path: &str) -> bool {
    path == "."
        || path.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && part.bytes().all(|b| word(b) || matches!(b, b'.' | b'-'))
        })
}

fn is_route(route: &str) -> bool {
    route.starts_with('/')
        && !route.starts_with("//")
        && !route
            .chars()
            .any(|c| c == '\\' || c.is_whitespace() || c == '\u{feff}')
}

fn is_repository(name: &str) -> bool {
    name.split_once('/').is_some_and(|(owner, name)| {
        !owner.is_empty()
            && !name.is_empty()
            && owner.bytes().all(|b| word(b) || b == b'-')
            && name.bytes().all(|b| word(b) || matches!(b, b'.' | b'-'))
    })
}

fn is_license_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.strip_prefix("license")
        .or_else(|| name.strip_prefix("licence"))
        .is_some_and(|rest| {
            rest.is_empty()
                || rest.strip_prefix('.').is_some_and(|extension| {
                    !extension.is_empty() && extension.bytes().all(|b| b.is_ascii_lowercase())
                })
        })
}

fn is_command(command: &[String]) -> bool {
    command
        .first()
        .is_some_and(|name| matches!(name.as_str(), "node" | "npm" | "pnpm" | "yarn"))
        && command.iter().all(|arg| !arg.is_empty())
}

impl Archive {
    fn is_valid(&self) -> bool {
        self.max_routes > 0
            && self.start_path.as_deref().is_none_or(is_route)
            && self.model_routes.as_ref().is_none_or(|routes| {
                routes.len() == self.max_routes
                    && routes.iter().all(|route| is_route(route))
                    && routes.iter().collect::<BTreeSet<_>>().len() == routes.len()
            })
    }
}

impl Project {
    fn is_valid(&self) -> bool {
        let key = self.key.as_bytes();
        key.first().is_some_and(|b| *b != b'-')
            && key
                .iter()
                .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
            && self.port >= 1024
            && !self.name.trim().is_empty()
            && !self.stack.trim().is_empty()
            && is_repository(&self.project)
            && self.repo == format!("https://github.com/{}.git", self.project)
            && files::is_hex(&self.commit, 40)
            && self.license == "MIT"
            && is_license_file(&self.license_file)
            && files::is_digest(&self.license_sha256)
            && is_relative(&self.subdir)
            && is_relative(&self.static_subdir)
            && self.static_subdir != "."
            && is_route(&self.route)
            && self.chart_count.is_none_or(|count| {
                (1..=8).contains(&count) && self.archive.is_none() && self.canvas_sha256.is_none()
            })
            && self.build_env.keys().all(|key| {
                key == "NODE_ENV"
                    || key.strip_prefix("VITE_").is_some_and(|name| {
                        !name.is_empty()
                            && name
                                .bytes()
                                .all(|b| matches!(b, b'A'..=b'Z' | b'0'..=b'9' | b'_'))
                    })
            })
            && self.canvas_sha256.as_deref().is_none_or(|digest| {
                files::is_digest(digest)
                    && self.archive.is_none()
                    && self.kind == Kind::Static
                    && self.route == "/"
                    && self.local_storage.is_none()
            })
            && self.archive.as_ref().is_none_or(Archive::is_valid)
            && is_command(&self.install)
            && !self.build.is_empty()
            && self.build.iter().all(|command| is_command(command))
    }

    /// The captures and the reconstruction start from an empty profile.
    pub(crate) fn has_initial_storage(&self) -> bool {
        self.local_storage
            .as_ref()
            .is_some_and(|items| !items.is_empty())
    }
}

pub(crate) fn validate(projects: &[Project]) -> Result {
    ensure!(!projects.is_empty(), "Missing showcase projects");
    let mut keys = BTreeSet::new();
    let mut ports = BTreeSet::new();
    for project in projects {
        ensure!(
            project.is_valid() && keys.insert(&project.key) && ports.insert(project.port),
            "Invalid or duplicate showcase project: {}",
            project.key
        );
    }
    Ok(())
}

pub(crate) fn parse(entries: serde_json::Value) -> Result<Vec<Project>> {
    let projects: Vec<Project> = serde_json::from_value(entries)
        .map_err(|error| format!("Invalid showcase project: {error}"))?;
    validate(&projects)?;
    Ok(projects)
}

/// Every pinned project. `DUI_SHOWCASE_CATALOG` names another reviewed catalog.
pub(crate) fn projects() -> Result<Vec<Project>> {
    let file = env::var_os("DUI_SHOWCASE_CATALOG")
        .filter(|s| !s.is_empty())
        .map_or_else(
            || repository().join("scripts/showcase-projects.json"),
            Into::into,
        );
    let mut catalog: serde_json::Value = files::json(&file)?;
    parse(catalog["projects"].take())
}

/// The projects with a reviewed pair of screens. A saved canvas has only its capture.
pub(crate) fn comparisons() -> Result<Vec<Project>> {
    let mut projects = projects()?;
    projects.retain(|project| project.canvas_sha256.is_none());
    Ok(projects)
}

pub(crate) fn select(projects: Vec<Project>, keys: Option<Vec<&str>>) -> Result<Vec<Project>> {
    let Some(keys) = keys else {
        return Ok(projects);
    };
    keys.into_iter()
        .map(|key| {
            projects
                .iter()
                .find(|project| project.key == key)
                .cloned()
                .ok_or_else(|| format!("Unknown showcase project: {key}").into())
        })
        .collect()
}
