//! Finds a save that came after a page loaded the file and before the page listened to the server:
//! the server told nobody that could have taken it in.

use crate::served_inputs::{MayAsk, ServedInput, ServedInputs, ask_some, digest};
use std::collections::BTreeSet;
use url::Url;

/// How often an address is asked for while the server answers for others.
const ROUNDS: usize = 4;

/// What the server at `origin` answers by now in another way than when a page `loaded` it, unless
/// those answers are `known` or the page has them by another address of the same file. An address
/// that it never answers for says nothing about the others.
pub(super) fn missed_answers(
    origin: &Url,
    loaded: &ServedInputs,
    known: &ServedInputs,
    may_ask: MayAsk<'_>,
) -> Option<ServedInputs> {
    missed(loaded, known, |wanted| {
        ask_again(wanted, |wanted| {
            ask_some(origin, wanted, may_ask, |_, body| digest(&body))
        })
    })
}

/// A changing response can finish this check without providing a stable
/// digest for later comparisons. An unanswered request does neither.
pub(super) struct Unchanged {
    pub(super) stable: ServedInputs,
    pub(super) checked: BTreeSet<ServedInput>,
}

/// The answers for all that was `loaded`, when the server still has the same of everything. A text
/// that is another one for each question belongs to the question and is left out. Nothing when there
/// was a change.
pub(super) fn unchanged(
    origin: &Url,
    loaded: &ServedInputs,
    may_ask: MayAsk<'_>,
) -> Option<Unchanged> {
    same(loaded, |wanted| {
        ask_again(wanted, |wanted| {
            ask_some(origin, wanted, may_ask, |_, body| digest(&body))
        })
    })
}

pub(super) fn same(
    loaded: &ServedInputs,
    mut ask: impl FnMut(BTreeSet<ServedInput>) -> ServedInputs,
) -> Option<Unchanged> {
    let mut now = ask(loaded.keys().cloned().collect());
    let mut other = other_than(loaded, now.clone());
    other.retain(|input, answer| !has_version(loaded, input, answer.as_ref()));
    let mut checked = BTreeSet::new();
    if !other.is_empty() {
        let again = ask(other.keys().cloned().collect());
        if again
            .iter()
            .any(|(input, answer)| other.get(input) == Some(answer))
        {
            return None;
        }
        // A missing second answer is still outstanding, even if the first
        // answer differed. Only two actual replies establish variation.
        checked.extend(again.into_keys().filter(|key| other.contains_key(key)));
        now.retain(|input, _| !other.contains_key(input));
    }
    checked.extend(now.keys().cloned());
    Some(Unchanged {
        stable: now,
        checked,
    })
}

/// Asks once more for what a busy server did not answer: this is the only look at these files, and
/// a save that it does not see is never shown. A server that answers for nothing is gone.
fn ask_again(
    mut wanted: BTreeSet<ServedInput>,
    mut ask: impl FnMut(BTreeSet<ServedInput>) -> ServedInputs,
) -> ServedInputs {
    let mut answers = ServedInputs::new();
    for _ in 0..ROUNDS {
        answers.extend(ask(wanted.clone()));
        wanted.retain(|input| !answers.contains_key(input));
        if wanted.is_empty() || answers.is_empty() {
            break;
        }
    }
    answers
}

fn missed(
    loaded: &ServedInputs,
    known: &ServedInputs,
    mut ask: impl FnMut(BTreeSet<ServedInput>) -> ServedInputs,
) -> Option<ServedInputs> {
    let mut first = other_than(loaded, ask(loaded.keys().cloned().collect()));
    first.retain(|input, answer| !has_version(loaded, input, answer.as_ref()));
    if first.is_empty() {
        return None;
    }
    // An answer that is another one each time says nothing about a save.
    let mut stable = ask(first.keys().cloned().collect());
    stable.retain(|input, answer| {
        first.get(input) == Some(answer) && known.get(input) != Some(answer)
    });
    (!stable.is_empty()).then_some(stable)
}

fn has_version(loaded: &ServedInputs, file: &ServedInput, answer: Option<&String>) -> bool {
    let mut versions = loaded.iter().filter(|(input, _)| input.is_version_of(file));
    answer.is_some() && versions.any(|(_, loaded)| loaded.as_ref() == answer)
}

