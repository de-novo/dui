//! Bounded static data read from registry packages already installed on disk.
//! No package is fetched and no package module is executed.
use crate::syntax::{File, children, field};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tree_sitter::Parser;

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

#[derive(Clone, Debug)]
pub(crate) struct IconNode {
    pub(crate) tag: String,
    pub(crate) props: BTreeMap<String, Value>,
}

#[derive(Clone, Debug)]
pub(crate) struct LucideIcon {
    pub(crate) size: f64,
    pub(crate) name: Option<String>,
    pub(crate) aliases: Vec<String>,
    pub(crate) nodes: Vec<IconNode>,
    pub(crate) provenance: String,
    pub(crate) sha256: String,
}

pub(crate) struct RegistryPackages {
    lucide: BTreeMap<String, BTreeMap<String, LucideIcon>>,
    installed: BTreeMap<String, BTreeMap<String, String>>,
    render_rules: BTreeMap<String, String>,
    zustand_create_rules: BTreeMap<String, String>,
    class_rules: Vec<ClassHelperRule>,
    lucide_provider: bool,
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

fn export_map(index: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in index.lines() {
        if !line.starts_with("export {") || !line.contains("./icons/") {
            continue;
        }
        let Some((names, target)) = line.split_once("} from") else {
            continue;
        };
        let names = names.trim_start_matches("export {");
        let Some(file) = target
            .split("./icons/")
            .nth(1)
            .and_then(|part| part.split(".mjs").next())
        else {
            continue;
        };
        for name in names.split(',') {
            if let Some(name) = name.trim().strip_prefix("default as ") {
                out.insert(name.to_owned(), file.to_owned());
            }
        }
    }
    out
}

fn text<'a>(src: &'a str, node: tree_sitter::Node<'_>) -> &'a str {
    node.utf8_text(src.as_bytes()).unwrap_or("")
}

fn literal_value(src: &str, node: tree_sitter::Node<'_>) -> Option<Value> {
    match node.kind() {
        "string" => Some(Value::String(
            text(src, node)
                .trim_matches('"')
                .trim_matches('\'')
                .to_owned(),
        )),
        "number" => text(src, node).parse::<f64>().ok().map(Value::from),
        "true" => Some(Value::Bool(true)),
        "false" => Some(Value::Bool(false)),
        _ => None,
    }
}

fn object_properties(src: &str, object: tree_sitter::Node<'_>) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for child in children(object) {
        if child.kind() != "pair" {
            continue;
        }
        let Some(key) = field(child, "key") else {
            continue;
        };
        let Some(value) = field(child, "value") else {
            continue;
        };
        let key = text(src, key)
            .trim_matches('"')
            .trim_matches('\'')
            .to_owned();
        if let Some(value) = literal_value(src, value) {
            out.insert(key, value);
        }
    }
    out
}

