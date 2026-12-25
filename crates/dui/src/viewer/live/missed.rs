//! Finds a save that came after a page loaded the file and before the page listened to the server:
//! the server told nobody that could have taken it in.

use crate::served_inputs::{ServedInput, ServedInputs, ask, digest};
use std::collections::BTreeSet;
use url::Url;

/// What the server at `origin` answers by now in another way than when a page `loaded` it, unless
/// those answers are `known`.
pub(super) fn missed_answers(
    origin: &Url,
    loaded: &ServedInputs,
    known: &ServedInputs,
) -> Option<ServedInputs> {
    missed(loaded, known, |wanted| {
        ask(origin, wanted, |_, body| digest(&body))
    })
}

fn missed(
    loaded: &ServedInputs,
    known: &ServedInputs,
    mut ask: impl FnMut(BTreeSet<ServedInput>) -> Option<ServedInputs>,
) -> Option<ServedInputs> {
    let first = other_than(loaded, ask(loaded.keys().cloned().collect())?);
    if first.is_empty() {
        return None;
    }
    // An answer that is another one each time says nothing about a save.
    let mut stable = ask(first.keys().cloned().collect())?;
    stable.retain(|input, answer| {
        first.get(input) == Some(answer) && known.get(input) != Some(answer)
    });
    (!stable.is_empty()).then_some(stable)
}

fn other_than(loaded: &ServedInputs, mut now: ServedInputs) -> ServedInputs {
    now.retain(|input, answer| loaded.get(input) != Some(answer));
    now
}

#[cfg(test)]
mod tests {
    use super::*;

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
            Some(now)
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
    fn an_answer_that_is_always_another_one_and_one_that_is_known_are_no_save() {
        let nothing = ServedInputs::new();
        let once: &[_] = &[("/a", Some("2"))];
        assert_eq!(found(&nothing, [once, &[("/a", Some("3"))]]), None);
        assert_eq!(found(&inputs(once), [once, once]), None);
        let next: &[_] = &[("/a", Some("3"))];
        assert_eq!(found(&inputs(once), [next, next]), Some(inputs(next)));
    }

    #[test]
    fn a_server_that_is_gone_says_nothing() {
        let loaded = inputs(&[("/a", Some("1"))]);
        assert_eq!(missed(&loaded, &ServedInputs::new(), |_| None), None);
    }
}
