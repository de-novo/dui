//! What is known about each screen of the run: its picture, whether that is what the server has
//! now, and what it was made of.

mod following;
mod mistakes;
mod order;
mod places;
mod saved;
mod source;

pub(in crate::viewer) use self::source::ScreenSource;
use self::{
    mistakes::Mistakes,
    places::Places,
    saved::{Doubts, Redraw, TOLD, UNSURE},
};
use super::{
    Condition, Outcome,
    kept::{Job, Restylable},
    undrawn::undrawn_in,
};
use crate::{
    restyle::{Restyle, SheetSwaps},
    served_changes::{Harmless, Recorded, ServedAnswers},
    served_inputs::{Reach, ServedInput, ServedInputs, lost, reach, refusal, replaced},
};
use dui_render_browserless::budget::used_up_budget_of;
pub(super) use order::Room;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};

/// A page that fails after so long got no answer in time: the server was busy with something else.
/// One that is refused fails sooner.
const LATE: Duration = Duration::from_secs(20);
/// How often such a page loads again without news.
const LATE_TRIES: u32 = 2;

pub(super) struct Picture {
    pub(super) number: u64,
    pub(super) model: Arc<[u8]>,
    pub(super) times: Value,
    /// The elements whose content is missing in it.
    undrawn: Option<String>,
}

impl Picture {
    /// Why this is not what the page comes to, when the sizes that its scripts were told are not
    /// those that it has with them.
    fn unsettled(&self) -> Option<String> {
        is_partial(&self.times).then(|| {
            let differs = self.times["layoutRefutes"].as_str();
            let differs = differs.map_or_else(String::new, |differs| format!("\n{differs}"));
            // A narrow card shows one or two lines of about thirty letters.
            format!(
                "Its scripts read other sizes.\nIt stays until the next save.\nThe sizes that its \
                 scripts asked for did not agree with its layout.{differs}"
            )
        })
    }
}

fn is_partial(times: &Value) -> bool {
    times["partial"] == true
}

/// What to say about a saved file that the page of a screen did not hear of.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Note {
    /// The page is not open yet.
    Opening(String),
    /// The page is open, and the server sent it nothing.
    Silent(String),
}

struct Screen {
    /// When the viewer has to hear about it again.
    revision: u64,
    condition: Condition,
    /// It is loading because nobody can tell whether the picture is old.
    is_unsure: bool,
    /// It failed because the server did not give its page.
    is_refused: bool,
    redraw: Redraw,
    /// The last execution asked the server for everything after this.
    began: Option<Instant>,
    /// What to say about a file that was saved after the picture, without a word of the server.
    silence: Option<Note>,
    /// Its page took something in and is not at rest for long already.
    computes: bool,
    picture: Option<Picture>,
    /// The picture is of a save before the last one, and `inputs` are of an earlier picture.
    is_late: bool,
    /// What stands there until the first picture: the same page before its scripts knew all sizes
    /// that they ask for. It is never current, and nothing is compared with it.
    early: Option<Picture>,
    /// What the picture was made of, or the same program at other addresses.
    inputs: ServedInputs,
    /// Earlier addresses still named by this page's worker after a confirmed replacement.
    replaced: ServedInputs,
    /// What the last execution loaded, when it gave no picture.
    failed: Option<ServedInputs>,
    /// The news that were there when it was loaded last.
    tried: u64,
    /// The new answers of the server to dui that were there then.
    tried_after: u64,
    /// How often it was loaded again without news.
    tries: u32,
    /// Whether the server gave the page no answer in time.
    is_too_late: bool,
    /// The page that `inputs` were loaded for, and what happened to its stylesheets since.
    kept: Option<Arc<dyn Restylable>>,
    swaps: SheetSwaps,
    /// Those of the changes that the picture does not show yet.
    waiting: Vec<Arc<Restyle>>,
    /// The scripts of the page may do something else since a size that they read changed.
    unconfirmed: bool,
    /// Whether it was loaded before. When it waits then, somebody changed something of it.
    loaded: bool,
    /// Which addition of this address a loader belongs to. The same route
    /// can be removed and recreated while the older page is still loading.
    added: Option<u64>,
}

