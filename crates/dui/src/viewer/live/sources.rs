//! What the analysis of the sources and the pictures of the running server say to each other.

use super::{Inner, LiveState, Openness};
use crate::viewer::hot_reload::{ScreenMap, ServedPictures};
use dui_core::source_model::SourceModel;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    sync::{Arc, Weak},
    time::Instant,
};

pub(super) fn start(inner: &Arc<Inner>) {
    let pictures: Weak<dyn ServedPictures> = Arc::downgrade(inner) as _;
    let session = &inner.source.session;
    session.stand_back_for(pictures);
    // An analysis that ends from now on tells it itself.
    if let Some(known) = session.sources() {
        inner.take_sources(known.model.source(), known.map.as_deref());
        inner.hear_of_saves(&known.saved);
    }
    inner.take_routes_note(session.routes_note().as_ref());
}

impl Inner {
    fn change_sources(&self, change: impl FnOnce(&mut LiveState)) {
        if let Some(mut state) = self.lock() {
            state.revision = self.common.next_revision();
            change(&mut state);
            self.changed.notify_all();
        }
    }
}

impl ServedPictures for Inner {
    fn are_at_work(&self) -> bool {
        self.lock().is_some_and(|state| {
            let is_opening = !state.shown.is_empty() && state.page == Openness::Opening;
            !state.paused
                && (is_opening
                    || !state.turns.are_free(Instant::now())
                    || state.screens.is_any_loading())
        })
    }

    fn hear_of_saves(&self, files: &BTreeSet<String>) {
        self.change_sources(|state| {
            state.saves += 1;
            state.save_count += u64::from(!state.turns.sees_saves());
            state.screens.hear_of_saves(files, state.revision);
        });
    }

    fn take_routes_note(&self, note: Option<&Value>) {
        if self
            .lock()
            .is_some_and(|state| state.routes.as_ref() != note)
        {
            self.change_sources(|state| state.routes = note.cloned());
        }
    }

    fn checking_routes(&self, checking: bool) {
        if let Some(mut state) = self.lock() {
            state.checking_routes = checking;
            if checking {
                super::rest::make_way(self, &mut state);
            }
            self.changed.notify_all();
        }
    }

    fn take_sources(&self, model: &SourceModel, map: Option<&ScreenMap>) {
        self.change_sources(|state| {
            if let Some(map) = map
                && let Some(gone) = state.map.take(map, state.revision)
            {
                state.taken.retain(|name, _| !gone.contains(name));
                state.screens.follow_map(map, &gone, state.revision);
                state.retire_missing_page();
                // A long server check must not delay the first load of a new route.
                super::rest::make_way(self, state);
            }
            state.screens.take_sources(model, state.revision);
        });
    }
}
