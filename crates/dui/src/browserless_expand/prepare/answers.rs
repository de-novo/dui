//! Whether the sizes that a page was told are those of the layout of what it came to.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// What the rectangle of an element and its place in the viewport are made of.
const RECTANGLE: [&str; 13] = [
    "x",
    "y",
    "width",
    "height",
    "visualX",
    "visualY",
    "visualWidth",
    "visualHeight",
    "visualStatus",
    "initialVisual",
    "hidden",
    "sizeOnly",
    "rectSize",
];

/// Why the layout of a page does not confirm what the page was told.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Refuted {
    pub(super) reason: String,
    /// The page got no answer at all to a question that the layout can answer, so what it drew
    /// lacks what it asked for.
    pub(super) is_unanswered: bool,
}

/// An answer to a size question of the page that `now`, the boxes of its layout, does not
/// confirm: the first one that was missing, else the first one. `given` are the measurements that
/// the execution started with.
pub(super) fn refuted_answer(
    given: Option<&Value>,
    reads: &Value,
    lookups: &Value,
    now: &Value,
) -> Option<Refuted> {
    let given = given.unwrap_or(&Value::Null);
    let told = &given["boxes"];
    let answered = answered_places(&given["lookups"], lookups);
    let rows = reads["reads"].as_array().into_iter().flatten();
    let mut all = rows
        .filter(|read| read["status"] != "deterministic")
        .filter_map(|read| Some((read, read["api"].as_str()?)))
        .flat_map(|(read, api)| {
            let places = places(read, &answered).into_iter();
            places.filter_map(move |place| {
                let (told, now) = (&told[place.told], &now[place.now]);
                let part = parts(api).iter().find(|part| told[**part] != now[**part])?;
                let is_unanswered = told[*part].is_null() && *part == parts(api)[0];
                let (told, now) = (words(&told[*part]), words(&now[*part]));
                let path = place.now;
                Some(Refuted {
                    reason: format!(
                        "{api} of {path}: the page was told {part} {told}, the layout has {now}"
                    ),
                    is_unanswered,
                })
            })
        });
    let first = all.next();
    let is_unanswered = first.as_ref().is_some_and(|first| first.is_unanswered);
    let refuted = match is_unanswered {
        true => first,
        false => all.find(|other| other.is_unanswered).or(first),
    };
    if refuted.is_some() || reads["truncated"].as_u64().unwrap_or(0) == 0 {
        return refuted;
    }
    // The page asked more than the reads list.
    let rows = lookups.as_array().into_iter().flatten();
    rows.filter(|lookup| lookup["disconnected"] != true)
        .filter_map(|lookup| lookup["settledXpath"].as_str())
        .map(Place::same)
        .chain(answered.into_values().flatten())
        .find(|place| told[place.told] != now[place.now])
        .map(|place| {
            let path = place.now;
            Refuted {
                reason: format!("the box of {path} is not the one that the page was told"),
                is_unanswered: told[place.told].is_null(),
            }
        })
}

/// The reads of an open page that the measurements it began with still answer. A later layout
/// can contradict neither an answer of the document at the read, nor an older answer to the same
/// question about the same element, which the page has replaced since.
///
/// Once a layout has confirmed all of them, they were right at their time, and `confirmed` leaves
/// only the reads without an answer. A browser asks for none of the others again either.
pub(super) fn told_at_the_opening(
    given: Option<&Value>,
    reads: &Value,
    lookups: &Value,
    confirmed: bool,
) -> Value {
    let given = given.unwrap_or(&Value::Null);
    let answered = answered_places(&given["lookups"], lookups);
    let question = |read: &Value| {
        let places = places(read, &answered).into_iter();
        let places = places.map(|place| place.now.to_owned());
        (read["api"].to_string(), places.collect::<BTreeSet<_>>())
    };
    let is_live = |read: &Value| {
        read["status"] == "known" && (read["readTime"] == true || read["deliveryTime"] == true)
    };
    let rows = || reads["reads"].as_array().into_iter().flatten();
    let live: BTreeSet<_> = rows().filter(|read| is_live(read)).map(question).collect();
    let told = rows()
        .filter(|read| !is_live(read) && !live.contains(&question(read)))
        .filter(|read| !confirmed || read["status"] != "known");
    let mut kept = reads.clone();
    if confirmed {
        kept["truncated"] = Value::from(0);
    }
    kept["reads"] = told.cloned().collect();
    kept
}

