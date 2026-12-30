//! Makes a screen of a declared route and the component it shows.

use crate::{
    symbols::{Files, symbol},
    syntax::File,
};
use dui_core::source_model as m;
use std::collections::BTreeSet;

/// The components of the model, by the names that files know them by.
pub(super) struct Components<'a> {
    files: &'a Files,
    ids: BTreeSet<String>,
}

impl<'a> Components<'a> {
    pub(super) fn of(files: &'a Files, model: &m::SourceModel) -> Self {
        Self {
            files,
            ids: model
                .components
                .iter()
                .map(|component| component.id.clone())
                .collect(),
        }
    }

    pub(super) fn named(&self, file: &File, name: &str) -> Option<String> {
        let (target, exported) = symbol(self.files, file, name)?;
        self.exported(target, exported)
    }

    pub(super) fn exported(&self, file: &File, name: &str) -> Option<String> {
        let id = format!("{}#{name}", file.path);
        self.ids.contains(&id).then_some(id)
    }
}

pub(super) enum Address {
    Route(String),
    /// A route with parameters whose values are not known.
    Template(String),
}

pub(super) fn screen(address: Address, component: String, location: m::Location) -> m::Screen {
    let (id, route, route_template) = match address {
        Address::Route(route) => (format!("route:{route}"), Some(route), None),
        Address::Template(route) => (format!("route-template:{route}"), None, Some(route)),
    };
    let name = component
        .rsplit_once('#')
        .map_or(component.as_str(), |(_, name)| name);
    m::Screen {
        id,
        name: name.into(),
        route,
        route_template,
        component,
        layout_chain: Vec::new(),
        ends_at: None,
        shown_state: None,
        departures: Vec::new(),
        origin: m::Origin::Syntax,
        location,
    }
}

pub(super) fn has_screen(model: &m::SourceModel, id: &str) -> bool {
    model.screens.iter().any(|screen| screen.id == id)
}
