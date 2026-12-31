//! Owns whether a run that asked something else than the one before it got the answers that the
//! next run would get too. A page often asks for more as soon as it knows its first sizes. The
//! run answers that from the boxes of the page as it was, by the path of the element at that
//! moment; the next one would do so from the boxes of this run, in the order of its questions.

use serde_json::Value;
use std::collections::BTreeSet;

/// What makes two questions the same one for a run that is told the earlier ones.
const QUESTION: [&str; 3] = ["xpath", "registration", "disconnected"];
/// A question with one of these was answered by a layout of its own moment, and the next run may
/// take another answer. The one that `metricAtRead` marks is asked for by the schedule alone, so
/// a run with the same schedule gets it again.
const ANSWERED_THEN: &str = "measuredAtRead";
/// They leave a scroll position behind, which is kept only in the order of the earlier run.
const SCROLLS: [&str; 2] = ["scrollTo", "scrollBy"];

/// Whether every question in `lookups` that `told` does not list in this place was answered as
/// `now`, the boxes of the run's own layout, answers it.
pub(super) fn are_answered(told: &Value, reads: &Value, lookups: &Value, now: &Value) -> bool {
    let (Some(before), Some(after)) = (told["lookups"].as_array(), lookups.as_array()) else {
        return false;
    };
    // A list that was cut off says nothing about the rest.
    if reads["truncated"].as_u64() != Some(0)
        || reads["lookupCount"].as_u64() != u64::try_from(after.len()).ok()
        || told.get("readTime").is_some()
        || reads["elementScrollMoved"] == true
        || rows(reads).any(|read| SCROLLS.iter().any(|api| read["api"] == *api))
    {
        return false;
    }
    let same = |(before, after): &(&Value, &Value)| {
        QUESTION.iter().all(|part| before[*part] == after[*part])
    };
    let known = before.iter().zip(after).take_while(same).count();
    // The element that was asked for ended up in another place than its answer was taken from.
    let stayed =
        |(before, after): (&Value, &Value)| before["settledXpath"] == after["settledXpath"];
    if !before.iter().zip(after).take(known).all(stayed) {
        return false;
    }
    let added = &after[known..];
    added
        .iter()
        .all(|row| has_the_answer_of(row, &told["boxes"], now))
        && !leaves_one_open(added, reads, now)
}

/// Whether the document of its own moment answered a question for the size of a text. A run that
/// is told the same up to there has the same document then, and with it the same answer.
pub(super) fn is_measured_text(row: &Value) -> bool {
    row["textRun"][1].is_number()
}

/// Whether the box at the path of the question is the same before and now.
fn has_the_answer_of(row: &Value, told: &Value, now: &Value) -> bool {
    if is_measured_text(row) {
        return true;
    }
    if !row[ANSWERED_THEN].is_null() || !row["textRun"].is_null() {
        return false;
    }
    if row["disconnected"] == true {
        return true;
    }
    let Some(path) = row["settledXpath"].as_str() else {
        return false;
    };
    // Only a run that is told the question itself reads a size without a rectangle.
    row["xpath"] == path && told[path] == now[path] && now[path]["sizeOnly"] != true
}

/// Whether an added question, or an observer of sizes, got no answer although there is one now.
fn leaves_one_open(added: &[Value], reads: &Value, now: &Value) -> bool {
    let paths: BTreeSet<_> = added
        .iter()
        .filter_map(|row| row["xpath"].as_str())
        .collect();
    rows(reads)
        .filter(|read| read["status"] == "unknown")
        .filter_map(|read| Some((read["api"] == "ResizeObserver", read["xpath"].as_str()?)))
        .any(|(observes, path)| (observes || paths.contains(path)) && !now[path].is_null())
}

