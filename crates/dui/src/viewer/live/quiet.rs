//! When the server may be asked for a document. A server can keep an update for the open pages only
//! until somebody asks for a document, which has all of it. The developer's browser is one of those
//! pages: a question of dui between the word of an update and the browser's request for it would
//! take the update away from it.

use crate::{
    served_inputs::{ServedInputs, keeps_updates},
    silent_save::ProjectFiles,
};
use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// The file of a workspace whose own server is most likely one of those.
const WORKSPACE: &str = "angular.json";
/// How long the server has to be silent. Measured: a page asks for its update up to 163 ms after the
/// word of it.
const QUIET: Duration = Duration::from_secs(1);
/// How long the word about a save is waited for. A build can take long, and a server says nothing of
/// a file that it does not need.
const BUILD: Duration = Duration::from_secs(10);
/// How long a look at the files counts for the next documents. A project can have many files, and
/// a build after a save takes longer.
const LOOK: Duration = Duration::from_millis(100);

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
    /// Since when the word about a save is waited for. More saves do not begin that again: while no
    /// page is open, nobody hears their words, and no page could ever open.
    waits: Option<Instant>,
    word: Option<Instant>,
    /// The save that the last word can be about.
    told: Option<Instant>,
}

impl Times {
    fn since(now: Instant) -> Self {
        Self {
            looked: now,
            save: None,
            waits: None,
            word: None,
            told: None,
        }
    }

    fn look(&mut self, now: Instant, is_saved: bool) {
        if is_saved {
            if self.is_built(now) {
                self.waits = Some(now);
            }
            self.save = Some([self.looked, now]);
        }
        self.looked = now;
    }

    /// Whether the server spoke after the newest save, or was waited for long enough.
    fn is_built(&self, now: Instant) -> bool {
        self.save.is_none_or(|[before, _]| {
            self.word.is_some_and(|word| word > before)
                || self
                    .waits
                    .is_none_or(|since| now.duration_since(since) >= BUILD)
        })
    }

    /// The server said something at `now`. The first word after a save is about it, and so can be
    /// each other one that follows soon: a build can end in several.
    fn hear(&mut self, now: Instant) {
        let before = self.word.filter(|word| *word < now);
        let goes_on = before.is_some_and(|word| now.duration_since(word) < QUIET);
        let told = self.save.and_then(|[old, seen]| {
            let is_first = before.is_none_or(|word| word <= old);
            (is_first || now.duration_since(seen) < BUILD).then_some(seen)
        });
        self.told = told.or(self.told.filter(|_| goes_on));
        self.word = self.word.max(Some(now));
    }

    fn is_quiet(&self, now: Instant) -> bool {
        let is_silent = self
            .word
            .is_none_or(|word| now.duration_since(word) >= QUIET);
        is_silent && self.is_built(now)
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

    /// The server said something to an open page at that time.
    pub(super) fn hear(&self, at: Instant) {
        if self
            .lock()
            .as_ref()
            .is_some_and(|it| it.times.word >= Some(at))
        {
            return;
        }
        // The save that it is about can be one that nobody has seen yet.
        let is_saved = self.look();
        if let Some(watch) = self.lock().as_mut() {
            // It can also be a save after the word, whose own word comes soon. No word is newer than
            // the last look: it would count for the next save as well, which nobody has seen yet.
            watch
                .times
                .hear(if is_saved { watch.times.looked } else { at });
        }
    }

    /// Looks for saved files, and whether there are any. A build begins with one, before the server
    /// says anything.
    fn look(&self) -> bool {
        self.lock().as_mut().is_some_and(|watch| {
            let now = Instant::now();
            let is_saved = watch.files.as_mut().is_some_and(ProjectFiles::has_save);
            watch.times.look(now, is_saved);
            is_saved
        })
    }

    /// Whether a document may be asked for, as far as it is known.
    pub(super) fn is_quiet(&self) -> bool {
        self.lock()
            .as_ref()
            .is_none_or(|watch| watch.times.is_quiet(Instant::now()))
    }

    /// The same after a look at the files. For the moment before the question.
    pub(super) fn may_ask(&self) -> bool {
        let is_fresh = |watch: &Watch| watch.times.looked.elapsed() < LOOK;
        if !self.lock().as_ref().is_some_and(is_fresh) {
            self.look();
        }
        self.is_quiet()
    }

    /// Whether the last word can be about a file that was saved after `start`.
    pub(super) fn told_of_save_since(&self, start: Instant) -> bool {
        let watch = self.lock();
        let told = watch.as_ref().and_then(|watch| watch.times.told);
        told.is_some_and(|seen| seen > start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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
        times.hear(word);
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
        times.hear(start + MOMENT);
        times.look(start + QUIET * 2, true);
        assert!(!times.is_quiet(start + QUIET * 3));
    }

    #[test]
    fn only_the_words_that_can_be_about_a_save_are() {
        let start = Instant::now();
        let mut times = Times::since(start);
        times.look(start + MOMENT, false);
        times.hear(start + MOMENT);
        assert_eq!(times.told, None);
        let saved = start + QUIET * 2;
        times.look(saved, true);
        // The build takes long, and its second word comes right after the first.
        let word = saved + BUILD * 2;
        for word in [word, word + QUIET / 2] {
            times.hear(word);
            assert_eq!(times.told, Some(saved));
        }
        times.hear(word + QUIET * 2);
        assert_eq!(times.told, None);
        // The word of a save can be followed by another one of the same build, after a pause.
        let again = word + BUILD;
        times.look(again, true);
        for word in [again + MOMENT, again + QUIET * 3] {
            times.hear(word);
            assert_eq!(times.told, Some(again));
        }
    }

    #[test]
    fn the_word_of_one_save_is_none_of_the_next_when_nobody_looks_in_between() {
        let folder = tempfile::tempdir().expect("folder");
        let git = std::process::Command::new("git")
            .arg("-C")
            .arg(folder.path())
            .args(["init", "--quiet"])
            .status();
        assert!(git.expect("git").success());
        let save = |text: &str| fs::write(folder.path().join("notes.html"), text).expect("save");
        save("1");
        let quiet = Quiet(Mutex::new(Some(Watch::of(folder.path()))));
        save("first");
        quiet.hear(Instant::now());
        save("the second");
        assert!(quiet.look(), "it is seen");
        let mut watch = quiet.lock();
        let times = &mut watch.as_mut().expect("a watch").times;
        let [_, seen] = times.save.expect("the second save");
        assert!(!times.is_quiet(seen + QUIET * 2), "it is not built yet");
        times.hear(seen + BUILD * 2);
        assert_eq!(times.told, Some(seen));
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

    #[test]
    fn saves_that_nobody_hears_of_hold_nobody_back_for_ever() {
        let start = Instant::now();
        let often = BUILD / 2 + MOMENT;
        let mut times = Times::since(start);
        times.look(start, true);
        times.look(start + often, true);
        assert!(!times.is_quiet(start + BUILD - MOMENT));
        assert!(times.is_quiet(start + BUILD), "a page can open");
        // The one after that is waited for as long.
        let next = start + often * 2;
        times.look(next, true);
        assert!(!times.is_quiet(next + BUILD - MOMENT));
        assert!(times.is_quiet(next + BUILD));
        // So is one after a word.
        times.look(next + often, true);
        times.look(next + often + MOMENT, false);
        times.hear(next + often + MOMENT);
        let later = next + often * 2;
        times.look(later, true);
        assert!(!times.is_quiet(later + BUILD - MOMENT));
        assert!(times.is_quiet(later + BUILD));
    }
}
