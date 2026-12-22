//! Evaluates external slots whose calls read only the static document.

use super::{
    super::{symbols::Files, syntax::File},
    syntax_queries::walk_all,
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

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
pub(super) fn link_static_document_calls(files: &Files, model: &mut m::SourceModel, html: &str) {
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
