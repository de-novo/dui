//! Parameterless literal messages from a declared Paraglide namespace.
//!
//! The binding is the documented local script
//! `paraglide-js compile --project <dir> --outdir <dir> --strategy localStorage baseLocale --emit-ts-declarations`,
//! `project.inlang/settings.json` (`baseLocale`, `locales`, one pinned message-format module,
//! and a single `plugin.inlang.messageFormat.pathPattern`), and a namespace re-export of that
//! outdir's `messages.js`. Callers use a dotted literal, as in `labels["shelf.closed"]()`.
//!
//! JSON catalogs are the message source. This module does not run the compiler, project
//! code, or a plugin. Generated JavaScript and declarations may be present or absent; their
//! bytes are provenance only.
//!
//! Official calls pass inputs first and a locale option second:
//! `labels["shelf.closed"]({}, { locale: "nl" })`. A `locale` field on the inputs
//! object is message data. A parameter, block binding, or destructuring pattern that
//! shadows the namespace keeps that call opaque.

use crate::{
    Files, literal,
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path},
};

mod trace;
pub use trace::trace_message_source;

pub(crate) struct Catalog {
    paths: BTreeMap<String, String>,
    base: String,
    locales: Vec<String>,
    messages: BTreeMap<String, BTreeMap<String, String>>,
    declared: String,
    major_only: bool,
    pub files: BTreeMap<String, String>,
}

/// Resolve one catalog call for a factory field or a projected static call.
///
/// `None` means the parent is not a call on this namespace, so the caller keeps its own
/// expression. A missing key, unknown locale, parameter, or optional chain returns an
/// opaque expression and stays a present value.
pub(crate) fn lower_literal_message(
    catalog: Option<&Catalog>,
    files: &Files,
    file: &File,
    value: tree_sitter::Node<'_>,
    slots: &[m::Slot],
) -> Option<m::Expr> {
    let catalog = catalog?;
    match classify(catalog, files, file, unwrap_expr(value), slots) {
        Outcome::Skip => None,
        Outcome::Value(expr) | Outcome::Opaque(expr) => Some(expr),
    }
}

/// Resolve a factory-field or text parent when that parent is one catalog call.
pub(crate) fn resolve_message_parent(
    catalog: &Catalog,
    files: &Files,
    file: &File,
    parent: tree_sitter::Node<'_>,
    slots: &[m::Slot],
) -> Option<m::Expr> {
    lower_literal_message(Some(catalog), files, file, parent, slots)
}

impl Catalog {
    /// Only consider package manifests that own a reachable messages module reference.
    pub(crate) fn reachable(project: &Path, files: &Files) -> Vec<Self> {
        let mut packages = BTreeSet::from([std::path::PathBuf::new()]);
        for file in files.values() {
            if !file.src.contains("/messages.js") {
                continue;
            }
            let Some(parent) = Path::new(&file.path).parent() else {
                continue;
            };
            if let Some(owner) = parent
                .ancestors()
                .find(|dir| project.join(dir).join("package.json").is_file())
            {
                packages.insert(owner.to_owned());
            }
        }
        packages
            .into_iter()
            .filter_map(|owner| {
                let package = project.join(&owner).canonicalize().ok()?;
                if !package.starts_with(project.canonicalize().ok()?) {
                    return None;
                }
                let mut catalog = Self::load(&package)?;
                if !owner.as_os_str().is_empty() {
                    catalog.declared = owner.join(&catalog.declared).to_str()?.replace('\\', "/");
                    for path in catalog.paths.values_mut() {
                        *path = owner.join(&*path).to_str()?.replace('\\', "/");
                    }
                    catalog.files = catalog
                        .files
                        .into_iter()
                        .map(|(path, hash)| {
                            (owner.join(path).to_string_lossy().replace('\\', "/"), hash)
                        })
                        .collect();
                }
                Some(catalog)
            })
            .collect()
    }