fn discard_replaced(confirmed: &mut ServedInputs, inputs: &mut ServedInputs, now: &ServedInputs) {
    confirmed.extend(replaced(inputs, now));
    inputs.retain(|input, answer| confirmed.get(input) != Some(answer));
}

impl Screen {
    fn is_refused(&self) -> bool {
        self.is_refused && matches!(self.condition, Condition::Failed(_))
    }

    /// Something can be newer than the picture. False when it was not called current anyway.
    fn doubt(&mut self, revision: u64) -> bool {
        let is_current = self.condition == Condition::Current;
        if is_current {
            self.condition = Condition::Loading;
            self.revision = revision;
        }
        is_current
    }

    fn new(revision: u64) -> Self {
        Self {
            revision,
            condition: Condition::Loading,
            is_unsure: false,
            is_refused: false,
            redraw: Redraw::default(),
            began: None,
            silence: None,
            computes: false,
            picture: None,
            is_late: false,
            early: None,
            inputs: ServedInputs::default(),
            replaced: ServedInputs::new(),
            failed: None,
            tried: 0,
            tried_after: 0,
            tries: 0,
            is_too_late: false,
            kept: None,
            swaps: SheetSwaps::default(),
            waiting: Vec::new(),
            unconfirmed: false,
            loaded: false,
            added: None,
        }
    }

    /// Takes in those differences of `answers` that need no execution. With any other
    /// difference the screen loads afresh, so none is taken in.
    fn accept(&mut self, answers: &ServedAnswers) {
        if let Some(failed) = &mut self.failed
            && let Some((same, restyles)) = harmless(failed, answers)
            && restyles.is_empty()
        {
            failed.extend(same);
        }
        let Some((inputs, restyles)) = harmless(&self.inputs, answers) else {
            return;
        };
        if !restyles.is_empty() {
            let Some(page) = &self.kept else {
                return;
            };
            for restyle in restyles {
                self.swaps.add(&restyle);
                if !self.waiting.is_empty() || page.reached_by(&restyle) {
                    self.waiting.push(restyle);
                }
            }
        }
        self.inputs.extend(inputs);
    }

    /// The condition when the server gives these `answers`; nothing when they say nothing new.
    fn after(&self, answers: &ServedAnswers) -> Option<Condition> {
        let now = &answers.now;
        let pictured = self.picture.as_ref().map(|_| match self.is_late {
            true => Reach::Changed,
            false => reach(&self.inputs, now),
        });
        if pictured == Some(Reach::Same) {
            return Some(if self.waiting.is_empty() {
                Condition::Current
            } else {
                Condition::Loading
            });
        }
        if let Some(failed) = &self.failed {
            // An end that names nothing it loaded cannot be compared: see `try_again`.
            if failed.is_empty() || reach(failed, now) == Reach::Same {
                return None;
            }
            if pictured.is_none() {
                return Some(Condition::Loading);
            }
        }
        match pictured? {
            Reach::Same | Reach::Changed => Some(Condition::Loading),
            // Another program may need the refused file no more, which only a load can tell.
            Reach::Refused(_) if self.is_other_program(answers) => Some(Condition::Loading),
            Reach::Refused(url) => Some(Condition::Failed(refusal(&url))),
        }
    }

    fn is_other_program(&self, answers: &ServedAnswers) -> bool {
        let mut inputs = self.inputs.iter();
        inputs.any(|(input, before)| answers.is_other_program(input, before))
    }

    /// Forgets an execution that ended with one of these messages about another file.
    fn forget(&mut self, over: &[String]) {
        if let Condition::Failed(reason) = &self.condition
            && over.contains(reason)
        {
            self.failed = None;
            self.condition = Condition::Loading;
        }
    }

    fn job(&self, now: &ServedInputs) -> Job {
        match &self.kept {
            Some(page)
                if !self.waiting.is_empty()
                    && !self.redraw.is_due()
                    && reach(&self.inputs, now) == Reach::Same =>
            {
                Job::Restyle(Arc::clone(page), self.swaps.clone())
            }
            Some(_) | None => Job::Load,
        }
    }

