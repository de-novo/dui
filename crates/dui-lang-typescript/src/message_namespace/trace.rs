//! Read-only evidence for one mapped JSX message. Never infer the request locale.
use super::{
    Bind, Catalog, Outcome, calls_in, classify, hex, import_binding, literal_index,
    namespace_ident, optional_call, options_locale, read_bytes, star_as, token_kind,
};
use crate::{
    Files,
    syntax::{self, File, children, field},
};
use dui_core::source_model as m;
use serde_json::{Value, json};
use std::{collections::BTreeMap, ops::Range, path::Path, sync::Arc};
use tree_sitter::{Node, Parser};

type Proof<T> = Result<T, &'static str>;

/// Prove a catalog string against the saved model and current files. Successful
/// traces still have incomplete coverage and grant no authority to edit.
pub fn trace_message_source(
    project: &Path,
    model: &m::SourceModel,
    node: &str,
    locale: &str,
    preview: Option<&str>,
) -> Proof<Value> {
    if locale.is_empty() {
        return Err("explicit locale required");
    }
    m::validate(model).map_err(|_| "invalid source model")?;
    let (text, slots) = selected_text(model, node)?;
    if !text.location.file.ends_with(".tsx") {
        return Err("expected a TSX text node");
    }
    let root = project.canonicalize().map_err(|_| "missing project")?;
    let files = mapped_files(&root, model)?;
    let file = files.get(&text.location.file).ok_or("missing mapped TSX")?;
    let call = calls_in(file.tree.root_node())
        .find(|&call| {
            call.start_byte() == text.location.start as usize && file.loc(call) == text.location
        })
        .filter(|call| call.parent().is_some_and(|p| p.kind() == "jsx_expression"))
        .ok_or("expected a direct JSX message call")?;
    let catalogs = Catalog::reachable(&root, &files);
    let catalog = Catalog::for_file(&catalogs, &files, file).ok_or("unproven catalog binding")?;
    let key = proven_call(catalog, &files, file, call, locale)?;
    if !catalog.locales.iter().any(|item| item == locale) {
        return Err("unknown locale");
    }
    let path = catalog.paths.get(locale).ok_or("missing locale catalog")?;
    let source = catalog_source(&root, model, catalog, path)?;
    let range = fields(&source)?.remove(&key).ok_or("missing message key")?;
    let before: String =
        serde_json::from_str(&source[range.clone()]).map_err(|_| "message is not a string")?;
    if catalog
        .messages
        .get(locale)
        .and_then(|entries| entries.get(&key))
        != Some(&before)
    {
        return Err("interpolated or unsupported message");
    }
    if !matches!(classify(catalog, &files, file, call, slots), Outcome::Value(expr) if text.parts == std::slice::from_ref(&expr))
    {
        return Err("mapped text disagrees with catalog");
    }
    if preview.is_some_and(|value| value.contains(['{', '}'])) {
        return Err("interpolated preview is unsupported");
    }
    let mut sites = Vec::new();
    for source_file in files.values() {
        for site in calls_in(source_file.tree.root_node()) {
            if literal_index(source_file, site).as_ref() == Some(&key)
                && proven_call(catalog, &files, source_file, site, locale).is_ok()
            {
                sites.push(source_file.loc(site));
            }
        }
    }
    sites.sort_by(|a, b| (&a.file, a.start).cmp(&(&b.file, b.start)));
    let mut blockers = vec!["incomplete-coverage"];
    if sites.len() > 1 {
        blockers.push("known-reuse");
    }
    let location =
        syntax::location_from_byte_range(path, &source, range.start as u32, range.end as u32);
    let mut report = json!({
        "status":"resolved", "node":node, "locale":locale, "key":key,
        "call":{"location":text.location,"sha256":file.sha256},
        "catalog":{"location":location,"sha256":catalog.files[path],"value":before},
        "impact":{"knownUseSites":sites,"coverage":"incomplete","knownReuse":sites.len()>1},
        "application":"blocked", "blockers":blockers,
    });
    if let Some(after) = preview {
        report["preview"] = json!({"before":before,"after":after});
    }
    Ok(report)
}

fn selected_text<'a>(model: &'a m::SourceModel, id: &str) -> Proof<(&'a m::Text, &'a [m::Slot])> {
    let mut found = None;
    for component in &model.components {
        let mut pending = vec![&component.root];
        while let Some(node) = pending.pop() {
            if node.id() == id {
                let m::Node::Text(text) = node else {
                    return Err("expected a mapped text node");
                };
                if found.replace((text, component.slots.as_slice())).is_some() {
                    return Err("ambiguous text node");
                }
            }
            pending.extend(node.children());
        }
    }
    found.ok_or("unknown text node")
}

// Reparse only mapped authored sources. A named import needs both the
// resolver's current target and a matching edge in the saved model.
fn mapped_files(root: &Path, model: &m::SourceModel) -> Proof<Files> {
    let mut parser = Parser::new();
    let mut files = Files::new();
    let mut packages = crate::workspace_package::WorkspacePackages::default();
    for meta in &model.files {
        if meta.language != m::Language::Typescript
            || !(meta.path.ends_with(".tsx") || meta.path.ends_with(".ts"))
            || meta.path.split('/').any(|part| part == "node_modules")
        {
            continue;
        }
        let (path, bytes) =
            read_bytes(root, &meta.path, 2 << 20).ok_or("unavailable mapped source")?;
        if path != meta.path || hex(&bytes) != meta.sha256 {
            return Err("stale mapped source");
        }
        let mut file = syntax::parse_file(
            &path,
            String::from_utf8(bytes).map_err(|_| "invalid UTF-8")?,
            &mut parser,
        )
        .map_err(|_| "source parse failed")?;
        file.sha256.clone_from(&meta.sha256);
        for call in calls_in(file.tree.root_node()) {
            let Some(ident) = namespace_ident(call) else {
                continue;
            };
            let local = file.text(ident);
            if file.bindings.contains_key(local) {
                continue;
            }
            if let Some((request, export)) = import_binding(&file, local)
                && export != "*"
                && let Some(target) = syntax::message_import(root, &path, request, &mut packages)
                && meta.imports.contains(&target)
            {
                file.bindings
                    .insert(local.to_owned(), (target, export.to_owned()));
            }
        }
        files.insert(path, Arc::new(file));
    }
    Ok(files)
}

