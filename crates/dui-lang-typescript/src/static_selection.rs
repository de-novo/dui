//! Link a source-observed archive selection to a local JSON manifest.
//!
//! The pass does not execute the component. It reads a relative import or a fetch whose URL
//! folds to one project file, records that file as an ordinary source input (path and sha256),
//! and embeds the default index or key in the modeled expression. A `URLSearchParams` read stays
//! a separate query slot. A missing key is not replaced with another row. The card renders the
//! modeled value and does not fetch the manifest. Unreferenced JSON is not recorded.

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
const MAX_VALUES: usize = 4_096;

struct Manifest {
    path: String,
    bytes: Vec<u8>,
    value: Value,
    sha256: String,
    /// True when the binding is a JSON import. A folded fetch is a source file, not an import.
    imported: bool,
    /// Small bounded JSON can remain a literal in the model. Larger or deeper JSON is
    /// referenced by digest and hydrated through source inputs instead of inlined.
    inline: bool,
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
                model,
                file,
                files,
                &html,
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
        for (name, id) in &collections {
            if link_direct_props(model, file, name, &manifests[*id]) {
                linked_ids.insert(*id);
            }
        }
        for id in linked_ids {
            record_source_file(model, &file.path, &manifests[id]);
        }
    }
    link_static_document_calls(files, model, &html);
    link_static_json_effects(project, files, model, &html);
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
}

fn call_at_location<'a>(file: &'a File, location: &m::Location, source: &str) -> Option<Ast<'a>> {
    let mut found = None;
    walk_all(file.tree.root_node(), &mut |node| {
        if found.is_none()
            && node.kind() == "call_expression"
            && ((node.start_byte() as u32 == location.start
                && node.end_byte() as u32 == location.end)
                || (node.start_byte() as u32 >= location.start
                    && node.end_byte() as u32 <= location.end
                    && file.text(node) == source))
        {
            found = Some(node);
        }
    });
    found
}

/// Recompile render-time project calls whose only browser dependency is static document
/// metadata. Normal extraction correctly leaves those calls external because the document is
/// runtime data; this pass supplies the already shipped HTML as bounded evidence. If any part
/// of the function remains opaque, the slot is left untouched.
fn link_static_document_calls(files: &Files, model: &mut m::SourceModel, html: &str) {
    for component_index in 0..model.components.len() {
        for slot_index in 0..model.components[component_index].slots.len() {
            let slot = model.components[component_index].slots[slot_index].clone();
            if slot.kind != m::SlotKind::External || slot.initial.is_some() || slot.source.is_none()
            {
                continue;
            }
            let Some(file) = files.get(&slot.location.file) else {
                continue;
            };
            let Some(call) =
                call_at_location(file, &slot.location, slot.source.as_deref().unwrap_or(""))
            else {
                continue;
            };
            let names = model.components[component_index]
                .slots
                .iter()
                .map(|slot| {
                    (
                        slot.name.clone(),
                        m::Expr::Slot {
                            slot: slot.id.clone(),
                            path: vec![],
                        },
                    )
                })
                .collect();
            let mut compiler = crate::pure::Compiler::new(
                files,
                Some(crate::pure::HostScope {
                    path: file.path.clone(),
                    names,
                }),
            )
            .with_static_html(html);
            let Some(expr) = compiler.compile_render_call(file, call) else {
                continue;
            };
            if crate::pure::has_opaque(&expr) {
                continue;
            }
            model.components[component_index].slots[slot_index].initial = Some(expr);
        }
    }
}

