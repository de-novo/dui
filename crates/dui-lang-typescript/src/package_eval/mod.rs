//! Bounded static evaluation of components from installed package build artifacts.
//!
//! This is an interpreter over syntax, never a process or browser execution of package code.
//! It is deliberately small and conservative: an unsupported expression, host object, cyclic
//! module, or unproven input makes the whole component evaluation absent rather than partial.
mod interp;
mod value;

use crate::syntax::{children, field, first};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tree_sitter::{Node as Ast, Parser, Tree};
use value::{
    ContextValue, ElementKind, ElementValue, JFunction, JObject, JValue, Native, RegexValue, Scope,
    js_number, js_string, loose_equal, same_value_zero, strict_equal, truthy, type_of,
};

const MAX_MODULE_BYTES: usize = 1024 * 1024;
const MAX_WORK: usize = 200_000;
const MAX_DEPTH: usize = 48;
const MAX_COLLECTION: usize = 2048;
const MAX_MODULES: usize = 256;

#[derive(Clone, Debug)]
pub(crate) struct EvaluatedElement {
    pub(crate) tag: String,
    pub(crate) props: BTreeMap<String, Json>,
    pub(crate) children: Vec<EvaluatedNode>,
}

#[derive(Clone, Debug)]
pub(crate) enum EvaluatedNode {
    Element(Box<EvaluatedElement>),
    Text(String),
}

pub(crate) struct EvaluatedComponent {
    pub(crate) root: EvaluatedElement,
    pub(crate) provenance: String,
    pub(crate) fingerprint: String,
}

struct JsModule {
    src: Rc<str>,
    tree: Tree,
    sha256: String,
}

enum ExportResolution {
    Local(PathBuf, String),
    Host(Native),
}

pub(crate) struct PackageEvaluator {
    root: PathBuf,
    modules: BTreeMap<PathBuf, Rc<JsModule>>,
    module_scopes: BTreeMap<PathBuf, Option<Rc<Scope>>>,
    active_modules: BTreeSet<PathBuf>,
    work: usize,
    next_context: u64,
    /// Project-visible imports of registry packages, keyed by package name. The values are
    /// the literal module specifiers and exported names written by project source.
    project_imports: BTreeMap<String, Vec<(String, String)>>,
}

struct EvalFailure;

type EvalResult<T> = Result<T, EvalFailure>;

fn fail<T>() -> EvalResult<T> {
    Err(EvalFailure)
}

impl PackageEvaluator {
    pub(crate) fn new(
        root: &Path,
        project_imports: BTreeMap<String, Vec<(String, String)>>,
    ) -> Self {
        Self {
            root: root.to_owned(),
            modules: BTreeMap::new(),
            module_scopes: BTreeMap::new(),
            active_modules: BTreeSet::new(),
            work: MAX_WORK,
            next_context: 1,
            project_imports,
        }
    }

    pub(crate) fn evaluate_component(
        &mut self,
        importer: &str,
        module_specifier: &str,
        export_name: &str,
        props: &BTreeMap<String, Json>,
    ) -> Option<EvaluatedComponent> {
        self.work = MAX_WORK;
        let importer_dir = self.root.join(importer).parent()?.to_owned();
        let (package_dir, package_name, version) = self.installed_package(&importer_dir, module_specifier)?;
        let entry = self.package_entry(&package_dir, module_specifier)?;
        let resolution = self.resolve_export(&entry, export_name, 0).ok()?;
        let value = match resolution {
            ExportResolution::Local(path, local) => self.exported_value(&path, &local).ok()?,
            ExportResolution::Host(_) => return None,
        };
        let mut input = BTreeMap::new();
        for (key, value) in props {
            input.insert(key.clone(), self.json_value(value));
        }
        let props = self.object_value(input);
        let result = self.invoke(&value, vec![props], 0).ok()?;
        let root = self.public_element(&result, 0).ok()?;
        let fingerprint = format!(
            "{}:{}:{:x}",
            package_name,
            version,
            Sha256::digest(format!("{entry:?}:{export_name}").as_bytes())
        );
        Some(EvaluatedComponent {
            root,
            provenance: format!("{package_name}@{version}"),
            fingerprint,
        })
    }

    fn spend(&mut self) -> EvalResult<()> {
        if self.work == 0 {
            return fail();
        }
        self.work -= 1;
        Ok(())
    }