    /// The viewer asks for a picture by the revision in which it heard of it, and has nothing to
    /// do for one that it shows already.
    fn show(&mut self, model: Arc<[u8]>, times: Value, revision: u64) {
        self.draw(model, times, revision);
        self.is_late = false;
        self.condition = Condition::Current;
    }

    /// Whether that is another picture.
    fn draw(&mut self, model: Arc<[u8]>, times: Value, revision: u64) -> bool {
        self.early = None;
        match &mut self.picture {
            // A viewer fetches finality and the reason for a disputed size by picture number.
            Some(known)
                if is_same_picture(&known.model, &model)
                    && is_partial(&known.times) == is_partial(&times)
                    && known.times["layoutRefutes"].as_str() == times["layoutRefutes"].as_str() =>
            {
                // It shows a later save as well.
                if let Some(updates) = times.get("updates") {
                    known.times["updates"] = updates.clone();
                }
                false
            }
            picture => {
                *picture = Some(Picture {
                    number: revision,
                    undrawn: undrawn_in(&model),
                    model,
                    times,
                });
                true
            }
        }
    }

    fn shown(&self) -> Option<&Picture> {
        self.picture.as_ref().or(self.early.as_ref())
    }
}

/// Whether two models show the same. A page that is loaded again can have another time, which is no
/// other picture as long as the page does not show it: the model only names it.
fn is_same_picture(known: &[u8], new: &[u8]) -> bool {
    const CLOCK: &[u8] = br#""fixedNow":"#;
    if known.len() != new.len() {
        return false;
    }
    let is_other = |(known, new): (&u8, &u8)| known != new;
    let Some(first) = known.iter().zip(new).position(is_other) else {
        return true;
    };
    let digits = |from: &[u8]| from.iter().take_while(|it| it.is_ascii_digit()).count();
    let before = &known[..first];
    let start = before.iter().rposition(|it| !it.is_ascii_digit());
    let start = start.map_or(0, |at| at + 1);
    let end = first + digits(&known[first..]);
    before[..start].ends_with(CLOCK)
        && end == first + digits(&new[first..])
        && known[end..] == new[end..]
}

/// The digests of the changed answers, when each of them needs no execution, and what they
/// change in the stylesheets.
fn harmless(
    loaded: &ServedInputs,
    answers: &ServedAnswers,
) -> Option<(ServedInputs, Vec<Arc<Restyle>>)> {
    let mut inputs = ServedInputs::new();
    let mut restyles: Vec<Arc<Restyle>> = Vec::new();
    for (input, before) in loaded {
        let Some(now) = answers.now.get(input).filter(|now| *now != before) else {
            continue;
        };
        match answers.harmless(input, before.as_ref()?)? {
            Harmless::Same => {}
            Harmless::Restyled(restyle) => {
                if !restyles.iter().any(|known| Arc::ptr_eq(known, &restyle)) {
                    restyles.push(restyle);
                }
            }
        }
        inputs.insert(input.clone(), now.clone());
    }
    Some((inputs, restyles))
}

#[derive(Default)]
pub(super) struct Screens {
    order: Vec<String>,
    known: BTreeMap<String, Screen>,
    templates: std::collections::BTreeSet<String>,
    /// What the server refuses, and what it said about that.
    mistakes: Mistakes,
    places: Places,
    doubts: Doubts,
    /// A screen began to have nothing but what the sources say.
    sources_needed: bool,
}

impl Screens {
    pub(super) fn new(order: Vec<String>, revision: u64) -> Self {
        let known = order
            .iter()
            .map(|name| (name.clone(), Screen::new(revision)))
            .collect();
        Self {
            order,
            known,
            mistakes: Mistakes::default(),
            places: Places::default(),
            doubts: Doubts::default(),
            templates: Default::default(),
            sources_needed: false,
        }
    }

    pub(super) fn changed_at(&self, revision: u64) -> bool {
        self.known
            .values()
            .any(|screen| screen.revision >= revision)
    }

