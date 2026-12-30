//! Owns choosing the screen an entry file shows when the project declares no route.

use super::component_rendering::ComponentRenderer;
use crate::{
    bootstrap::{self, Discovery},
    module_exports::resolve_default_export,
    symbols::Files,
    syntax::File,
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

/// Add the entry's screen. A mount that names no component returns the diagnostic to
/// report when no later step finds a screen either.
pub(super) fn add_entry_screen(
    renderer: &ComponentRenderer<'_>,
    model: &mut m::SourceModel,
) -> Option<m::Diagnostic> {
    let files = renderer.scope.files;
    let entry = renderer.entry;
    let entry_file = &files[entry];
    match bootstrap::discover_mounted_root(files, entry_file, model) {
        Discovery::Component(id) => {
            let screen = model.components.iter().find(|c| c.id == id).map(screen_of);
            model.screens.extend(screen);
            None
        }
        Discovery::InlineJsx { node, name } => {
            add_mounted_jsx(renderer, entry_file, node, name, model);
            None
        }
        Discovery::Unresolved { reason, location } => Some(m::Diagnostic {
            code: "unresolved-bootstrap-mount".into(),
            message: format!("{entry}: {reason}"),
            location: Some(location),
        }),
        Discovery::None => {
            let screen = exported_root(files, entry_file, model).map(screen_of);
            model.screens.extend(screen);
            None
        }
    }
}

fn screen_of(component: &m::Component) -> m::Screen {
    m::Screen {
        route_template: None,
        id: component.id.clone(),
        name: component.name.clone(),
        route: None,
        component: component.id.clone(),
        layout_chain: Vec::new(),
        ends_at: None,
        shown_state: None,
        departures: Vec::new(),
        origin: m::Origin::Syntax,
        location: component.location.clone(),
    }
}

fn add_mounted_jsx(
    renderer: &ComponentRenderer<'_>,
    file: &File,
    node: Ast<'_>,
    name: String,
    model: &mut m::SourceModel,
) {
    let base_id = format!("{}#{name}", file.path);
    let id = if model.components.iter().any(|c| c.id == base_id) {
        format!("{base_id}@mount@{}", node.start_byte())
    } else {
        base_id
    };
    let root = renderer.render_mounted_jsx(file, node, &id, model);
    let component = m::Component {
        id,
        name,
        location: file.loc(node),
        slots: Vec::new(),
        root,
    };
    model.screens.push(screen_of(&component));
    model.components.push(component);
}

/// The component the entry's default export names, else its only component, else the only
/// one it exports.
fn exported_root<'m>(
    files: &Files,
    entry_file: &File,
    model: &'m mut m::SourceModel,
) -> Option<&'m m::Component> {
    let default = match resolve_default_export(files, entry_file) {
        Ok(default) => Some(default),
        Err(error) => {
            if error.reason != "module does not declare a default export" {
                model.diagnostics.push(m::Diagnostic {
                    code: "unresolved-default-export".into(),
                    message: format!("{}: {}", entry_file.path, error.reason),
                    location: error.location,
                });
            }
            None
        }
    };
    let components = &model.components;
    if let Some((target, name)) = default {
        target.renderable_component_declaration(name)?;
        let id = format!("{}#{name}", target.path);
        if let Some(component) = components.iter().find(|c| c.id == id) {
            return Some(component);
        }
    }
    let candidates: Vec<_> = components
        .iter()
        .filter(|c| c.location.file == entry_file.path)
        .collect();
    if let [only] = candidates.as_slice() {
        return Some(only);
    }
    let exported: Vec<_> = entry_file
        .exported_names()
        .into_iter()
        .filter_map(|exported| candidates.iter().find(|c| c.name == exported).copied())
        .collect();
    match exported.as_slice() {
        [only] => Some(only),
        _ => None,
    }
}