/// Link a one-shot local JSON fetch effect into the external state it settles.
///
/// This is deliberately narrower than executing effects: the callback must read a response
/// through the built-in JSON path, the URL must fold to one project file, and the setter may
/// receive either that JSON value or one unary call of a pure project function. The pure
/// function is already bounded by the shared pure-expression compiler; cancellation flags,
/// cleanup and dependency bookkeeping are not modeled. Anything outside that shape remains
/// unknown.
fn link_static_json_effects(project: &Path, files: &Files, model: &mut m::SourceModel, html: &str) {
    struct Target {
        component: usize,
        slot: usize,
        file: String,
        component_id: String,
        state: String,
        setter: String,
    }

    let mut targets = Vec::new();
    for (component_index, component) in model.components.iter().enumerate() {
        for (slot_index, slot) in component.slots.iter().enumerate() {
            if !matches!(slot.kind, m::SlotKind::External | m::SlotKind::Local)
                || slot.first_visit.is_some()
                || (slot.kind == m::SlotKind::External && slot.initial.is_some())
                || (slot.kind == m::SlotKind::Local
                    && !matches!(slot.initial, Some(m::Expr::Literal { value: Value::Null })))
            {
                continue;
            }
            let Some(file) = files.get(&slot.location.file) else {
                continue;
            };
            let Some((state, setter)) = state_pair_for_slot(file, &slot.name) else {
                continue;
            };
            targets.push(Target {
                component: component_index,
                slot: slot_index,
                file: file.path.clone(),
                component_id: component.id.clone(),
                state,
                setter,
            });
        }
    }

    let mut linked_files = Vec::new();
    for target in targets {
        let Some(file) = files.get(&target.file) else {
            continue;
        };
        let Some((url, raw, argument)) = static_effect_binding(
            file,
            &target.state,
            &target.setter,
            files,
            html,
            model,
            &target.component_id,
        ) else {
            continue;
        };
        let Some(asset) = load_url(project, &url) else {
            continue;
        };
        let json = if asset.bytes.len() <= 64 * 1024 {
            m::Expr::Literal {
                value: asset.value.clone(),
            }
        } else {
            m::Expr::StaticAsset {
                path: asset.path.clone(),
                sha256: asset.sha256.clone(),
            }
        };
        let value = if argument.kind() == "identifier" && file.text(argument) == raw {
            json
        } else if argument.kind() == "call_expression" {
            let args = children(field(argument, "arguments").unwrap_or(argument));
            let [only] = args.as_slice() else {
                continue;
            };
            let only = unwrap_expr(*only);
            if only.kind() != "identifier" || file.text(only) != raw {
                continue;
            }
            let Some(callee_node) = field(argument, "function") else {
                continue;
            };
            let mut compiler = crate::pure::Compiler::new(files, None);
            let Some(callee) = compiler.compile_render_expression(file, callee_node) else {
                continue;
            };
            if crate::pure::has_opaque(&callee) {
                continue;
            }
            m::Expr::Call {
                callee: Box::new(callee),
                arguments: vec![json],
            }
        } else {
            continue;
        };
        let slot = &mut model.components[target.component].slots[target.slot];
        if slot.first_visit.is_none() {
            slot.first_visit = Some(value);
            linked_files.push((target.file.clone(), asset.path, asset.sha256));
        }
    }
    for (referrer, path, sha256) in linked_files {
        record_source_file(
            model,
            &referrer,
            &Manifest {
                path,
                bytes: Vec::new(),
                value: Value::Null,
                sha256,
                imported: false,
                inline: false,
            },
        );
    }
}

fn state_pair_for_slot(file: &File, state: &str) -> Option<(String, String)> {
    let mut out = None;
    walk_all(file.tree.root_node(), &mut |node| {
        if out.is_some()
            || node.kind() != "variable_declarator"
            || field(node, "name").is_none_or(|name| name.kind() != "array_pattern")
            || field(node, "value")
                .map(unwrap_expr)
                .is_none_or(|value| !is_react_hook(file, value, "useState"))
        {
            return;
        }
        let names: Vec<_> = children(field(node, "name").unwrap_or(node))
            .into_iter()
            .filter(|child| child.kind() == "identifier")
            .map(|child| file.text(child).to_owned())
            .collect();
        if names.len() == 2 && names[0] == state {
            out = Some((names[0].clone(), names[1].clone()));
        }
    });
    out
}

fn is_react_hook(file: &File, call: Ast<'_>, name: &str) -> bool {
    if call.kind() != "call_expression" {
        return false;
    }
    let Some(function) = field(call, "function") else {
        return false;
    };
    (function.kind() == "identifier" && file.text(function) == name)
        || (function.kind() == "member_expression" && file.name(function, "property") == Some(name))
}

fn walk_all<'a>(node: Ast<'a>, visit: &mut impl FnMut(Ast<'a>)) {
    visit(node);
    for child in children(node) {
        walk_all(child, visit);
    }
}

fn descendant_of(node: Ast<'_>, ancestor: Ast<'_>) -> bool {
    let mut current = Some(node);
    while let Some(item) = current {
        if item.id() == ancestor.id() {
            return true;
        }
        current = item.parent();
    }
    false
}

fn enclosing_function(mut node: Ast<'_>) -> Option<Ast<'_>> {
    while let Some(parent) = node.parent() {
        if matches!(
            parent.kind(),
            "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
        ) {
            return Some(parent);
        }
        node = parent;
    }
    None
}

fn find_declarator<'a>(file: &File, root: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut found = None;
    walk_all(root, &mut |node| {
        if found.is_none()
            && node.kind() == "variable_declarator"
            && field(node, "name").is_some_and(|pattern| {
                file.text(pattern) == name
                    || children(pattern)
                        .into_iter()
                        .any(|child| child.kind() == "identifier" && file.text(child) == name)
            })
        {
            found = Some(node);
        }
    });
    found
}

fn effect_callbacks<'a>(file: &File, root: Ast<'a>) -> Vec<Ast<'a>> {
    let mut out = Vec::new();
    walk_all(root, &mut |node| {
        if node.kind() == "call_expression"
            && is_react_hook(file, node, "useEffect")
            && let Some(callback) = first_arg(node).map(unwrap_expr)
            && matches!(callback.kind(), "arrow_function" | "function_expression")
        {
            out.push(callback);
        }
    });
    out
}

fn expression_roots(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    let node = unwrap_expr(node);
    match node.kind() {
        "identifier" | "shorthand_property_identifier" => {
            out.insert(file.text(node).to_owned());
        }
        "member_expression" | "subscript_expression" => {
            if let Some(object) = field(node, "object") {
                expression_roots(file, object, out);
            }
        }
        "call_expression" => {
            if let Some(arguments) = field(node, "arguments") {
                for argument in children(arguments) {
                    expression_roots(file, argument, out);
                }
            }
        }
        _ => {
            for child in children(node) {
                expression_roots(file, child, out);
            }
        }
    }
}

