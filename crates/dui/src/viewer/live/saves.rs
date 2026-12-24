//! Names a saved file that the developer's server says nothing about, beside the pictures.

use super::{Inner, ended};
use crate::silent_save::{LOOK, SaveWatch};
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
            let Some((last_word, shown, loaded)) = inner.lock().map(|state| {
                let loaded = state.screens.loaded(&state.shown);
                (state.last_word, state.shown.clone(), loaded)
            }) else {
                return;
            };
            let file = watch.look(Instant::now(), last_word).map(str::to_owned);
            let silence = file.map(|file| {
                let urls = loaded.keys().map(|input| input.url.as_str());
                let note = watch.note(&file, session.project(), urls);
                (shown, note)
            });
            inner.note(&cancel, silence);
        }
    });
}