fn proven_call(
    catalog: &Catalog,
    files: &Files,
    file: &File,
    call: Node<'_>,
    locale: &str,
) -> Proof<String> {
    let ident = namespace_ident(call).ok_or("expected namespace access")?;
    let local = file.text(ident);
    if file.tree.root_node().has_error()
        || !matches!(catalog.bind(files, file, call), Bind::Declared)
        || crate::initial_media_query::import_is_shadowed(file, ident, local)
        || !value_import(files, file, local)
    {
        return Err("shadowed or unproven namespace");
    }
    if optional_call(call) || field(call, "optional_chain").is_some() {
        return Err("optional message call");
    }
    let args = field(call, "arguments")
        .filter(|n| n.kind() == "arguments")
        .ok_or("expected arguments")?;
    let args = children(args);
    if !args.is_empty() && options_locale(file, &args).as_deref() != Some(locale) {
        return Err("message arguments or locale conflict");
    }
    literal_index(file, call).ok_or("dynamic message key")
}

// The preview extractor tolerates incomplete programs. A trace additionally
// needs exactly one runtime import, with no competing module declaration.
fn value_import(files: &Files, file: &File, local: &str) -> bool {
    let mut count = 0;
    for stmt in children(file.tree.root_node())
        .into_iter()
        .filter(|s| s.kind() == "import_statement")
    {
        for clause in children(stmt)
            .into_iter()
            .filter(|s| s.kind() == "import_clause")
            .flat_map(children)
        {
            let names = match clause.kind() {
                "named_imports" | "namespace_import" => children(clause),
                _ => vec![clause],
            };
            for name in names {
                if file
                    .name(name, "alias")
                    .or_else(|| file.name(name, "name"))
                    .unwrap_or(file.text(name))
                    == local
                {
                    if token_kind(stmt, "type") || token_kind(name, "type") {
                        return false;
                    }
                    count += 1;
                }
            }
        }
    }
    if count != 1 {
        return false;
    }
    if let Some((module, export)) = file.bindings.get(local) {
        let Some(target) = files.get(module) else {
            return false;
        };
        return !target.tree.root_node().has_error()
            && children(target.tree.root_node()).into_iter().any(|stmt| {
                stmt.kind() == "export_statement"
                    && !token_kind(stmt, "type")
                    && star_as(target, stmt).is_some_and(|(name, _)| name == export)
            });
    }
    true
}

fn catalog_source(
    root: &Path,
    model: &m::SourceModel,
    catalog: &Catalog,
    selected: &str,
) -> Proof<String> {
    let mut result = None;
    for (path, hash) in &catalog.files {
        if !path.ends_with(".json") {
            continue;
        }
        if !model.files.iter().any(|meta| {
            meta.language == m::Language::Json && meta.path == *path && meta.sha256 == *hash
        }) {
            return Err("stale or missing catalog metadata");
        }
        let (actual, bytes) = read_bytes(root, path, 2 << 20).ok_or("missing catalog evidence")?;
        if actual != *path || hex(&bytes) != *hash {
            return Err("stale catalog evidence");
        }
        let source = String::from_utf8(bytes).map_err(|_| "invalid catalog UTF-8")?;
        if path == selected {
            result = Some(source);
        } else if path.ends_with("package.json") || path.ends_with("settings.json") {
            for (key, range) in fields(&source)? {
                if matches!(key.as_str(), "scripts" | "plugin.inlang.messageFormat") {
                    fields(&source[range])?;
                }
            }
        }
    }
    result.ok_or("unproven locale path")
}

// The ordinary JSON object representation collapses duplicate keys. Walk
// validated members with serde_json's own decoder, retaining raw token bounds.
fn fields(source: &str) -> Proof<BTreeMap<String, Range<usize>>> {
    const INVALID: &str = "invalid JSON object";
    serde_json::from_str::<serde_json::Map<String, Value>>(source).map_err(|_| INVALID)?;
    let mut rest = source
        .trim_start()
        .strip_prefix('{')
        .ok_or(INVALID)?
        .trim_start();
    let mut fields = BTreeMap::new();
    while !rest.starts_with('}') {
        let mut keys = serde_json::Deserializer::from_str(rest).into_iter::<String>();
        let key = keys.next().ok_or(INVALID)?.map_err(|_| INVALID)?;
        rest = rest[keys.byte_offset()..]
            .trim_start()
            .strip_prefix(':')
            .ok_or(INVALID)?
            .trim_start();
        let start = source.len() - rest.len();
        let mut values = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
        values.next().ok_or(INVALID)?.map_err(|_| INVALID)?;
        let end = start + values.byte_offset();
        if fields.insert(key, start..end).is_some() {
            return Err("duplicate JSON key");
        }
        rest = source[end..].trim_start();
        if let Some(next) = rest.strip_prefix(',') {
            rest = next.trim_start();
        }
    }
    Ok(fields)
}
