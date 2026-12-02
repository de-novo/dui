//! Link a source-observed archive selection to a local JSON manifest.
//!
//! The pass does not execute the component. It reads a relative import or a fetch whose URL
//! folds to one project file, records that file as an ordinary source input (path and sha256),
//! and embeds the default index or key in the modeled expression. A `URLSearchParams` read stays
//! a separate query slot. A missing key is not replaced with another row. The card renders the
//! modeled value and does not fetch the manifest. Unreferenced JSON is not recorded.

use super::static_eval::{self, SVal, json_to_static};
use super::{
    Files, field, first, literal, m, symbol,
    syntax::{File, children, unwrap_expr},
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tree_sitter::Node as Ast;

const MAX_BYTES: u64 = 65_536;
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_VALUES: usize = 4_096;

struct Manifest {
    path: String,
    bytes: Vec<u8>,
    value: Value,
    sha256: String,
    /// True when the binding is a JSON import. A folded fetch is a source file, not an import.
    imported: bool,
}

enum Default {
    IndexZero,
    Key(String),
}

struct Selection {
    query: String,
    key_field: String,
    default: Default,
    collection: String,
}

struct Binding<'a> {
    value: Ast<'a>,
    file: &'a File,
}

pub(super) fn apply(project: &Path, files: &Files, model: &mut m::SourceModel) {
    let html = fs::read_to_string(project.join("index.html")).unwrap_or_default();
    let mut manifests: Vec<Manifest> = Vec::new();
    let mut manifest_ids: BTreeMap<String, usize> = BTreeMap::new();
    for file in files.values() {
        let bindings = program_bindings(file);
        let mut selected: BTreeMap<String, Selection> = BTreeMap::new();
        let mut collections: BTreeMap<String, usize> = BTreeMap::new();
        for (name, binding) in &bindings {
            if let Some(manifest) = manifest_for(project, files, binding.file, binding.value, &html)
                && let Some(id) = remember(&mut manifests, &mut manifest_ids, manifest)
            {
                collections.insert(name.clone(), id);
            }
            if let Some(selection) = selection_for(binding.file, binding.value, &bindings) {
                selected.insert(name.clone(), selection);
            }
        }
        let mut linked_ids = BTreeSet::new();
        for (name, selection) in &selected {
            let Some(id) = collections.get(&selection.collection).copied() else {
                model.diagnostics.push(m::Diagnostic {
                    code: "static-manifest-unresolved".into(),
                    message: format!(
                        "source selects {:?} from {} but no local manifest file is referenced; query {:?} stays separate",
                        name, selection.collection, selection.query
                    ),
                    location: Some(binding_loc(file, name, &bindings)),
                });
                continue;
            };
            let rows = match &manifests[id].value {
                Value::Array(items) => items.clone(),
                _ => continue,
            };
            let default_row = match &selection.default {
                Default::IndexZero => rows.first().cloned(),
                Default::Key(key) => rows
                    .iter()
                    .find(|row| row.get(&selection.key_field).and_then(Value::as_str) == Some(key))
                    .cloned(),
            };
            if default_row.is_none() {
                model.diagnostics.push(m::Diagnostic {
                    code: "static-manifest-missing".into(),
                    message: format!(
                        "static manifest {} has no row for the source-observed default; query {:?} stays separate and does not fall back",
                        manifests[id].path, selection.query
                    ),
                    location: Some(binding_loc(file, name, &bindings)),
                });
            }
            if link_props(
                project,
                files,
                &html,
                model,
                file,
                &bindings,
                name,
                selection,
                &rows,
                default_row,
                &manifests[id],
            ) {
                linked_ids.insert(id);
            }
        }
        for id in linked_ids {
            record_source_file(model, &file.path, &manifests[id]);
        }
    }
    if let Some(rows) = manifests
        .iter()
        .find(|manifest| manifest.path == "archive/runs.json")
        .and_then(|manifest| manifest.value.as_array())
        .cloned()
    {
        rewrite_mobile_archive_cards(project, files, model, &rows);
    }
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
}

/// The linked manifest is an ordinary source file. Its hash is the bytes embedded in the
/// expression, so a later extract replaces both together and does not leave an old archive copy.
fn record_source_file(model: &mut m::SourceModel, referrer: &str, manifest: &Manifest) {
    if let Some(existing) = model.files.iter_mut().find(|f| f.path == manifest.path) {
        existing.language = m::Language::Json;
        existing.sha256.clone_from(&manifest.sha256);
    } else {
        model.files.push(m::SourceFile {
            path: manifest.path.clone(),
            language: m::Language::Json,
            sha256: manifest.sha256.clone(),
            imports: Vec::new(),
        });
    }
    if manifest.imported
        && let Some(owner) = model.files.iter_mut().find(|file| file.path == referrer)
        && !owner.imports.iter().any(|path| path == &manifest.path)
    {
        owner.imports.push(manifest.path.clone());
        owner.imports.sort();
    }
}

fn binding_loc(file: &File, name: &str, bindings: &BTreeMap<String, Binding<'_>>) -> m::Location {
    bindings
        .get(name)
        .map(|binding| binding.file.loc(binding.value))
        .unwrap_or_else(|| file.loc(file.tree.root_node()))
}

fn remember(
    manifests: &mut Vec<Manifest>,
    ids: &mut BTreeMap<String, usize>,
    manifest: Manifest,
) -> Option<usize> {
    if let Some(id) = ids.get(&manifest.path) {
        return Some(*id);
    }
    let id = manifests.len();
    ids.insert(manifest.path.clone(), id);
    manifests.push(manifest);
    Some(id)
}

fn static_asset(
    path: &str,
    sha256: &str,
    bytes: u64,
    projection: Option<&str>,
    value: Value,
) -> Option<m::StaticAsset> {
    let payload_bytes = serde_json::to_vec(&value).ok()?;
    let payload_sha256 = format!("{:x}", Sha256::digest(&payload_bytes));
    let inline = (payload_bytes.len() as u64 <= MAX_BYTES).then_some(value);
    Some(m::StaticAsset {
        path: path.into(),
        sha256: sha256.into(),
        bytes,
        projection: projection.map(str::to_owned),
        payload_sha256: Some(payload_sha256),
        payload_bytes: Some(payload_bytes.len() as u64),
        value: inline,
    })
}

fn default_archive_asset(
    project: &Path,
    rows: &[Value],
    selection: &Selection,
    manifest: &Manifest,
) -> Option<m::StaticAsset> {
    let row = match &selection.default {
        Default::IndexZero => rows.first()?,
        Default::Key(default) => rows
            .iter()
            .find(|row| row.get(&selection.key_field).and_then(Value::as_str) == Some(default))?,
    };
    let key = row.get(&selection.key_field).and_then(Value::as_str)?;
    if key.is_empty() || key.contains('/') || key.contains('\\') || key.contains("..") {
        return None;
    }
    let archive_dir = Path::new(&manifest.path)
        .parent()?
        .to_string_lossy()
        .replace('\\', "/");
    let relative = format!("{archive_dir}/{key}/graph.json");
    let root = project.canonicalize().ok()?;
    let full = root.join(&relative).canonicalize().ok()?;
    if !full.starts_with(&root) {
        return None;
    }
    let bytes = fs::read(&full).ok()?;
    if bytes.len() > 4 * 1024 * 1024 {
        return None;
    }
    let raw: Value = serde_json::from_slice(&bytes).ok()?;
    let decoded = super::static_archive::decode_overview(&raw)?;
    static_asset(
        &relative,
        &format!("{:x}", Sha256::digest(&bytes)),
        bytes.len() as u64,
        Some("dui-archive-overview-v1"),
        decoded,
    )
}