    /// Everything that changed after `since`.
    pub(super) fn report(&self, since: Option<u64>) -> Vec<Value> {
        self.known
            .iter()
            .filter(|(_, screen)| since.is_none_or(|since| screen.revision > since))
            .map(|(name, screen)| {
                let unsettled = screen.picture.as_ref().and_then(Picture::unsettled);
                let (condition, reason) = match (&screen.condition, &screen.silence) {
                    // Both say already that the picture is old.
                    (Condition::Loading, _) if screen.is_unsure => ("unbuilt", Some(UNSURE)),
                    (Condition::Loading, _) => ("loading", None),
                    (Condition::Failed(reason), _) => ("failed", Some(reason.as_str())),
                    (Condition::Current, _) if screen.redraw.checking => ("loading", None),
                    (Condition::Current, _) if screen.redraw.is_told => ("unbuilt", Some(TOLD)),
                    (Condition::Current, _) if screen.computes => ("computing", None),
                    (Condition::Current, Some(Note::Opening(note))) => {
                        ("opening", Some(note.as_str()))
                    }
                    (Condition::Current, Some(Note::Silent(note))) => {
                        ("silent", Some(note.as_str()))
                    }
                    (Condition::Current, None) => {
                        let picture = screen.picture.as_ref();
                        let undrawn = picture.and_then(|picture| picture.undrawn.as_deref());
                        // The viewers name what is missing in the picture below any other reason.
                        match (unsettled.as_deref(), undrawn) {
                            (Some(reason), _) => ("failed", Some(reason)),
                            (None, Some(undrawn)) => ("incomplete", Some(undrawn)),
                            (None, None) => ("current", None),
                        }
                    }
                };
                json!({
                    "screen": name,
                    "condition": condition,
                    "reason": reason,
                    "timeLimitMs": reason.and_then(used_up_budget_of),
                    "refused": screen.is_refused(),
                    "place": self.places.of(name),
                    "picture": screen.shown().map(|picture| json!({
                        "number": picture.number,
                        "times": picture.times,
                    })),
                })
            })
            .collect()
    }

    pub(super) fn model(&self, number: u64) -> Option<Arc<[u8]>> {
        let mut pictures = self.known.values().filter_map(Screen::shown);
        pictures
            .find(|picture| picture.number == number)
            .map(|picture| Arc::clone(&picture.model))
    }

    /// Clearing a compiler message can be the only visible effect of a stylesheet
    /// update. Check the scripts named by that message before accepting the picture.
    pub(super) fn repair_scripts(&self, name: &str, inputs: &ServedInputs) -> Option<ServedInputs> {
        let screen = self.known.get(name)?;
        let Condition::Failed(message) = &screen.condition else {
            return None;
        };
        screen.picture.as_ref()?;
        let scripts: ServedInputs = inputs
            .iter()
            .filter(|(file, answer)| {
                file.destination == "script"
                    && answer.is_some()
                    && mistakes::names(message, &file.url)
            })
            .map(|(file, answer)| (file.clone(), answer.clone()))
            .collect();
        (!scripts.is_empty()).then_some(scripts)
    }

    /// Only a previous picture can tell that this is a replacement.
    pub(super) fn replaced_script(&self, name: &str, now: &ServedInputs) -> bool {
        self.known.get(name).is_some_and(|screen| {
            screen.picture.is_some() && crate::served_inputs::took_in_script(&screen.inputs, now)
        })
    }

    pub(super) fn templates_of(&mut self, model: &dui_core::source_model::SourceModel) {
        self.templates = model
            .screens
            .iter()
            .filter(|s| s.route.is_none() && s.route_template.is_some())
            .map(|s| s.id.clone())
            .collect();
    }

    pub(super) fn document(&self, name: &str) -> Option<(String, String)> {
        self.known
            .get(name)?
            .inputs
            .iter()
            .find_map(|(input, digest)| {
                if !input.is_document() {
                    return None;
                }
                Some((input.url.clone(), digest.clone()?))
            })
    }

    /// What the picture of `name` was made of.
    pub(super) fn loaded(&self, name: &str) -> ServedInputs {
        self.known
            .get(name)
            .map(|screen| screen.inputs.clone())
            .unwrap_or_default()
    }

