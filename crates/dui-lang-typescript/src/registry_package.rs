//! Bounded facts read from packages already installed below the selected source root.
//!
//! The reader never fetches packages and never follows a package entry point. It reads only
//! package manifests at ordinary `node_modules` locations visible to the importing source file.
use crate::syntax::File;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const RENDER_DELEGATION_PACK: &str = include_str!("../../../rules/render-delegation.json");

#[derive(Clone, Debug)]
pub(crate) struct RenderDelegationRule {
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) module: String,
    pub(crate) symbol: String,
    pub(crate) minimum: [u64; 3],
    pub(crate) maximum_major: u64,
}

pub(crate) fn render_delegation_rules() -> Vec<RenderDelegationRule> {
    let Ok(pack) = serde_json::from_str::<Value>(RENDER_DELEGATION_PACK) else {
        return Vec::new();
    };
    pack.get("renderDelegationRules")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|rule| {
            let version = |index: usize| {
                rule.get("versions")?
                    .get("minimum")?
                    .as_str()?
                    .split('.')
                    .nth(index)?
                    .parse::<u64>()
                    .ok()
            };
            Some(RenderDelegationRule {
                id: rule.get("id")?.as_str()?.to_owned(),
                package: rule.get("package")?.as_str()?.to_owned(),
                module: rule.get("module")?.as_str()?.to_owned(),
                symbol: rule.get("symbol")?.as_str()?.to_owned(),
                minimum: [version(0)?, version(1)?, version(2)?],
                maximum_major: rule.get("versions")?.get("maximumMajor")?.as_u64()?,
            })
        })
        .collect()
}

fn package_name(module: &str) -> Option<&str> {
    if module.starts_with('.') || module.starts_with('/') || module.contains('\\') {
        return None;
    }
    let mut parts = module.split('/');
    if module.starts_with('@') {
        let scope = parts.next()?;
        let name = parts.next()?;
        (!scope.is_empty() && !name.is_empty()).then(|| {
            let end = scope.len() + 1 + name.len();
            &module[..end]
        })
    } else {
        parts
            .next()
            .filter(|part| !part.is_empty())
            .map(|part| &module[..part.len()])
    }
}

fn installed_manifest(root: &Path, importer: &Path, package: &str) -> Option<(PathBuf, Value)> {
    // Package installation follows Node's resolution evidence: a workspace package can use a
    // registry dependency hoisted to an ancestor node_modules directory. The walk never leaves
    // the local machine and stops at the first matching installation.
    for directory in importer.ancestors() {
        let directory = directory.join("node_modules").join(package);
        let Ok(metadata) = fs::symlink_metadata(&directory) else {
            continue;
        };
        let directory = if metadata.file_type().is_symlink() {
            // pnpm installs registry packages as links into node_modules/.pnpm. Accept only
            // a link whose canonical target remains inside the selected root's node_modules;
            // workspace or machine-local links outside that installation are not registry data.
            let Ok(canonical) = fs::canonicalize(&directory) else {
                continue;
            };
            let Ok(canonical_root) = fs::canonicalize(root) else {
                continue;
            };
            if !canonical.starts_with(&canonical_root)
                || !canonical.strip_prefix(&canonical_root).is_ok_and(|rest| {
                    rest.components()
                        .any(|part| part.as_os_str() == "node_modules")
                })
            {
                continue;
            }
            canonical
        } else if metadata.is_dir() {
            directory
        } else {
            continue;
        };
        let manifest_path = directory.join("package.json");
        let manifest_metadata = fs::metadata(&manifest_path).ok()?;
        if !manifest_metadata.is_file() || manifest_metadata.len() > 1024 * 1024 {
            continue;
        }
        let manifest: Value = serde_json::from_slice(&fs::read(&manifest_path).ok()?).ok()?;
        if manifest.get("name").and_then(Value::as_str) != Some(package) {
            continue;
        }
        return Some((directory, manifest));
    }
    None
}

fn semver(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.');
    Some([
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ])
}

fn in_range(version: [u64; 3], rule: &RenderDelegationRule) -> bool {
    version >= rule.minimum && version[0] < rule.maximum_major
}

/// Per-file installed-package facts. Keys are project-relative importing source paths.
pub(crate) struct RegistryPackages {
    render_rules: BTreeMap<String, String>,
}

impl RegistryPackages {
    pub(crate) fn load(root: &Path, files: &BTreeMap<String, std::sync::Arc<File>>) -> Self {
        let rules = render_delegation_rules();
        let mut render_rules = BTreeMap::new();
        for file in files.values() {
            for (module, symbol) in file.bindings.values() {
                for rule in &rules {
                    if module != &rule.module || symbol != &rule.symbol {
                        continue;
                    }
                    let Some(package) = package_name(module) else {
                        continue;
                    };
                    if package != rule.package {
                        continue;
                    }
                    let importer = root.join(&file.path).parent().map(Path::to_owned);
                    let version = importer.and_then(|importer| {
                        installed_manifest(root, &importer, package).and_then(|(_, manifest)| {
                            manifest.get("version")?.as_str().map(str::to_owned)
                        })
                    });
                    if let Some(version) = version
                        && semver(&version).is_some_and(|version| in_range(version, rule))
                    {
                        render_rules.insert(file.path.clone(), rule.id.clone());
                    }
                }
            }
        }
        Self { render_rules }
    }

    /// The render-delegation rule active for one importing source file, plus provenance text
    /// used in the render cache fingerprint.
    pub(crate) fn render_rule(&self, path: &str) -> Option<(&str, String)> {
        self.render_rules
            .get(path)
            .map(|rule| (rule.as_str(), format!("render-delegation:{rule}")))
    }
}