fn collect_instances(value: &Value, target: &str, out: &mut Vec<Value>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("instance")
                && object.get("component").and_then(Value::as_str) == Some(target)
            {
                out.push(value.clone());
            }
            for child in object.values() {
                collect_instances(child, target, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_instances(child, target, out);
            }
        }
        _ => {}
    }
}

fn singleton_instance_prop(model: &m::SourceModel, component: &str, prop: &str) -> Option<m::Expr> {
    let encoded = serde_json::to_value(model).ok()?;
    let mut instances = Vec::new();
    collect_instances(&encoded, component, &mut instances);
    let [instance] = instances.as_slice() else {
        return None;
    };
    let expression = instance.get("props")?.get(prop)?.clone();
    serde_json::from_value(expression).ok()
}

fn model_expr_value(model: &m::SourceModel, expr: &m::Expr, depth: usize) -> Option<Value> {
    if depth > 16 {
        return None;
    }
    match expr {
        m::Expr::Literal { value } => Some(value.clone()),
        m::Expr::Undefined => None,
        m::Expr::Slot { slot, path } => {
            let slot = model
                .components
                .iter()
                .flat_map(|component| component.slots.iter())
                .find(|candidate| candidate.id == *slot)?;
            let mut value = model_expr_value(model, slot.initial.as_ref()?, depth + 1)?;
            for key in path {
                value = value.get(key)?.clone();
            }
            Some(value)
        }
        m::Expr::Object { properties } => {
            let mut out = serde_json::Map::new();
            for (key, value) in properties {
                out.insert(key.clone(), model_expr_value(model, value, depth + 1)?);
            }
            Some(Value::Object(out))
        }
        m::Expr::Binary {
            operator,
            left,
            right,
        } if operator == "===" || operator == "!==" => {
            let left = model_expr_value(model, left, depth + 1)?;
            let right = model_expr_value(model, right, depth + 1)?;
            Some(Value::Bool((left == right) == (operator == "===")))
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            let condition = model_expr_value(model, condition, depth + 1)?;
            let truthy = match condition {
                Value::Null => false,
                Value::Bool(value) => value,
                Value::Number(value) => value.as_f64().is_some_and(|value| value != 0.),
                Value::String(value) => !value.is_empty(),
                Value::Array(_) | Value::Object(_) => true,
            };
            model_expr_value(
                model,
                if truthy { consequent } else { alternate },
                depth + 1,
            )
        }
        _ => None,
    }
}

fn singleton_prop_value(model: &m::SourceModel, component: &str, prop: &str) -> Option<Value> {
    let expression = singleton_instance_prop(model, component, prop)?;
    model_expr_value(model, &expression, 0)
}

fn setter_call_count(file: &File, root: Ast<'_>, setter: &str) -> usize {
    let mut count = 0;
    walk_all(root, &mut |node| {
        if node.kind() == "call_expression"
            && field(node, "function").is_some_and(|function| {
                function.kind() == "identifier" && file.text(function) == setter
            })
        {
            count += 1;
        }
    });
    count
}

fn fetch_url_argument<'a>(file: &File, call: Ast<'a>) -> Option<Ast<'a>> {
    let args = children(field(call, "arguments")?);
    let [url, options @ ..] = args.as_slice() else {
        return None;
    };
    if options.is_empty() {
        return Some(unwrap_expr(*url));
    }
    let [options] = options else {
        return None;
    };
    let options = unwrap_expr(*options);
    if options.kind() != "object" {
        return None;
    }
    for child in children(options) {
        if child.kind() != "pair" {
            return None;
        }
        let Some(key) = field(child, "key").and_then(|key| crate::render::object_key(file, key))
        else {
            return None;
        };
        if !matches!(key.as_str(), "cache" | "signal") {
            return None;
        }
    }
    Some(unwrap_expr(*url))
}

fn direct_fetch_argument<'a>(file: &File, node: Ast<'a>) -> Option<Ast<'a>> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression"
        || callee_name(file, node)? != "fetch"
        || file.bindings.contains_key("fetch")
        || scope_binds(file, file.tree.root_node(), "fetch")
        || locally_shadowed(file, node, "fetch")
    {
        return None;
    }
    fetch_url_argument(file, node)
}