    /// The complete picture of `name`.
    pub(super) fn drawn(&self, name: &str) -> Option<(Arc<[u8]>, Value)> {
        let picture = self.known.get(name)?.picture.as_ref()?;
        Some((Arc::clone(&picture.model), picture.times.clone()))
    }

    pub(super) fn is_loading(&self, name: &str) -> bool {
        self.known
            .get(name)
            .is_some_and(|screen| screen.condition == Condition::Loading)
    }

    /// The kept page of `name`, unless a page that opens like it can come to something else, and
    /// whether the picture is what it came to.
    pub(super) fn kept(&self, name: &str) -> Option<(Arc<dyn Restylable>, bool)> {
        let screen = self.known.get(name)?;
        let is_right = screen.picture.is_some()
            && !screen.is_late
            && !screen.unconfirmed
            && !matches!(screen.condition, Condition::Failed(_));
        let page = screen.kept.as_ref().filter(|_| is_right)?;
        let is_drawn = screen.swaps.is_empty();
        (!page.is_refuted()).then(|| (Arc::clone(page), is_drawn))
    }

    /// A page that was opened just now came to the picture of `name`.
    pub(super) fn confirm(&mut self, name: &str, revision: u64) {
        let screen = self.known.get(name);
        if screen.is_some_and(|screen| {
            screen.condition == Condition::Loading && screen.picture.is_some() && !screen.is_late
        }) {
            self.set_condition(name, Condition::Current, revision);
        }
        if let Some(screen) = self.known.get_mut(name)
            && screen.condition == Condition::Current
        {
            let before = screen.redraw;
            screen.redraw.drawn();
            if screen.redraw != before {
                screen.revision = revision;
            }
        }
    }

    /// Says what the page did not hear of over the named screen, and nothing over the others.
    pub(super) fn note(&mut self, silence: Option<&(String, Note)>, revision: u64) {
        for (name, screen) in &mut self.known {
            let note = silence.filter(|(about, _)| about == name);
            let note = note.map(|(_, note)| note.clone());
            if screen.silence != note {
                screen.silence = note;
                screen.revision = revision;
            }
        }
    }

    /// Says over the named screen that its page still computes, and nothing over the others.
    pub(super) fn set_computing(&mut self, name: Option<&str>, revision: u64) {
        for (known, screen) in &mut self.known {
            let computes = name == Some(known.as_str());
            if screen.computes != computes {
                screen.computes = computes;
                screen.revision = revision;
            }
        }
    }

    pub(super) fn set_condition(&mut self, name: &str, condition: Condition, revision: u64) {
        if let Some(screen) = self.known.get_mut(name)
            && screen.condition != condition
        {
            screen.is_unsure = false;
            screen.is_refused = false;
            screen.condition = condition;
            screen.revision = revision;
        }
    }

    /// The page took in a new stylesheet during one of our own requests. A saved
    /// document can change with it. Wait only on cards that used the same sheet.
    pub(super) fn wait_for_shared_sheet(
        &mut self,
        shown: &str,
        now: &ServedInputs,
        revision: u64,
    ) -> bool {
        let Some(page) = self.known.get(shown) else {
            return false;
        };
        let loaded = |(input, digest): (&ServedInput, &Option<String>)| {
            input.destination == "style" && digest.is_some()
        };
        let previous: std::collections::BTreeSet<_> = page
            .inputs
            .iter()
            .filter(|pair| loaded(*pair))
            .map(|(_, hash)| hash)
            .collect();
        // A cache-busting address alone does not give the other screens work.
        if previous.is_empty()
            || !now
                .iter()
                .any(|pair| loaded(pair) && !previous.contains(pair.1))
        {
            return false;
        }
        let shared = |(input, digest): (&ServedInput, &Option<String>)| {
            loaded((input, digest)) && page.inputs.get(input) == Some(digest)
        };
        let wait: Vec<_> = self
            .known
            .iter()
            .filter(|(name, screen)| {
                *name != shown
                    && screen.condition == Condition::Current
                    && screen.inputs.keys().any(ServedInput::is_document)
                    && screen.inputs.iter().any(shared)
            })
            .map(|(name, _)| name.clone())
            .collect();
        for name in &wait {
            self.doubt(name, revision);
        }
        !wait.is_empty()
    }