fn link_props(
    project: &Path,
    files: &Files,
    html: &str,
    model: &mut m::SourceModel,
    file: &File,
    bindings: &BTreeMap<String, Binding<'_>>,
    binding_name: &str,
    selection: &Selection,
    array: &[Value],
    default_row: Option<Value>,
    manifest: &Manifest,
) -> bool {
    let passes = program_jsx_passes(file);
    let mut targets: BTreeSet<String> = BTreeSet::new();
    for (tag, _prop, ident) in &passes {
        if (ident == binding_name || ident == &selection.collection)
            && let Some(id) = component_id(file, tag)
            && model.components.iter().any(|component| component.id == id)
        {
            targets.insert(id);
        }
    }
    let mut linked_components = Vec::new();
    let mut ambiguous = false;
    let mut archive_files_to_record = Vec::new();
    for target_id in targets {
        let Some(component) = model
            .components
            .iter_mut()
            .find(|component| component.id == target_id)
        else {
            continue;
        };
        let query_id = format!("{}.search.{}", component.id, selection.query);
        if component.slots.iter().any(|slot| slot.id == query_id) {
            continue;
        }
        if component
            .slots
            .iter()
            .any(|slot| slot.name == format!("search.{}", selection.query))
        {
            continue;
        }
        let location = bindings
            .get(binding_name)
            .map(|binding| binding.file.loc(binding.value))
            .unwrap_or_else(|| component.location.clone());
        let selected_expr =
            selected_expr(&query_id, &selection.key_field, array, default_row.clone());
        let collection_expr = m::Expr::Literal {
            value: Value::Array(array.to_vec()),
        };
        let mut linked = false;
        let mut props_for: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (tag, prop, ident) in &passes {
            if component_id(file, tag).as_deref() == Some(component.id.as_str()) {
                props_for
                    .entry(prop.clone())
                    .or_default()
                    .insert(ident.clone());
            }
        }
        for (variable, expr) in [
            (binding_name, selected_expr),
            (selection.collection.as_str(), collection_expr),
        ] {
            let mut chosen: Option<String> = None;
            for (prop, idents) in &props_for {
                if idents.len() != 1 || !idents.contains(variable) {
                    if idents.contains(variable) {
                        ambiguous = true;
                    }
                    continue;
                }
                if component
                    .slots
                    .iter()
                    .any(|slot| slot.name == *prop && slot.initial.is_none())
                {
                    chosen = Some(prop.clone());
                    break;
                }
            }
            if let Some(prop) = chosen
                && let Some(slot) = component.slots.iter_mut().find(|slot| slot.name == prop)
                && slot.initial.is_none()
            {
                // A settled asynchronous read is input evidence, not a source-model initial.
                // Only the proven first-visit key is materialized; unproven query keys stay absent.
                let value = if variable == binding_name {
                    default_row.clone()
                } else {
                    Some(Value::Array(array.to_vec()))
                };
                if let Some(value) = value {
                    slot.static_asset = static_asset(
                        &manifest.path,
                        &manifest.sha256,
                        manifest.bytes.len() as u64,
                        None,
                        value,
                    );
                    linked = slot.static_asset.is_some();
                }
                let _ = expr;
            }
        }
        // Dependent static reads are discovered by evaluating their URL expressions with the
        // already proven manifest row values. The outer decoder need not be evaluable for the
        // URL itself to be proven; when it is not, only a documented content projection of the
        // loaded JSON can become the input value. Otherwise the prop stays unresolved.
        let mut static_env: BTreeMap<String, SVal<'_>> = BTreeMap::new();
        static_env.insert(
            selection.collection.clone(),
            json_to_static(&Value::Array(array.to_vec())),
        );
        if let Some(row) = &default_row {
            static_env.insert(binding_name.to_owned(), json_to_static(row));
        }
        let mut resolved_static_props = BTreeSet::new();
        for _ in 0..8 {
            let mut progressed = false;
            for (prop, idents) in &props_for {
                if resolved_static_props.contains(prop) || idents.len() != 1 {
                    continue;
                }
                if component
                    .slots
                    .iter()
                    .find(|slot| slot.name == *prop)
                    .is_none_or(|slot| slot.initial.is_some() || slot.static_asset.is_some())
                {
                    resolved_static_props.insert(prop.clone());
                    continue;
                }
                let ident = idents.iter().next().expect("one identifier");
                let Some(binding) = bindings.get(ident) else {
                    continue;
                };
                let assets = static_json_manifests(project, files, html, binding, &static_env);
                if assets.len() != 1 {
                    continue;
                }
                let asset = assets.into_iter().next().expect("one asset");
                if asset.path == manifest.path {
                    continue;
                }
                let exact = exact_static_read(files, binding);
                let (value, projection) = if exact {
                    (Some(asset.value.clone()), None)
                } else {
                    super::static_archive::decode_overview(&asset.value)
                        .map(|value| (Some(value), Some("dui-archive-overview-v1")))
                        .unwrap_or((None, None))
                };
                archive_files_to_record.push((asset.path.clone(), asset.sha256.clone()));
                if let Some(value) = value {
                    let asset_evidence = static_asset(
                        &asset.path,
                        &asset.sha256,
                        asset.bytes.len() as u64,
                        projection,
                        value.clone(),
                    );
                    if let Some(asset_evidence) = asset_evidence
                        && let Some(slot) = component
                            .slots
                            .iter_mut()
                            .find(|slot| slot.name == *prop && slot.initial.is_none())
                    {
                        slot.static_asset = Some(asset_evidence);
                        linked = true;
                        static_env.insert(ident.clone(), json_to_static(&value));
                        resolved_static_props.insert(prop.clone());
                        progressed = true;
                    }
                }
            }
            if !progressed {
                break;
            }
        }
        if !linked {
            continue;
        }
        let screen_id = component.id.clone();
        let screen_name = component.name.clone();
        let screen_location = component.location.clone();
        component.slots.insert(
            0,
            m::Slot {
                id: query_id,
                name: format!("search.{}", selection.query),
                kind: m::SlotKind::Query,
                ty: m::TypeRef::String,
                optional: true,
                initial: Some(m::Expr::Literal { value: Value::Null }),
                first_visit: None,
                measurement: None,
                static_asset: None,
                source: Some(selection.query.clone()),
                origin: m::Origin::Syntax,
                location,
            },
        );
        linked_components.push((screen_id, screen_name, screen_location));
    }
    for (path, sha256) in archive_files_to_record {
        record_source_file(
            model,
            &file.path,
            &Manifest {
                path,
                bytes: Vec::new(),
                value: Value::Null,
                sha256,
                imported: false,
            },
        );
    }
    if ambiguous {
        model.diagnostics.push(m::Diagnostic {
            code: "static-manifest-ambiguous".into(),
            message: format!(
                "static manifest {} is not applied because {} is passed to the same prop from unrelated roots",
                manifest.path, binding_name
            ),
            location: Some(binding_loc(file, binding_name, bindings)),
        });
    }
    let linked = !linked_components.is_empty();
    for (screen_id, screen_name, screen_location) in linked_components {
        if !model
            .screens
            .iter()
            .any(|screen| screen.component == screen_id || screen.id == screen_id)
        {
            model.screens.push(m::Screen {
                id: screen_id.clone(),
                name: screen_name,
                route: None,
                route_template: None,
                component: screen_id,
                origin: m::Origin::Syntax,
                location: screen_location.clone(),
            });
        }
        model.diagnostics.push(m::Diagnostic {
            code: "static-manifest".into(),
            message: format!(
                "static manifest {} sha256 {} bytes {} default {}; provided query {:?} is a separate slot and is not a static answer",
                manifest.path,
                manifest.sha256,
                manifest.bytes.len(),
                describe_default(selection),
                selection.query
            ),
            location: Some(screen_location),
        });
    }
    linked
}

fn json_read_url_argument<'a>(files: &Files, file: &'a File, call: Ast<'a>) -> Option<Ast<'a>> {
    if call.kind() != "call_expression" {
        return None;
    }
    if let Some(receiver) = json_receiver(file, call) {
        return fetched_argument(file, receiver);
    }
    let name = callee_name(file, call)?;
    if locally_shadowed(file, call, name) || !json_wrapper(files, file, name) {
        return None;
    }
    sole_argument(call)
}

fn walk_static_reads<'a>(node: Ast<'a>, out: &mut Vec<Ast<'a>>, root: bool) {
    if !root
        && matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration" | "method_definition"
        )
    {
        return;
    }
    if node.kind() == "call_expression" {
        out.push(node);
    }
    for child in children(node) {
        walk_static_reads(child, out, false);
    }
}

