//! When the server may be asked for a document. A server can keep an update for the open pages only
//! until somebody asks for a document, which has all of it. The developer's browser is one of those
//! pages: a question of dui between the word of an update and the browser's request for it would
//! take the update away from it.

use crate::{served_inputs::ServedInputs, silent_save::ProjectFiles};
use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};
use url::Url;

/// The file of a workspace whose own server is most likely one of those.
const WORKSPACE: &str = "angular.json";
/// Where such a server answers for its updates.
const UPDATES: &str = "/@ng/component";
/// How long the server has to be silent. Measured: a page asks for its update up to 22 ms after the
/// word of it.
const QUIET: Duration = Duration::from_secs(1);
/// How long the word about a save is waited for. A build can take long, and a server says nothing of
/// a file that it does not need.
const BUILD: Duration = Duration::from_secs(10);

/// The saves and the words of a server that keeps updates like that. Of any other server this knows
/// nothing, and holds nothing back.
#[derive(Default)]
pub(super) struct Quiet(Mutex<Option<Watch>>);

struct Watch {
    files: Option<ProjectFiles>,
    times: Times,
}

struct Times {
    /// When the files were looked at last.
    looked: Instant,
    /// The newest save: the file was still the old one at the first time, and new at the second.
    save: Option<[Instant; 2]>,
    word: Option<Instant>,
}

/// Whether a page that `loaded` this is from a server that keeps updates.
pub(super) fn keeps_updates(loaded: &ServedInputs) -> bool {
    let keeps = |url: &str| Url::parse(url).is_ok_and(|url| url.path() == UPDATES);
    loaded.keys().any(|input| keeps(&input.url))
}

impl Times {
    fn since(now: Instant) -> Self {
        Self {
            looked: now,
            save: None,
            word: None,
        }
    }

    fn look(&mut self, now: Instant, is_saved: bool) {
        if is_saved {
            self.save = Some([self.looked, now]);
        }
        self.looked = now;
    }

    fn is_quiet(&self, now: Instant) -> bool {
        let is_silent = self
            .word
            .is_none_or(|word| now.duration_since(word) >= QUIET);
        let is_built = self.save.is_none_or(|[before, seen]| {
            self.word.is_some_and(|word| word > before) || now.duration_since(seen) >= BUILD
        });
        is_silent && is_built
    }
}

impl Watch {
    fn of(root: &Path) -> Self {
        Self {
            times: Times::since(Instant::now()),
            files: ProjectFiles::open(root),
        }
    }
}

impl Quiet {
    /// Expects such a server before the first page of `project` tells: a save can come during the
    /// first questions. `root` has the sources.
    pub(super) fn expecting(project: &Path, root: &Path) -> Self {
        let is_likely = project
            .ancestors()
            .any(|folder| folder.join(WORKSPACE).is_file());
        Self(Mutex::new(is_likely.then(|| Watch::of(root))))
    }

    fn lock(&self) -> MutexGuard<'_, Option<Watch>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Learns from what a page `loaded` whether the server keeps updates. `root` has the sources.
    pub(super) fn learn(&self, loaded: &ServedInputs, root: impl FnOnce() -> Box<Path>) {
        if !self.applies() && keeps_updates(loaded) {
            let watch = Watch::of(&root());
            self.lock().get_or_insert(watch);
        }
    }

    /// Whether the server keeps updates.
    pub(super) fn applies(&self) -> bool {
        self.lock().is_some()
    }

    /// The server said something to an open page.
    pub(super) fn hear(&self) {
        // The save that it is about can be one that nobody has seen yet.
        self.look();
        if let Some(watch) = self.lock().as_mut() {
            watch.times.word = Some(Instant::now());
        }
    }

    /// Looks for saved files. A build begins with one, before the server says anything.
    fn look(&self) {
        if let Some(watch) = self.lock().as_mut() {
            let now = Instant::now();
            let is_saved = watch.files.as_mut().is_some_and(ProjectFiles::has_save);
            watch.times.look(now, is_saved);
        }
    }

    /// Whether a document may be asked for, as far as it is known.
    pub(super) fn is_quiet(&self) -> bool {
        self.lock()
            .as_ref()
            .is_none_or(|watch| watch.times.is_quiet(Instant::now()))
    }

    /// The same after a look at the files. For the moment before the question.
    pub(super) fn may_ask(&self) -> bool {
        self.look();
        self.is_quiet()
    }

    /// Whether a file was saved after `start`.
    pub(super) fn has_save_since(&self, start: Instant) -> bool {
        let watch = self.lock();
        let save = watch.as_ref().and_then(|watch| watch.times.save);
        save.is_some_and(|[_, seen]| seen > start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOMENT: Duration = Duration::from_millis(10);

    #[test]
    fn a_save_holds_documents_back_until_its_word_is_over() {
        let start = Instant::now();
        let mut times = Times::since(start);
        assert!(times.is_quiet(start));
        let saved = start + QUIET;
        times.look(saved, true);
        assert!(!times.is_quiet(saved));
        assert!(!times.is_quiet(saved + BUILD - MOMENT));
        let word = saved + QUIET * 2;
        times.word = Some(word);
        assert!(!times.is_quiet(word));
        assert!(times.is_quiet(word + QUIET));
        // Another save during that time starts the wait again.
        let again = word + QUIET / 2;
        times.look(again, false);
        times.look(again + MOMENT, true);
        assert!(!times.is_quiet(word + QUIET));
        assert!(times.is_quiet(again + MOMENT + BUILD));
    }

    #[test]
    fn an_earlier_word_is_no_answer_to_a_save() {
        let start = Instant::now();
        let mut times = Times::since(start);
        times.look(start + MOMENT, false);
        times.word = Some(start + MOMENT);
        times.look(start + QUIET * 2, true);
        assert!(!times.is_quiet(start + QUIET * 3));
    }

    #[test]
    fn a_save_that_the_server_says_nothing_about_holds_nobody_back_for_long() {
        let start = Instant::now();
        let mut times = Times::since(start);
        times.look(start, true);
        assert!(times.is_quiet(start + BUILD));
        times.look(start + BUILD + MOMENT, false);
        assert!(times.is_quiet(start + BUILD + MOMENT));
    }
}