    fn json_value(&self, value: &Json) -> JValue {
        match value {
            Json::Null => JValue::Null,
            Json::Bool(value) => JValue::Bool(*value),
            Json::Number(value) => JValue::Number(value.as_f64().unwrap_or(f64::NAN)),
            Json::String(value) => JValue::String(value.clone()),
            Json::Array(items) => JValue::Array(Rc::new(RefCell::new(
                items.iter().map(|item| self.json_value(item)).collect(),
            ))),
            Json::Object(fields) => self.object_value(
                fields
                    .iter()
                    .map(|(key, value)| (key.clone(), self.json_value(value)))
                    .collect(),
            ),
        }
    }

    fn object_value(&self, fields: BTreeMap<String, JValue>) -> JValue {
        let object = JObject::new();
        object.fields.replace(fields);
        JValue::Object(object)
    }

    fn canonical_root(&self) -> Option<PathBuf> {
        self.root.canonicalize().ok()
    }

    fn inside_root(&self, path: &Path) -> Option<PathBuf> {
        let canonical = path.canonicalize().ok()?;
        let root = self.canonical_root()?;
        canonical.starts_with(root).then_some(canonical)
    }

    fn package_request(module: &str) -> Option<(String, String)> {
        if module.starts_with(['.', '/'])
            || module.contains(['\\', ':', '%', '#', '?'])
            || module
                .split('/')
                .any(|part| matches!(part, "" | "." | ".." | "node_modules"))
        {
            return None;
        }
        let mut separators = module.match_indices('/');
        if module.starts_with('@') {
            let (first, _) = separators.next()?;
            if first <= 1 {
                return None;
            }
        }
        let end = separators.next().map_or(module.len(), |(index, _)| index);
        Some((
            module[..end].to_owned(),
            module.get(end + 1..).unwrap_or("").to_owned(),
        ))
    }

