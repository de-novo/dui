//! Owns the sizes of the query containers in the last picture of a screen. The next execution
//! starts its styles with them, so that one expansion is enough where the sizes stayed.
//!
//! They are a guess about the new page. They count only when its own layout proves each of them
//! again; otherwise the rounds begin with none, as for a screen that was never shown.

use super::{
    super::request::PrepareModelRequest, cache_file, opening::window_key, plan::ExecutionPlan,
};
use std::{collections::BTreeMap, path::PathBuf};

/// Changes when the meaning of an entry does.
const FOLDER: &str = "container-sizes/v2";

/// The inline size of each container, by its place in the document.
type Sizes = BTreeMap<String, f64>;
/// The same as the bits of each number: only the very same size counts as proven again.
type Entry = BTreeMap<String, u64>;

pub(super) struct KeptContainers {
    place: Option<PathBuf>,
    sizes: Sizes,
}

impl KeptContainers {
    /// The sizes that the last execution of `request` left. They hold for one size of the window.
    pub(super) fn read(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan) -> Self {
        let place = window_key(request, plan).and_then(|key| cache_file::place(FOLDER, &key));
        let entry = place.as_ref().and_then(cache_file::read::<Entry>);
        Self {
            place,
            sizes: entry.map(sizes_of).unwrap_or_default(),
        }
    }

    pub(super) fn sizes(&self) -> &Sizes {
        &self.sizes
    }

    /// Keeps the `sizes` of a new picture for the next execution.
    pub(super) fn keep(&mut self, sizes: &Sizes) {
        let Some(place) = self.place.as_ref().filter(|_| self.sizes != *sizes) else {
            return;
        };
        if sizes.is_empty() {
            cache_file::remove(place);
        } else {
            cache_file::write(place, &entry_of(sizes));
        }
        self.sizes.clone_from(sizes);
    }
}

fn entry_of(sizes: &Sizes) -> Entry {
    let bits = |(id, size): (&String, &f64)| (id.clone(), size.to_bits());
    sizes.iter().map(bits).collect()
}

fn sizes_of(entry: Entry) -> Sizes {
    let size = |(id, bits)| (id, f64::from_bits(bits));
    entry.into_iter().map(size).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_the_very_same_after_it_was_kept() {
        let folder = tempfile::tempdir().expect("folder");
        let place = folder.path().join("entry.json");
        let sizes = Sizes::from([
            ("a@1".into(), 0.1 + 0.2),
            ("b@2".into(), 1_007.359_375_000_1),
        ]);
        let mut kept = KeptContainers {
            place: Some(place.clone()),
            sizes: Sizes::new(),
        };
        kept.keep(&sizes);
        assert_eq!(cache_file::read::<Entry>(&place).map(sizes_of), Some(sizes));
        kept.keep(&Sizes::new());
        assert!(!place.exists());
    }
}
