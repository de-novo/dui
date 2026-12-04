//! Bounded static data read from registry packages already installed on disk.
//! No package is fetched and no package module is executed.
use crate::syntax::{File, children, field};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const RENDER_DELEGATION_PACK: &str = include_str!("../../../rules/render-delegation.json");
const COMPONENT_STATE_PACK: &str = include_str!("../../../rules/component-state.json");
const STORE_PACK: &str = include_str!("../../../rules/store-zustand.json");
const CLASS_HELPER_PACK: &str = include_str!("../../../rules/class-helpers.json");

#[derive(Clone, Debug)]
pub(crate) struct RenderDelegationRule {
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) module: String,
    pub(crate) symbol: String,
    pub(crate) minimum: [u64; 3],
    pub(crate) maximum_major: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct ComponentStateRule {
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) module: String,
    pub(crate) minimum: [u64; 3],
    pub(crate) maximum_major: u64,
}

pub(crate) fn component_state_rules() -> Vec<ComponentStateRule> {
    let Ok(pack) = serde_json::from_str::<Value>(COMPONENT_STATE_PACK) else {
        return Vec::new();
    };
    pack.get("componentStateRules")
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
            Some(ComponentStateRule {
                id: rule.get("id")?.as_str()?.to_owned(),
                package: rule.get("package")?.as_str()?.to_owned(),
                module: rule.get("module")?.as_str()?.to_owned(),
                minimum: [version(0)?, version(1)?, version(2)?],
                maximum_major: rule.get("versions")?.get("maximumMajor")?.as_u64()?,
            })
        })
        .collect()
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

#[derive(Clone, Debug)]
pub(crate) struct StoreRule {
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) module: String,
    pub(crate) symbol: String,
    pub(crate) minimum: [u64; 3],
    pub(crate) maximum_major: u64,
}

