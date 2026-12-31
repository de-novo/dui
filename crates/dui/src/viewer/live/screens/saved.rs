//! Which screens a save can have made old although nobody can say so by a digest: the server writes
//! their document anew for each request.

use super::{Screen, Screens};
use crate::{
    served_changes::{Loaded, Varied},
    served_inputs::ServedInputs,
    served_words::Variation,
    silent_save::Saved,
    viewer::live::Condition,
};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

/// How long after a save, and after the first word of the server about it, the old text may still be
/// answered.
const SETTLES: Duration = Duration::from_secs(10);

pub(super) const UNSURE: &str = "A file was saved. The server writes this page anew for each request, so dui cannot tell whether the picture is old. It is drawn again.";

pub(super) const TOLD: &str =
    "The server sends another text now. dui cannot tell whether a file changed.";

/// Why a screen is to be loaded again although no digest says so: its document can have changed with
/// a save, or it changed although dui saw none. Then a file that git ignores can have changed, or a
/// clock in the page went on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Redraw {
    /// It is to be loaded for that. Neither a look at the server's answers nor another stylesheet for
    /// the old document takes this back.
    due: Option<Due>,
    /// It was drawn again without a save. This happens once until the next save.
    is_drawn: bool,
    /// The document changed once more, and the picture stays.
    pub(super) is_told: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Due {
    is_saved: bool,
    /// How many loads began for it so far.
    loads: usize,
}

/// What is known of such documents, and of the last save.
#[derive(Default)]
pub(super) struct Doubts {
    varied: Varied,
    save: Option<Save>,
}

struct Save {
    saved: Saved,
    /// When the server said its first word after it.
    answered: Option<Instant>,
}

impl Redraw {
    /// How many loads may begin for one redraw. A change that comes again and again ends each.
    const LOADS: usize = 3;

    pub(super) fn is_due(&self) -> bool {
        self.due.is_some()
    }

    /// A load of the screen begins.
    pub(super) fn begin(&mut self) {
        if let Some(due) = &mut self.due {
            due.loads += 1;
        }
    }

    fn begin_again(&mut self) {
        if let Some(due) = &mut self.due {
            due.loads = 0;
        }
    }

    /// The screen has another picture, which came from the server just now.
    pub(super) fn drawn(&mut self) {
        self.is_drawn |= self.due.is_some_and(|due| !due.is_saved);
        self.due = None;
        self.is_told = false;
    }
}

impl Doubts {
    /// How the documents among `inputs`, which were asked for after `began`, are older than the
    /// last save. Without a save since then nothing is.
    fn of(&self, inputs: &ServedInputs, began: Instant) -> Option<Variation> {
        let save = self.save.as_ref()?;
        let before = save.saved.before;
        let heard = save.answered.map_or(before, |word| word.max(before));
        let counts = |variation: &Variation| match variation {
            Variation::Request => false,
            Variation::Source => began < heard + SETTLES,
            Variation::Unknown => began < heard,
        };
        let documents = inputs.iter().filter(|(input, _)| input.is_document());
        let known = documents.filter_map(|(input, digest)| {
            let key = (input.clone(), digest.clone()?);
            self.varied.get(&key).copied()
        });
        // One that is known to be old needs no doubt.
        known
            .filter(counts)
            .min_by_key(|it| *it != Variation::Source)
    }

    /// The documents among `inputs` that say something else by now, with or without a save.
    fn changed(&self, inputs: &ServedInputs) -> impl Iterator<Item = Loaded> {
        let documents = inputs.iter().filter(|(input, _)| input.is_document());
        let loaded = documents.filter_map(|(input, digest)| Some((input.clone(), digest.clone()?)));
        loaded.filter(|loaded| self.varied.get(loaded) == Some(&Variation::Source))
    }

    pub(super) fn learn(&mut self, varied: &Varied) {
        self.varied.clone_from(varied);
    }
}

impl Screen {
    /// Gives the screen its turn when a save can have changed its document.
    pub(super) fn suspect(&mut self, doubts: &Doubts) {
        let inputs = match (&self.condition, &self.failed) {
            // Its stylesheet may be all that it waits for.
            (Condition::Current | Condition::Loading, _) => &self.inputs,
            (Condition::Failed(_), Some(failed)) => failed,
            (Condition::Failed(_), None) => return,
        };
        let Some(variation) = self.began.and_then(|began| doubts.of(inputs, began)) else {
            return;
        };
        if self.redraw.due.is_none_or(|due| !due.is_saved) {
            self.redraw.due = Some(Due {
                is_saved: true,
                loads: 0,
            });
        }
        if self.condition == Condition::Loading {
            return;
        }
        self.is_unsure = variation == Variation::Unknown && self.failed.is_none();
        self.condition = Condition::Loading;
    }