/// An observed element whose size is not the one that its observer was told last.
#[derive(Clone)]
pub(super) struct OutdatedSize {
    pub(super) reason: String,
    /// The boxes of all observed elements.
    pub(super) boxes: Value,
}

/// Compares what observers were told with `now`, the boxes of the layout.
pub(super) fn outdated_size(watched: &Value, now: &Value) -> Option<OutdatedSize> {
    let size =
        |row: &Value, width: &str, height: &str| [width, height].map(|side| row[side].as_f64());
    let rows = || {
        let rows = watched.as_array().into_iter().flatten();
        rows.filter_map(|row| Some((row["xpath"].as_str()?, row)))
    };
    let reason = rows().find_map(|(path, row)| {
        let told = size(row, "width", "height");
        let found = &now[path]["resize"];
        let found = match row["border"] == true {
            true => size(found, "borderWidth", "borderHeight"),
            false => size(found, "contentWidth", "contentHeight"),
        };
        let words = |[width, height]: [Option<f64>; 2]| match (width, height) {
            (Some(width), Some(height)) => format!("{width}x{height}"),
            (None, _) | (_, None) => "no proven size".to_owned(),
        };
        (told != found).then(|| {
            let (told, found) = (words(told), words(found));
            format!("ResizeObserver of {path}: it was told {told}, the layout has {found}")
        })
    })?;
    let boxes = rows().filter(|(path, _)| now[*path]["resize"].is_object());
    let boxes = boxes.map(|(path, _)| {
        let size = serde_json::json!({ "resize": now[path]["resize"] });
        (path.to_owned(), size)
    });
    Some(OutdatedSize {
        reason,
        boxes: Value::Object(boxes.collect()),
    })
}

/// The path of the box that answered a question, and the one where the element ended up.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Place<'a> {
    told: &'a str,
    now: &'a str,
}

impl<'a> Place<'a> {
    fn same(path: &'a str) -> Self {
        Self {
            told: path,
            now: path,
        }
    }
}

/// The places of the elements that a question at a path was about; none for one that is gone.
type Answered<'a> = BTreeMap<&'a str, BTreeSet<Place<'a>>>;

/// Goes through the questions of an execution beside `before`, those of the one that its
/// measurements are from, as the worker does. While both ask the same, the box of the place where
/// the element ended up before is the answer, and after that the one at the path of the question.
fn answered_places<'a>(before: &'a Value, lookups: &'a Value) -> Answered<'a> {
    const QUESTION: [&str; 3] = ["xpath", "registration", "disconnected"];
    let mut before = before.as_array().into_iter().flatten().fuse();
    let mut in_step = true;
    let mut answered = Answered::new();
    for lookup in lookups.as_array().into_iter().flatten() {
        let prior = if in_step { before.next() } else { None };
        let prior = prior.filter(|prior| QUESTION.iter().all(|part| prior[*part] == lookup[*part]));
        in_step = prior.is_some();
        let Some(asked) = lookup["xpath"].as_str() else {
            continue;
        };
        // A live layout gave these their answer, and the read itself names the place.
        if lookup["deliveryTime"] == true || lookup["measuredAtRead"] == true {
            continue;
        }
        let told = prior.map_or(Some(asked), |prior| prior["settledXpath"].as_str());
        let places = answered.entry(asked).or_default();
        if let (Some(told), Some(now)) = (told, lookup["settledXpath"].as_str())
            && lookup["disconnected"] != true
        {
            places.insert(Place { told, now });
        }
    }
    answered
}

/// The places that decide whether the answer of `read` holds; none when the element is gone.
fn places<'a>(read: &'a Value, answered: &Answered<'a>) -> Vec<Place<'a>> {
    // The worker names the last place only for an unknown or a live answer.
    if let Some(settled) = read.get("settledXpath") {
        return settled.as_str().map(Place::same).into_iter().collect();
    }
    let asked = read["xpath"].as_str();
    asked.map_or_else(Vec::new, |asked| {
        answered.get(asked).map_or_else(
            || vec![Place::same(asked)],
            |places| places.iter().copied().collect(),
        )
    })
}

/// The fields of a box that answer `api`.
fn parts(api: &str) -> &[&str] {
    match api {
        "clientWidth" => &["clientWidth"],
        "clientHeight" => &["clientHeight"],
        "offsetWidth" => &["offsetWidth"],
        "offsetHeight" => &["offsetHeight"],
        "scrollWidth" => &["scrollWidth"],
        "scrollHeight" => &["scrollHeight"],
        "offsetLeft" => &["offsetLeft"],
        "offsetTop" => &["offsetTop"],
        "ResizeObserver" => &["resize"],
        _ => &RECTANGLE,
    }
}

