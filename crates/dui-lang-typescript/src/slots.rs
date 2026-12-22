//! Owns listing the props, state and locals a component reads.
//!
//! `reader` holds the slots found so far, `patterns` reads destructuring patterns. `props`,
//! `local_values` and `hook_calls` each add the slots of one kind of declaration.

mod hook_calls;
mod local_values;
mod patterns;
mod props;
mod reader;

use self::{hook_calls::HookCall, reader::SlotReader};
use super::{
    class_initial_state, class_view, module_state,
    mutation::mutated_locals,
    symbols::Files,
    syntax::{File, children, field, first},
    url_params::apply_url_query_comparisons,
};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

pub(crate) use self::patterns::destructured_props;

/// Slots of the component `f` declares, in source order. `public_names` receives the public
/// key of every prop the body reads under another name.
pub(crate) fn slots(
    files: &Files,
    file: &File,
    f: Ast<'_>,
    id: &str,
    diagnostics: &mut Vec<m::Diagnostic>,
    public_names: &mut BTreeMap<String, String>,
) -> Vec<m::Slot> {
    if f.kind() == "method_definition" {
        let mut slots = class_view::props(file, f, id);
        if let Some(slot) = class_initial_state::initial_slot(file, f, id, &slots) {
            slots.push(slot);
        }
        return slots;
    }
    let mut reader = SlotReader {
        files,
        file,
        component: f,
        id,
        props_object: props_object_name(file, f),
        slots: Vec::new(),
        diagnostics,
    };
    reader.add_props(public_names);
    let Some(body) = field(f, "body") else {
        return reader.slots;
    };
    let mutated = mutated_locals(file, body);
    for declarator in children(body)
        .into_iter()
        .filter(|d| matches!(d.kind(), "lexical_declaration" | "variable_declaration"))
        .flat_map(children)
    {
        let (Some(pattern), Some(value)) = (field(declarator, "name"), field(declarator, "value"))
        else {
            continue;
        };
        if value.kind() != "call_expression" {
            reader.add_local_value(declarator, pattern, value, &mutated);
        } else if let Some(hook) = HookCall::new(files, file, declarator, pattern, value) {
            reader.add_hook_call(&hook, &mutated);
        }
    }
    let mut slots = reader.slots;
    slots.extend(module_state::render_call_slots(files, file, f, id));
    apply_url_query_comparisons(file, body, id, &mut slots);
    let mut seen = BTreeSet::new();
    slots.retain(|slot| seen.insert((slot.id.clone(), slot.name.clone())));
    slots
}

pub(crate) fn props_object_name<'a>(file: &'a File, f: Ast<'_>) -> Option<&'a str> {
    let param = field(f, "parameters").and_then(first)?;
    field(param, "pattern")
        .filter(|pattern| pattern.kind() == "identifier")
        .map(|pattern| file.text(pattern))
}
