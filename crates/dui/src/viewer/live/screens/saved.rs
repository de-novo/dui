//! Which screens a save can have made old although nobody can say so by a digest: the server writes
//! their document anew for each request.

use super::{Screen, Screens};
use crate::{
    served_changes::Varied, served_inputs::ServedInputs, served_words::Variation,
    silent_save::Saved, viewer::live::Condition,
};
use std::time::{Duration, Instant};

/// How long after a save, and after the first word of the server about it, the old text may still be
/// answered.
const SETTLES: Duration = Duration::from_secs(10);

pub(super) const UNSURE: &str = "A file was saved. The server writes this page anew for each request, so dui cannot tell whether the picture is old. It is drawn again.";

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

impl Doubts {
    /// How the documents among `inputs`, which were asked for after `began`, are older than the
    /// last save. Without a save since then nothing is: each draws a page once, however often
    /// somebody looks.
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

    pub(super) fn learn(&mut self, varied: &Varied) {
        self.varied.clone_from(varied);
    }
}

impl Screen {
    /// Gives the screen its turn when a save can have changed its document.
    pub(super) fn doubt(&mut self, doubts: &Doubts) {
        let inputs = match (&self.condition, &self.failed) {
            (Condition::Current, _) => &self.inputs,
            (Condition::Failed(_), Some(failed)) => failed,
            (Condition::Failed(_), None) | (Condition::Loading, _) => return,
        };
        let Some(variation) = self.began.and_then(|began| doubts.of(inputs, began)) else {
            return;
        };
        self.is_unsure = variation == Variation::Unknown && self.failed.is_none();
        self.condition = Condition::Loading;
    }
}

impl Screens {
    /// A file was `saved`. The server said its last news at `last_news`.
    pub(in crate::viewer::live) fn saved(
        &mut self,
        shown: &str,
        saved: Option<Saved>,
        last_news: Option<Instant>,
        revision: u64,
    ) {
        self.doubts.save = saved.map(|saved| Save {
            saved,
            answered: last_news.filter(|news| *news >= saved.after),
        });
        for (name, screen) in &mut self.known {
            let before = screen.condition.clone();
            if name != shown {
                screen.doubt(&self.doubts);
            }
            if screen.condition != before {
                screen.revision = revision;
            }
        }
    }

    pub(in crate::viewer::live) fn server_answered(&mut self, now: Instant) {
        if let Some(save) = &mut self.doubts.save {
            save.answered.get_or_insert(now);
        }
    }
}