/// Evaluate every statically reachable fetch/JSON URL in one program-level initializer.
/// The URL expressions are ordinary pure project expressions; the outer value need not be
/// constructible for the file itself to be proven as shipped input evidence.
fn static_json_manifests(
    project: &Path,
    files: &Files,
    html: &str,
    binding: &Binding<'_>,
    env: &BTreeMap<String, SVal<'_>>,
) -> Vec<Manifest> {
    let mut calls = Vec::new();
    walk_static_reads(binding.value, &mut calls, true);
    let mut eval = static_eval::Eval::new(files, html);
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for call in calls {
        let Some(argument) = json_read_url_argument(files, binding.file, call) else {
            continue;
        };
        let Some(url) = eval.string(binding.file, argument, env) else {
            continue;
        };
        if let Some(manifest) = load_url(project, &url)
            && seen.insert(manifest.path.clone())
        {
            out.push(manifest);
        }
    }
    out
}

fn exact_static_read(files: &Files, binding: &Binding<'_>) -> bool {
    let node = unwrap_await(binding.value);
    node.kind() == "call_expression" && json_read_url_argument(files, binding.file, node).is_some()
}

fn tree_has(file: &File, node: Ast<'_>, string: &str, ident: &str) -> (bool, bool) {
    let mut pending = vec![node];
    let mut has_string = false;
    let mut has_ident = false;
    while let Some(node) = pending.pop() {
        if literal(file, node)
            .and_then(|value| value.as_str().map(str::to_owned))
            .as_deref()
            == Some(string)
        {
            has_string = true;
        }
        if node.kind() == "identifier" && file.text(node) == ident {
            has_ident = true;
        }
        pending.extend(children(node));
    }
    (has_string, has_ident)
}

fn tree_has_texts(file: &File, node: Ast<'_>, first_text: &str, second_text: &str) -> (bool, bool) {
    let mut pending = vec![node];
    let mut first = false;
    let mut second = false;
    while let Some(node) = pending.pop() {
        if matches!(
            node.kind(),
            "identifier" | "property_identifier" | "shorthand_property_identifier"
        ) {
            let text = file.text(node);
            first |= text == first_text;
            second |= text == second_text;
        }
        pending.extend(children(node));
    }
    (first, second)
}

fn static_archive_expr(
    project: &Path,
    file: &File,
    bindings: &BTreeMap<String, Binding<'_>>,
    run_binding: &str,
    props_for: &BTreeMap<String, BTreeSet<String>>,
    rows: &[Value],
    selection: &Selection,
    component_id: &str,
    manifest: &Manifest,
) -> Option<(String, m::Expr, Vec<(String, String)>, bool, bool)> {
    let (archive_prop, archive_ident, _binding) = props_for.iter().find_map(|(prop, idents)| {
        if idents.len() != 1 {
            return None;
        }
        let ident = idents.iter().next()?;
        let binding = bindings.get(ident)?;
        let (has_graph, has_run) = tree_has(file, binding.value, "graph.json", run_binding);
        (has_graph && has_run).then(|| (prop.clone(), ident.clone(), binding))
    })?;
    let run_props = props_for.iter().find_map(|(prop, idents)| {
        (idents.len() == 1 && idents.contains(run_binding)).then_some(prop.clone())
    })?;
    let archive_dir = Path::new(&manifest.path)
        .parent()?
        .to_string_lossy()
        .replace('\\', "/");
    let mut pairs = Vec::new();
    let mut files = Vec::new();
    let mut no_source_model = true;
    let mut no_source_inputs = true;
    for row in rows {
        let key = row.get(&selection.key_field).and_then(Value::as_str)?;
        if key.is_empty() || key.contains('/') || key.contains('\\') || key.contains("..") {
            return None;
        }
        let relative = format!("{archive_dir}/{key}/graph.json");
        let path = project.join(&relative);
        let bytes = fs::read(&path).ok()?;
        if bytes.len() > 4 * 1024 * 1024 {
            return None;
        }
        let raw: Value = serde_json::from_slice(&bytes).ok()?;
        let decoded = super::static_archive::decode_overview(&raw)?;
        no_source_model &= decoded.get("sourceModel").is_none();
        no_source_inputs &= decoded.get("sourceInputs").is_none();
        files.push((relative, format!("{:x}", Sha256::digest(&bytes))));
        pairs.push(Value::Array(vec![key.into(), decoded]));
    }
    for (prop, absent) in [
        ("sourceModel", &mut no_source_model),
        ("sourceInputs", &mut no_source_inputs),
    ] {
        let proven = props_for.get(prop).is_some_and(|idents| {
            idents.len() == 1
                && idents
                    .iter()
                    .next()
                    .and_then(|ident| bindings.get(ident))
                    .is_some_and(|binding| {
                        let (uses_archive, uses_member) =
                            tree_has_texts(file, binding.value, &archive_ident, prop);
                        uses_archive && uses_member
                    })
        });
        *absent &= proven;
    }
    if pairs.is_empty() {
        return None;
    }
    let run_slot = m::Expr::Slot {
        slot: format!("{component_id}.{run_props}"),
        path: vec![],
    };
    let selected_key = m::Expr::Index {
        object: Box::new(run_slot.clone()),
        key: Box::new(m::Expr::Literal {
            value: selection.key_field.clone().into(),
        }),
    };
    let indexed = m::Expr::Index {
        object: Box::new(m::Expr::Entries {
            source: Box::new(m::Expr::Literal {
                value: Value::Array(pairs),
            }),
        }),
        key: Box::new(selected_key),
    };
    let expr = m::Expr::Conditional {
        condition: Box::new(run_slot),
        consequent: Box::new(indexed),
        alternate: Box::new(m::Expr::Undefined),
    };
    Some((archive_prop, expr, files, no_source_model, no_source_inputs))
}

// The static demo passes one URL closure into the deck. When the closure implementation,
// every caller, the finite archive cells and the URL alphabet are all proven, lower the
// deck's local capture-image derivation into model expressions. Any failed proof leaves
// the original opaque expressions unchanged.
fn compact_source(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn archive_url_implementation_proven(files: &Files) -> bool {
    let compact = files
        .values()
        .map(|file| compact_source(&file.src))
        .collect::<String>();
    [
        "exportfunctionarchiveFileUrl(name:string,runKey:string):string{constbase=staticArchiveBase();if(base){return`${base}/${encodeURIComponent(runKey)}/${encodeURIComponent(name)}`;}return`/archive/${encodeURIComponent(name)}?run=${encodeURIComponent(runKey)}`;}",
        "functionarchiveUrl(name:string,run:Run){returnarchiveFileUrl(name,run.key);}",
        "functionimageUrlFor(run:Run){leturl=imageUrls.get(run);if(!url){url=(name:string)=>archiveUrl(name,run);imageUrls.set(run,url);}returnurl;}",
    ]
    .into_iter()
    .all(|needle| compact.contains(needle))
}

fn uri_identity(text: &str) -> bool {
    !text.is_empty()
        && text.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
                )
        })
}

fn archive_cells_shape_proven(project: &Path, rows: &[Value]) -> bool {
    for row in rows {
        let Some(key) = row.get("key").and_then(Value::as_str) else {
            return false;
        };
        if !uri_identity(key) {
            return false;
        }
        let Ok(text) = fs::read_to_string(project.join(format!("archive/{key}/graph.json"))) else {
            return false;
        };
        let Ok(raw) = serde_json::from_str::<Value>(&text) else {
            return false;
        };
        let Some(archive) = super::static_archive::decode_overview(&raw) else {
            return false;
        };
        let Some(screens) = archive.get("screens").and_then(Value::as_array) else {
            return false;
        };
        for screen in screens {
            let Some(cells) = screen.get("cells").and_then(Value::as_array) else {
                return false;
            };
            let first_has_image = cells
                .first()
                .and_then(|cell| cell.get("image"))
                .and_then(Value::as_str)
                .is_some_and(uri_identity);
            let later_has_image = cells.iter().skip(1).any(|cell| {
                cell.get("image")
                    .and_then(Value::as_str)
                    .is_some_and(|image| !image.is_empty())
            });
            // `cells[0]` is a sound reduction of `find(image) ?? cells[0]` except
            // in this one ordering case; leave that archive opaque instead of inventing it.
            if !first_has_image && later_has_image {
                return false;
            }
            let mut widths = BTreeSet::new();
            for cell in cells {
                let Some(width) = cell.get("width").and_then(Value::as_i64) else {
                    return false;
                };
                if !widths.insert(width) {
                    return false;
                }
                if let Some(image) = cell.get("image").and_then(Value::as_str)
                    && !uri_identity(image)
                {
                    return false;
                }
            }
        }
    }
    true
}