    /// Takes the notice and the turn back when the server sends the text of the picture again.
    pub(super) fn recall(&mut self, doubts: &Doubts) {
        let is_changed = doubts.changed(&self.inputs).next().is_some();
        self.redraw.is_told &= is_changed;
        let stays = |due: &Due| due.is_saved || is_changed;
        self.redraw.due = self.redraw.due.filter(stays);
    }

    /// A change to the sheet and the document can reach us before the file watcher
    /// sees the save. A restyle would show the old text as current and skip the
    /// later check for a clock, which only considers current screens.
    pub(super) fn check_restyle(&mut self, doubts: &Doubts) {
        if self.condition == Condition::Loading
            && !self.waiting.is_empty()
            && !self.redraw.is_due()
            && doubts.changed(&self.inputs).next().is_some()
        {
            self.draw_unsaved();
        }
    }

    fn draw_unsaved(&mut self) {
        if self.redraw.is_drawn {
            self.redraw.is_told = true;
        } else {
            self.redraw.due = Some(Due {
                is_saved: false,
                loads: 0,
            });
            self.condition = Condition::Loading;
        }
    }

    /// Keeps the turn that the screen has until it was drawn: another look can come before that.
    /// When no load came to a picture, it only says that it can be old. After a save it says why the
    /// last one failed, which was its condition `before`.
    pub(super) fn keep_turn(&mut self, before: &Condition) {
        let Some(due) = self.redraw.due else {
            return;
        };
        if self.condition != Condition::Current {
            return;
        }
        let is_over = due.loads >= Redraw::LOADS;
        match before {
            Condition::Failed(_) if is_over && due.is_saved => self.condition = before.clone(),
            Condition::Failed(_) | Condition::Loading | Condition::Current
                if is_over && !due.is_saved =>
            {
                self.redraw.due = None;
                self.redraw.is_told = true;
            }
            Condition::Failed(_) | Condition::Loading | Condition::Current => {
                self.condition = Condition::Loading;
            }
        }
    }
}

impl Screens {
    /// A file was `saved`. The server said `answered` when it had said something new since then.
    pub(in crate::viewer::live) fn saved(
        &mut self,
        shown: &str,
        saved: Saved,
        answered: Option<Instant>,
        revision: u64,
    ) {
        self.doubts.save = Some(Save { saved, answered });
        for (name, screen) in &mut self.known {
            let before = screen.condition.clone();
            screen.redraw.is_drawn = false;
            // What failed before this save can work now.
            screen.redraw.begin_again();
            if name != shown {
                screen.suspect(&self.doubts);
            }
            if screen.condition != before {
                screen.revision = revision;
            }
        }
    }

    /// The documents of current pictures that changed without a save. The `shown` screen hears of its
    /// changes itself.
    pub(in crate::viewer::live) fn changed_unsaved(&self, shown: &str) -> BTreeSet<Loaded> {
        let screens = self.known.iter().filter(|(name, screen)| {
            let is_current = screen.condition == Condition::Current && !screen.redraw.is_told;
            *name != shown && is_current
        });
        screens
            .flat_map(|(_, screen)| self.doubts.changed(&screen.inputs))
            .collect()
    }

    /// Draws the screens of these `changed` documents again. One that was drawn again for that
    /// since the last save only says that it can be old.
    pub(in crate::viewer::live) fn draw_unsaved(
        &mut self,
        shown: &str,
        changed: &BTreeSet<Loaded>,
        revision: u64,
    ) {
        for (name, screen) in &mut self.known {
            if name == shown
                || screen.condition != Condition::Current
                || screen.redraw.is_told
                || !self
                    .doubts
                    .changed(&screen.inputs)
                    .any(|document| changed.contains(&document))
            {
                continue;
            }
            screen.draw_unsaved();
            screen.revision = revision;
        }
    }

    pub(in crate::viewer::live) fn server_answered(&mut self, now: Instant) {
        if let Some(save) = &mut self.doubts.save {
            save.answered.get_or_insert(now);
        }
    }
}
