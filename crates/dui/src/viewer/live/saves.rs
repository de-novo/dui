//! Names a saved file that the developer's server says nothing about, beside the pictures.

use super::{Inner, ScreenSource, ended};
use crate::silent_save::{LOOK, SaveWatch};
use std::{
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::Instant,
};

pub(super) fn start(inner: &Arc<Inner>, source: &Arc<ScreenSource>, cancel: &Arc<AtomicBool>) {
    let (inner, source, cancel) = (Arc::clone(inner), Arc::clone(source), Arc::clone(cancel));
    thread::spawn(move || {
        let Some(mut watch) = SaveWatch::open(&source.session.source_root(), Instant::now()) else {
            return;
        };
        while !ended(&cancel) {
            thread::sleep(LOOK);
            let Some((last_word, loaded)) = inner.lock().and_then(|state| {
                let shown = &state.shown.as_ref()?.screen;
                Some((state.last_word, state.screens.loaded(shown)))
            }) else {
                return;
            };
            let file = watch.look(Instant::now(), last_word).map(str::to_owned);
            let note = file.map(|file| {
                let urls = loaded.keys().map(|input| input.url.as_str());
                watch.note(&file, source.session.project(), urls)
            });
            inner.note(&cancel, note);
        }
    });
}
