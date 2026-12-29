//! Dates, wheels and words keep live objects, callback order and errors.
use super::*;
fn date(text: &str) -> V {
    json!({ "$date": text })
}

#[test]
fn parts_and_ranges_keep_the_original_dates() {
    let rows = run(vec![
        hold("day", date("2024-02-03")),
        call_as(
            "parts",
            "calendar-values.calendarParts",
            json!(["selected", [reference("day"), 5]]),
        ),
        same(reference("parts.selected"), reference("day")),
        show(reference("parts.others")),
        call_as(
            "entered",
            "calendar-values.calendarFacts",
            json!([
                {"platform":"gtk","look":"adwaita","kind":"calendar"},
                {"selected":reference("day"),"decorations":[{"date":reference("day"),"decoration":reference("parts")}]}
            ]),
        ),
        same(
            reference("entered.slots.decoration-3.0"),
            reference("parts"),
        ),
        call(
            "calendar-values.calendarParts",
            json!(["time", {"arguments":{"minute":null}}]),
        ),
    ]);
    assert_eq!(rows[2], true);
    assert_eq!(rows[3], json!([5]));
    assert_eq!(value(&rows[4])["numbers"]["decorated"], 1);
    assert_eq!(value(&rows[6]), &json!({"hour":undefined(),"minute":0}));
}

#[test]
fn error_words_run_once_and_only_when_they_show() {
    let control = json!({"platform":"flutter","look":"flutter","kind":"date-picker"});
    let entered = |texts: V, errors: V| {
        json!([control, {
            "mode":"input","entered":texts,
            "first":date("2024-02-02"),"last":date("2024-02-09"),
            "words":{"errors":errors}
        }])
    };
    let words = json!({
        "format":returns("format", json!("Bad")),
        "outside":returns("outside", json!("Out")),
        "order":unused(),
    });
    let facts = "calendar-values.calendarFacts";
    let rows = run(vec![
        call(facts, entered(json!(["2/3/2024"]), words.clone())),
        calls("format"),
        call(facts, entered(json!(["soon"]), words.clone())),
        calls("format"),
        call(facts, entered(json!(["3/3/2024"]), words)),
        calls("outside"),
        call(facts, entered(json!(["soon"]), json!({"format":unused()}))),
    ]);
    assert_eq!(value(&rows[0]), &undefined());
    assert_eq!(rows[1], json!([]));
    assert_eq!(value(&rows[2])["slots"]["supporting-text"], json!(["Bad"]));
    assert_eq!(rows[3], json!([[]]));
    assert_eq!(value(&rows[4])["slots"]["supporting-text"], json!(["Out"]));
    assert_eq!(rows[5], json!([[]]));
    assert_eq!(message(&rows[6]), "unexpected observation");
}

#[test]
fn a_failed_year_or_locale_leaves_the_next_call_intact() {
    let years = |written: V| json!([{"columns":3,"least":3,"above":0},{"first":date("2020-01-01"),"last":date("2022-01-01"),"selected":date("2021-01-01")},written]);
    let rows = run(vec![
        call("calendar-host.yearsOf", years(unused())),
        call("calendar-host.yearsOf", years(undefined())),
        call("calendar-interop.weekStartOf", json!(["bad_locale"])),
        call("calendar-interop.weekStartOf", json!(["de-DE"])),
        call("calendar-host.dateOf", json!([{"year":number("NaN")}])),
        call("calendar-host.dateOf", json!(["2024-02-03", undefined()])),
    ]);
    assert_eq!(message(&rows[0]), "unexpected observation");
    assert_eq!(
        value(&rows[1])["slots"]["years"],
        json!(["2020", "2021", "2022"])
    );
    assert_eq!(rows[2]["error"]["name"], "RangeError");
    assert_eq!(value(&rows[3]), 1);
    assert_eq!(value(&rows[4]), &undefined());
    assert_eq!(value(&rows[5]), "2024-02-03T00:00:00.000Z");
}

#[test]
fn full_formatter_caches_start_again() {
    let names = |locale: String| call("calendar-interop.weekdayNames", json!([1, locale]));
    let mut requests: Vec<_> = (0..300).map(|n| names(format!("de-x-a{n}"))).collect();
    requests.push(names("de-x-a0".into()));
    requests.push(names("en-US".into()));
    let rows = run(requests);
    assert!(rows[..301].iter().all(|row| row == &rows[0]));
    assert_eq!(value(&rows[0]), &json!(["M", "D", "M", "D", "F", "S", "S"]));
    assert_eq!(
        value(&rows[301]),
        &json!(["M", "T", "W", "T", "F", "S", "S"])
    );
}

#[test]
fn a_speaker_marks_its_screen_when_a_word_is_read() {
    let words = json!({"material.okButtonLabel":"Done","material.size":"$a of $b"});
    let rows = run(vec![
        hold("screen", json!({})),
        call_as(
            "speaker",
            "local-words.speakerAt",
            json!([{"locale":"de","words":words}, reference("screen")]),
        ),
        json!([
            "$call",
            [null, reference("speaker.say"), ["material.okButtonLabel"]]
        ]),
        show(reference("screen")),
        json!(["$call", [null, reference("speaker.say"), ["material.size", {"a":1,"b":null}]]]),
        json!([
            "$call",
            [
                null,
                reference("speaker.say"),
                ["material.cancelButtonLabel"]
            ]
        ]),
        show(reference("screen")),
        json!([
            "$call",
            [null, reference("speaker.isKnown"), ["material.none"]]
        ]),
    ]);
    assert_eq!(value(&rows[1])["targetPlatform"], undefined());
    assert_eq!(value(&rows[2]), "Done");
    assert_eq!(rows[3], json!({}));
    assert_eq!(value(&rows[4]), "1 of $b");
    assert_eq!(value(&rows[5]), "Abbrechen");
    assert_eq!(
        rows[6],
        json!({"language":{"language":"de","source":"state"}})
    );
    assert_eq!(value(&rows[7]), true);
}