fn words(part: &Value) -> String {
    match part {
        Value::Null => "nothing".to_owned(),
        Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)
        | Value::Object(_) => part.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PATH: &str = "/html[1]/p[1]";

    /// What the worker reports of a known read: it names no other place of the element.
    fn read(api: &str) -> Value {
        json!({"truncated": 0, "reads": [
            {"api": api, "xpath": "/old", "status": "known"},
        ]})
    }

    fn lookups() -> Value {
        json!([{"xpath": "/old", "settledXpath": PATH}])
    }

    fn boxes(x: f64, width: f64) -> Value {
        json!({PATH: {"x": x, "width": width, "clientWidth": width}})
    }

    #[test]
    fn only_what_the_page_asked_for_refutes_an_answer() {
        let given = json!({"lookups": lookups(), "boxes": boxes(0.0, 40.0)});
        let refuted =
            |api: &str, now: &Value| refuted_answer(Some(&given), &read(api), &lookups(), now);
        assert_eq!(refuted("clientWidth", &boxes(9.0, 40.0)), None);
        assert_eq!(refuted("getBoundingClientRect", &boxes(0.0, 40.0)), None);
        assert_eq!(
            refuted("clientWidth", &boxes(9.0, 41.0)),
            Some(Refuted {
                reason: format!(
                    "clientWidth of {PATH}: the page was told clientWidth 40.0, the layout has 41.0"
                ),
                is_unanswered: false,
            })
        );
        let moved = refuted("getBoundingClientRect", &boxes(9.0, 40.0));
        assert!(moved.is_some_and(|it| it.reason.contains("told x 0.0")));
    }

    #[test]
    fn an_open_page_that_measures_again_is_not_held_to_what_it_was_told_before() {
        let given = json!({"lookups": lookups(), "boxes": boxes(0.0, 40.0)});
        let lookups = json!([
            {"xpath": "/old", "settledXpath": PATH},
            {"xpath": PATH, "settledXpath": PATH, "measuredAtRead": true},
        ]);
        let refuted = |again: Value| {
            let opening = json!({"api": "clientWidth", "xpath": "/old", "status": "known"});
            let reads = json!({"truncated": 0, "reads": [opening, again]});
            let told = told_at_the_opening(Some(&given), &reads, &lookups, false);
            refuted_answer(Some(&given), &told, &lookups, &boxes(0.0, 41.0))
        };
        let again = |api: &str, xpath: &str, live: bool| {
            let status = if live { "known" } else { "unknown" };
            json!({"api": api, "xpath": xpath, "settledXpath": xpath, "status": status,
                "readTime": live.then_some(true)})
        };
        assert_eq!(refuted(again("clientWidth", PATH, true)), None);
        // Another question, another element or no answer leaves the first one as it was.
        assert!(refuted(again("offsetLeft", PATH, true)).is_some());
        assert!(refuted(again("clientWidth", "/other", true)).is_some());
        assert!(refuted(again("clientWidth", PATH, false)).is_some());
    }

    #[test]
    fn an_answer_that_a_layout_confirmed_once_is_not_held_against_a_later_one() {
        let given = json!({"lookups": lookups(), "boxes": boxes(0.0, 40.0)});
        let refuted = |status: &str, confirmed: bool| {
            let mut reads = read("clientWidth");
            reads["reads"][0]["status"] = json!(status);
            reads["truncated"] = json!(3);
            let told = told_at_the_opening(Some(&given), &reads, &lookups(), confirmed);
            refuted_answer(Some(&given), &told, &lookups(), &boxes(0.0, 41.0)).is_some()
        };
        assert!(refuted("known", false));
        assert!(!refuted("known", true));
        // Nothing has answered this one yet.
        assert!(refuted("unknown", true));
    }

    #[test]
    fn an_observer_is_told_again_when_the_side_it_watches_has_changed() {
        let watched = |border: bool, width: f64| json!([{"xpath": PATH, "border": border, "width": width, "height": 20}]);
        let now = json!({"/other": {"resize": {}}, PATH: {"width": 9, "resize": {
            "contentWidth": 40.0, "contentHeight": 20.0,
            "borderWidth": 44.0, "borderHeight": 20.0}}});
        assert!(outdated_size(&watched(false, 40.0), &now).is_none());
        assert!(outdated_size(&watched(true, 44.0), &now).is_none());
        assert!(outdated_size(&json!(null), &now).is_none());
        let outdated = outdated_size(&watched(true, 40.0), &now).expect("another width");
        assert!(
            outdated
                .reason
                .ends_with("it was told 40x20, the layout has 44x20"),
            "{}",
            outdated.reason
        );
        assert_eq!(
            outdated.boxes,
            json!({PATH: {"resize": now[PATH]["resize"]}})
        );
        let unproven = outdated_size(&watched(false, 40.0), &json!({})).expect("no size");
        assert!(unproven.reason.ends_with("the layout has no proven size"));
        assert_eq!(unproven.boxes, json!({}));
    }

    fn widths(widths: &[(&str, f64)]) -> Value {
        let boxes = widths
            .iter()
            .map(|(path, width)| ((*path).to_owned(), json!({"clientWidth": width})));
        Value::Object(boxes.collect())
    }

    #[test]
    fn an_element_that_moved_is_compared_where_it_ended_up() {
        let given = json!({"lookups": lookups(),
            "boxes": widths(&[("/old", 10.0), (PATH, 40.0)])});
        let refuted = |now: &[(&str, f64)]| {
            let reads = read("clientWidth");
            refuted_answer(Some(&given), &reads, &lookups(), &widths(now))
        };
        // Another element is at its old place.
        assert_eq!(refuted(&[("/old", 11.0), (PATH, 40.0)]), None);
        let wider = refuted(&[("/old", 10.0), (PATH, 41.0)]);
        assert!(wider.is_some_and(|it| it.reason.contains("told clientWidth 40.0")));
    }

    #[test]
    fn a_new_question_was_answered_from_the_place_where_the_element_was() {
        let given = json!({"lookups": [], "boxes": widths(&[("/old", 10.0), (PATH, 40.0)])});
        let reads = read("clientWidth");
        let refuted = |width: f64| {
            let now = widths(&[(PATH, width)]);
            refuted_answer(Some(&given), &reads, &lookups(), &now)
        };
        assert_eq!(refuted(10.0), None);
        assert!(refuted(40.0).is_some_and(|it| it.reason.contains("told clientWidth 10.0")));
    }

    #[test]
    fn an_element_that_is_gone_refutes_nothing() {
        let gone = json!([{"xpath": "/old", "settledXpath": null}]);
        let given = json!({"lookups": gone, "boxes": widths(&[("/old", 10.0)])});
        let reads = read("clientWidth");
        assert_eq!(
            refuted_answer(Some(&given), &reads, &gone, &json!({})),
            None
        );
    }

    #[test]
    fn a_page_that_was_told_nothing_is_right_when_the_layout_knows_no_more() {
        let refuted = |now: &Value| refuted_answer(None, &read("clientWidth"), &lookups(), now);
        assert_eq!(refuted(&json!({})), None);
        let known = refuted(&boxes(0.0, 40.0));
        assert!(known.is_some_and(|it| {
            it.is_unanswered && it.reason.contains("told clientWidth nothing")
        }));
        let none = json!({"truncated": 0, "reads": []});
        assert_eq!(
            refuted_answer(None, &none, &json!([]), &boxes(0.0, 40.0)),
            None
        );
    }

    #[test]
    fn questions_beyond_the_list_are_compared_as_well() {
        let mut reads = read("clientWidth");
        reads["truncated"] = json!(3);
        let given = json!({"lookups": lookups(), "boxes": boxes(0.0, 40.0)});
        let refuted = refuted_answer(Some(&given), &reads, &lookups(), &boxes(9.0, 40.0));
        assert!(refuted.is_some_and(|it| it.reason.contains(PATH)));
    }

    #[test]
    fn a_missing_answer_counts_before_another_one() {
        let row = |xpath: &str| json!({"api": "clientWidth", "xpath": xpath, "settledXpath": xpath, "status": "unknown"});
        let reads = json!({"truncated": 0, "reads": [row("/a"), row("/b")]});
        let refuted = |told: &[(&str, f64)]| {
            let given = json!({"lookups": [], "boxes": widths(told)});
            let now = widths(&[("/a", 11.0), ("/b", 20.0)]);
            refuted_answer(Some(&given), &reads, &json!([]), &now)
        };
        let missing = refuted(&[("/a", 10.0)]);
        assert!(missing.is_some_and(|it| it.is_unanswered && it.reason.contains("/b")));
        let changed = refuted(&[("/a", 10.0), ("/b", 20.0)]);
        assert!(changed.is_some_and(|it| !it.is_unanswered && it.reason.contains("/a")));
        assert_eq!(refuted(&[("/a", 11.0), ("/b", 20.0)]), None);
    }
}
