//! Names a saved file that the shown page did not hear of, beside the pictures.

use super::{Inner, Openness, ended, screens::Note};
use crate::silent_save::{LOOK, SaveWatch, Unheard};
use std::{
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::Instant,
};

pub(super) fn start(inner: &Arc<Inner>, cancel: &Arc<AtomicBool>) {
    let (inner, cancel) = (Arc::clone(inner), Arc::clone(cancel));
    thread::spawn(move || {
        let session = &inner.source.session;
        let Some(mut watch) = SaveWatch::open(&session.source_root(), Instant::now()) else {
            return;
        };
        while !ended(&cancel) {
            thread::sleep(LOOK);
            let Some((last_word, is_opening, shown, loaded)) = inner.lock().map(|state| {
                let loaded = state.screens.loaded(&state.shown);
                let is_opening = state.page == Openness::Opening;
                (state.last_word, is_opening, state.shown.clone(), loaded)
            }) else {
                return;
            };
            let unheard = watch.look(Instant::now(), last_word, is_opening);
            let note = unheard.map(|unheard| match unheard {
                Unheard::Opening(file) => Note::Opening(format!(
                    "{file} was saved. What it changes shows as soon as the screen is open."
                )),
                Unheard::Silent(file) => {
                    let urls = loaded.keys().map(|input| input.url.as_str());
                    Note::Silent(watch.note(&file, session.project(), urls))
                }
            });
            let silence = note.map(|note| (shown, note));
            inner.note(&cancel, silence);
        }
    });
}