fn promise_effect_binding<'a>(
    file: &'a File,
    callback: Ast<'a>,
    setter: &str,
) -> Option<(Ast<'a>, String, Ast<'a>)> {
    let mut found = None;
    walk_all(callback, &mut |node| {
        if found.is_some() || node.kind() != "call_expression" {
            return;
        }
        let Some(function) = field(node, "function") else {
            return;
        };
        if function.kind() != "member_expression" || file.name(function, "property") != Some("then")
        {
            return;
        }
        let Some(settle_callback) = first_arg(node).map(unwrap_expr) else {
            return;
        };
        if !matches!(
            settle_callback.kind(),
            "arrow_function" | "function_expression"
        ) || setter_call_count(file, settle_callback, setter) != 1
        {
            return;
        }
        let Some(raw) = sole_parameter(file, settle_callback).map(str::to_owned) else {
            return;
        };
        let mut setter_argument = None;
        walk_all(settle_callback, &mut |inner| {
            if setter_argument.is_some() || inner.kind() != "call_expression" {
                return;
            }
            if field(inner, "function").is_some_and(|function| {
                function.kind() == "identifier" && file.text(function) == setter
            }) {
                setter_argument = sole_argument(inner);
            }
        });
        let Some(setter_argument) = setter_argument else {
            return;
        };
        let Some(first_then) = field(function, "object").map(unwrap_expr) else {
            return;
        };
        if first_then.kind() != "call_expression" {
            return;
        }
        let Some(first_function) = field(first_then, "function") else {
            return;
        };
        if first_function.kind() != "member_expression"
            || file.name(first_function, "property") != Some("then")
        {
            return;
        }
        let Some(json_callback) = first_arg(first_then).map(unwrap_expr) else {
            return;
        };
        if !matches!(
            json_callback.kind(),
            "arrow_function" | "function_expression"
        ) || !file.text(json_callback).contains(".json")
        {
            return;
        }
        let Some(fetch_call) = field(first_function, "object").map(unwrap_expr) else {
            return;
        };
        let Some(fetch_arg) = direct_fetch_argument(file, fetch_call) else {
            return;
        };
        found = Some((fetch_arg, raw, setter_argument));
    });
    found
}

fn static_effect_binding<'a>(
    file: &'a File,
    state: &str,
    setter: &str,
    files: &Files,
    html: &str,
    model: &m::SourceModel,
    component_id: &str,
) -> Option<(String, String, Ast<'a>)> {
    let state_decl = find_declarator(file, file.tree.root_node(), state)?;
    let owner = enclosing_function(state_decl).unwrap_or(file.tree.root_node());
    for callback in effect_callbacks(file, owner) {
        if !descendant_of(callback, owner) {
            continue;
        }
        let mut result = None;
        walk_all(callback, &mut |node| {
            if result.is_some() || node.kind() != "call_expression" {
                return;
            }
            let Some(function) = field(node, "function") else {
                return;
            };
            if function.kind() != "identifier" || file.text(function) != setter {
                return;
            }
            let Some(argument) = sole_argument(node) else {
                return;
            };
            let raw = if argument.kind() == "identifier" {
                file.text(argument).to_owned()
            } else if argument.kind() == "call_expression" {
                let args = children(field(argument, "arguments").unwrap_or(argument));
                let [only] = args.as_slice() else {
                    return;
                };
                let only = unwrap_expr(*only);
                if only.kind() != "identifier" {
                    return;
                }
                file.text(only).to_owned()
            } else {
                return;
            };
            let Some(raw_decl) = find_declarator(file, callback, &raw) else {
                return;
            };
            let Some(raw_value) = field(raw_decl, "value").map(unwrap_await) else {
                return;
            };
            let Some(receiver) = json_receiver(file, raw_value) else {
                return;
            };
            if receiver.kind() != "identifier" {
                return;
            }
            let Some(response_decl) = find_declarator(file, callback, file.text(receiver)) else {
                return;
            };
            let Some(fetch_arg) = field(response_decl, "value")
                .map(unwrap_await)
                .and_then(|response| fetched_argument(file, response))
            else {
                return;
            };
            result = Some((fetch_arg, raw, argument));
        });
        if result.is_none() {
            result = promise_effect_binding(file, callback, setter);
        }
        let Some((fetch_arg, raw, argument)) = result else {
            continue;
        };
        let env = BTreeMap::new();
        if let Some(StaticValue::Str(url)) =
            eval_static_value(files, file, fetch_arg, &env, html, 0)
        {
            return Some((url, raw, argument));
        }
        let mut roots = BTreeSet::new();
        expression_roots(file, fetch_arg, &mut roots);
        if roots.len() != 1 {
            continue;
        }
        let root = roots.into_iter().next()?;
        let Some(value) = singleton_prop_value(model, component_id, &root) else {
            continue;
        };
        let mut env = BTreeMap::new();
        env.insert(root, static_json(&value));
        if let Some(StaticValue::Str(url)) =
            eval_static_value(files, file, fetch_arg, &env, html, 0)
        {
            return Some((url, raw, argument));
        }
    }
    None
}

fn manifest_expr(manifest: &Manifest) -> m::Expr {
    if manifest.inline {
        m::Expr::Literal {
            value: manifest.value.clone(),
        }
    } else {
        m::Expr::StaticAsset {
            path: manifest.path.clone(),
            sha256: manifest.sha256.clone(),
        }
    }
}

