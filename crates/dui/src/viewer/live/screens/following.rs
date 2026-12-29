//! Which screens there are, as the sources gain and lose some.

use super::{Screen, Screens};
use crate::viewer::hot_reload::ScreenMap;
use std::collections::BTreeSet;

impl Screens {
    pub(in crate::viewer::live) fn contains(&self, name: &str) -> bool {
        self.known.contains_key(name)
    }

    /// Takes in new screens, each behind the one that it follows in the sources, and forgets those
    /// that are gone.
    pub(in crate::viewer::live) fn follow_map(
        &mut self,
        map: &ScreenMap,
        gone: &BTreeSet<String>,
        revision: u64,
    ) {
        self.order.retain(|name| !gone.contains(name));
        self.known.retain(|name, _| !gone.contains(name));
        let mut place = 0;
        for name in map.screens() {
            if let Some(known) = self.order.iter().position(|other| other == name) {
                place = known + 1;
                continue;
            }
            self.order.insert(place, name.to_owned());
            let screen = Screen {
                added: Some(revision),
                ..Screen::new(revision)
            };
            self.known.insert(name.to_owned(), screen);
            place += 1;
        }
    }
}
