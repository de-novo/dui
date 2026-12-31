//! What the observers of an open document were told last. A browser calls an observer again when
//! its element has another size, so an outdated size is news and not a wrong answer.
use super::DOCUMENT;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Watched(BTreeMap<u32, Told>);

struct Told {
    /// The observer asked for the border box. It hears of no other change.
    border: bool,
    size: Option<[f64; 2]>,
}

impl Watched {
    pub(super) fn forget(&mut self, id: u32) {
        self.0.remove(&id);
    }

    fn size(&self, id: u32) -> Option<[f64; 2]> {
        self.0.get(&id).and_then(|told| told.size)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_watch(id: u32, border: bool) {
    let told = Told { border, size: None };
    DOCUMENT.with_borrow_mut(|c| c.watched.0.insert(id, told));
}

/// Whether anybody was told a size and still waits for another one.
#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_watches() -> bool {
    DOCUMENT.with_borrow(|c| c.watched.0.values().any(|told| told.size.is_some()))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_watched(id: u32) -> bool {
    DOCUMENT.with_borrow(|c| c.watched.size(id).is_some())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_border(id: u32) -> bool {
    DOCUMENT.with_borrow(|c| c.watched.0.get(&id).is_some_and(|told| told.border))
}

/// The size that the observer was told last, or NaN.
#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_told(id: u32, height: bool) -> f64 {
    let size = DOCUMENT.with_borrow(|c| c.watched.size(id));
    size.map_or(f64::NAN, |size| size[usize::from(height)])
}

/// Notes a proven size. False when the observer knows it already.
#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_tell(id: u32, w: f64, h: f64, bw: f64, bh: f64) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        // It was let go in the meantime, after its size had been gathered.
        let Some(told) = c.watched.0.get_mut(&id) else {
            return true;
        };
        let size = if told.border { [bw, bh] } else { [w, h] };
        told.size.replace(size) != Some(size)
    })
}

/// Gathers an observer once more. All of them are measured before the first one is called.
#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_again(id: u32) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        // The first size is still on its way.
        if c.watched.size(id).is_none() || c.queued.contains_key(&id) {
            return false;
        }
        c.queued.insert(id, 0);
        c.delivering.push(id);
        true
    })
}