fn parse_icon(src: &str, provenance: String) -> Option<LucideIcon> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
        .ok()?;
    let tree = parser.parse(src, None)?;
    let mut todo = vec![tree.root_node()];
    while let Some(node) = todo.pop() {
        todo.extend(children(node));
        if node.kind() != "variable_declarator"
            || field(node, "name").map(|n| text(src, n)) != Some("__iconData")
        {
            continue;
        }
        let object = field(node, "value").filter(|value| value.kind() == "object")?;
        let mut size = 24.0;
        let mut name = None;
        let mut aliases = Vec::new();
        let mut nodes = Vec::new();
        for member in children(object) {
            if member.kind() != "pair" {
                continue;
            }
            let key = field(member, "key").map(|key| text(src, key));
            let value = field(member, "value");
            if key == Some("size")
                && let Some(value) = value
                    .and_then(|value| literal_value(src, value))
                    .and_then(|v| v.as_f64())
            {
                size = value;
            }
            if key == Some("name")
                && let Some(value) = value
                    .and_then(|value| literal_value(src, value))
                    .and_then(|v| v.as_str().map(str::to_owned))
            {
                name = Some(value);
            }
            if key == Some("aliases")
                && let Some(list) = value.filter(|value| value.kind() == "array")
            {
                aliases = children(list)
                    .into_iter()
                    .filter_map(|entry| literal_value(src, entry))
                    .filter_map(|value| value.as_str().map(str::to_owned))
                    .collect();
            }
            if key == Some("node")
                && let Some(list) = value.filter(|value| value.kind() == "array")
            {
                for entry in children(list) {
                    if entry.kind() != "array" {
                        continue;
                    }
                    let parts = children(entry);
                    let tag = parts
                        .first()
                        .and_then(|tag| literal_value(src, *tag))
                        .and_then(|v| v.as_str().map(str::to_owned));
                    let props = parts.get(1).filter(|props| props.kind() == "object");
                    if let (Some(tag), Some(props)) = (tag, props) {
                        let mut props = object_properties(src, *props);
                        props.remove("key");
                        nodes.push(IconNode { tag, props });
                    }
                }
            }
        }
        if !nodes.is_empty() {
            return Some(LucideIcon {
                size,
                name,
                aliases,
                nodes,
                provenance,
                sha256: format!("{:x}", Sha256::digest(src.as_bytes())),
            });
        }
    }
    None
}

fn lucide_icons(root: &Path, file: &File) -> BTreeMap<String, LucideIcon> {
    let mut out = BTreeMap::new();
    let importer = root.join(&file.path).parent().map(Path::to_owned);
    let Some(importer) = importer else { return out };
    let Some((package, version)) = installed_package(root, &importer, "lucide-react") else {
        return out;
    };
    let Ok(index) = fs::read_to_string(package.join("dist/esm/lucide-react.mjs")) else {
        return out;
    };
    let exports = export_map(&index);
    for (module, export) in file.bindings.values() {
        if module != "lucide-react" {
            continue;
        }
        let Some(icon_file) = exports.get(export) else {
            continue;
        };
        let path = package
            .join("dist/esm/icons")
            .join(format!("{icon_file}.mjs"));
        let Ok(src) = fs::read_to_string(path) else {
            continue;
        };
        if src.len() > 1024 * 1024 {
            continue;
        }
        if let Some(icon) = parse_icon(&src, format!("lucide-react@{version}")) {
            out.insert(export.clone(), icon);
        }
    }
    out
}

impl RegistryPackages {
    pub(crate) fn load(root: &Path, files: &BTreeMap<String, Arc<File>>) -> Self {
        let rules = render_delegation_rules();
        let store_rules = store_rules();
        let mut lucide = BTreeMap::new();
        let mut installed = BTreeMap::new();
        let mut render_rules = BTreeMap::new();
        let mut zustand_create_rules = BTreeMap::new();
        let lucide_provider = files.values().any(|file| {
            file.bindings
                .values()
                .any(|(module, export)| module == "lucide-react" && export == "LucideProvider")
        });
        for file in files.values() {
            if file
                .bindings
                .values()
                .any(|(module, _)| module == "lucide-react")
            {
                lucide.insert(file.path.clone(), lucide_icons(root, file));
            }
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
            lucide,
            installed,
            render_rules,
            zustand_create_rules,
            class_rules: class_helper_rules(),
            lucide_provider,
        }
    }

    pub(crate) fn lucide_icon(&self, path: &str, export: &str) -> Option<&LucideIcon> {
        self.lucide.get(path)?.get(export)
    }

    pub(crate) fn installed(&self, path: &str, package: &str) -> bool {
        self.installed
            .get(path)
            .is_some_and(|packages| packages.contains_key(package))
    }

    pub(crate) fn lucide_provider_used(&self) -> bool {
        self.lucide_provider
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
        if let Some(icons) = self.lucide.get(path) {
            for (export, icon) in icons {
                out.push_str(&format!(
                    "lucide:{export}:{}:{};",
                    icon.provenance, icon.sha256
                ));
            }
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
