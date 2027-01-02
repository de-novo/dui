//! What a save changed for the screens that were made of the server's answers: nothing, only a
//! stylesheet, or more. It rests on the answers alone, not on what kind of server gives them.

use crate::{
    restyle::{Restyle, SheetHistory},
    served_documents,
    served_inputs::{MayAsk, ServedInput, ServedInputs, ask, digest},
    served_texts::{PackedText, ServedTexts, as_before, imported},
    served_words::{Variation, compare},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use url::Url;

/// The digests that the screens recorded for each address.
pub(crate) type Recorded = BTreeMap<ServedInput, BTreeSet<Option<String>>>;

/// One file by an older and by a newer address.
type Pair = (ServedInput, ServedInput);

/// What the server answers now, and what is proven about the answers that differ.
#[derive(Default)]
pub(crate) struct ServedAnswers {
    pub(crate) now: ServedInputs,
    /// Digests of an older text that is the same program as the one now.
    same: BTreeSet<(ServedInput, String)>,
    /// Digests of an older text that differs only in the addresses of files, one of which the
    /// server refuses.
    naming_refused: BTreeSet<(ServedInput, String)>,
    /// Digests of an older text that differs in one stylesheet only.
    restyled: BTreeMap<(ServedInput, String), Arc<Restyle>>,
    /// Of a document that the server writes anew for each request, the digests of an older text
    /// that differs in more than that, or for which nobody can tell.
    pub(crate) varied: Varied,
    /// The first of the two different answers for each document of that kind.
    pub(crate) first: ServedInputs,
}

/// A document, and the digest of an older text of it.
pub(crate) type Loaded = (ServedInput, String);

/// How the documents that `now` leaves out differ from the texts with these digests.
pub(crate) type Varied = BTreeMap<Loaded, Variation>;

/// A difference that needs no new execution.
pub(crate) enum Harmless {
    Same,
    Restyled(Arc<Restyle>),
}

impl ServedAnswers {
    /// How the answer now for `input` differs from the one that had the digest `before`, when
    /// that is proven to need no new execution.
    pub(crate) fn harmless(&self, input: &ServedInput, before: &str) -> Option<Harmless> {
        let key = (input.clone(), before.to_owned());
        if self.same.contains(&key) {
            return Some(Harmless::Same);
        }
        let restyle = self.restyled.get(&key)?;
        Some(Harmless::Restyled(Arc::clone(restyle)))
    }

    /// Whether the server gives another program for `input` than the one that had the digest
    /// `before`. A file that only names a refused one by another address is none.
    pub(crate) fn is_other_program(&self, input: &ServedInput, before: &Option<String>) -> bool {
        let Some(now @ Some(_)) = self.now.get(input) else {
            return false;
        };
        let is_known = |before: &String| {
            let naming_refused = &self.naming_refused;
            self.harmless(input, before).is_some()
                || naming_refused.contains(&(input.clone(), before.clone()))
        };
        now != before && !before.as_ref().is_some_and(is_known)
    }

    #[cfg(test)]
    pub(crate) fn of(now: ServedInputs) -> Self {
        Self {
            now,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn restyled(mut self, input: ServedInput, before: &str, by: Arc<Restyle>) -> Self {
        self.restyled.insert((input, before.to_owned()), by);
        self
    }
}

/// Remembers what the server served, to tell what a new answer changes.
pub(crate) struct ServedChanges<'a> {
    texts: SharedTexts,
    sheets: SheetHistory,
    may_ask: MayAsk<'a>,
}

#[cfg(test)]
impl Default for ServedChanges<'_> {
    fn default() -> Self {
        Self::with(&SharedTexts::default(), &crate::served_inputs::at_once)
    }
}

/// The texts that several who ask one server know together. Nobody holds them while it asks: a
/// server can take long for one answer.
#[derive(Clone, Default)]
pub(crate) struct SharedTexts(Arc<Mutex<ServedTexts>>);

impl SharedTexts {
    pub(crate) fn document(&self, digest: &str) -> Option<String> {
        self.lock().text(digest)
    }

    /// Keeps the document that a screen loaded. Its digest never comes back when the server writes
    /// it anew for each request.
    pub(crate) fn keep_loaded(&self, (digest, text): (String, PackedText)) {
        self.lock().keep_loaded(digest, text);
    }

    fn lock(&self) -> MutexGuard<'_, ServedTexts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<'a> ServedChanges<'a> {
    pub(crate) fn with(texts: &SharedTexts, may_ask: MayAsk<'a>) -> Self {
        Self {
            texts: texts.clone(),
            sheets: SheetHistory::default(),
            may_ask,
        }
    }

    /// Asks the server for everything in `recorded` again; nothing when it does not answer. The
    /// shown page has the stylesheets `sheets` by now. An address that gets two different answers
    /// in a row is left out: its text belongs to the request and not to the source. What else a
    /// document of that kind says is compared word for word. `first` gets the answers as soon as
    /// they are there.
    pub(crate) fn look(
        &mut self,
        origin: &Url,
        recorded: &Recorded,
        sheets: &[Arc<str>],
        first: impl FnOnce(&ServedInputs),
    ) -> Option<ServedAnswers> {
        self.sheets.note(sheets);
        let now = self.answers(origin, recorded.keys().cloned().collect())?;
        first(&now);
        let changed: BTreeSet<_> = recorded
            .iter()
            .filter(|(input, before)| before.iter().any(|before| now.get(input) != Some(before)))
            .map(|(input, _)| input.clone())
            .collect();
        let again = self.answers(origin, changed)?;
        let varied = self.varied(recorded, &now, &again);
        let is_same = |input: &ServedInput, answer: &mut Option<String>| {
            again.get(input).is_none_or(|again| again == answer)
        };
        let mut first = now;
        let now: ServedInputs = first.extract_if(.., is_same).collect();
        first.retain(|input, _| input.is_document());
        self.texts.lock().retain(|digest| {
            let known = |answer: &Option<String>| answer.as_deref() == Some(digest);
            now.values().chain(first.values()).any(known) || recorded.values().flatten().any(known)
        });
        let mut answers = ServedAnswers {
            now,
            varied,
            first,
            ..ServedAnswers::default()
        };
        self.prove(origin, recorded, &again, &mut answers)?;
        Some(answers)
    }

    /// Compares the documents that got two different answers with those that the screens loaded.
    fn varied(&self, recorded: &Recorded, now: &ServedInputs, again: &ServedInputs) -> Varied {
        let text = |digest: &str| self.texts.lock().text(digest);
        let mut varied = Varied::new();
        let mut counting = Vec::new();
        let mut documents = Vec::new();
        for (input, again) in again.iter().filter(|(input, _)| input.is_document()) {
            let (Some(Some(now)), Some(again)) = (now.get(input), again) else {
                continue;
            };
            if now == again {
                continue;
            }
            let answers = text(now).zip(text(again));
            for before in recorded[input].iter().flatten() {
                let comparison = match (text(before), &answers) {
                    (Some(loaded), Some((now, again))) => compare(&loaded, now, again),
                    (None, _) | (_, None) => Variation::Unknown.into(),
                };
                let key = (input.clone(), before.clone());
                varied.insert(key.clone(), comparison.variation);
                if !comparison.counts.is_empty() {
                    counting.push((key, comparison.counts));
                }
            }
            documents.extend(answers);
        }
        // One document alone does not tell whose count it is. A count that grows while dui asks is
        // the same again in all answers to one of the two questions.
        let is_the_servers = |count: &String| {
            let has = |text: &String| text.contains(count.as_str());
            let (mut now, mut again) = (documents.iter(), documents.iter());
            documents.len() > 1
                && (now.all(|(now, _)| has(now)) || again.all(|(_, again)| has(again)))
        };
        for (key, counts) in counting {
            if !counts.iter().all(is_the_servers) {
                varied.insert(key, Variation::Source);
            }
        }
        varied.retain(|_, variation| *variation != Variation::Request);
        varied
    }

    /// Compares the `loaded` documents once a clock can have moved since the `first` answers.
    /// A refusal or missing text leaves just that comparison unknown.
    pub(crate) fn still_changed(
        &mut self,
        origin: &Url,
        loaded: BTreeSet<Loaded>,
        first: &ServedInputs,
    ) -> Option<Varied> {
        let wanted = loaded.iter().map(|(input, _)| input.clone()).collect();
        let later = self.answers(origin, wanted)?;
        let texts = self.texts.lock();
        let text = |answers: &ServedInputs, input: &ServedInput| {
            texts.text(answers.get(input)?.as_deref()?)
        };
        let variation = |(input, before): &Loaded| {
            let (first, later) = (text(first, input)?, text(&later, input)?);
            let comparison = compare(&texts.text(before)?, &first, &later);
            // The look has found already that such a number is no count of the server.
            if comparison.variation == Variation::Request && !comparison.counts.is_empty() {
                return Some(Variation::Source);
            }
            Some(comparison.variation)
        };
        let mut result = Varied::new();
        for key in loaded {
            let difference = variation(&key).unwrap_or(Variation::Unknown);
            result.insert(key, difference);
        }
        Some(result)
    }

    /// Which of the `changed` answers are another program than the one that the page `loaded`. A
    /// text that nobody looked at before counts as one.
    pub(crate) fn new_programs(
        &mut self,
        origin: &Url,
        loaded: &ServedInputs,
        changed: ServedInputs,
    ) -> Option<ServedInputs> {
        let recorded = changed.keys().map(|input| {
            let before = loaded.get(input).cloned().flatten();
            (input.clone(), BTreeSet::from([before]))
        });
        let recorded = recorded.collect();
        let again = self.answers(origin, changed.keys().cloned().collect())?;
        self.keep_as_loaded(loaded, &again);
        let mut answers = ServedAnswers {
            now: changed,
            ..ServedAnswers::default()
        };
        self.prove(origin, &recorded, &again, &mut answers)?;
        let same = std::mem::take(&mut answers.same);
        let mut changed = answers.now;
        changed.retain(|input, _| {
            let before = loaded.get(input).cloned().flatten();
            !before.is_some_and(|before| same.contains(&(input.clone(), before)))
        });
        Some(changed)
    }

    /// Finds the texts that a page `loaded` before anybody else looked at them. When such a file
    /// differs from its answer in `now` only in the addresses that it names, those of the page
    /// give the text with the digest that the page had.
    fn keep_as_loaded(&self, loaded: &ServedInputs, now: &ServedInputs) {
        for (input, now) in now {
            let (Some(Some(before)), Some(now)) = (loaded.get(input), now) else {
                continue;
            };
            let now = {
                let texts = self.texts.lock();
                texts.text(now).filter(|_| !texts.knows(before))
            };
            let text = now.and_then(|now| {
                let addresses = addresses(input, &now, loaded)?;
                as_before(&now, addresses, |text| digest(text.as_bytes()) == *before)
            });
            if let Some(text) = text.and_then(|text| PackedText::new(text.as_bytes())) {
                self.texts.lock().keep(before.clone(), text);
            }
        }
    }

    /// What the server answers by now for all that was `loaded`; nothing when it does not for one.
    pub(crate) fn now(&mut self, origin: &Url, loaded: &ServedInputs) -> Option<ServedInputs> {
        self.answers(origin, loaded.keys().cloned().collect())
    }

    /// Whether a page can only have `loaded` files as they were at one time since `start`, which is
    /// what each file was at some time before the page began. When it has the new version of one
    /// file and the old one of another, it can be a page that never was. Nothing when the server
    /// does not answer.
    pub(crate) fn is_of_one_save(
        &mut self,
        origin: &Url,
        start: &ServedInputs,
        loaded: &ServedInputs,
        now: &ServedInputs,
    ) -> Option<bool> {
        let others = |known: &ServedInputs, than: &ServedInputs| -> ServedInputs {
            let known = known
                .iter()
                .filter(|(input, before)| than.get(*input).is_some_and(|answer| answer != *before));
            let answer = |input| Some((ServedInput::clone(input), now.get(input)?.clone()));
            known.filter_map(|(input, _)| answer(input)).collect()
        };
        // A new version can have an address of its own.
        let mut start = start.clone();
        for (input, answer) in loaded {
            if !start.contains_key(input) {
                let versions = start.iter().filter(|(file, _)| input.is_version_of(file));
                let before = versions
                    .map(|(_, before)| before)
                    .max_by_key(|it| *it == answer);
                if let Some(before) = before.cloned() {
                    start.insert(input.clone(), before);
                }
            }
        }
        let newer = self.new_programs(origin, &start, others(&start, loaded))?;
        let older = self.new_programs(origin, loaded, others(loaded, now))?;
        Some(
            newer
                .keys()
                .all(|new| older.keys().all(|old| old.is_version_of(new))),
        )
    }

    /// The digests of the answers now. Every new text gets kept.
    fn answers(&mut self, origin: &Url, wanted: BTreeSet<ServedInput>) -> Option<ServedInputs> {
        let texts = &self.texts;
        let answers = ask(origin, wanted, self.may_ask, |input, body| {
            let digest = digest(&body);
            let new = input.is_text() && !texts.lock().knows(&digest);
            let text = new.then(|| PackedText::new(&body)).flatten();
            (digest, text)
        })?;
        let mut digests = ServedInputs::new();
        let mut texts = self.texts.lock();
        for (input, answer) in answers {
            let digest = answer.map(|(digest, text)| {
                if let Some(text) = text {
                    texts.keep(digest.clone(), text);
                }
                digest
            });
            digests.insert(input, digest);
        }
        Some(digests)
    }

    /// Finds out which of the `changed` answers need no new execution.
    fn prove(
        &mut self,
        origin: &Url,
        recorded: &Recorded,
        changed: &ServedInputs,
        answers: &mut ServedAnswers,
    ) -> Option<()> {
        let mut readdressed = Vec::new();
        for (input, now) in changed {
            let Some(now) = now.as_ref().filter(|_| answers.now.contains_key(input)) else {
                continue;
            };
            let before = recorded[input].iter().flatten().map(String::as_str);
            let before: BTreeSet<&str> = before.filter(|before| before != now).collect();
            let text = self.texts.lock().text(now);
            if let Some(text) = text {
                for (digest, restyle) in self.sheets.proofs(&text, &before) {
                    answers.restyled.insert((input.clone(), digest), restyle);
                }
            }
            readdressed.extend(before.into_iter().filter_map(|before| {
                let pairs = self.readdressed(input, before, now)?;
                Some(((input.clone(), before.to_owned()), pairs))
            }));
        }
        // A file with another address is the same one if the server answers the same for both.
        let named = readdressed.iter().flat_map(|(_, pairs)| pairs);
        let named = named.flat_map(|(old, new)| [old.clone(), new.clone()]);
        let named = self.answers(origin, named.collect())?;
        let answer = |input: &ServedInput| named.get(input).and_then(Option::as_ref);
        let is_same = |(old, new): &Pair| answer(old).is_some() && answer(old) == answer(new);
        let is_refused = |(_, new): &Pair| named.get(new) == Some(&None);
        for (older, pairs) in readdressed {
            if pairs.iter().all(is_same) {
                answers.same.insert(older);
            } else if pairs.iter().all(|pair| is_same(pair) || is_refused(pair)) {
                answers.naming_refused.insert(older);
            }
        }
        Some(())
    }

    /// The files that the text `now` of `input` names by another address than the text `before`,
    /// by both; nothing when the texts differ in anything else.
    fn readdressed(&self, input: &ServedInput, before: &str, now: &str) -> Option<Vec<Pair>> {
        match input.destination.as_str() {
            "script" => {
                let pairs = self.texts.lock().readdressed(before, now)?;
                let pairs = pairs.iter();
                pairs
                    .map(|(old, new)| Some((input.import(old)?, input.import(new)?)))
                    .collect()
            }
            "document" => {
                let texts = self.texts.lock();
                let (before, now) = (texts.text(before)?, texts.text(now)?);
                drop(texts);
                let pairs = served_documents::readdressed(&before, &now)?;
                let pairs = pairs.iter();
                pairs
                    .map(|(old, new)| Some((input.linked(old)?, input.linked(new)?)))
                    .collect()
            }
            _ => None,
        }
    }
}

/// Where the `text` of `input` names other files, and how it would name what was `loaded` of each
/// by another address.
fn addresses(
    input: &ServedInput,
    text: &str,
    loaded: &ServedInputs,
) -> Option<Vec<(Range<usize>, Vec<String>)>> {
    let named: Vec<_> = match input.destination.as_str() {
        "script" => {
            let places = imported(text)?.into_iter();
            places
                .map(|at| (at.clone(), input.import(&text[at])))
                .collect()
        }
        "document" => {
            let links = served_documents::addresses(text)?.into_iter();
            links.map(|(at, link)| (at, input.linked(&link))).collect()
        }
        _ => return None,
    };
    let file = |url: &str| url.split('?').next().map_or(0, str::len);
    let others = |at: &Range<usize>, named: ServedInput| -> Vec<String> {
        let written = &text[at.clone()];
        let path = &written[..file(written)];
        let versions = loaded.keys().filter(|it| {
            it.destination == named.destination
                && it.url != named.url
                && it.url[..file(&it.url)] == named.url[..file(&named.url)]
        });
        versions
            .map(|it| format!("{path}{}", &it.url[file(&it.url)..]))
            .collect()
    };
    let named = named.into_iter().map(|(at, named)| {
        let others = named.map_or_else(Vec::new, |named| others(&at, named));
        (at, others)
    });
    Some(named.collect())
}

#[cfg(test)]
mod tests;