fn jl(value: impl Into<Value>) -> Value {
    serde_json::json!({"kind":"literal","value":value.into()})
}
fn js(component: &str, name: &str, path: &[&str]) -> Value {
    serde_json::json!({"kind":"slot","slot":format!("{component}.{name}"),"path":path})
}
fn ji(list: &str, path: &[&str]) -> Value {
    serde_json::json!({"kind":"item","list":list,"path":path})
}
fn jx(object: Value, key: Value) -> Value {
    serde_json::json!({"kind":"index","object":object,"key":key})
}
fn jo(object: Value, key: &str) -> Value {
    serde_json::json!({"kind":"optionalIndex","object":object,"key":jl(key)})
}
fn jb(operator: &str, left: Value, right: Value) -> Value {
    serde_json::json!({"kind":"binary","operator":operator,"left":left,"right":right})
}
fn jn(value: Value) -> Value {
    serde_json::json!({"kind":"unary","operator":"!","value":value})
}
fn jc(condition: Value, consequent: Value, alternate: Value) -> Value {
    serde_json::json!({"kind":"conditional","condition":condition,"consequent":consequent,"alternate":alternate})
}

fn mobile_screen_diff(component: &str, list: &str) -> Value {
    jc(
        js(component, "diffActive", &[]),
        jx(js(component, "diffsByPath", &[]), ji(list, &["path"])),
        serde_json::json!({"kind":"undefined"}),
    )
}

fn mobile_card_exprs(component: &str, list: &str, base: &str) -> Value {
    let exact = serde_json::json!({
        "kind":"selectRows",
        "source":ji(list,&["cells"]),
        "field":"width",
        "equals":js(component,"width",&[]),
        "first":true
    });
    let exact_ok = jb(
        "&&",
        jb(
            "!==",
            js(component, "width", &[]),
            serde_json::json!({"kind":"undefined"}),
        ),
        jb("&&", exact.clone(), jx(exact.clone(), jl("image"))),
    );
    let cell = jc(exact_ok, exact, jx(ji(list, &["cells"]), jl("0")));
    let url = jb(
        "+",
        jb(
            "+",
            jb("+", jl(base), jl("/")),
            js(component, "afterRunKey", &[]),
        ),
        jb("+", jl("/"), jx(cell.clone(), jl("image"))),
    );
    let fallback = jc(
        jo(cell.clone(), "image"),
        url,
        serde_json::json!({"kind":"undefined"}),
    );
    let diff = mobile_screen_diff(component, list);
    let diff_url = serde_json::json!({"kind":"opaque","text":"resolveCardDiffImageUrl(diffVisualMode, screenDiff, beforeRunKey, afterRunKey, fallbackSrc)"});
    serde_json::json!({"cell":cell,"src":jc(diff,diff_url,fallback)})
}

fn opaque_key(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn opaque_replacement(text: &str, exprs: &Value, component: &str, list: &str) -> Option<Value> {
    let src = exprs.get("src")?.clone();
    let cell = exprs.get("cell")?.clone();
    match opaque_key(text).as_str() {
        "src" => Some(src),
        "cell?.width" => Some(jo(cell, "width")),
        "cell.width" => Some(jx(cell, jl("width"))),
        "!src && sourceModel && screen.component" => Some(jb(
            "&&",
            jb("&&", jn(src), js(component, "sourceModel", &[])),
            ji(list, &["component"]),
        )),
        "screen.nativeSource && !cell && !src && !screen.component" => Some(jb(
            "&&",
            jb(
                "&&",
                jb("&&", ji(list, &["nativeSource"]), jn(cell)),
                jn(src),
            ),
            jn(ji(list, &["component"])),
        )),
        "!src && !screenDiff && liveRun" => Some(jb(
            "&&",
            jb("&&", jn(src), jn(mobile_screen_diff(component, list))),
            js(component, "liveRun", &[]),
        )),
        _ => None,
    }
}

fn rewrite_json_exprs(value: &mut Value, exprs: &Value, component: &str, list: &str) {
    match value {
        Value::Object(object) => {
            let replacement = if object.get("kind").and_then(Value::as_str) == Some("opaque") {
                object
                    .get("text")
                    .and_then(Value::as_str)
                    .and_then(|text| opaque_replacement(text, exprs, component, list))
            } else {
                None
            };
            if let Some(replacement) = replacement {
                *value = replacement;
                return;
            }
            for child in object.values_mut() {
                rewrite_json_exprs(child, exprs, component, list);
            }
        }
        Value::Array(items) => {
            for child in items {
                rewrite_json_exprs(child, exprs, component, list);
            }
        }
        _ => {}
    }
}

fn find_screen_list(value: &Value, archive_slot: &str) -> Option<String> {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("list")
                && object.get("item").and_then(Value::as_str) == Some("screen")
                && object
                    .get("source")
                    .and_then(|s| s.get("slot"))
                    .and_then(Value::as_str)
                    == Some(archive_slot)
                && object.get("source").and_then(|s| s.get("path"))
                    == Some(&serde_json::json!(["screens"]))
            {
                return object.get("id").and_then(Value::as_str).map(str::to_owned);
            }
            object
                .values()
                .find_map(|child| find_screen_list(child, archive_slot))
        }
        Value::Array(items) => items
            .iter()
            .find_map(|child| find_screen_list(child, archive_slot)),
        _ => None,
    }
}

fn json_instances<'a>(value: &'a Value, out: &mut Vec<&'a Value>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("instance") {
                out.push(value);
            }
            for child in object.values() {
                json_instances(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                json_instances(child, out);
            }
        }
        _ => {}
    }
}

fn mobile_deck_callers_proven(model: &m::SourceModel, deck: &str) -> bool {
    let mut saw = false;
    for caller in &model.components {
        let Ok(root) = serde_json::to_value(&caller.root) else {
            return false;
        };
        let mut instances = Vec::new();
        json_instances(&root, &mut instances);
        for instance in instances {
            if instance.get("component").and_then(Value::as_str) != Some(deck) {
                continue;
            }
            saw = true;
            let props = instance.get("props").and_then(Value::as_object);
            let image_slot = props
                .and_then(|p| p.get("imageUrl"))
                .and_then(|e| e.get("slot"))
                .and_then(Value::as_str);
            let after = props.and_then(|p| p.get("afterRunKey"));
            let after_slot = after.and_then(|e| e.get("slot")).and_then(Value::as_str);
            let (Some(image_slot), Some(after_slot)) = (image_slot, after_slot) else {
                return false;
            };
            if after.and_then(|e| e.get("path")).cloned() != Some(serde_json::json!(["key"]))
                || !after_slot.ends_with(".run")
                || image_slot.strip_suffix(".imageUrl") != after_slot.strip_suffix(".run")
            {
                return false;
            }
            let Some(slot) = caller.slots.iter().find(|slot| slot.id == image_slot) else {
                return false;
            };
            if slot.source.as_deref().map(str::trim) != Some("imageUrlFor(run)") {
                return false;
            }
        }
    }
    saw
}

fn rewrite_mobile_archive_cards(
    project: &Path,
    files: &Files,
    model: &mut m::SourceModel,
    rows: &[Value],
) {
    let html = fs::read_to_string(project.join("index.html")).unwrap_or_default();
    let MetaRead::Value(base) = html_meta(&html, "dui-static-archive") else {
        return;
    };
    let base = base.trim().trim_end_matches('/');
    if base.is_empty()
        || !archive_url_implementation_proven(files)
        || !archive_cells_shape_proven(project, rows)
    {
        return;
    }
    let Some(index) = model
        .components
        .iter()
        .position(|c| c.id.ends_with("#MobileScreenDeck"))
    else {
        return;
    };
    let deck = model.components[index].id.clone();
    if !mobile_deck_callers_proven(model, &deck) {
        return;
    }
    let archive_slot = format!("{deck}.archive");
    let Ok(mut root) = serde_json::to_value(&model.components[index].root) else {
        return;
    };
    let Some(list) = find_screen_list(&root, &archive_slot) else {
        return;
    };
    let exprs = mobile_card_exprs(&deck, &list, base);
    rewrite_json_exprs(&mut root, &exprs, &deck, &list);
    if let Ok(root) = serde_json::from_value::<m::Node>(root) {
        model.components[index].root = root;
    }
}