fn rows(reads: &Value) -> impl Iterator<Item = &Value> {
    reads["reads"].as_array().into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FIRST: &str = "/html[1]/p[1]";
    const SECOND: &str = "/html[1]/p[2]";

    fn row(path: &str) -> Value {
        json!({"xpath": path, "settledXpath": path})
    }

    fn read(path: &str) -> Value {
        json!({"api": "clientWidth", "xpath": path, "status": "known"})
    }

    fn boxes() -> Value {
        json!({FIRST: {"clientWidth": 40.0}, SECOND: {"clientWidth": 50.0}})
    }

    /// The page asked for the first element, and in the next run for `lookups`.
    fn answered(lookups: &[Value], reads: &[Value], now: &Value) -> bool {
        let told = json!({"boxes": boxes(), "lookups": [row(FIRST)]});
        let reads = json!({"truncated": 0, "lookupCount": lookups.len(), "reads": reads});
        are_answered(&told, &reads, &json!(lookups), now)
    }

    #[test]
    fn an_added_question_is_answered_by_a_box_that_stayed() {
        let (lookups, reads) = ([row(FIRST), row(SECOND)], [read(FIRST), read(SECOND)]);
        assert!(answered(&lookups, &reads, &boxes()));
        let mut now = boxes();
        now[SECOND]["clientWidth"] = json!(51.0);
        assert!(!answered(&lookups, &reads, &now));
        now[SECOND] = json!({"clientWidth": 50.0, "sizeOnly": true});
        assert!(!answered(&lookups, &reads, &now));
    }

    #[test]
    fn a_question_less_leaves_the_others_answered() {
        assert!(answered(&[], &[], &boxes()));
        assert!(answered(&[row(SECOND)], &[read(SECOND)], &boxes()));
    }

    #[test]
    fn an_answer_that_is_there_now_needs_another_run() {
        let lookups = [row(FIRST), row(SECOND)];
        let mut open = read(SECOND);
        open["status"] = json!("unknown");
        assert!(!answered(&lookups, &[read(FIRST), open.clone()], &boxes()));
        // Nobody knows more about an element that the layout has no box for.
        let absent = "/html[1]/p[3]";
        open["xpath"] = json!(absent);
        assert!(answered(&[row(FIRST), row(absent)], &[open], &boxes()));
        let waiting = json!({"api": "ResizeObserver", "xpath": FIRST, "status": "unknown"});
        assert!(!answered(&lookups, &[waiting], &boxes()));
    }

    #[test]
    fn an_element_that_moved_was_answered_by_another_box() {
        let mut moved = row(SECOND);
        moved["settledXpath"] = json!(FIRST);
        assert!(!answered(&[row(FIRST), moved.clone()], &[], &boxes()));
        moved["xpath"] = json!(FIRST);
        moved["settledXpath"] = json!(SECOND);
        assert!(!answered(&[moved], &[], &boxes()));
    }

    #[test]
    fn a_run_that_depends_on_its_moments_is_not_judged() {
        let mut measured = row(SECOND);
        measured["measuredAtRead"] = json!(true);
        assert!(!answered(&[row(FIRST), measured], &[], &boxes()));
        let mut text = row("/html[1]/span[1]");
        text["textRun"] = json!(["a digest", 0.0, 0.0, 12.0, 15.0]);
        assert!(answered(&[row(FIRST), text.clone()], &[], &boxes()));
        text["textRun"] = json!([1, null, null, null, null]);
        assert!(!answered(&[row(FIRST), text], &[], &boxes()));
        let mut scheduled = row(SECOND);
        scheduled["metricAtRead"] = json!(["IntersectionObserver", null]);
        assert!(answered(&[row(FIRST), scheduled], &[], &boxes()));
        let scroll = json!({"api": "scrollTo", "xpath": SECOND, "status": "known"});
        assert!(!answered(&[row(FIRST), row(SECOND)], &[scroll], &boxes()));
        let told = json!({"boxes": boxes(), "lookups": [row(FIRST)]});
        let cut = json!({"truncated": 1, "lookupCount": 2, "reads": []});
        let lookups = json!([row(FIRST), row(SECOND)]);
        assert!(!are_answered(&told, &cut, &lookups, &boxes()));
    }
}
