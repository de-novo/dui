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
    pub(crate) symbol: Option<String>,
    pub(crate) open_prop: Option<String>,
    pub(crate) default_open_prop: Option<String>,
    pub(crate) sub_default_open_prop: Option<String>,
    pub(crate) value_prop: Option<String>,
    pub(crate) default_value_prop: Option<String>,
    pub(crate) default_host: Option<String>,
    pub(crate) host_override_props: Vec<String>,
    pub(crate) item_value_prop: Option<String>,
    pub(crate) item_value_auto_generated: bool,
    pub(crate) root_renders_element: bool,
    pub(crate) item_renders_element: bool,
    pub(crate) item_scoped_roles: Vec<String>,
    pub(crate) force_mount_prop: Option<String>,
    /// Roles whose mounted-always override falls back to the enclosing portal part's own value
    /// when the part does not carry the prop itself.
    pub(crate) force_mount_inheriting_roles: Vec<String>,
    pub(crate) modal_prop: Option<String>,
    pub(crate) modal_parts: Vec<String>,
    /// Presence role to the export names of the parts that carry it. The `root` role provides the
    /// open or selected-value state to the other parts and renders no element of its own unless
    /// `root_renders_element` is true. Selection roles provide label evidence independently
    /// of the open state that controls the popup.
    pub(crate) parts: BTreeMap<String, Vec<String>>,
    pub(crate) minimum: [u64; 3],
    pub(crate) maximum_major: u64,
}

impl ComponentStateRule {
    pub(crate) fn gates_by_value(&self) -> bool {
        self.value_prop.is_some() && !self.parts.contains_key("selectionDisplay")
    }
}

pub(crate) fn component_state_rules() -> &'static [ComponentStateRule] {
    static RULES: std::sync::LazyLock<Vec<ComponentStateRule>> =
        std::sync::LazyLock::new(parse_component_state_rules);
    &RULES
}

fn string_list(rule: &Value, key: &str) -> Vec<String> {
    rule.get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_component_state_rules() -> Vec<ComponentStateRule> {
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
            let mut parts = BTreeMap::new();
            for (role, export) in rule.get("parts")?.as_object()? {
                let exports = if let Some(name) = export.as_str() {
                    if name.is_empty() {
                        return None;
                    }
                    vec![name.to_owned()]
                } else {
                    let items = export.as_array()?;
                    let names: Vec<String> = items
                        .iter()
                        .filter_map(Value::as_str)
                        .filter(|name| !name.is_empty())
                        .map(str::to_owned)
                        .collect();
                    if names.len() != items.len() || names.is_empty() {
                        return None;
                    }
                    names
                };
                parts.insert(role.clone(), exports);
            }
            if parts.is_empty() {
                return None;
            }
            let open_prop = rule
                .get("openProp")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let value_prop = rule
                .get("valueProp")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if open_prop.is_none() && value_prop.is_none() {
                return None;
            }
            Some(ComponentStateRule {
                id: rule.get("id")?.as_str()?.to_owned(),
                package: rule.get("package")?.as_str()?.to_owned(),
                module: rule.get("module")?.as_str()?.to_owned(),
                symbol: rule
                    .get("symbol")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                open_prop,
                default_open_prop: rule
                    .get("defaultOpenProp")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                sub_default_open_prop: rule
                    .get("subDefaultOpenProp")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                value_prop,
                default_value_prop: rule
                    .get("defaultValueProp")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                default_host: rule
                    .get("defaultHost")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                host_override_props: string_list(rule, "hostOverrideProps"),
                item_value_prop: rule
                    .get("itemValueProp")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                item_value_auto_generated: rule
                    .get("itemValueAutoGenerated")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                root_renders_element: rule
                    .get("rootRendersElement")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                item_renders_element: rule
                    .get("itemRendersElement")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                item_scoped_roles: string_list(rule, "itemScopedRoles"),
                force_mount_prop: rule
                    .get("forceMountProp")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                force_mount_inheriting_roles: string_list(rule, "forceMountInheritingRoles"),
                modal_prop: rule
                    .get("modalProp")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                modal_parts: string_list(rule, "modalParts"),
                parts,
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
        let mut installed = BTreeMap::new();
        let mut render_rules = BTreeMap::new();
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
            }
        }
        Self {
            installed,
            render_rules,
            class_rules: class_helper_rules(),
        }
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

    pub(crate) fn component_state_rule_applies(
        &self,
        path: &str,
        rule: &ComponentStateRule,
    ) -> bool {
        self.consistent_installed_version(path, &rule.package)
            .and_then(semver)
            .is_some_and(|version| in_component_state_range(version, rule))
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
                && semver(version).is_some_and(|version| in_component_state_range(version, rule))
            {
                out.push_str(&format!("component-state:{}:{};", rule.id, version));
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn component_state_pack_parses_every_rule_with_valid_roles() {
        let pack: Value =
            serde_json::from_str(COMPONENT_STATE_PACK).expect("valid component-state.json");
        let raw_rules = pack
            .get("componentStateRules")
            .and_then(Value::as_array)
            .expect("componentStateRules array");
        let parsed = component_state_rules();
        assert_eq!(
            parsed.len(),
            raw_rules.len(),
            "every componentStateRules entry must parse cleanly without silent drops"
        );
        let mut ids = BTreeSet::new();
        for rule in parsed {
            assert!(ids.insert(rule.id.clone()), "duplicate rule id {}", rule.id);
            assert!(
                rule.parts.contains_key("root"),
                "rule {} must declare a root role",
                rule.id
            );
            assert!(
                rule.parts
                    .keys()
                    .any(|role| !matches!(role.as_str(), "root" | "subRoot" | "item")),
                "rule {} must declare at least one gated part",
                rule.id
            );
            for role in &rule.force_mount_inheriting_roles {
                assert!(
                    rule.parts.contains_key(role),
                    "rule {} forceMountInheritingRoles references unknown role {role}",
                    rule.id
                );
            }
            for role in &rule.modal_parts {
                assert!(
                    rule.parts.contains_key(role),
                    "rule {} modalParts references unknown role {role}",
                    rule.id
                );
            }
            for role in &rule.item_scoped_roles {
                assert!(
                    rule.parts.contains_key(role),
                    "rule {} itemScopedRoles references unknown role {role}",
                    rule.id
                );
            }
            if rule.parts.contains_key("subRoot") {
                assert!(
                    rule.open_prop.is_some(),
                    "rule {} declares subRoot without openProp",
                    rule.id
                );
            }
            if rule.value_prop.is_some()
                && (rule.parts.contains_key("item") || !rule.item_scoped_roles.is_empty())
            {
                assert!(
                    rule.item_value_prop.is_some(),
                    "rule {} uses item-scoped value gating without itemValueProp",
                    rule.id
                );
            }
        }
    }
}