    pub(crate) fn for_file<'a>(
        catalogs: &'a [Self],
        files: &Files,
        file: &File,
    ) -> Option<&'a Self> {
        if let [single] = catalogs {
            return single.applies(files, file).then_some(single);
        }
        let mut matching = catalogs.iter().filter(|catalog| {
            calls_in(file.tree.root_node())
                .any(|node| matches!(catalog.bind(files, file, node), Bind::Declared))
        });
        let first = matching.next()?;
        matching.next().is_none().then_some(first)
    }

    pub(crate) fn load(project: &Path) -> Option<Self> {
        let root = project.canonicalize().ok()?;
        let (package_path, package_bytes) = read_bytes(&root, "package.json", 1 << 16)?;
        let package: Value = serde_json::from_slice(&package_bytes).ok()?;
        let scripts = package.get("scripts")?.as_object()?;
        let mut command = None;
        for value in scripts.values() {
            let Some(text) = value.as_str() else {
                continue;
            };
            let Some(found) = compile_command(text) else {
                continue;
            };
            if command.replace(found).is_some() {
                return None;
            }
        }
        let (project_dir, outdir) = command?;
        if Path::new(&project_dir)
            .file_name()
            .and_then(|name| name.to_str())
            != Some("project.inlang")
        {
            return None;
        }
        let settings_rel = format!("{project_dir}/settings.json");
        let (settings_path, settings_bytes) = read_bytes(&root, &settings_rel, 1 << 16)?;
        let settings: Value = serde_json::from_slice(&settings_bytes).ok()?;
        let (base, locales, pattern) = accepted_settings(&settings)?;
        let declared = format!("{outdir}/messages.js");
        let mut files = BTreeMap::from([
            (package_path, hex(&package_bytes)),
            (settings_path, hex(&settings_bytes)),
        ]);
        for name in ["messages.js", "messages.d.ts"] {
            let relative = format!("{outdir}/{name}");
            if let Some((path, bytes)) = read_bytes(&root, &relative, 2 << 20) {
                files.insert(path, hex(&bytes));
            }
        }
        let mut paths = BTreeMap::new();
        let mut messages = BTreeMap::new();
        let mut total = 0usize;
        for locale in &locales {
            let Some(relative) = catalog_file(&project_dir, &pattern, locale) else {
                return None;
            };
            let Some((path, bytes)) = read_bytes(&root, &relative, 2 << 20) else {
                continue;
            };
            total = total.saturating_add(bytes.len());
            if total > 8 << 20 {
                return None;
            }
            paths.insert(locale.clone(), relative);
            files.insert(path, hex(&bytes));
            let Ok(Value::Object(json)) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            messages.insert(locale.clone(), plain_messages(&json));
        }
        Some(Self {
            paths,
            base,
            locales,
            messages,
            declared,
            major_only: settings["modules"][0]
                .as_str()
                .is_some_and(|s| s.ends_with("@4/dist/index.js")),
            files,
        })
    }

    pub(crate) fn applies(&self, files: &Files, file: &File) -> bool {
        calls_in(file.tree.root_node())
            .any(|node| !matches!(self.bind(files, file, node), Bind::None))
    }

    pub(crate) fn component_calls<'tree>(
        &self,
        files: &Files,
        file: &File,
        function: tree_sitter::Node<'tree>,
        factory_calls: impl Iterator<Item = tree_sitter::Node<'tree>>,
    ) -> Vec<tree_sitter::Node<'tree>> {
        let mut seen = BTreeSet::new();
        calls_in(function)
            .chain(factory_calls)
            .filter(|&node| {
                !matches!(self.bind(files, file, node), Bind::None) && seen.insert(node.id())
            })
            .collect()
    }

    pub(crate) fn declares(
        &self,
        files: &Files,
        file: &File,
        calls: &[tree_sitter::Node<'_>],
    ) -> bool {
        calls
            .iter()
            .any(|&node| matches!(self.bind(files, file, node), Bind::Declared))
    }

    pub fn slot(&self, file: &File, function: tree_sitter::Node<'_>, id: &str) -> m::Slot {
        m::Slot {
            id: format!("{id}.$previewLocale"),
            name: "$previewLocale".into(),
            kind: m::SlotKind::Context,
            ty: m::TypeRef::String,
            optional: true,
            initial: Some(m::Expr::Literal {
                value: self.base.clone().into(),
            }),
            first_visit: None,
            measurement: None,
            source: Some(
                "Static preview locale from project.inlang/settings.json#/baseLocale; localStorage is runtime state. Supply the request locale to override."
                    .into(),
            ),
            origin: m::Origin::Inferred,
            location: file.loc(function),
        }
    }

    pub fn diagnostics(
        &self,
        files: &Files,
        file: &File,
        function: tree_sitter::Node<'_>,
        calls: &[tree_sitter::Node<'_>],
        slots: &[m::Slot],
        diagnostics: &mut Vec<m::Diagnostic>,
    ) {
        let mut runtime = false;
        for &node in calls {
            match classify(self, files, file, node, slots) {
                Outcome::Skip => {}
                Outcome::Value(expr) => runtime |= uses_preview_slot(&expr),
                Outcome::Opaque(m::Expr::Opaque { text, .. }) => {
                    match self.bind(files, file, node) {
                        Bind::Declared => {
                            runtime = true;
                            diagnostics.push(m::Diagnostic {
                                code: "unresolved-translation".into(),
                                message: text,
                                location: Some(file.loc(node)),
                            });
                        }
                        Bind::Other | Bind::Ambiguous => {
                            diagnostics.push(m::Diagnostic {
                                code: "unresolved-translation".into(),
                                message: text,
                                location: Some(file.loc(node)),
                            });
                        }
                        Bind::None | Bind::Shadowed => {}
                    }
                }
                Outcome::Opaque(_) => {}
            }
        }
        if self.major_only && !calls.is_empty() {
            diagnostics.push(m::Diagnostic {
                code: "static-catalog-preview".into(),
                message: "Plain message values come from local JSON. The configured plugin specifies major version 4 and its exact runtime build is unknown.".into(),
                location: Some(file.loc(function)),
            });
        }
        if runtime {
            diagnostics.push(m::Diagnostic {
                code: "unresolved-translation".into(),
                message: format!(
                    "Static translation preview uses baseLocale {}; the localStorage runtime locale is unresolved.",
                    self.base
                ),
                location: Some(file.loc(function)),
            });
        }
    }

    fn bind(&self, files: &Files, file: &File, call: tree_sitter::Node<'_>) -> Bind {
        let Some(ident) = namespace_ident(call) else {
            return Bind::None;
        };
        let local = file.text(ident);
        let resolved = namespace_bind(files, file, local, self.declared.as_str(), 0);
        if matches!(resolved, Bind::None) {
            return Bind::None;
        }
        if name_is_shadowed(file, ident, local) {
            return Bind::Shadowed;
        }
        resolved
    }

    fn translations(&self, key: &str) -> Map<String, Value> {
        let mut values = Map::new();
        for locale in &self.locales {
            if let Some(text) = self.messages.get(locale).and_then(|entry| entry.get(key)) {
                values.insert(locale.clone(), text.clone().into());
            }
        }
        values
    }
}

fn calls_in(root: tree_sitter::Node<'_>) -> impl Iterator<Item = tree_sitter::Node<'_>> {
    let mut pending = vec![root];
    std::iter::from_fn(move || {
        while let Some(node) = pending.pop() {
            pending.extend(children(node));
            if node.kind() == "call_expression" {
                return Some(node);
            }
        }
        None
    })
}

enum Outcome {
    Skip,
    Value(m::Expr),
    Opaque(m::Expr),
}

enum Bind {
    None,
    Declared,
    Other,
    Ambiguous,
    Shadowed,
}

fn classify(
    catalog: &Catalog,
    files: &Files,
    file: &File,
    call: tree_sitter::Node<'_>,
    slots: &[m::Slot],
) -> Outcome {
    if call.kind() != "call_expression" || field(call, "optional_chain").is_some() {
        return Outcome::Skip;
    }
    let bind = catalog.bind(files, file, call);
    if matches!(bind, Bind::None) {
        return Outcome::Skip;
    }
    let source = file.text(call).to_owned();
    if !matches!(bind, Bind::Declared) {
        return Outcome::Opaque(opaque(source));
    }
    if optional_call(call) {
        return Outcome::Opaque(opaque("Unresolved translation: optional chain".into()));
    }
    let Some(key) = literal_index(file, call) else {
        return Outcome::Opaque(opaque("Unresolved translation: dynamic key".into()));
    };
    let args = field(call, "arguments").map(children).unwrap_or_default();
    if args.is_empty() {
        let Some(slot) = preview_slot(slots) else {
            return Outcome::Opaque(opaque(
                "Unresolved translation: preview locale is unavailable".into(),
            ));
        };
        let values = catalog.translations(&key);
        if values.is_empty() {
            return Outcome::Opaque(opaque(format!("Unresolved translation: {key}")));
        }
        return Outcome::Value(m::Expr::Index {
            object: Box::new(m::Expr::Literal {
                value: Value::Object(values),
            }),
            key: Box::new(m::Expr::Slot {
                slot: slot.id.clone(),
                path: vec![],
            }),
        });
    }
    let Some(locale) = options_locale(file, &args) else {
        return Outcome::Opaque(opaque(format!("Unresolved translation: {key}")));
    };
    if !catalog.locales.iter().any(|item| item == &locale) {
        return Outcome::Opaque(opaque(format!(
            "Unresolved translation: unknown locale {locale}"
        )));
    }
    let Some(text) = catalog
        .messages
        .get(&locale)
        .and_then(|entry| entry.get(&key))
    else {
        return Outcome::Opaque(opaque(format!("Unresolved translation: {key}")));
    };
    Outcome::Value(m::Expr::Literal {
        value: text.clone().into(),
    })
}

fn uses_preview_slot(expr: &m::Expr) -> bool {
    if let m::Expr::Index { key, .. } = expr {
        return matches!(key.as_ref(), m::Expr::Slot { .. });
    }
    false
}

fn opaque(text: String) -> m::Expr {
    m::Expr::Opaque {
        text,
        reads: vec![],
    }
}

fn preview_slot(slots: &[m::Slot]) -> Option<&m::Slot> {
    slots.iter().find(|slot| {
        slot.name == "$previewLocale"
            && slot.origin == m::Origin::Inferred
            && slot
                .source
                .as_deref()
                .is_some_and(|text| text.contains("settings.json#/baseLocale"))
    })
}

fn optional_call(call: tree_sitter::Node<'_>) -> bool {
    if token_kind(call, "?.") {
        return true;
    }
    field(call, "function")
        .map(unwrap_expr)
        .is_some_and(|function| field(function, "optional_chain").is_some())
}

fn token_kind(node: tree_sitter::Node<'_>, kind: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| child.kind() == kind)
}

fn namespace_ident(call: tree_sitter::Node<'_>) -> Option<tree_sitter::Node<'_>> {
    let function = unwrap_expr(field(call, "function")?);
    if function.kind() != "subscript_expression" {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    (object.kind() == "identifier").then_some(object)
}

fn name_is_shadowed(file: &File, ident: tree_sitter::Node<'_>, name: &str) -> bool {
    let mut scope = ident.parent();
    while let Some(node) = scope {
        if scope_shadows(file, node, name) {
            return true;
        }
        scope = node.parent();
    }
    false
}

fn scope_shadows(file: &File, node: tree_sitter::Node<'_>, name: &str) -> bool {
    match node.kind() {
        "arrow_function"
        | "function_declaration"
        | "function_expression"
        | "generator_function"
        | "generator_function_declaration"
        | "method_definition" => function_shadows(file, node, name),
        "statement_block" => children(node)
            .iter()
            .any(|stmt| declaration_binds(file, *stmt, name)),
        _ => false,
    }
}

fn function_shadows(file: &File, node: tree_sitter::Node<'_>, name: &str) -> bool {
    if field(node, "name").is_some_and(|id| id.kind() == "identifier" && file.text(id) == name) {
        return true;
    }
    if field(node, "parameter").is_some_and(|pattern| pattern_binds(file, pattern, name)) {
        return true;
    }
    field(node, "parameters").is_some_and(|pattern| pattern_binds(file, pattern, name))
}

fn declaration_binds(file: &File, node: tree_sitter::Node<'_>, name: &str) -> bool {
    match node.kind() {
        "lexical_declaration" | "variable_declaration" => children(node).iter().any(|decl| {
            decl.kind() == "variable_declarator"
                && field(*decl, "name").is_some_and(|pattern| pattern_binds(file, pattern, name))
        }),
        "function_declaration" | "class_declaration" | "generator_function_declaration" => {
            field(node, "name").is_some_and(|id| id.kind() == "identifier" && file.text(id) == name)
        }
        _ => false,
    }
}

fn pattern_binds(file: &File, pattern: tree_sitter::Node<'_>, name: &str) -> bool {
    match pattern.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => file.text(pattern) == name,
        "rest_pattern" | "formal_parameters" | "object_pattern" | "array_pattern" => {
            children(pattern)
                .iter()
                .any(|child| pattern_binds(file, *child, name))
        }
        "assignment_pattern" | "object_assignment_pattern" => {
            field(pattern, "left").is_some_and(|left| pattern_binds(file, left, name))
        }
        "pair_pattern" => {
            field(pattern, "value").is_some_and(|value| pattern_binds(file, value, name))
        }
        "required_parameter" | "optional_parameter" => {
            field(pattern, "pattern").is_some_and(|item| pattern_binds(file, item, name))
                || field(pattern, "name").is_some_and(|item| pattern_binds(file, item, name))
        }
        _ => false,
    }
}

fn literal_index(file: &File, call: tree_sitter::Node<'_>) -> Option<String> {
    let function = field(call, "function")?;
    let index = unwrap_expr(field(function, "index")?);
    literal(file, index)?.as_str().map(str::to_owned)
}

fn options_locale(file: &File, args: &[tree_sitter::Node<'_>]) -> Option<String> {
    let [inputs, options] = args else {
        return None;
    };
    if !closed_empty_object(*inputs) {
        return None;
    }
    explicit_locale(file, *options)
}

fn closed_empty_object(node: tree_sitter::Node<'_>) -> bool {
    let node = unwrap_expr(node);
    node.kind() == "object" && children(node).is_empty()
}

fn explicit_locale(file: &File, argument: tree_sitter::Node<'_>) -> Option<String> {
    let argument = unwrap_expr(argument);
    if argument.kind() != "object" {
        return None;
    }
    let mut locale = None;
    for child in children(argument) {
        if child.kind() != "pair" {
            return None;
        }
        if crate::render::object_key(file, field(child, "key")?)? != "locale" {
            return None;
        }
        if locale.is_some() {
            return None;
        }
        locale = literal(file, field(child, "value")?)?
            .as_str()
            .map(str::to_owned);
    }
    locale
}

fn namespace_bind(files: &Files, file: &File, local: &str, declared: &str, depth: usize) -> Bind {
    if depth > 8 {
        return Bind::Ambiguous;
    }
    let Some((specifier, export)) = import_binding(file, local) else {
        return Bind::None;
    };
    if export == "*" {
        return messages_bind(file.path.as_str(), specifier, declared);
    }
    let Some((module, _)) = file.bindings.get(local) else {
        return Bind::None;
    };
    let Some(target) = files.get(module.as_str()) else {
        return Bind::None;
    };
    if target.path == file.path {
        return Bind::None;
    }
    match namespace_specifiers(target, export) {
        Specifiers::None => Bind::None,
        Specifiers::Ambiguous => Bind::Ambiguous,
        Specifiers::One(target_spec) => messages_bind(target.path.as_str(), target_spec, declared),
    }
}

fn messages_bind(from: &str, specifier: &str, declared: &str) -> Bind {
    let Some(path) = join_specifier(from, specifier) else {
        return Bind::None;
    };
    if path != declared && !path.ends_with("/messages.js") {
        return Bind::None;
    }
    if path == declared {
        Bind::Declared
    } else if path.ends_with("/messages.js") {
        Bind::Other
    } else {
        Bind::None
    }
}

enum Specifiers<'a> {
    None,
    One(&'a str),
    Ambiguous,
}

fn namespace_specifiers<'a>(file: &'a File, export: &str) -> Specifiers<'a> {
    let mut found = None;
    for statement in children(file.tree.root_node()) {
        if statement.kind() != "export_statement" {
            continue;
        }
        let Some((name, specifier)) = star_as(file, statement) else {
            continue;
        };
        if name != export {
            continue;
        }
        if found.replace(specifier).is_some() {
            return Specifiers::Ambiguous;
        }
    }
    found.map_or(Specifiers::None, Specifiers::One)
}

fn star_as<'a>(file: &'a File, statement: tree_sitter::Node<'a>) -> Option<(&'a str, &'a str)> {
    let source = field(statement, "source")?;
    let specifier = unquote(file.text(source))?;
    let namespace = children(statement)
        .into_iter()
        .find(|node| node.kind() == "namespace_export")?;
    let name = children(namespace)
        .into_iter()
        .find(|node| node.kind() == "identifier")?;
    Some((file.text(name), specifier))
}

fn import_binding<'a>(file: &'a File, local: &str) -> Option<(&'a str, &'a str)> {
    for statement in children(file.tree.root_node()) {
        if statement.kind() != "import_statement" {
            continue;
        }
        let Some(source) = field(statement, "source").or_else(|| {
            children(statement)
                .into_iter()
                .find(|node| node.kind() == "string")
        }) else {
            continue;
        };
        let Some(specifier) = unquote(file.text(source)) else {
            continue;
        };
        for clause in children(statement)
            .into_iter()
            .filter(|node| node.kind() == "import_clause")
            .flat_map(children)
        {
            match clause.kind() {
                "namespace_import" => {
                    let Some(alias) = first(clause) else {
                        continue;
                    };
                    if file.text(alias) == local {
                        return Some((specifier, "*"));
                    }
                }
                "named_imports" => {
                    for imported in children(clause) {
                        if imported.kind() != "import_specifier" {
                            continue;
                        }
                        let Some(name) = file.name(imported, "name") else {
                            continue;
                        };
                        let alias = file.name(imported, "alias").unwrap_or(name);
                        if alias == local {
                            return Some((specifier, name));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn compile_command(value: &str) -> Option<(String, String)> {
    if value.contains([
        '"', '\'', '`', '$', ';', '|', '&', '>', '<', '\\', '\n', '\r',
    ]) {
        return None;
    }
    let tokens: Vec<&str> = value.split_whitespace().collect();
    let [
        bin,
        "compile",
        "--project",
        project,
        "--outdir",
        outdir,
        "--strategy",
        "localStorage",
        "baseLocale",
        "--emit-ts-declarations",
        artifact_flags @ ..,
    ] = tokens.as_slice()
    else {
        return None;
    };
    if *bin != "paraglide-js"
        || artifact_flags
            .iter()
            .any(|flag| !matches!(*flag, "--no-emit-readme" | "--no-emit-prettier-ignore"))
    {
        return None;
    }
    Some((project_path(project)?, project_path(outdir)?))
}

fn accepted_settings(settings: &Value) -> Option<(String, Vec<String>, String)> {
    let object = settings.as_object()?;
    if object.keys().any(|key| {
        !matches!(
            key.as_str(),
            "$schema" | "baseLocale" | "locales" | "modules" | "plugin.inlang.messageFormat"
        )
    }) {
        return None;
    }
    let base = object.get("baseLocale")?.as_str()?;
    if !locale_token(base) {
        return None;
    }
    let listed = object.get("locales")?.as_array()?;
    if listed.is_empty() || listed.len() > 32 {
        return None;
    }
    let mut locales = Vec::new();
    for locale in listed {
        let locale = locale.as_str()?;
        if !locale_token(locale) || locales.iter().any(|seen| seen == locale) {
            return None;
        }
        locales.push(locale.to_owned());
    }
    if !locales.iter().any(|locale| locale == base) {
        return None;
    }
    let modules = object.get("modules")?.as_array()?;
    let [module] = modules.as_slice() else {
        return None;
    };
    if !message_format_module(module.as_str()?) {
        return None;
    }
    let plugin = object.get("plugin.inlang.messageFormat")?.as_object()?;
    if plugin.len() != 1 {
        return None;
    }
    let pattern = plugin.get("pathPattern")?.as_str()?;
    if pattern.matches("{locale}").count() != 1
        || pattern.contains("{languageTag}")
        || !pattern.ends_with(".json")
    {
        return None;
    }
    project_path(&pattern.replace("{locale}", "en"))?;
    Some((base.to_owned(), locales, pattern.to_owned()))
}

fn message_format_module(value: &str) -> bool {
    let Some(rest) =
        value.strip_prefix("https://cdn.jsdelivr.net/npm/@inlang/plugin-message-format@")
    else {
        return false;
    };
    let Some(version) = rest.strip_suffix("/dist/index.js") else {
        return false;
    };
    if version == "4" {
        return true;
    }
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

fn plain_messages(json: &Map<String, Value>) -> BTreeMap<String, String> {
    json.iter()
        .filter_map(|(key, value)| {
            let text = value.as_str()?;
            if key.is_empty() || key.len() > 256 || text.contains(['{', '}']) {
                return None;
            }
            Some((key.clone(), text.to_owned()))
        })
        .collect()
}

fn locale_token(locale: &str) -> bool {
    !locale.is_empty()
        && locale.len() <= 32
        && locale
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn project_path(token: &str) -> Option<String> {
    let token = token.strip_prefix("./").unwrap_or(token);
    if token.is_empty()
        || token.starts_with('/')
        || token.contains('\\')
        || token
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    Some(token.to_owned())
}

fn catalog_file(project_dir: &str, pattern: &str, locale: &str) -> Option<String> {
    let relative = project_path(&pattern.replace("{locale}", locale))?;
    match Path::new(project_dir)
        .parent()
        .and_then(|path| path.to_str())
    {
        Some(parent) if !parent.is_empty() => Some(format!("{parent}/{relative}")),
        _ => Some(relative),
    }
}

fn join_specifier(from: &str, specifier: &str) -> Option<String> {
    if !specifier.starts_with('.') {
        return None;
    }
    let mut parts: Vec<&str> = Path::new(from)
        .parent()?
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => part.to_str(),
            Component::CurDir
            | Component::ParentDir
            | Component::RootDir
            | Component::Prefix(_) => None,
        })
        .collect();
    for component in Path::new(specifier).components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => parts.push(part.to_str()?),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}

fn unquote(text: &str) -> Option<&str> {
    let open = text.chars().next()?;
    if open != '"' && open != '\'' {
        return None;
    }
    let inner = text.get(1..text.len().checked_sub(1)?)?;
    if !text.ends_with(open) || inner.contains(['\\', '\n', '\r', open]) {
        return None;
    }
    Some(inner)
}

fn read_bytes(root: &Path, relative: &str, limit: u64) -> Option<(String, Vec<u8>)> {
    let relative_path = Path::new(relative);
    if relative_path
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return None;
    }
    let path = root.join(relative_path).canonicalize().ok()?;
    let relative_path = path.strip_prefix(root).ok()?;
    if relative_path
        .components()
        .any(|component| component.as_os_str() == "node_modules")
        || !path.is_file()
        || fs::metadata(&path).ok()?.len() > limit
    {
        return None;
    }
    let relative = relative_path.to_str()?.replace('\\', "/");
    let bytes = fs::read(&path).ok()?;
    (bytes.len() as u64 <= limit).then_some((relative, bytes))
}

fn hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
