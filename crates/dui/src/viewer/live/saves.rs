//! Names a saved file that the shown page did not hear of, beside the pictures, and says when a
//! file was saved: only then a screen can be old that nobody can compare with the server.

use super::{Inner, Openness, ended, screens::Note};
use crate::silent_save::{LOOK, SaveWatch, Shown, Unheard};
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
        let mut last = None;
        while !ended(&cancel) {
            thread::sleep(LOOK);
            let Some((page, shown, loaded)) = inner.lock().map(|state| {
                let page = Shown {
                    last_word: state.last_word,
                    read_after: state.read_after,
                    is_opening: state.page == Openness::Opening,
                };
                let loaded = state.screens.loaded(&state.shown);
                (page, state.shown.clone(), loaded)
            }) else {
                return;
            };
            let unheard = watch.look(Instant::now(), page);
            if watch.last() != last {
                last = watch.last();
                inner.change(&cancel, |state| state.saved(last));
            }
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