/// Link a JSON value passed directly to a component prop. This is the unselected form of
/// the same evidence: the source proved one project file and the component asked for the
/// decoded JSON value. Small values stay literals; large values are digest references.
fn link_direct_props(
    model: &mut m::SourceModel,
    file: &File,
    binding_name: &str,
    manifest: &Manifest,
) -> bool {
    let passes = program_jsx_passes(file);
    let mut props_for: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
    for (tag, prop, ident) in &passes {
        if ident != binding_name {
            continue;
        }
        let Some(component) = component_id(file, &tag) else {
            continue;
        };
        props_for
            .entry(prop.clone())
            .or_default()
            .insert((component, tag.clone()));
    }
    let mut linked = false;
    for (_prop, uses) in props_for {
        if uses.len() != 1 {
            continue;
        }
        let (target_id, _) = uses.into_iter().next().expect("one use");
        let Some(component) = model
            .components
            .iter_mut()
            .find(|component| component.id == target_id)
        else {
            continue;
        };
        let prop = passes
            .iter()
            .find(|(tag, _, ident)| {
                ident == binding_name
                    && component_id(file, tag).as_deref() == Some(component.id.as_str())
            })
            .map(|(_, prop, _)| prop.clone());
        let Some(prop) = prop else {
            continue;
        };
        if let Some(slot) = component
            .slots
            .iter_mut()
            .find(|slot| slot.name == prop && slot.initial.is_none())
        {
            slot.initial = Some(manifest_expr(manifest));
            linked = true;
        }
    }
    linked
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

fn link_props(
    project: &Path,
    model: &mut m::SourceModel,
    file: &File,
    files: &Files,
    html: &str,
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
    let mut row_files_to_record = Vec::new();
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
        let collection_expr = manifest_expr(manifest);
        let selected_expr = selected_expr(
            &query_id,
            &selection.key_field,
            array,
            default_row.clone(),
            &collection_expr,
            manifest.inline,
            matches!(selection.default, Default::IndexZero),
        );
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
                slot.initial = Some(expr);
                linked = true;
            }
        }
        // A row-dependent JSON read is a finite local input keyed by the same manifest rows.
        // Link it only when the binding is the fetched JSON value itself. A value passed
        // through application code stays unresolved because the extractor does not execute or
        // reproduce application transformations.
        if let Some((json_prop, json_expr, json_files)) = row_json_expr(
            project,
            file,
            files,
            html,
            bindings,
            binding_name,
            &props_for,
            array,
            selection,
            &component.id,
        ) {
            if let Some(slot) = component
                .slots
                .iter_mut()
                .find(|slot| slot.name == json_prop && slot.initial.is_none())
            {
                slot.initial = Some(json_expr);
                linked = true;
            }
            row_files_to_record.extend(json_files);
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
                source: Some(selection.query.clone()),
                origin: m::Origin::Syntax,
                location,
            },
        );
        linked_components.push((screen_id, screen_name, screen_location));
    }
    for (path, sha256) in row_files_to_record {
        record_source_file(
            model,
            &file.path,
            &Manifest {
                path,
                bytes: Vec::new(),
                value: Value::Null,
                sha256,
                imported: false,
                inline: false,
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

fn tree_uses_ident(file: &File, node: Ast<'_>, ident: &str) -> bool {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if node.kind() == "identifier" && file.text(node) == ident {
            return true;
        }
        pending.extend(children(node));
    }
    false
}

#[derive(Clone, Debug, PartialEq)]
enum StaticValue {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Object(BTreeMap<String, StaticValue>),
    Array(Vec<StaticValue>),
}

fn static_json(value: &Value) -> StaticValue {
    match value {
        Value::Null => StaticValue::Null,
        Value::Bool(value) => StaticValue::Bool(*value),
        Value::Number(value) => StaticValue::Number(value.as_f64().unwrap_or(f64::NAN)),
        Value::String(value) => StaticValue::Str(value.clone()),
        Value::Array(items) => StaticValue::Array(items.iter().map(static_json).collect()),
        Value::Object(fields) => StaticValue::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), static_json(value)))
                .collect(),
        ),
    }
}

fn static_truthy(value: &StaticValue) -> bool {
    match value {
        StaticValue::Undefined | StaticValue::Null => false,
        StaticValue::Bool(value) => *value,
        StaticValue::Number(value) => *value != 0.0 && !value.is_nan(),
        StaticValue::Str(value) => !value.is_empty(),
        StaticValue::Object(_) | StaticValue::Array(_) => true,
    }
}

fn static_text(value: &StaticValue) -> Option<String> {
    match value {
        StaticValue::Null => Some("null".into()),
        StaticValue::Undefined => Some("undefined".into()),
        StaticValue::Bool(value) => Some(value.to_string()),
        StaticValue::Number(value) if value.is_finite() => {
            if value.fract() == 0.0 {
                Some(format!("{}", *value as i64))
            } else {
                Some(value.to_string())
            }
        }
        StaticValue::Str(value) => Some(value.clone()),
        _ => None,
    }
}

