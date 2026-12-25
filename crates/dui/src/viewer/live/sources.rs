//! What the analysis of the sources and the pictures of the running server say to each other.

use super::{Inner, LiveState, Openness};
use crate::viewer::hot_reload::ServedPictures;
use dui_core::source_model::SourceModel;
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
    if let Some((model, saved)) = session.sources() {
        inner.take_sources(model.source());
        inner.hear_of_saves(&saved);
    }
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
            is_opening || !state.turns.are_free(Instant::now()) || state.screens.is_any_loading()
        })
    }

    fn hear_of_saves(&self, files: &BTreeSet<String>) {
        self.change_sources(|state| state.screens.hear_of_saves(files, state.revision));
    }

    fn take_sources(&self, model: &SourceModel) {
        self.change_sources(|state| state.screens.take_sources(model, state.revision));
    }
}