fn describe_default(selection: &Selection) -> String {
    match &selection.default {
        Default::IndexZero => "index 0".into(),
        Default::Key(key) => format!("key {key}"),
    }
}

fn selected_expr(
    query_id: &str,
    key_field: &str,
    rows: &[Value],
    default_row: Option<Value>,
) -> m::Expr {
    let query = m::Expr::Slot {
        slot: query_id.into(),
        path: vec![],
    };
    let consequent = match default_row {
        Some(row) => m::Expr::Literal { value: row },
        None => m::Expr::Index {
            object: Box::new(m::Expr::Object {
                properties: BTreeMap::new(),
            }),
            key: Box::new(m::Expr::Literal {
                value: "missing".into(),
            }),
        },
    };
    let keys_are_strings = rows.iter().all(|row| {
        row.get(key_field)
            .and_then(Value::as_str)
            .is_some_and(|key| !key.is_empty())
    });
    let alternate = if keys_are_strings {
        m::Expr::Index {
            object: Box::new(m::Expr::Entries {
                source: Box::new(m::Expr::Project {
                    source: Box::new(m::Expr::Literal {
                        value: Value::Array(rows.to_vec()),
                    }),
                    parameter: "row".into(),
                    body: Box::new(m::Expr::Array {
                        items: vec![
                            m::Expr::Index {
                                object: Box::new(m::Expr::Binding {
                                    name: "row".into(),
                                    path: vec![],
                                }),
                                key: Box::new(m::Expr::Literal {
                                    value: key_field.into(),
                                }),
                            },
                            m::Expr::Binding {
                                name: "row".into(),
                                path: vec![],
                            },
                        ],
                    }),
                }),
            }),
            key: Box::new(query.clone()),
        }
    } else {
        m::Expr::Index {
            object: Box::new(m::Expr::Object {
                properties: BTreeMap::new(),
            }),
            key: Box::new(query.clone()),
        }
    };
    m::Expr::Conditional {
        condition: Box::new(m::Expr::Binary {
            operator: "===".into(),
            left: Box::new(query),
            right: Box::new(m::Expr::Literal { value: Value::Null }),
        }),
        consequent: Box::new(consequent),
        alternate: Box::new(alternate),
    }
}

fn component_id(file: &File, tag: &str) -> Option<String> {
    if file.functions().iter().any(|(name, _)| *name == tag) {
        return Some(format!("{}#{tag}", file.path));
    }
    None
}

/// Program-level JSX only. Function bodies are separate scopes and are not mixed in.
fn program_jsx_passes(file: &File) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    walk_program(file.tree.root_node(), &mut |node| {
        if !matches!(node.kind(), "jsx_element" | "jsx_self_closing_element") {
            return;
        }
        let open = if node.kind() == "jsx_self_closing_element" {
            node
        } else {
            let Some(open) = children(node)
                .into_iter()
                .find(|child| child.kind() == "jsx_opening_element")
            else {
                return;
            };
            open
        };
        let Some(tag) = file.name(open, "name") else {
            return;
        };
        if !tag.starts_with(char::is_uppercase) {
            return;
        }
        for attribute in children(open) {
            if attribute.kind() != "jsx_attribute" {
                continue;
            }
            // The attribute name is the first child. This grammar has no `name` field.
            let Some(prop) = first(attribute).map(|name| file.text(name)) else {
                continue;
            };
            let Some(value) =
                field(attribute, "value").or_else(|| children(attribute).get(1).copied())
            else {
                continue;
            };
            let value = unwrap_expr(value);
            if value.kind() == "identifier" {
                out.push((tag.to_owned(), prop.to_owned(), file.text(value).to_owned()));
            }
        }
    });
    out
}

fn program_bindings<'a>(file: &'a File) -> BTreeMap<String, Binding<'a>> {
    let mut out = BTreeMap::new();
    walk_program(file.tree.root_node(), &mut |node| match node.kind() {
        "import_statement" => {
            if let Some((name, source)) = json_import(file, node) {
                out.insert(
                    name,
                    Binding {
                        value: source,
                        file,
                    },
                );
            }
        }
        "variable_declarator" => {
            if let Some(name) = file.name(node, "name")
                && let Some(value) = field(node, "value")
            {
                out.insert(name.to_owned(), Binding { value, file });
            }
        }
        "assignment_expression" => {
            if let Some(left) = field(node, "left").filter(|left| left.kind() == "identifier")
                && let Some(value) = field(node, "right")
            {
                out.insert(file.text(left).to_owned(), Binding { value, file });
            }
        }
        _ => {}
    });
    out
}

fn json_import<'a>(file: &'a File, statement: Ast<'a>) -> Option<(String, Ast<'a>)> {
    let source = field(statement, "source")?;
    let spec = literal(file, source)?.as_str()?.to_owned();
    if !spec.ends_with(".json") {
        return None;
    }
    let clause = children(statement)
        .into_iter()
        .find(|node| node.kind() == "import_clause")?;
    let name = if clause.kind() == "identifier" {
        file.text(clause)
    } else {
        let nested = children(clause)
            .into_iter()
            .find(|node| node.kind() == "identifier")?;
        file.text(nested)
    };
    Some((name.to_owned(), source))
}

fn walk_program<'a>(node: Ast<'a>, visit: &mut impl FnMut(Ast<'a>)) {
    if matches!(
        node.kind(),
        "function_declaration"
            | "function_expression"
            | "arrow_function"
            | "generator_function"
            | "generator_function_declaration"
            | "method_definition"
            | "class_declaration"
    ) {
        return;
    }
    visit(node);
    for child in children(node) {
        walk_program(child, visit);
    }
}

fn manifest_for(
    project: &Path,
    files: &Files,
    file: &File,
    value: Ast<'_>,
    html: &str,
) -> Option<Manifest> {
    let node = unwrap_expr(value);
    if let Some(import) = node
        .parent()
        .filter(|parent| parent.kind() == "import_statement")
        && field(import, "source") == Some(node)
    {
        let mut tokens = import.walk();
        if import
            .children(&mut tokens)
            .any(|token| token.kind() == "type")
        {
            return None;
        }
        let spec = literal(file, node)?;
        let mut manifest = load_spec(project, &file.path, spec.as_str()?)?;
        manifest.imported = true;
        return Some(manifest);
    }
    let call = awaited_value(node)?;
    if call.kind() != "call_expression" {
        return None;
    }
    let argument = if let Some(receiver) = json_receiver(file, call) {
        fetched_argument(file, receiver)?
    } else {
        let name = callee_name(file, call)?;
        if locally_shadowed(file, call, name) || !json_wrapper(files, file, name) {
            return None;
        }
        sole_argument(call)?
    };
    let url = fold_string(files, file, argument, &BTreeMap::new(), html, 0)?;
    load_url(project, &url)
}

fn selection_for(
    file: &File,
    value: Ast<'_>,
    bindings: &BTreeMap<String, Binding<'_>>,
) -> Option<Selection> {
    let node = unwrap_await(value);
    if node.kind() != "ternary_expression" {
        return None;
    }
    // The local holding the query (`key`) and the parameter (`"run"`) are different names.
    let (null_name, query) = query_binding(file, field(node, "condition")?, bindings)?;
    let (collection, key_field, compared) = find_arm(file, field(node, "alternative")?)?;
    if compared != Compared::Name(null_name) {
        return None;
    }
    let default = match default_arm(file, field(node, "consequence")?)? {
        DefaultArm::Index { collection: name } if name == collection => Default::IndexZero,
        DefaultArm::Find {
            collection: name,
            key_field: field_name,
            compared: Compared::Literal(key),
        } if name == collection && field_name == key_field => Default::Key(key),
        _ => return None,
    };
    Some(Selection {
        query,
        key_field,
        default,
        collection,
    })
}