fn static_same(left: &StaticValue, right: &StaticValue) -> bool {
    left == right
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        let c = *byte as char;
        if c.is_ascii_alphanumeric()
            || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
        {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

enum Flow {
    End,
    Return(StaticValue),
    Fail,
}

fn parameter_names<'a>(file: &'a File, function: Ast<'a>) -> Option<Vec<&'a str>> {
    let parameters = field(function, "parameters")?;
    let mut out = Vec::new();
    for parameter in children(parameters) {
        let name = match parameter.kind() {
            "identifier" => Some(file.text(parameter)),
            "required_parameter" | "optional_parameter" => file
                .name(parameter, "pattern")
                .or_else(|| file.name(parameter, "name")),
            _ => None,
        }?;
        out.push(name);
    }
    Some(out)
}

fn eval_static_statements(
    files: &Files,
    file: &File,
    statements: &[Ast<'_>],
    env: &mut BTreeMap<String, StaticValue>,
    html: &str,
    depth: usize,
) -> Flow {
    if statements.len() > 40 || depth > 10 {
        return Flow::Fail;
    }
    for statement in statements {
        match statement.kind() {
            "lexical_declaration" | "variable_declaration" => {
                for declarator in children(*statement) {
                    if declarator.kind() != "variable_declarator" {
                        return Flow::Fail;
                    }
                    let Some(name) = file.name(declarator, "name") else {
                        return Flow::Fail;
                    };
                    let Some(value) = field(declarator, "value") else {
                        return Flow::Fail;
                    };
                    let Some(value) = eval_static_value(files, file, value, env, html, depth + 1)
                    else {
                        return Flow::Fail;
                    };
                    env.insert(name.to_owned(), value);
                }
            }
            "if_statement" => {
                let Some(condition) = field(*statement, "condition").and_then(|condition| {
                    eval_static_value(files, file, condition, env, html, depth + 1)
                }) else {
                    return Flow::Fail;
                };
                let branch = if static_truthy(&condition) {
                    field(*statement, "consequence")
                } else {
                    field(*statement, "alternative").and_then(|clause| first(clause))
                };
                if let Some(branch) = branch {
                    let nested = if branch.kind() == "statement_block" {
                        children(branch)
                    } else {
                        vec![branch]
                    };
                    match eval_static_statements(files, file, &nested, env, html, depth + 1) {
                        Flow::End => {}
                        flow => return flow,
                    }
                }
            }
            "return_statement" => {
                return first(*statement)
                    .and_then(|value| eval_static_value(files, file, value, env, html, depth + 1))
                    .map(Flow::Return)
                    .unwrap_or(Flow::Return(StaticValue::Undefined));
            }
            "throw_statement" => return Flow::Fail,
            "expression_statement" | "type_alias_declaration" | "interface_declaration" => {}
            _ => return Flow::Fail,
        }
    }
    Flow::End
}

fn eval_static_function(
    files: &Files,
    file: &File,
    function: Ast<'_>,
    arguments: Vec<StaticValue>,
    html: &str,
    depth: usize,
) -> Option<StaticValue> {
    if depth > 10 {
        return None;
    }
    if let Some(meta) = meta_content(file, function, html) {
        return Some(match meta {
            Fold::Str(value) => StaticValue::Str(value),
            Fold::Null => StaticValue::Null,
        });
    }
    let names = parameter_names(file, function)?;
    if arguments.len() > names.len() {
        return None;
    }
    let mut env = BTreeMap::new();
    for (index, name) in names.iter().enumerate() {
        env.insert(
            (*name).to_owned(),
            arguments
                .get(index)
                .cloned()
                .unwrap_or(StaticValue::Undefined),
        );
    }
    let body = field(function, "body")?;
    if body.kind() != "statement_block" {
        return eval_static_value(files, file, body, &mut env, html, depth + 1);
    }
    match eval_static_statements(files, file, &children(body), &mut env, html, depth + 1) {
        Flow::Return(value) => Some(value),
        _ => None,
    }
}

fn eval_static_value(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &BTreeMap<String, StaticValue>,
    html: &str,
    depth: usize,
) -> Option<StaticValue> {
    if depth > 16 {
        return None;
    }
    let node = unwrap_await(node);
    if let Some(value) = literal(file, node) {
        return Some(static_json(&value));
    }
    match node.kind() {
        "undefined" => Some(StaticValue::Undefined),
        "identifier" | "shorthand_property_identifier" => env.get(file.text(node)).cloned(),
        "template_string" => {
            let mut out = String::new();
            for child in children(node) {
                match child.kind() {
                    "string_fragment" | "template_chars" => out.push_str(file.text(child)),
                    "template_substitution" | "substitution" => {
                        let value = first(child).and_then(|value| {
                            eval_static_value(files, file, value, env, html, depth + 1)
                        })?;
                        out.push_str(&static_text(&value)?);
                    }
                    _ => {}
                }
            }
            Some(StaticValue::Str(out))
        }
        "member_expression" | "subscript_expression" => {
            let object = field(node, "object")
                .and_then(|object| eval_static_value(files, file, object, env, html, depth + 1))?;
            let key = if node.kind() == "member_expression" {
                file.name(node, "property")?.to_owned()
            } else {
                let key = field(node, "index")
                    .and_then(|key| eval_static_value(files, file, key, env, html, depth + 1))?;
                static_text(&key)?
            };
            match object {
                StaticValue::Object(fields) => {
                    fields.get(&key).cloned().or(Some(StaticValue::Undefined))
                }
                StaticValue::Array(items) => key
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| items.get(index).cloned())
                    .or(Some(StaticValue::Undefined)),
                StaticValue::Null | StaticValue::Undefined
                    if field(node, "optional_chain").is_some() =>
                {
                    Some(StaticValue::Undefined)
                }
                _ => None,
            }
        }
        "ternary_expression" => {
            let condition = field(node, "condition").and_then(|condition| {
                eval_static_value(files, file, condition, env, html, depth + 1)
            })?;
            eval_static_value(
                files,
                file,
                field(
                    node,
                    if static_truthy(&condition) {
                        "consequence"
                    } else {
                        "alternative"
                    },
                )?,
                env,
                html,
                depth + 1,
            )
        }
        "unary_expression" if file.name(node, "operator") == Some("!") => {
            let value = field(node, "argument")
                .or_else(|| first(node))
                .and_then(|value| eval_static_value(files, file, value, env, html, depth + 1))?;
            Some(StaticValue::Bool(!static_truthy(&value)))
        }
        "binary_expression" => {
            let operator = file.name(node, "operator")?;
            let left_node = field(node, "left")?;
            let right_node = field(node, "right")?;
            let left = eval_static_value(files, file, left_node, env, html, depth + 1)?;
            match operator {
                "&&" => {
                    if static_truthy(&left) {
                        eval_static_value(files, file, right_node, env, html, depth + 1)
                    } else {
                        Some(left)
                    }
                }
                "||" => {
                    if static_truthy(&left) {
                        Some(left)
                    } else {
                        eval_static_value(files, file, right_node, env, html, depth + 1)
                    }
                }
                "??" => {
                    if matches!(left, StaticValue::Null | StaticValue::Undefined) {
                        eval_static_value(files, file, right_node, env, html, depth + 1)
                    } else {
                        Some(left)
                    }
                }
                "===" => {
                    let right = eval_static_value(files, file, right_node, env, html, depth + 1)?;
                    Some(StaticValue::Bool(static_same(&left, &right)))
                }
                "!==" => {
                    let right = eval_static_value(files, file, right_node, env, html, depth + 1)?;
                    Some(StaticValue::Bool(!static_same(&left, &right)))
                }
                "+" => {
                    let right = eval_static_value(files, file, right_node, env, html, depth + 1)?;
                    if matches!(left, StaticValue::Str(_)) || matches!(right, StaticValue::Str(_)) {
                        Some(StaticValue::Str(format!(
                            "{}{}",
                            static_text(&left)?,
                            static_text(&right)?
                        )))
                    } else if let (StaticValue::Number(a), StaticValue::Number(b)) = (&left, &right)
                    {
                        Some(StaticValue::Number(a + b))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        "call_expression" => {
            let function = field(node, "function")?;
            let argument_nodes = children(field(node, "arguments")?);
            let mut arguments = Vec::new();
            for argument in &argument_nodes {
                arguments.push(eval_static_value(
                    files,
                    file,
                    *argument,
                    env,
                    html,
                    depth + 1,
                )?);
            }
            if function.kind() == "member_expression" {
                let property = file.name(function, "property")?;
                let receiver = field(function, "object").and_then(|object| {
                    eval_static_value(files, file, object, env, html, depth + 1)
                })?;
                return match (property, receiver, arguments.len()) {
                    ("trim", StaticValue::Str(value), 0) => {
                        Some(StaticValue::Str(value.trim().into()))
                    }
                    _ => None,
                };
            }
            if function.kind() != "identifier" {
                return None;
            }
            let name = file.text(function);
            if name == "encodeURIComponent" && arguments.len() == 1 {
                return Some(StaticValue::Str(encode_uri_component(&static_text(
                    &arguments[0],
                )?)));
            }
            if name == "String" && arguments.len() == 1 {
                return Some(StaticValue::Str(static_text(&arguments[0])?));
            }
            let (target, export) = symbol(files, file, name)?;
            let declaration = function_decl(target, export)?;
            eval_static_function(files, target, declaration, arguments, html, depth + 1)
        }
        _ => None,
    }
}

fn direct_json_url<'a>(
    files: &Files,
    file: &'a File,
    node: Ast<'a>,
    run_binding: &str,
) -> Option<Ast<'a>> {
    fn json_url<'a>(files: &Files, file: &'a File, node: Ast<'a>) -> Option<Ast<'a>> {
        let node = unwrap_await(node);
        if node.kind() != "call_expression" {
            return None;
        }
        if let Some(name) = callee_name(file, node)
            && json_wrapper(files, file, name)
        {
            return sole_argument(node);
        }
        let receiver = json_receiver(file, node)?;
        fetched_argument(file, receiver)
    }

    let node = unwrap_await(node);
    if node.kind() == "call_expression" {
        return json_url(files, file, node);
    }
    if node.kind() != "ternary_expression" {
        return None;
    }
    let condition = field(node, "condition").map(unwrap_expr)?;
    if condition.kind() != "identifier" || file.text(condition) != run_binding {
        return None;
    }
    let consequence = field(node, "consequence").map(unwrap_expr)?;
    let alternate = field(node, "alternative").map(unwrap_expr)?;
    (alternate.kind() == "undefined").then(|| json_url(files, file, consequence))?
}

fn row_json_expr(
    project: &Path,
    file: &File,
    files: &Files,
    html: &str,
    bindings: &BTreeMap<String, Binding<'_>>,
    run_binding: &str,
    props_for: &BTreeMap<String, BTreeSet<String>>,
    rows: &[Value],
    selection: &Selection,
    component_id: &str,
) -> Option<(String, m::Expr, Vec<(String, String)>)> {
    let (json_prop, _, binding) = props_for.iter().find_map(|(prop, idents)| {
        if idents.len() != 1 {
            return None;
        }
        let ident = idents.iter().next()?;
        let binding = bindings.get(ident)?;
        (tree_uses_ident(file, binding.value, run_binding)
            && direct_json_url(files, file, binding.value, run_binding).is_some())
        .then(|| (prop.clone(), ident.clone(), binding))
    })?;
    let run_props = props_for.iter().find_map(|(prop, idents)| {
        (idents.len() == 1 && idents.contains(run_binding)).then_some(prop.clone())
    })?;
    let url_argument = direct_json_url(files, file, binding.value, run_binding)?;
    let mut pairs = Vec::new();
    let mut json_files = Vec::new();
    for row in rows {
        let key = row.get(&selection.key_field).and_then(Value::as_str)?;
        if key.is_empty() || key.contains('/') || key.contains('\\') || key.contains("..") {
            return None;
        }
        let mut environment = BTreeMap::new();
        environment.insert(run_binding.to_owned(), static_json(row));
        let StaticValue::Str(url) =
            eval_static_value(files, file, url_argument, &environment, html, 0)?
        else {
            return None;
        };
        let asset = load_url(project, &url)?;
        let value = if asset.bytes.len() <= 64 * 1024 {
            m::Expr::Literal {
                value: asset.value.clone(),
            }
        } else {
            m::Expr::StaticAsset {
                path: asset.path.clone(),
                sha256: asset.sha256.clone(),
            }
        };
        json_files.push((asset.path.clone(), asset.sha256.clone()));
        pairs.push(m::Expr::Array {
            items: vec![m::Expr::Literal { value: key.into() }, value],
        });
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
            source: Box::new(m::Expr::Array { items: pairs }),
        }),
        key: Box::new(selected_key),
    };
    let expr = m::Expr::Conditional {
        condition: Box::new(run_slot),
        consequent: Box::new(indexed),
        alternate: Box::new(m::Expr::Undefined),
    };
    Some((json_prop, expr, json_files))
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
    collection_expr: &m::Expr,
    inline: bool,
    default_is_index_zero: bool,
) -> m::Expr {
    let query = m::Expr::Slot {
        slot: query_id.into(),
        path: vec![],
    };
    let consequent = if inline {
        match default_row {
            Some(row) => m::Expr::Literal { value: row },
            None => m::Expr::Index {
                object: Box::new(m::Expr::Object {
                    properties: BTreeMap::new(),
                }),
                key: Box::new(m::Expr::Literal {
                    value: "missing".into(),
                }),
            },
        }
    } else {
        match default_row {
            Some(row) if default_is_index_zero => m::Expr::Index {
                object: Box::new(collection_expr.clone()),
                key: Box::new(m::Expr::Literal { value: 0.into() }),
            },
            Some(row) => row
                .get(key_field)
                .cloned()
                .map(|key| m::Expr::SelectRows {
                    source: Box::new(collection_expr.clone()),
                    field: key_field.into(),
                    equals: Box::new(m::Expr::Literal { value: key }),
                    first: true,
                })
                .unwrap_or_else(|| m::Expr::Index {
                    object: Box::new(m::Expr::Object {
                        properties: BTreeMap::new(),
                    }),
                    key: Box::new(m::Expr::Literal {
                        value: "missing".into(),
                    }),
                }),
            None => m::Expr::Index {
                object: Box::new(m::Expr::Object {
                    properties: BTreeMap::new(),
                }),
                key: Box::new(m::Expr::Literal {
                    value: "missing".into(),
                }),
            },
        }
    };
    let keys_are_strings = rows.iter().all(|row| {
        row.get(key_field)
            .and_then(Value::as_str)
            .is_some_and(|key| !key.is_empty())
    });
    let source = if inline {
        m::Expr::Literal {
            value: Value::Array(rows.to_vec()),
        }
    } else {
        collection_expr.clone()
    };
    let alternate = if keys_are_strings {
        m::Expr::Index {
            object: Box::new(m::Expr::Entries {
                source: Box::new(m::Expr::Project {
                    source: Box::new(source),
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
    fetch_url_argument(file, call)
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

fn meta_selector_name(text: &str) -> Option<String> {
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

pub(crate) enum MetaRead {
    Absent,
    Value(String),
    Competing,
}

/// Read one meta tag's content. Comments and other elements are skipped. Two meta tags
/// with the same name and different content are competing and are not a static value.
pub(crate) fn html_meta(html: &str, name: &str) -> MetaRead {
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
    let absolute = path.starts_with('/');
    let relative = path
        .strip_prefix('/')
        .unwrap_or(path)
        .trim_start_matches("./");
    load_local_manifest(project, relative).or_else(|| {
        absolute.then(|| load_local_manifest(project, &format!("public/{relative}")))?
    })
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
    const MAX_ASSET_BYTES: u64 = 16 * 1024 * 1024;
    if bytes.is_empty() || bytes.len() as u64 > MAX_ASSET_BYTES {
        return None;
    }
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let inline = bytes.len() as u64 <= MAX_BYTES && bounded(&value, 0, &mut 0);
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    Some(Manifest {
        path: relative.to_owned(),
        sha256,
        bytes,
        value,
        imported: false,
        inline,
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