fn store_rules() -> Vec<StoreRule> {
    let Ok(pack) = serde_json::from_str::<Value>(STORE_PACK) else {
        return Vec::new();
    };
    pack.get("storeRules")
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
            Some(StoreRule {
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

fn in_store_range(version: [u64; 3], rule: &StoreRule) -> bool {
    version >= rule.minimum && version[0] < rule.maximum_major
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

fn in_component_state_range(version: [u64; 3], rule: &ComponentStateRule) -> bool {
    version >= rule.minimum && version[0] < rule.maximum_major
}

#[derive(Clone, Debug)]
pub(crate) struct ClassHelperRule {
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) module: String,
    pub(crate) symbol: String,
    pub(crate) helper: String,
    pub(crate) minimum: [u64; 3],
    pub(crate) maximum_major: u64,
}

fn version_parts(rule: &Value, index: usize) -> Option<u64> {
    rule.get("versions")?
        .get("minimum")?
        .as_str()?
        .split('.')
        .nth(index)?
        .parse::<u64>()
        .ok()
}

pub(crate) fn class_helper_rules() -> Vec<ClassHelperRule> {
    let Ok(pack) = serde_json::from_str::<Value>(CLASS_HELPER_PACK) else {
        return Vec::new();
    };
    pack.get("classHelperRules")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|rule| {
            Some(ClassHelperRule {
                id: rule.get("id")?.as_str()?.to_owned(),
                package: rule.get("package")?.as_str()?.to_owned(),
                module: rule.get("module")?.as_str()?.to_owned(),
                symbol: rule.get("symbol")?.as_str()?.to_owned(),
                helper: rule.get("helper")?.as_str()?.to_owned(),
                minimum: [
                    version_parts(rule, 0)?,
                    version_parts(rule, 1)?,
                    version_parts(rule, 2)?,
                ],
                maximum_major: rule.get("versions")?.get("maximumMajor")?.as_u64()?,
            })
        })
        .collect()
}

fn class_version_in_range(version: [u64; 3], rule: &ClassHelperRule) -> bool {
    version >= rule.minimum && version[0] < rule.maximum_major
}

pub(crate) struct RegistryPackages {
    installed: BTreeMap<String, BTreeMap<String, String>>,
    render_rules: BTreeMap<String, String>,
    zustand_create_rules: BTreeMap<String, String>,
    class_rules: Vec<ClassHelperRule>,
}

fn package_name(module: &str) -> Option<&str> {
    if module.starts_with('.') || module.starts_with('/') || module.contains('\\') {
        return None;
    }
    let mut parts = module.split('/');
    if module.starts_with('@') {
        let scope = parts.next()?;
        let name = parts.next()?;
        (!scope.is_empty() && !name.is_empty()).then(|| &module[..scope.len() + 1 + name.len()])
    } else {
        parts.next().filter(|part| !part.is_empty())
    }
}

fn installed_package(root: &Path, importer: &Path, package: &str) -> Option<(PathBuf, String)> {
    for ancestor in importer.ancestors() {
        let directory = ancestor.join("node_modules").join(package);
        let Ok(metadata) = fs::symlink_metadata(&directory) else {
            continue;
        };
        let directory = if metadata.file_type().is_symlink() {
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
        let Ok(bytes) = fs::read(&manifest_path) else {
            continue;
        };
        if bytes.len() > 1024 * 1024 {
            continue;
        }
        let Ok(manifest) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        if manifest.get("name").and_then(Value::as_str) != Some(package) {
            continue;
        }
        let version = manifest.get("version")?.as_str()?.to_owned();
        return Some((directory, version));
    }
    None
}

fn text<'a>(src: &'a str, node: tree_sitter::Node<'_>) -> &'a str {
    node.utf8_text(src.as_bytes()).unwrap_or("")
}

impl RegistryPackages {
    pub(crate) fn load(root: &Path, files: &BTreeMap<String, Arc<File>>) -> Self {
        let rules = render_delegation_rules();
        let store_rules = store_rules();
        let mut installed = BTreeMap::new();
        let mut render_rules = BTreeMap::new();
        let mut zustand_create_rules = BTreeMap::new();
        for file in files.values() {
            let mut packages = BTreeMap::new();
            let mut modules: Vec<&str> = file
                .bindings
                .values()
                .map(|(module, _)| module.as_str())
                .collect();
            for statement in children(file.tree.root_node()) {
                if statement.kind() != "export_statement" {
                    continue;
                }
                if let Some(source) = field(statement, "source") {
                    let raw = text(&file.src, source);
                    modules.push(raw.trim_matches('"').trim_matches('\''));
                }
            }
            for module in modules {
                let Some(package) = package_name(module) else {
                    continue;
                };
                if packages.contains_key(package) {
                    continue;
                }
                if let Some(importer) = root.join(&file.path).parent()
                    && let Some((_, version)) = installed_package(root, importer, package)
                {
                    packages.insert(package.to_owned(), version);
                }
            }
            installed.insert(file.path.clone(), packages);
        }
        for file in files.values() {
            for (module, symbol) in file.bindings.values() {
                for rule in &rules {
                    if module == &rule.module
                        && symbol == &rule.symbol
                        && let Some(version) = installed
                            .get(&file.path)
                            .and_then(|packages| packages.get(rule.package.as_str()))
                        && semver(version).is_some_and(|version| in_range(version, rule))
                    {
                        render_rules.insert(file.path.clone(), rule.id.clone());
                    }
                }
                for rule in &store_rules {
                    if module == &rule.module
                        && symbol == &rule.symbol
                        && let Some(version) = installed
                            .get(&file.path)
                            .and_then(|packages| packages.get(rule.package.as_str()))
                        && semver(version).is_some_and(|version| in_store_range(version, rule))
                    {
                        zustand_create_rules.insert(file.path.clone(), rule.id.clone());
                    }
                }
            }
        }
        Self {
            installed,
            render_rules,
            zustand_create_rules,
            class_rules: class_helper_rules(),
        }
    }

    pub(crate) fn installed(&self, path: &str, package: &str) -> bool {
        self.installed
            .get(path)
            .is_some_and(|packages| packages.contains_key(package))
    }

    pub(crate) fn render_rule(&self, path: &str) -> Option<(&str, String)> {
        self.render_rules
            .get(path)
            .map(|rule| (rule.as_str(), format!("render-delegation:{rule}")))
    }

    fn consistent_installed_version(&self, path: &str, package: &str) -> Option<&str> {
        self.installed_version(path, package).or_else(|| {
            let mut versions = self
                .installed
                .values()
                .filter_map(|packages| packages.get(package).map(String::as_str));
            let first = versions.next()?;
            versions.all(|version| version == first).then_some(first)
        })
    }

    pub(crate) fn component_state_rule(&self, path: &str, module: &str, rule_id: &str) -> bool {
        let rules = component_state_rules();
        let Some(rule) = rules
            .iter()
            .find(|rule| rule.id == rule_id && rule.module == module)
        else {
            return false;
        };
        self.consistent_installed_version(path, &rule.package)
            .and_then(semver)
            .is_some_and(|version| in_component_state_range(version, rule))
    }

    pub(crate) fn zustand_create_rule(&self, path: &str) -> bool {
        self.zustand_create_rules.contains_key(path)
    }

    pub(crate) fn installed_version(&self, path: &str, package: &str) -> Option<&str> {
        self.installed.get(path)?.get(package).map(String::as_str)
    }

    pub(crate) fn class_helper_rule(
        &self,
        path: &str,
        module: &str,
        symbol: &str,
    ) -> Option<(&ClassHelperRule, String)> {
        let rule = self
            .class_rules
            .iter()
            .find(|rule| rule.module == module && rule.symbol == symbol)?;
        let version = self.installed_version(path, &rule.package).or_else(|| {
            let mut versions = self
                .installed
                .values()
                .filter_map(|packages| packages.get(&rule.package).map(String::as_str));
            let first = versions.next()?;
            versions.all(|version| version == first).then_some(first)
        })?;
        if semver(version).is_some_and(|version| class_version_in_range(version, rule)) {
            Some((rule, format!("{}@{version}", rule.package)))
        } else {
            None
        }
    }

    pub(crate) fn fingerprint(&self, path: &str) -> String {
        let mut out = String::new();
        if let Some((_, provenance)) = self.render_rule(path) {
            out.push_str(&provenance);
            out.push(';');
        }
        for rule in component_state_rules() {
            if let Some(version) = self.consistent_installed_version(path, &rule.package)
                && semver(version).is_some_and(|version| in_component_state_range(version, &rule))
            {
                out.push_str(&format!("component-state:{}:{};", rule.id, version));
            }
        }
        if let Some(rule) = self.zustand_create_rules.get(path) {
            out.push_str(&format!("store:{rule};"));
        }
        if let Some(version) = self
            .installed
            .get(path)
            .and_then(|packages| packages.get("@xyflow/react"))
        {
            out.push_str(&format!("xyflow:{version};"));
        }
        if let Some(packages) = self.installed.get(path) {
            for package in ["clsx", "class-variance-authority", "tailwind-merge", "cn"] {
                if let Some(version) = packages.get(package) {
                    out.push_str(&format!("class-helper:{package}:{version};"));
                }
            }
        }
        out
    }
}