    /// The server announced a save, and only a look at all screens tells which ones it changes. Until
    /// then none but the `shown` one, which hears of it itself, is called current.
    pub(super) fn wait_for_look(&mut self, shown: &str, revision: u64) {
        for (name, screen) in &mut self.known {
            if name != shown {
                screen.doubt(revision);
            }
        }
    }

    /// No longer calls `name` current. False when it was not.
    pub(super) fn doubt(&mut self, name: &str, revision: u64) -> bool {
        let screen = self.known.get_mut(name);
        screen.is_some_and(|screen| screen.doubt(revision))
    }

    /// The server did not give the page of `name`, for this `reason`.
    pub(super) fn refuse(&mut self, name: &str, reason: String, revision: u64) {
        self.set_condition(name, Condition::Failed(reason), revision);
        if let Some(screen) = self.known.get_mut(name)
            && !screen.is_refused
        {
            screen.is_refused = true;
            screen.revision = revision;
        }
    }

    /// Whether the same page can do better at another time although nothing was saved.
    pub(super) fn can_try_again(&self, name: &str) -> bool {
        let is_refused = self.known.get(name).is_some_and(Screen::is_refused);
        is_refused || self.ran_out_of_time(name)
    }

    /// Whether the page of `name` used up its processor time. When its scripts do end, the same page
    /// can do better while the computer has less to do.
    fn ran_out_of_time(&self, name: &str) -> bool {
        let screen = self.known.get(name);
        screen.is_some_and(|screen| match &screen.condition {
            Condition::Failed(reason) => used_up_budget_of(reason).is_some(),
            Condition::Loading | Condition::Current => false,
        })
    }

    /// Takes back what is said to be wrong with `name`: a later version of it is being opened.
    pub(super) fn forget_failure(&mut self, name: &str, revision: u64) {
        let screen = self.known.get(name);
        if screen.is_some_and(|screen| matches!(screen.condition, Condition::Failed(_))) {
            self.set_condition(name, Condition::Loading, revision);
        }
    }

    /// The server check and the picture can finish in either order. Keep the
    /// confirmed replacements for this opening only, and only for the same bytes.
    pub(super) fn current_inputs(
        &mut self,
        name: &str,
        first: bool,
        inputs: &mut ServedInputs,
        now: &ServedInputs,
    ) {
        if let Some(screen) = self.known.get_mut(name) {
            if first {
                screen.replaced.clear();
            }
            screen
                .replaced
                .retain(|input, answer| inputs.get(input) == Some(answer));
            discard_replaced(&mut screen.replaced, inputs, now);
        }
    }

    /// Shows what the page of `name` is before it knows all its sizes, unless it had a picture
    /// before: one that is complete is worth more than this one.
    pub(super) fn show_early(&mut self, name: &str, model: Arc<[u8]>, times: Value, revision: u64) {
        if let Some(screen) = self.known.get_mut(name)
            && screen.picture.is_none()
        {
            screen.early = Some(Picture {
                number: revision,
                // It never counts as complete.
                undrawn: None,
                model,
                times,
            });
            screen.revision = revision;
        }
    }

