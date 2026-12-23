//! Content images shared between the cards of one asset folder.
//!
//! Every card of a saved run reads its images from the run's folder, so a picture the
//! screens have in common is read and decoded once. The store lives while a card of the
//! folder does, like the faces of [`crate::page_fonts`].

use crate::shared::{Images, SharedPaintContext};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
    rc::{Rc, Weak},
};

thread_local! {
    static FOLDERS: RefCell<BTreeMap<PathBuf, Weak<RefCell<Images>>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Let `context` draw from the image store of the live cards of `folder`, or make its own
/// store the folder's.
pub(crate) fn share(context: &mut SharedPaintContext, folder: &Path) {
    FOLDERS.with(|folders| {
        let mut folders = folders.borrow_mut();
        folders.retain(|_, store| store.strong_count() > 0);
        match folders.get(folder).and_then(Weak::upgrade) {
            Some(store) => context.use_image_store(store),
            None => {
                folders.insert(folder.to_owned(), Rc::downgrade(&context.image_store()));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_of_one_folder_share_a_store_while_one_lives() {
        let folder = Path::new("/run-a");
        let mut first = SharedPaintContext::default();
        let mut second = SharedPaintContext::default();
        let mut other = SharedPaintContext::default();
        share(&mut first, folder);
        share(&mut second, folder);
        share(&mut other, Path::new("/run-b"));
        assert!(Rc::ptr_eq(&first.image_store(), &second.image_store()));
        assert!(!Rc::ptr_eq(&first.image_store(), &other.image_store()));
        // Once every card of the folder is gone, a new card starts a new store.
        let old = Rc::downgrade(&first.image_store());
        drop((first, second));
        assert_eq!(old.strong_count(), 0);
        let mut third = SharedPaintContext::default();
        share(&mut third, folder);
        assert!(old.upgrade().is_none());
    }
}