/// Returns the local compared with null, and the literal `URLSearchParams` key it reads.
fn query_binding(
    file: &File,
    condition: Ast<'_>,
    bindings: &BTreeMap<String, Binding<'_>>,
) -> Option<(String, String)> {
    let condition = unwrap_expr(condition);
    if condition.kind() != "binary_expression" {
        return None;
    }
    let operator = file.name(condition, "operator")?;
    if operator != "===" && operator != "==" {
        return None;
    }
    let left = unwrap_expr(field(condition, "left")?);
    let right = unwrap_expr(field(condition, "right")?);
    let (name, null_side) = if left.kind() == "identifier" {
        (file.text(left), right)
    } else if right.kind() == "identifier" {
        (file.text(right), left)
    } else {
        return None;
    };
    if null_side.kind() != "null" {
        return None;
    }
    let binding = bindings.get(name)?;
    let call = call_node(unwrap_await(binding.value))?;
    let function = field(call, "function")?;
    if function.kind() != "member_expression"
        || binding.file.name(function, "property") != Some("get")
    {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    let constructor = field(object, "constructor")?;
    if object.kind() != "new_expression" || binding.file.text(constructor) != "URLSearchParams" {
        return None;
    }
    let param = literal(binding.file, first_arg(call)?)?
        .as_str()?
        .to_owned();
    Some((name.to_owned(), param))
}

#[derive(PartialEq, Eq)]
enum Compared {
    Name(String),
    Literal(String),
}

enum DefaultArm {
    Index {
        collection: String,
    },
    Find {
        collection: String,
        key_field: String,
        compared: Compared,
    },
}

fn default_arm(file: &File, node: Ast<'_>) -> Option<DefaultArm> {
    let node = unwrap_expr(node);
    if node.kind() == "subscript_expression" {
        let object = unwrap_expr(field(node, "object")?);
        if object.kind() != "identifier" {
            return None;
        }
        let index = literal(file, field(node, "index")?)?;
        if index.as_u64()? != 0 {
            return None;
        }
        return Some(DefaultArm::Index {
            collection: file.text(object).to_owned(),
        });
    }
    let (collection, key_field, compared) = find_arm(file, node)?;
    Some(DefaultArm::Find {
        collection,
        key_field,
        compared,
    })
}

fn find_arm(file: &File, node: Ast<'_>) -> Option<(String, String, Compared)> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let function = field(node, "function")?;
    if function.kind() != "member_expression" || file.name(function, "property") != Some("find") {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    if object.kind() != "identifier" {
        return None;
    }
    let collection = file.text(object).to_owned();
    let arrow = first_arg(node).map(unwrap_expr)?;
    if arrow.kind() != "arrow_function" {
        return None;
    }
    let parameter = arrow_parameter(file, arrow)?;
    let body = field(arrow, "body")?;
    let body = if body.kind() == "statement_block" {
        let ret = children(body)
            .into_iter()
            .find(|child| child.kind() == "return_statement")?;
        first(ret)?
    } else {
        body
    };
    let body = unwrap_expr(body);
    if body.kind() != "binary_expression" || file.name(body, "operator") != Some("===") {
        return None;
    }
    let left = unwrap_expr(field(body, "left")?);
    let right = unwrap_expr(field(body, "right")?);
    let (member, other) = if left.kind() == "member_expression" {
        (left, right)
    } else if right.kind() == "member_expression" {
        (right, left)
    } else {
        return None;
    };
    let member_object = unwrap_expr(field(member, "object")?);
    if member_object.kind() != "identifier" || file.text(member_object) != parameter {
        return None;
    }
    let key_field = file.name(member, "property")?.to_owned();
    let compared = if other.kind() == "identifier" {
        Compared::Name(file.text(other).to_owned())
    } else {
        Compared::Literal(literal(file, other)?.as_str()?.to_owned())
    };
    Some((collection, key_field, compared))
}

fn arrow_parameter<'a>(file: &'a File, arrow: Ast<'a>) -> Option<&'a str> {
    if let Some(parameter) = field(arrow, "parameter") {
        return (parameter.kind() == "identifier").then(|| file.text(parameter));
    }
    let params = field(arrow, "parameters")?;
    if params.kind() == "identifier" {
        return Some(file.text(params));
    }
    let parts = children(params);
    let only = parts.first().copied()?;
    if parts.len() != 1 {
        return None;
    }
    match only.kind() {
        "identifier" => Some(file.text(only)),
        "required_parameter" => file.name(only, "pattern"),
        _ => None,
    }
}

fn call_node(node: Ast<'_>) -> Option<Ast<'_>> {
    let node = unwrap_await(node);
    (node.kind() == "call_expression").then_some(node)
}

fn unwrap_await(mut node: Ast<'_>) -> Ast<'_> {
    loop {
        node = unwrap_expr(node);
        if node.kind() == "await_expression" {
            let Some(child) = first(node) else {
                return node;
            };
            node = child;
            continue;
        }
        return node;
    }
}

fn callee_name<'a>(file: &'a File, call: Ast<'a>) -> Option<&'a str> {
    let function = field(call, "function")?;
    (function.kind() == "identifier").then(|| file.text(function))
}

fn first_arg(call: Ast<'_>) -> Option<Ast<'_>> {
    field(call, "arguments").and_then(first)
}

fn json_wrapper(files: &Files, file: &File, name: &str) -> bool {
    let Some((target, export)) = symbol(files, file, name) else {
        return false;
    };
    let Some(decl) = function_decl(target, export) else {
        return false;
    };
    if decl.kind() != "function_declaration"
        || decl.child(0).is_none_or(|node| node.kind() != "async")
    {
        return false;
    }
    let Some(parameter) = sole_parameter(target, decl) else {
        return false;
    };
    let Some(body) = field(decl, "body") else {
        return false;
    };
    let statements = children(body);
    let Some((ret, setup)) = statements.split_last() else {
        return false;
    };
    if ret.kind() != "return_statement" {
        return false;
    }
    let Some(receiver) = first(*ret).and_then(|expr| json_receiver(target, unwrap_await(expr)))
    else {
        return false;
    };
    let fetch = match setup {
        [] => Some(receiver),
        [init] | [init, _] if receiver.kind() == "identifier" => {
            let name = target.text(receiver);
            if setup
                .get(1)
                .is_some_and(|guard| !throws_on_failed_response(target, *guard, name))
            {
                return false;
            }
            let vars = children(*init);
            let [var] = vars.as_slice() else {
                return false;
            };
            if init.kind() != "lexical_declaration"
                || init.child(0).is_none_or(|kind| kind.kind() != "const")
                || var.kind() != "variable_declarator"
                || target.name(*var, "name") != Some(name)
            {
                return false;
            }
            field(*var, "value")
        }
        _ => None,
    };
    fetch
        .and_then(|expr| fetched_argument(target, expr))
        .is_some_and(|arg| arg.kind() == "identifier" && target.text(arg) == parameter)
}

fn throws_on_failed_response(file: &File, guard: Ast<'_>, name: &str) -> bool {
    if guard.kind() != "if_statement" || field(guard, "alternative").is_some() {
        return false;
    }
    let Some(condition) = field(guard, "condition").map(unwrap_expr) else {
        return false;
    };
    let Some(member) = field(condition, "argument").map(unwrap_expr) else {
        return false;
    };
    if condition.kind() != "unary_expression"
        || file.name(condition, "operator") != Some("!")
        || member.kind() != "member_expression"
        || file.name(member, "object") != Some(name)
        || file.name(member, "property") != Some("ok")
    {
        return false;
    }
    let Some(arm) = field(guard, "consequence") else {
        return false;
    };
    match arm.kind() {
        "throw_statement" => true,
        "statement_block" => {
            matches!(children(arm).as_slice(), [only] if only.kind() == "throw_statement")
        }
        _ => false,
    }
}

fn awaited_value(node: Ast<'_>) -> Option<Ast<'_>> {
    let node = unwrap_expr(node);
    (node.kind() == "await_expression").then(|| unwrap_await(node))
}

fn sole_argument(call: Ast<'_>) -> Option<Ast<'_>> {
    let args = children(field(call, "arguments")?);
    match args.as_slice() {
        [arg] => Some(unwrap_expr(*arg)),
        _ => None,
    }
}

fn json_receiver<'a>(file: &File, call: Ast<'a>) -> Option<Ast<'a>> {
    if call.kind() != "call_expression" || !children(field(call, "arguments")?).is_empty() {
        return None;
    }
    let method = field(call, "function")?;
    (method.kind() == "member_expression" && file.name(method, "property") == Some("json"))
        .then(|| field(method, "object").map(unwrap_expr))?
}

fn fetched_argument<'a>(file: &File, receiver: Ast<'a>) -> Option<Ast<'a>> {
    let call = awaited_value(receiver)?;
    if call.kind() != "call_expression"
        || callee_name(file, call)? != "fetch"
        || file.bindings.contains_key("fetch")
        || scope_binds(file, file.tree.root_node(), "fetch")
        || locally_shadowed(file, call, "fetch")
    {
        return None;
    }
    sole_argument(call)
}

// An unresolved or shadowed function name is not evidence for the built-in JSON response path.
fn locally_shadowed(file: &File, node: Ast<'_>, name: &str) -> bool {
    let mut ancestor = node.parent();
    while let Some(scope) = ancestor {
        if matches!(scope.kind(), "statement_block" | "switch_body")
            && scope_binds(file, scope, name)
        {
            return true;
        }
        if super::binding_names(
            file,
            field(scope, "parameters").or_else(|| field(scope, "parameter")),
        )
        .contains(name)
        {
            return true;
        }
        ancestor = scope.parent();
    }
    false
}

fn scope_binds(file: &File, scope: Ast<'_>, name: &str) -> bool {
    let mut pending = children(scope);
    while let Some(node) = pending.pop() {
        match node.kind() {
            "function_declaration" | "generator_function_declaration" | "class_declaration" => {
                if file.name(node, "name") == Some(name) {
                    return true;
                }
            }
            "function_expression"
            | "arrow_function"
            | "generator_function"
            | "method_definition"
            | "class" => {}
            "variable_declarator" => {
                if super::binding_names(file, field(node, "name")).contains(name) {
                    return true;
                }
            }
            _ => pending.extend(children(node)),
        }
    }
    false
}

fn sole_parameter<'a>(file: &'a File, decl: Ast<'a>) -> Option<&'a str> {
    let params = field(decl, "parameters")?;
    let parts: Vec<Ast<'a>> = if params.kind() == "identifier" {
        vec![params]
    } else {
        children(params)
    };
    let formals: Vec<Ast<'a>> = parts
        .into_iter()
        .filter(|node| {
            matches!(
                node.kind(),
                "identifier" | "required_parameter" | "optional_parameter"
            )
        })
        .collect();
    let [formal] = formals.as_slice() else {
        return None;
    };
    match formal.kind() {
        "identifier" => Some(file.text(*formal)),
        _ => file
            .name(*formal, "pattern")
            .or_else(|| file.name(*formal, "name")),
    }
}

fn returns_in(body: Ast<'_>) -> Vec<Ast<'_>> {
    let mut out = Vec::new();
    fn walk<'a>(node: Ast<'a>, root: bool, out: &mut Vec<Ast<'a>>) {
        if !root
            && matches!(
                node.kind(),
                "function_declaration"
                    | "function_expression"
                    | "arrow_function"
                    | "generator_function_declaration"
                    | "method_definition"
                    | "class_declaration"
            )
        {
            return;
        }
        if node.kind() == "return_statement" {
            out.push(node);
        }
        for child in children(node) {
            walk(child, false, out);
        }
    }
    walk(body, true, &mut out);
    out
}

fn function_decl<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
    file.declarations().into_iter().find(|node| {
        file.name(*node, "name") == Some(name)
            && matches!(
                node.kind(),
                "function_declaration" | "generator_function_declaration"
            )
    })
}

fn fold_string(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    locals: &BTreeMap<String, Ast<'_>>,
    html: &str,
    depth: usize,
) -> Option<String> {
    match fold_value(files, file, node, locals, html, depth)? {
        Fold::Str(value) => Some(value),
        Fold::Null => None,
    }
}

enum Fold {
    Str(String),
    Null,
}

fn fold_value(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    locals: &BTreeMap<String, Ast<'_>>,
    html: &str,
    depth: usize,
) -> Option<Fold> {
    if depth > 8 {
        return None;
    }
    let node = unwrap_await(node);
    if let Some(value) = literal(file, node) {
        return match value {
            Value::String(value) => Some(Fold::Str(value)),
            Value::Null => Some(Fold::Null),
            _ => None,
        };
    }
    match node.kind() {
        "template_string" => {
            let mut out = String::new();
            for child in children(node) {
                match child.kind() {
                    "string_fragment" | "template_chars" => out.push_str(file.text(child)),
                    "template_substitution" | "substitution" => {
                        let inner = first(child)?;
                        match fold_value(files, file, inner, locals, html, depth + 1)? {
                            Fold::Str(value) => out.push_str(&value),
                            Fold::Null => return None,
                        }
                    }
                    _ => {}
                }
            }
            Some(Fold::Str(out))
        }
        "identifier" => {
            let name = file.text(node);
            if let Some(value) = locals.get(name) {
                return fold_value(files, file, *value, locals, html, depth + 1);
            }
            None
        }
        "call_expression" => {
            if callee_name(file, node)?.is_empty() || first_arg(node).is_some() {
                return None;
            }
            let name = callee_name(file, node)?;
            let (target, export) = symbol(files, file, name)?;
            let decl = function_decl(target, export)?;
            if let Some(content) = meta_content(target, decl, html) {
                return Some(content);
            }
            let body = field(decl, "body")?;
            if returns_in(body).len() != 1 {
                return None;
            }
            let mut inner = BTreeMap::new();
            for statement in children(body) {
                if matches!(
                    statement.kind(),
                    "lexical_declaration" | "variable_declaration"
                ) {
                    for declarator in children(statement) {
                        if let Some(name) = target.name(declarator, "name")
                            && let Some(value) = field(declarator, "value")
                        {
                            inner.insert(name.to_owned(), value);
                        }
                    }
                }
            }
            let returned = children(body).into_iter().find_map(|statement| {
                (statement.kind() == "return_statement")
                    .then(|| first(statement))
                    .flatten()
            })?;
            fold_value(files, target, returned, &inner, html, depth + 1)
        }
        "ternary_expression" => {
            let condition = field(node, "condition")?;
            let condition_name = unwrap_expr(condition);
            let decided = if condition_name.kind() == "identifier" {
                locals
                    .get(file.text(condition_name))
                    .and_then(|value| fold_value(files, file, *value, locals, html, depth + 1))
            } else {
                fold_value(files, file, condition, locals, html, depth + 1)
            };
            match decided? {
                Fold::Null => fold_value(
                    files,
                    file,
                    field(node, "alternative")?,
                    locals,
                    html,
                    depth + 1,
                ),
                Fold::Str(value) if value.is_empty() => fold_value(
                    files,
                    file,
                    field(node, "alternative")?,
                    locals,
                    html,
                    depth + 1,
                ),
                Fold::Str(_) => fold_value(
                    files,
                    file,
                    field(node, "consequence")?,
                    locals,
                    html,
                    depth + 1,
                ),
            }
        }
        "binary_expression" if file.name(node, "operator") == Some("+") => {
            let left = fold_value(files, file, field(node, "left")?, locals, html, depth + 1)?;
            let right = fold_value(files, file, field(node, "right")?, locals, html, depth + 1)?;
            match (left, right) {
                (Fold::Str(left), Fold::Str(right)) => Some(Fold::Str(left + &right)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A zero-argument function whose only browser result is one meta tag's content.
/// The non-browser arm must be `typeof document === "undefined"` returning null.
/// Any other return is a competing path and stays unresolved. Comments and non-meta
/// tags in the HTML are not reads.
fn meta_content(file: &File, func: Ast<'_>, html: &str) -> Option<Fold> {
    let body = field(func, "body")?;
    let returns = returns_in(body);
    let mut saw_host_null = false;
    let mut final_return = None;
    for ret in returns {
        if children(body).iter().any(|child| *child == ret) {
            if final_return.is_some() {
                return None;
            }
            final_return = Some(ret);
        } else if return_is_null(file, ret) && return_under_undefined_document(file, ret) {
            saw_host_null = true;
        } else {
            return None;
        }
    }
    if !saw_host_null {
        return None;
    }
    let final_return = final_return?;
    let expr = unwrap_expr(first(final_return)?);
    if expr.kind() != "ternary_expression" || !node_is_null(file, field(expr, "alternative")?) {
        return None;
    }
    let name = sole_meta_selector(file, body)?;
    let raw = match html_meta(html, &name) {
        MetaRead::Absent => String::new(),
        MetaRead::Value(value) => value,
        MetaRead::Competing => return None,
    };
    let trimmed = raw.trim().trim_end_matches('/').to_owned();
    if trimmed.is_empty() {
        Some(Fold::Null)
    } else {
        Some(Fold::Str(trimmed))
    }
}

fn return_is_null(file: &File, ret: Ast<'_>) -> bool {
    first(ret).is_some_and(|expr| node_is_null(file, expr))
}

fn node_is_null(file: &File, node: Ast<'_>) -> bool {
    let node = unwrap_expr(node);
    node.kind() == "null" || literal(file, node).is_some_and(|value| value.is_null())
}

fn return_under_undefined_document(file: &File, ret: Ast<'_>) -> bool {
    let mut cursor = ret.parent();
    while let Some(node) = cursor {
        if matches!(
            node.kind(),
            "function_declaration"
                | "function_expression"
                | "arrow_function"
                | "generator_function_declaration"
                | "method_definition"
                | "class_declaration"
        ) {
            return false;
        }
        if node.kind() == "if_statement"
            && field(node, "condition")
                .is_some_and(|condition| is_typeof_document_undefined(file, condition))
        {
            return true;
        }
        cursor = node.parent();
    }
    false
}

fn is_typeof_document_undefined(file: &File, condition: Ast<'_>) -> bool {
    let condition = unwrap_expr(condition);
    if condition.kind() != "binary_expression" || file.name(condition, "operator") != Some("===") {
        return false;
    }
    let Some(left) = field(condition, "left").map(unwrap_expr) else {
        return false;
    };
    let Some(right) = field(condition, "right").map(unwrap_expr) else {
        return false;
    };
    let (unary, other) = if left.kind() == "unary_expression" {
        (left, right)
    } else if right.kind() == "unary_expression" {
        (right, left)
    } else {
        return false;
    };
    if file.name(unary, "operator") != Some("typeof") {
        return false;
    }
    let Some(argument) = field(unary, "argument").or_else(|| first(unary)) else {
        return false;
    };
    let argument = unwrap_expr(argument);
    argument.kind() == "identifier"
        && file.text(argument) == "document"
        && literal(file, other)
            .and_then(|value| value.as_str().map(str::to_owned))
            .as_deref()
            == Some("undefined")
}

fn sole_meta_selector(file: &File, body: Ast<'_>) -> Option<String> {
    let mut names = Vec::new();
    fn walk(file: &File, node: Ast<'_>, root: bool, names: &mut Vec<String>) {
        if !root
            && matches!(
                node.kind(),
                "function_declaration"
                    | "function_expression"
                    | "arrow_function"
                    | "generator_function_declaration"
                    | "method_definition"
                    | "class_declaration"
            )
        {
            return;
        }
        if node.kind() == "call_expression"
            && let Some(function) = field(node, "function")
            && function.kind() == "member_expression"
            && file.name(function, "property") == Some("querySelector")
        {
            let name = first_arg(node)
                .and_then(|arg| literal(file, unwrap_expr(arg)))
                .and_then(|value| value.as_str().map(str::to_owned))
                .and_then(|text| meta_selector_name(&text))
                .unwrap_or_default();
            names.push(name);
        }
        for child in children(node) {
            walk(file, child, false, names);
        }
    }
    walk(file, body, true, &mut names);
    let [name] = names.as_slice() else {
        return None;
    };
    (!name.is_empty()).then(|| name.clone())
}

pub(super) fn meta_selector_name(text: &str) -> Option<String> {
    let rest = text.strip_prefix("meta[name=")?;
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let rest = rest.get(quote.len_utf8()..)?;
    let end = rest.find(quote)?;
    let name = &rest[..end];
    if rest.get(end + quote.len_utf8()..)? != "]" {
        return None;
    }
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then(|| name.to_owned())
}

pub(super) enum MetaRead {
    Absent,
    Value(String),
    Competing,
}

/// Read one meta tag's content. Comments and other elements are skipped. Two meta tags
/// with the same name and different content are competing and are not a static value.
pub(super) fn html_meta(html: &str, name: &str) -> MetaRead {
    let bytes = html.as_bytes();
    let mut index = 0;
    let mut found: Option<String> = None;
    while index < bytes.len() {
        if html[index..].starts_with("<!--") {
            let Some(end) = html[index + 4..].find("-->") else {
                break;
            };
            index += 4 + end + 3;
            continue;
        }
        if bytes[index] != b'<'
            || index + 1 >= bytes.len()
            || !bytes[index + 1].is_ascii_alphabetic()
        {
            index += utf8_width(bytes[index]);
            continue;
        }
        let rest = &html[index + 1..];
        let name_len = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .unwrap_or(rest.len());
        let tag = &rest[..name_len];
        let Some(tag_end) = tag_end_after(&html[index + 1 + name_len..]) else {
            break;
        };
        let close = index + 1 + name_len + tag_end;
        if tag.eq_ignore_ascii_case("meta") {
            let attrs = tag_attributes(&html[index..close]);
            if attrs
                .iter()
                .any(|(key, value)| key.eq_ignore_ascii_case("name") && value == name)
            {
                let content = attrs
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case("content"))
                    .map(|(_, value)| value.clone())
                    .unwrap_or_default();
                match &found {
                    Some(previous) if previous != &content => return MetaRead::Competing,
                    Some(_) => {}
                    None => found = Some(content),
                }
            }
        }
        index = close;
    }
    match found {
        Some(value) => MetaRead::Value(value),
        None => MetaRead::Absent,
    }
}

fn utf8_width(lead: u8) -> usize {
    match lead {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

fn tag_end_after(text: &str) -> Option<usize> {
    let mut quote = None;
    for (offset, ch) in text.char_indices() {
        match quote {
            Some(open) if ch == open => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(offset + ch.len_utf8()),
            None => {}
        }
    }
    None
}

fn tag_attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = tag.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_alphabetic() {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'-')
        {
            index += 1;
        }
        let key = tag[start..index].to_owned();
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            continue;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let quote = bytes[index];
        if quote == b'"' || quote == b'\'' {
            index += 1;
            let value_start = index;
            while index < bytes.len() && bytes[index] != quote {
                index += 1;
            }
            out.push((key, tag[value_start..index].to_owned()));
            if index < bytes.len() {
                index += 1;
            }
        }
    }
    out
}

fn load_spec(project: &Path, from: &str, spec: &str) -> Option<Manifest> {
    if !(spec.starts_with("./") || spec.starts_with("../")) || spec.contains(['?', '#', '%']) {
        return None;
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    if parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    load_local_manifest(project, &parts.join("/"))
}

fn load_url(project: &Path, url: &str) -> Option<Manifest> {
    // A fragment never reaches the server. A query can select an entirely different resource.
    let path = url.split_once('#').map_or(url, |(path, _)| path);
    if path.starts_with("//")
        || path.contains(['?', '%'])
        || path.trim() != path
        || path.chars().any(|c| c.is_ascii_control())
        || path.split('/').next()?.contains(':')
    {
        return None;
    }
    let relative = path
        .strip_prefix('/')
        .unwrap_or(path)
        .trim_start_matches("./");
    load_local_manifest(project, relative)
}

fn load_local_manifest(project: &Path, relative: &str) -> Option<Manifest> {
    if relative.is_empty()
        || relative.contains('\\')
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let full = project.join(relative);
    let canonical_project = project.canonicalize().ok()?;
    let canonical = full.canonicalize().ok()?;
    if !canonical.starts_with(&canonical_project) || !canonical.is_file() {
        return None;
    }
    let bytes = fs::read(&canonical).ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_FILE_BYTES {
        return None;
    }
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    Some(Manifest {
        path: relative.to_owned(),
        sha256,
        bytes,
        value,
        imported: false,
    })
}

fn bounded(value: &Value, depth: usize, count: &mut usize) -> bool {
    *count += 1;
    if depth > 6 || *count > MAX_VALUES {
        return false;
    }
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => true,
        Value::String(text) => text.len() <= 400,
        Value::Array(items) => items.iter().all(|item| bounded(item, depth + 1, count)),
        Value::Object(fields) => {
            fields.len() <= 32
                && fields.keys().all(|key| !key.is_empty() && key.len() <= 80)
                && fields.values().all(|item| bounded(item, depth + 1, count))
        }
    }
}
