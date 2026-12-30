//! How long the steps of a picture take, and how often each of them is done.

use serde::Serialize;
use std::{collections::BTreeMap, time::Instant};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Step {
    /// The page runs again with the sizes that its layout found. Has `Answers` in it.
    Run,
    /// A layout that the page waits for while it runs.
    Answers,
    /// The styles of all elements are decided for such an answer.
    AnswersStyle,
    /// The page is laid out for such an answer.
    AnswersLayout,
    /// The page runs once more, to see whether it comes out the same.
    SecondRun,
    /// The styles of all elements are decided.
    Style,
    /// The page is laid out, with its texts.
    Layout,
    /// The sizes of the images are read.
    Images,
    /// What the page asked of its layout is looked up in the last one.
    Reads,
    /// The same, with a layout of its own.
    ReadsWithLayout,
    /// The model is made ready to be written.
    Publish,
}

#[derive(Debug, Default, Serialize)]
struct Spent {
    count: u32,
    ms: f64,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct StepTimes(BTreeMap<Step, Spent>);

impl StepTimes {
    pub(crate) fn time<T>(&mut self, step: Step, work: impl FnOnce() -> T) -> T {
        let since = Instant::now();
        let done = work();
        self.add(step, since);
        done
    }

    pub(crate) fn add(&mut self, step: Step, since: Instant) {
        let spent = self.0.entry(step).or_default();
        spent.count += 1;
        spent.ms += since.elapsed().as_secs_f64() * 1000.0;
    }

    /// The steps of a page that was laid out for an answer.
    pub(crate) fn take_in_answer(&mut self, answer: Self) {
        let steps = answer.0.into_iter().map(|(step, spent)| {
            let step = match step {
                Step::Style => Step::AnswersStyle,
                Step::Layout => Step::AnswersLayout,
                other => other,
            };
            (step, spent)
        });
        self.take_in(Self(steps.collect()));
    }

    pub(crate) fn take_in(&mut self, others: Self) {
        for (step, more) in others.0 {
            let spent = self.0.entry(step).or_default();
            spent.count += more.count;
            spent.ms += more.ms;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_step_has_its_count_and_its_time() {
        let mut layouts = StepTimes::default();
        assert_eq!(layouts.time(Step::Layout, || 7), 7);
        let mut all = StepTimes::default();
        all.time(Step::Layout, || ());
        all.time(Step::SecondRun, || ());
        all.take_in(layouts);
        let report = serde_json::to_value(&all).expect("report");
        assert_eq!(report["layout"]["count"], json!(2));
        assert_eq!(report["secondRun"]["count"], json!(1));
        assert!(report["layout"]["ms"].as_f64().is_some_and(|ms| ms >= 0.0));
        assert_eq!(report["run"], json!(null));
    }

    #[test]
    fn the_steps_of_an_answer_are_counted_apart_from_those_of_the_page() {
        let mut answer = StepTimes::default();
        answer.time(Step::Style, || ());
        answer.time(Step::Layout, || ());
        let mut page = StepTimes::default();
        page.time(Step::Style, || ());
        page.take_in_answer(answer);
        let report = serde_json::to_value(&page).expect("report");
        for step in ["style", "answersStyle", "answersLayout"] {
            assert_eq!(report[step]["count"], json!(1), "{step}");
        }
        assert_eq!(report["layout"], json!(null));
    }
}