    fn installed_package(
        &self,
        importer_dir: &Path,
        module_specifier: &str,
    ) -> Option<(PathBuf, String, String)> {
        let (package_name, _) = Self::package_request(module_specifier)?;
        for ancestor in importer_dir
            .ancestors()
            .take_while(|dir| dir.starts_with(&self.root))
        {
            let directory = ancestor.join("node_modules").join(&package_name);
            let Ok(metadata) = fs::symlink_metadata(&directory) else {
                continue;
            };
            let directory = if metadata.file_type().is_symlink() {
                let canonical = fs::canonicalize(&directory).ok()?;
                let root = self.canonical_root()?;
                if !canonical.starts_with(&root)
                    || !canonical.strip_prefix(&root).is_ok_and(|rest| {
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
            let bytes = fs::read(&manifest_path).ok()?;
            if bytes.len() > 1024 * 1024 {
                continue;
            }
            let manifest: Json = serde_json::from_slice(&bytes).ok()?;
            if manifest.get("name").and_then(Json::as_str) != Some(package_name.as_str()) {
                continue;
            }
            let version = manifest.get("version")?.as_str()?.to_owned();
            return Some((directory, package_name, version));
        }
        None
    }

    fn manifest(package_dir: &Path) -> Option<Json> {
        let bytes = fs::read(package_dir.join("package.json")).ok()?;
        (bytes.len() <= 1024 * 1024)
            .then(|| serde_json::from_slice::<Json>(&bytes).ok())?
    }

    fn export_target(value: &Json) -> Option<String> {
        if let Some(target) = value.as_str() {
            return Some(target.to_owned());
        }
        let object = value.as_object()?;
        // Prefer the ESM artifact. Conditions are static package metadata, not runtime detection.
        for key in ["import", "module", "browser", "default", "node"] {
            if let Some(target) = object.get(key).and_then(Self::export_target) {
                return Some(target);
            }
        }
        None
    }

    fn resolve_exports_target(exports: &Json, subpath: &str) -> Option<String> {
        let key = if subpath.is_empty() {
            ".".to_owned()
        } else {
            format!("./{subpath}")
        };
        if let Some(target) = exports.get(&key).and_then(Self::export_target) {
            return Some(target);
        }
        let object = exports.as_object()?;
        for (pattern, value) in object {
            let Some((prefix, suffix)) = pattern.split_once('*') else {
                continue;
            };
            if !key.starts_with(prefix) || !key.ends_with(suffix) || key.len() < prefix.len() + suffix.len() {
                continue;
            }
            let matched = &key[prefix.len()..key.len() - suffix.len()];
            let target = Self::export_target(value)?;
            return Some(target.replacen('*', matched, 1));
        }
        None
    }

    fn package_entry(&self, package_dir: &Path, module_specifier: &str) -> Option<PathBuf> {
        let (_, subpath) = Self::package_request(module_specifier)?;
        let manifest = Self::manifest(package_dir)?;
        let target = if let Some(exports) = manifest.get("exports") {
            Self::resolve_exports_target(exports, &subpath)?
        } else if subpath.is_empty() {
            manifest
                .get("module")
                .and_then(Json::as_str)
                .or_else(|| manifest.get("main").and_then(Json::as_str))?
            .to_owned()
        } else {
            format!("./{subpath}")
        };
        let target = target.strip_prefix("./").unwrap_or(&target).to_owned();
        if target.contains(['\\', '%', '?', '#'])
            || target
                .split('/')
                .any(|part| matches!(part, "" | "." | ".." | "node_modules"))
        {
            return None;
        }
        self.resolve_file(&package_dir.join(target), package_dir)
    }

    fn resolve_file(&self, base: &Path, boundary: &Path) -> Option<PathBuf> {
        let mut candidates = vec![base.to_owned()];
        if base.extension().is_none() {
            candidates.push(base.with_extension("mjs"));
            candidates.push(base.with_extension("js"));
            candidates.push(base.join("index.mjs"));
            candidates.push(base.join("index.js"));
        }
        for candidate in candidates {
            let Ok(file) = candidate.canonicalize() else {
                continue;
            };
            if !file.is_file() || !file.starts_with(boundary) {
                continue;
            }
            if !matches!(
                file.extension().and_then(|ext| ext.to_str()),
                Some("mjs" | "js")
            ) {
                continue;
            }
            if self.inside_root(&file).as_ref() != Some(&file) {
                continue;
            }
            return Some(file);
        }
        None
    }

    fn resolve_module(&mut self, from: &Path, specifier: &str) -> EvalResult<PathBuf> {
        self.spend()?;
        if specifier.starts_with('.') {
            let Some(parent) = from.parent() else { return fail() };
            let package_boundary = parent
                .ancestors()
                .find(|dir| dir.join("package.json").is_file())
                .unwrap_or(parent);
            return self.resolve_file(&parent.join(specifier), package_boundary).ok_or(EvalFailure);
        }
        if specifier == "react" || specifier == "react/jsx-runtime" {
            return fail();
        }
        let Some(importer_dir) = from.parent() else { return fail() };
        let Some((package_dir, _, _)) = self.installed_package(importer_dir, specifier) else {
            return fail();
        };
        self.package_entry(&package_dir, specifier).ok_or(EvalFailure)
    }

    fn parse_module(&mut self, path: &Path) -> EvalResult<Rc<JsModule>> {
        if let Some(module) = self.modules.get(path) {
            return Ok(module.clone());
        }
        if self.modules.len() >= MAX_MODULES {
            return fail();
        }
        self.spend()?;
        let bytes = fs::read(path).map_err(|_| EvalFailure)?;
        if bytes.len() > MAX_MODULE_BYTES {
            return fail();
        }
        let src = String::from_utf8(bytes).map_err(|_| EvalFailure)?;
        let sha256 = format!("{:x}", Sha256::digest(src.as_bytes()));
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_javascript::LANGUAGE.into())
            .map_err(|_| EvalFailure)?;
        let tree = parser.parse(src.as_bytes(), None).ok_or(EvalFailure)?;
        if tree.root_node().has_error() {
            return fail();
        }
        let module = Rc::new(JsModule {
            src: Rc::from(src),
            tree,
            sha256,
        });
        self.modules.insert(path.to_owned(), module.clone());
        Ok(module)
    }

    fn text<'a>(module: &'a JsModule, node: Ast<'_>) -> &'a str {
        node.utf8_text(module.src.as_bytes()).unwrap_or("")
    }

    fn string_literal(module: &JsModule, node: Ast<'_>) -> Option<String> {
        if node.kind() != "string" {
            return None;
        }
        let raw = Self::text(module, node);
        let inner = raw.get(1..raw.len().saturating_sub(1))?;
        unescape_js(inner)
    }

    fn resolve_import_path(&mut self, module_path: &Path, specifier: &str) -> EvalResult<PathBuf> {
        self.resolve_module(module_path, specifier)
    }

    fn export_clause_entries(module: &JsModule, statement: Ast<'_>) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for child in children(statement) {
            if child.kind() != "export_clause" {
                continue;
            }
            for spec in children(child) {
                if spec.kind() != "export_specifier" {
                    continue;
                }
                let Some(name) = field(spec, "name") else { continue };
                let inner = Self::text(module, name).trim_matches(['"', '\'']).to_owned();
                let exported = field(spec, "alias")
                    .map(|alias| Self::text(module, alias).trim_matches(['"', '\'']).to_owned())
                    .unwrap_or_else(|| inner.clone());
                out.push((exported, inner));
            }
        }
        out
    }

    fn resolve_export(
        &mut self,
        path: &Path,
        export_name: &str,
        depth: usize,
    ) -> EvalResult<ExportResolution> {
        self.spend()?;
        if depth >= MAX_DEPTH {
            return fail();
        }
        let module = self.parse_module(path)?;
        let root = module.tree.root_node();
        let mut star = Vec::new();
        for statement in children(root) {
            if statement.kind() != "export_statement" {
                continue;
            }
            let source = field(statement, "source")
                .and_then(|source| Self::string_literal(&module, source));
            if let Some(specifier) = source.clone() {
                let entries = Self::export_clause_entries(&module, statement);
                if entries.is_empty() {
                    if Self::text(&module, statement).trim_start().starts_with("export *") {
                        star.push(specifier);
                    }
                    continue;
                }
                for (exported, inner) in entries {
                    if exported == export_name {
                        let target = self.resolve_import_path(path, &specifier)?;
                        return self.resolve_export(&target, &inner, depth + 1);
                    }
                }
                continue;
            }
            if let Some(declaration) = field(statement, "declaration") {
                for name in declaration_names(&module, declaration) {
                    if name == export_name {
                        return Ok(ExportResolution::Local(path.to_owned(), name));
                    }
                }
                let is_default = children(statement)
                    .iter()
                    .any(|child| child.kind() == "default")
                    || Self::text(&module, statement).trim_start().starts_with("export default");
                if is_default && export_name == "default" {
                    return Ok(ExportResolution::Local(path.to_owned(), "default".into()));
                }
                continue;
            }
            let entries = Self::export_clause_entries(&module, statement);
            for (exported, inner) in entries {
                if exported == export_name {
                    return Ok(ExportResolution::Local(path.to_owned(), inner));
                }
            }
            if export_name == "default"
                && Self::text(&module, statement).trim_start().starts_with("export default")
            {
                return Ok(ExportResolution::Local(path.to_owned(), "default".into()));
            }
        }
        for specifier in star {
            if export_name == "default" {
                continue;
            }
            if let Ok(target) = self.resolve_import_path(path, &specifier)
                && let Ok(found) = self.resolve_export(&target, export_name, depth + 1)
            {
                return Ok(found);
            }
        }
        fail()
    }

    fn exported_value(&mut self, path: &Path, name: &str) -> EvalResult<JValue> {
        let scope = self.module_scope(path)?;
        scope.get(name).ok_or(EvalFailure)
    }
}

fn declaration_names(module: &JsModule, declaration: Ast<'_>) -> Vec<String> {
    match declaration.kind() {
        "function_declaration" | "class_declaration" => field(declaration, "name")
            .map(|name| PackageEvaluator::text(module, name).to_owned())
            .into_iter()
            .collect(),
        "lexical_declaration" | "variable_declaration" => children(declaration)
            .into_iter()
            .filter(|child| child.kind() == "variable_declarator")
            .filter_map(|child| field(child, "name"))
            .filter(|name| name.kind() == "identifier")
            .map(|name| PackageEvaluator::text(module, name).to_owned())
            .collect(),
        _ => Vec::new(),
    }
}

fn unescape_js(input: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'v' => out.push('\u{b}'),
            '0' => out.push('\0'),
            '\\' => out.push('\\'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            '`' => out.push('`'),
            '$' => out.push('$'),
            'x' => {
                let hex = chars.next()?.to_digit(16)? * 16 + chars.next()?.to_digit(16)?;
                out.push(char::from_u32(hex)?);
            }
            'u' => {
                let mut value = 0u32;
                for _ in 0..4 {
                    value = value * 16 + chars.next()?.to_digit(16)?;
                }
                out.push(char::from_u32(value)?);
            }
            other => out.push(other),
        }
    }
    Some(out)
}
