//! The one try to open a page at the time of its picture.
//!
//! A page can be as wide as the time that it writes. Each document of a server has a later time, so
//! the page that is to stay open never has the sizes of the picture. Then the next try runs at the
//! time of that picture. It is one try: when that page is refused as well, no other one follows
//! until something changes.

use super::{
    Inner, News, ended,
    follower::Found,
    repair::{Ended, has_changed},
};
use crate::browserless_expand::Unconfirmed;
use std::{sync::atomic::AtomicBool, thread, time::Duration};

const CHECK: Duration = Duration::from_millis(50);

/// A page that was refused because its layout has other sizes than the picture.
pub(super) struct SameTime {
    pub(super) picture: Unconfirmed,
    pub(super) reason: String,
    /// What was known of saves then. After another one the page has its own time again.
    news: News,
}

impl SameTime {
    /// The try that has to follow a page which ended with `found`. Nothing when the page ended for
    /// another reason or something changed since `news`.
    pub(super) fn after(inner: &Inner, found: &Found, news: News) -> Option<Self> {
        let picture = found.unconfirmed.filter(|_| !found.was_open)?;
        (inner.news() == news).then(|| Self {
            picture,
            reason: found.refused.clone().unwrap_or_default(),
            news,
        })
    }

    pub(super) fn still_holds(&self, inner: &Inner) -> bool {
        inner.news() == self.news
    }

    /// Waits for news, or until the server has another version of something else than the document:
    /// that one is another for each question.
    pub(super) fn wait_for_change(
        &self,
        inner: &Inner,
        screen: &str,
        found: &Found,
        cancel: &AtomicBool,
    ) {
        let is_wanted = || !ended(cancel) && self.still_holds(inner);
        let page = found.last.clone().unwrap_or_else(|| {
            let pictured = inner.lock().map(|state| state.screens.loaded(screen));
            Ended::drawn(pictured.unwrap_or_default())
        });
        let page = Ended::without_documents(page.loaded);
        let page = (!page.loaded.is_empty()).then_some(page);
        while is_wanted() {
            match &page {
                Some(page) if has_changed(inner, screen, page, &is_wanted) => return,
                Some(_) => {}
                None => thread::sleep(CHECK),
            }
        }
    }
}