    /// Takes the end of an execution. A failure keeps the last good picture. So does a page
    /// that opened without a script of that picture, which this gives.
    pub(super) fn finish(
        &mut self,
        name: &str,
        outcome: Outcome,
        revision: u64,
    ) -> Option<ServedInput> {
        let screen = self.known.get_mut(name)?;
        screen.loaded = true;
        screen.is_unsure = false;
        screen.is_refused = outcome.picture.is_err() && outcome.inputs.is_empty();
        screen.began = Some(outcome.began);
        screen.is_too_late = outcome.picture.is_err() && outcome.began.elapsed() >= LATE;
        let lost = lost(&outcome.refused, &screen.inputs).cloned();
        if let Err(reason) = &outcome.picture {
            let known = self.mistakes.hear(reason);
            let stands =
                matches!(&screen.condition, Condition::Failed(now) if self.mistakes.knows(now));
            // The server tells every page that is open, also one that has nothing to do with it.
            let strange =
                screen.picture.is_some() && self.mistakes.is_strange(reason, &screen.inputs);
            if known && stands || strange && screen.condition == Condition::Current {
                return lost;
            }
        }
        screen.revision = revision;
        let picture = match &lost {
            Some(script) => outcome.picture.and(Err(match &screen.condition {
                // It says what is wrong with the script.
                Condition::Failed(reason) => reason.clone(),
                Condition::Loading | Condition::Current => refusal(&script.url),
            })),
            None => outcome.picture,
        };
        match picture {
            Ok((model, times)) => {
                screen.show(model, times, revision);
                screen.redraw.drawn();
                screen.inputs = outcome.inputs;
                screen.failed = None;
                screen.kept = outcome.kept;
                screen.swaps = SheetSwaps::default();
                screen.waiting.clear();
                screen.unconfirmed = false;
            }
            Err(reason) => {
                screen.condition = Condition::Failed(reason);
                // One that failed before a save fails after it as well, most of the time.
                self.sources_needed |= screen.picture.is_none() && screen.failed.is_none();
                screen.failed = Some(outcome.inputs);
            }
        }
        lost
    }

    /// Shows a picture of a save that is not the last one any more. It stays an old one, and what
    /// it was made of counts for nothing.
    pub(super) fn show_late(
        &mut self,
        name: &str,
        (model, times): (Arc<[u8]>, Value),
        revision: u64,
    ) {
        let Some(screen) = self.known.get_mut(name) else {
            return;
        };
        if screen.draw(model, times, revision) {
            screen.is_late = true;
            screen.is_unsure = false;
            screen.condition = Condition::Loading;
            screen.revision = revision;
            // That page belongs to the picture before.
            screen.kept = None;
            screen.swaps = SheetSwaps::default();
            screen.waiting.clear();
        }
    }

    /// Takes the picture that `name` has with other stylesheets. Without one it loads afresh.
    pub(super) fn restyled(
        &mut self,
        name: &str,
        picture: Result<(Arc<[u8]>, Value), String>,
        revision: u64,
    ) {
        let Some(screen) = self.known.get_mut(name) else {
            return;
        };
        // A comparison overtook this work. Keep the swaps until the document is settled.
        if screen.redraw.checking {
            return;
        }
        let Some(page) = screen.kept.take() else {
            return;
        };
        if let Ok((model, times)) = picture {
            screen.revision = revision;
            screen.show(model, times, revision);
            if screen.redraw.is_due() {
                // Its document is an old one.
                screen.condition = Condition::Loading;
            }
            screen.waiting.clear();
            screen.unconfirmed |= page.is_refuted();
            screen.kept = Some(page);
        }
    }

    /// Skip checked inputs per screen so other screens keep their own answers.
    pub(super) fn recorded(&self, skip: impl Fn(&str, &ServedInput) -> bool) -> Recorded {
        let mut recorded = Recorded::new();
        for (name, screen) in &self.known {
            for (input, answer) in screen.inputs.iter().chain(screen.failed.iter().flatten()) {
                if !skip(name, input) {
                    recorded
                        .entry(input.clone())
                        .or_default()
                        .insert(answer.clone());
                }
            }
        }
        recorded
    }

    pub(super) fn has_failed(&self, name: &str) -> bool {
        let screen = self.known.get(name);
        screen.is_some_and(|screen| matches!(screen.condition, Condition::Failed(_)))
    }

    /// Nobody knows any more whether the pictures are what the source says.
    pub(super) fn server_gone(&mut self, revision: u64) {
        for screen in self.known.values_mut() {
            if screen.condition == Condition::Current {
                screen.condition = Condition::Failed("The local server is gone".to_owned());
                screen.revision = revision;
                self.sources_needed = true;
            }
        }
    }

    /// Whether the server can say again now what it said before.
    pub(super) fn can_echo(&self) -> bool {
        self.mistakes.stand()
    }