fn other_than(loaded: &ServedInputs, mut now: ServedInputs) -> ServedInputs {
    now.retain(|input, answer| loaded.get(input) != Some(answer));
    now
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::served_inputs::{
        at_once,
        dropping_server::{dropping, script},
    };

    fn inputs(answers: &[(&str, Option<&str>)]) -> ServedInputs {
        let input = |url: &str| ServedInput {
            url: url.to_owned(),
            destination: "script".to_owned(),
        };
        let answers = answers.iter();
        answers
            .map(|(url, answer)| (input(url), answer.map(str::to_owned)))
            .collect()
    }

    /// What is missed when the server gives `answers` one after another.
    fn found(known: &ServedInputs, answers: [&[(&str, Option<&str>)]; 2]) -> Option<ServedInputs> {
        let loaded = inputs(&[("/a", Some("1")), ("/b", Some("1")), ("/bad", None)]);
        let mut answers = answers.into_iter();
        missed(&loaded, known, |wanted| {
            let mut now = inputs(answers.next().expect("an answer"));
            now.retain(|input, _| wanted.contains(input));
            now
        })
    }

    #[test]
    fn a_save_that_the_page_did_not_read_is_missed() {
        let nothing = ServedInputs::new();
        let same: &[_] = &[("/a", Some("1")), ("/b", Some("1")), ("/bad", None)];
        assert_eq!(found(&nothing, [same, same]), None);
        // Another text, a file that is refused now, and one that is repaired.
        for changed in [("/a", Some("2")), ("/a", None), ("/bad", Some("1"))] {
            let now: &[_] = &[changed, ("/b", Some("1"))];
            assert_eq!(found(&nothing, [now, now]), Some(inputs(&[changed])));
        }
    }

    #[test]
    fn a_text_of_each_question_is_no_change_and_is_not_waited_for() {
        let loaded = inputs(&[("/a", Some("1")), ("/b", Some("1")), ("/bad", None)]);
        let same_after = |answers: [&[(&str, Option<&str>)]; 2]| {
            let mut answers = answers.into_iter();
            same(&loaded, |wanted| {
                let mut now = inputs(answers.next().expect("an answer"));
                now.retain(|input, _| wanted.contains(input));
                now
            })
            .map(|answer| answer.stable)
        };
        let all: &[_] = &[("/a", Some("1")), ("/b", Some("1")), ("/bad", None)];
        assert_eq!(same_after([all, &[]]), Some(loaded.clone()));
        let next: &[_] = &[("/a", Some("2")), ("/b", Some("1")), ("/bad", None)];
        assert_eq!(
            same_after([next, &[("/a", Some("3"))]]),
            Some(inputs(&[("/b", Some("1")), ("/bad", None)]))
        );
        assert_eq!(same_after([next, &[("/a", Some("2"))]]), None);
        let broken: &[_] = &[("/a", None)];
        assert_eq!(same_after([broken, broken]), None);
    }

    #[test]
    fn an_answer_that_is_always_another_one_and_one_that_is_known_are_no_save() {
        let nothing = ServedInputs::new();
        let once: &[_] = &[("/a", Some("2"))];
        assert_eq!(found(&nothing, [once, &[("/a", Some("3"))]]), None);
        assert_eq!(found(&inputs(once), [once, once]), None);
        let next: &[_] = &[("/a", Some("3"))];
        assert_eq!(found(&inputs(once), [next, next]), Some(inputs(next)));
    }

    #[test]
    fn a_save_that_the_page_took_in_by_another_address_is_not_missed() {
        let loaded = inputs(&[("/a", Some("1")), ("/a?t=1", Some("2")), ("/b", Some("1"))]);
        let found = |answers: &[(&str, Option<&str>)]| {
            missed(&loaded, &ServedInputs::new(), |wanted| {
                let mut now = inputs(answers);
                now.retain(|input, _| wanted.contains(input));
                now
            })
        };
        assert_eq!(found(&[("/a", Some("2")), ("/a?t=1", Some("2"))]), None);
        // Saved once more, and what another file answers is no version of this one.
        let newer = [("/a", Some("3")), ("/a?t=1", Some("3"))];
        assert_eq!(found(&newer), Some(inputs(&newer)));
        assert_eq!(
            found(&[("/b", Some("2"))]),
            Some(inputs(&[("/b", Some("2"))]))
        );
        assert_eq!(found(&[("/a", None)]), Some(inputs(&[("/a", None)])));
    }

    #[test]
    fn a_save_is_missed_also_when_the_server_does_not_answer_for_another_file() {
        let origin = dropping(&[("/b", usize::MAX)]);
        let [a, b] = ["/a", "/b"].map(|path| script(&origin, path));
        let old = Some("old".to_owned());
        let loaded = ServedInputs::from([(a.clone(), old.clone()), (b, old)]);
        let found =
            missed_answers(&origin, &loaded, &ServedInputs::new(), &at_once).expect("missed");
        assert_eq!(found, ServedInputs::from([(a, Some(digest(b"/a")))]));
    }

    #[test]
    fn a_save_is_missed_also_when_the_server_is_too_busy_to_answer_at_first() {
        // One question is three connections.
        let origin = dropping(&[("/a", 4)]);
        let [a, b] = ["/a", "/b"].map(|path| script(&origin, path));
        let loaded = ServedInputs::from([
            (a.clone(), Some("old".to_owned())),
            (b, Some(digest(b"/b"))),
        ]);
        let found = missed_answers(&origin, &loaded, &ServedInputs::new(), &at_once);
        let saved = ServedInputs::from([(a, Some(digest(b"/a")))]);
        assert_eq!(found, Some(saved));
    }

    #[test]
    fn a_server_that_is_gone_says_nothing() {
        let loaded = inputs(&[("/a", Some("1"))]);
        assert_eq!(
            missed(&loaded, &ServedInputs::new(), |_| ServedInputs::new()),
            None
        );
    }
}
