//! Where the sources have each screen. A picture is no answer to that: another file can move the
//! screen in its own, and the picture stays as it is.

use super::Screens;
use dui_core::source_model::{Location, SourceModel};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Places {
    /// The file of the page, or else that of the route, by screen.
    known: BTreeMap<String, Location>,
    /// The files that were saved after `known` was found out.
    saved: BTreeSet<String>,
}

impl Places {
    fn of_model(model: &SourceModel) -> Self {
        let known = model.screens.iter().map(|screen| {
            let mut components = model.components.iter();
            let page = components.find(|component| component.id == screen.component);
            let place = page.map_or(&screen.location, |page| &page.location);
            (screen.id.clone(), place.clone())
        });
        Self {
            known: known.collect(),
            saved: BTreeSet::new(),
        }
    }

    /// Without a line when its file was saved since.
    pub(super) fn of(&self, screen: &str) -> Option<String> {
        let Location {
            file, line, column, ..
        } = self.known.get(screen)?;
        Some(if self.saved.contains(file) {
            file.clone()
        } else {
            format!("{file}:{line}:{column}")
        })
    }
}

impl Screens {
    /// The sources are what `model` says.
    pub(in crate::viewer::live) fn take_sources(&mut self, model: &SourceModel, revision: u64) {
        self.templates_of(model);
        self.replace_places(Places::of_model(model), revision);
    }

    /// Nobody knows what these files say now.
    pub(in crate::viewer::live) fn hear_of_saves(
        &mut self,
        files: &BTreeSet<String>,
        revision: u64,
    ) {
        let places = Places {
            known: self.places.known.clone(),
            saved: files.clone(),
        };
        self.replace_places(places, revision);
    }

    fn replace_places(&mut self, places: Places, revision: u64) {
        for (name, screen) in &mut self.known {
            if places.of(name) != self.places.of(name) {
                screen.revision = revision;
            }
        }
        self.places = places;
    }
}