    /// Whether what ended last was only what the server had said before. Asked once for each end.
    pub(super) fn take_echo(&mut self) -> bool {
        std::mem::take(&mut self.mistakes.echo)
    }

    /// Marks what the server's answers mean for each screen. The shown one tells itself what
    /// changed, but not whether an error that the server told it concerns it.
    pub(super) fn compare(&mut self, shown: &str, answers: &ServedAnswers, revision: u64) {
        let over = self.mistakes.compare(&answers.now);
        self.doubts.learn(&answers.varied);
        for (name, screen) in &mut self.known {
            let before = (screen.condition.clone(), screen.is_unsure, screen.redraw);
            let condition = if name == shown {
                discard_replaced(&mut screen.replaced, &mut screen.inputs, &answers.now);
                self.mistakes.after(screen, &answers.now)
            } else {
                screen.accept(answers);
                screen.forget(&over);
                let after = screen.after(answers);
                after.map(|condition| self.mistakes.explained(condition, screen, &answers.now))
            };
            if let Some(condition) = condition {
                screen.condition = condition;
                // What is known to be old needs no doubt.
                screen.is_unsure &= screen.condition == Condition::Loading
                    && reach(&screen.inputs, &answers.now) == Reach::Same;
            }
            if name != shown {
                screen.suspect(&self.doubts);
            }
            let changed = screen.recall(&self.doubts);
            screen.redraw.checking = false;
            if name != shown {
                screen.keep_turn(&before.0, &answers.now);
                // The rule can target only the new document. In that case
                // the old picture needs no restyle, but a card already waiting
                // for this comparison must not be called current in between.
                screen.redraw.checking = changed
                    && !screen.redraw.is_due()
                    && !screen.redraw.is_told
                    && match screen.condition {
                        Condition::Current => before.0 == Condition::Loading || before.2.checking,
                        Condition::Loading => {
                            screen.kept.is_some()
                                && !screen.waiting.is_empty()
                                && reach(&screen.inputs, &answers.now) == Reach::Same
                        }
                        Condition::Failed(_) => false,
                    };
            }
            if (screen.condition.clone(), screen.is_unsure, screen.redraw) != before {
                screen.revision = revision;
            }
        }
    }

    /// Lets those load again that failed and name nothing they loaded, when there are other `news`
    /// than at their last load. Without any they would only fail again, and the end of each load
    /// asks for another look at all screens. One that the server had no time for loads again a few
    /// times when the server gave new `answers` to dui: it is less busy then.
    pub(super) fn try_again(&mut self, shown: &str, news: u64, answers: u64, revision: u64) {
        for (name, screen) in &mut self.known {
            let is_nameless = screen.failed.as_ref().is_some_and(ServedInputs::is_empty);
            let has_time =
                screen.is_too_late && screen.tried_after != answers && screen.tries < LATE_TRIES;
            if name != shown && is_nameless && (screen.tried != news || has_time) {
                screen.condition = Condition::Loading;
                screen.revision = revision;
            }
        }
    }

    /// The screen `name` is loaded now, after so many `news` and new `answers`.
    pub(super) fn tries(&mut self, name: &str, news: u64, answers: u64) {
        if let Some(screen) = self.known.get_mut(name) {
            screen.tries = match screen.is_too_late && screen.tried == news {
                true => screen.tries + 1,
                false => 0,
            };
            screen.redraw.begin();
            screen.tried = news;
            screen.tried_after = answers;
        }
    }

    /// Whether a screen began to need what the sources say. Asked once for each time.
    pub(super) fn take_need(&mut self) -> bool {
        std::mem::take(&mut self.sources_needed)
    }

    /// Whether one beside `shown` waits for its picture.
    pub(super) fn is_other_loading(&self, shown: &str) -> bool {
        let mut screens = self.known.iter();
        screens.any(|(name, screen)| name != shown && screen.condition == Condition::Loading)
    }

    pub(super) fn is_any_loading(&self) -> bool {
        let mut screens = self.known.values();
        screens.any(|screen| screen.condition == Condition::Loading)
    }
}

#[cfg(test)]
mod tests;
