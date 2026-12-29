use super::*;

#[test]
fn a_date_has_the_fields_of_the_calendar() {
    let of = |time: f64| {
        let at = fields(time).expect("a date");
        [
            at.year, at.month, at.day, at.hour, at.minute, at.second, at.weekday,
        ]
    };
    assert_eq!(of(0.), [1970, 0, 1, 0, 0, 0, 4]);
    assert_eq!(of(-1.), [1969, 11, 31, 23, 59, 59, 3]);
    assert_eq!(of(951_782_400_000.), [2000, 1, 29, 0, 0, 0, 2]);
    assert_eq!(of(-62_198_755_200_000.), [-1, 0, 1, 0, 0, 0, 5]);
    assert_eq!(of(8.64e15), [275_760, 8, 13, 0, 0, 0, 6]);
    assert_eq!(of(-8.64e15), [-271_821, 3, 20, 0, 0, 0, 2]);
    assert!(fields(8.64e15 + 1.).is_none() && fields(f64::NAN).is_none());
    // Each day of 800 years follows the one before it, and comes back from its fields.
    let mut before = fields(midnight(1600., 0., 1.) - 1.).expect("a day");
    for day in 0..292_194 {
        let time = midnight(1600., 0., 1. + f64::from(day));
        let at = fields(time).expect("a day");
        assert_eq!(
            midnight(at.year as f64, at.month as f64, at.day as f64),
            time
        );
        assert_eq!(at.weekday, (before.weekday + 1) % 7);
        assert!((at.year, at.month, at.day) > (before.year, before.month, before.day));
        before = at;
    }
    assert_eq!((before.year, before.month, before.day), (2399, 11, 31));
}
#[test]
fn a_month_or_a_day_past_its_end_counts_on() {
    assert_eq!(midnight(2024., 13., 1.), midnight(2025., 1., 1.));
    assert_eq!(midnight(2024., 2., 0.), midnight(2024., 1., 29.));
    assert_eq!(midnight(2024., -1., 31.), midnight(2023., 11., 31.));
    assert!(midnight(f64::NAN, 0., 1.).is_nan() && midnight(300_000., 0., 1.).is_nan());
}

fn written(tag: &str, options: &[(&str, &str)], time: f64) -> Result<String, String> {
    let options = options
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()));
    Writer::new(tag, &options.collect::<Vec<_>>())?.text(time)
}
#[test]
fn a_language_writes_its_own_order_names_and_marks() {
    let time = midnight(2026., 2., 9.) + 47_100_000.;
    let day = [
        ("timeZone", "UTC"),
        ("year", "numeric"),
        ("month", "short"),
        ("day", "numeric"),
    ];
    let clock = [
        ("timeZone", "UTC"),
        ("hour", "numeric"),
        ("minute", "2-digit"),
    ];
    for (tag, date, hours) in [
        ("en-US", "Mar 9, 2026", "1:05 PM"),
        ("en-GB", "9 Mar 2026", "13:05"),
        ("de-DE", "9. März 2026", "13:05"),
        ("ko-KR", "2026년 3월 9일", "오후 1:05"),
        ("fr-FR", "9 mars 2026", "13:05"),
        ("fr-CA", "9 mars 2026", "13 h 05"),
        ("ne-NP-u-ca-gregory-nu-deva", "२०२६ मार्च ९", "१३:०५"),
    ] {
        assert_eq!(written(tag, &day, time).as_deref(), Ok(date));
        assert_eq!(written(tag, &clock, time).as_deref(), Ok(hours));
    }
    assert_eq!(written("de-x-a7", &day, time), written("de", &day, time));
}
#[test]
fn a_zone_keeps_its_summer_time() {
    let hour = |zone, time| {
        let mut options = vec![("timeZone", zone), ("hourCycle", "h23")];
        let fields = ["year", "month", "day", "hour", "minute", "second"];
        options.extend(fields.map(|name| (name, "numeric")));
        written("en-US", &options, time)
    };
    let (winter, summer) = (midnight(2026., 0., 5.), midnight(2026., 6., 5.));
    let shown = |text: &str| Ok(text.to_owned());
    assert_eq!(
        hour("America/New_York", winter),
        shown("1/4/2026, 19:00:00")
    );
    assert_eq!(
        hour("America/New_York", summer),
        shown("7/4/2026, 20:00:00")
    );
    assert_eq!(hour("Asia/Seoul", summer), shown("7/5/2026, 09:00:00"));
    for (zone, time) in [
        ("Europe/Paris", 0.),
        ("Asia/Seoul", -1.),
        ("Asia/Seoul", 4.2e12),
    ] {
        assert!(hour(zone, time).is_err(), "{zone} at {time}");
    }
}
#[test]
fn what_is_not_recorded_is_an_error_that_names_it() {
    let utc = ("timeZone", "UTC");
    for (tag, options, wanted) in [
        ("ja-JP", vec![utc], "the language ja-JP is not recorded"),
        (
            "en-u-ca-buddhist",
            vec![utc],
            "en-u-ca-buddhist is not recorded",
        ),
        (
            "en",
            vec![utc, ("era", "long")],
            "the date option era is not recorded",
        ),
        (
            "en",
            vec![utc, ("day", "2-digit")],
            "[day:2-digit] of en is not recorded",
        ),
        ("en", vec![("day", "numeric")], "a date needs a time zone"),
    ] {
        let error = written(tag, &options, 0.).expect_err(wanted);
        assert!(error.contains(wanted), "{error}");
    }
    let error = written("en", &[utc], f64::NAN).expect_err("no date");
    assert_eq!(error, "RangeError: Invalid time value");
}
#[test]
fn two_dates_share_what_is_the_same_in_both() {
    let options = [
        ("timeZone", "UTC"),
        ("year", "numeric"),
        ("month", "short"),
        ("day", "numeric"),
    ];
    let options = options.map(|(name, value)| (name.to_string(), value.to_string()));
    let from = midnight(2025., 0., 10.);
    let range = |tag: &str, to: f64| {
        let parts = Writer::new(tag, &options)?.range(from, to)?;
        Ok::<_, String>(parts.into_iter().map(|(_, text)| text).collect::<String>())
    };
    let later = [
        midnight(2025., 0., 16.),
        midnight(2025., 1., 1.),
        midnight(2026., 1., 1.),
    ];
    // Recorded with Node 26.13.1.
    for (tag, texts) in RANGES {
        for (to, text) in later.into_iter().zip(texts) {
            assert_eq!(range(tag, to).as_deref(), Ok(text));
        }
    }
    assert_eq!(range("en-US", from + 1.).as_deref(), Ok("Jan 10, 2025"));
    let clock = [
        ("timeZone".to_owned(), "UTC".to_owned()),
        ("second".to_owned(), "2-digit".to_owned()),
    ];
    let error = Writer::new("en", &clock).and_then(|writer| writer.range(from, from));
    assert!(error.is_err());
}
const RANGES: [(&str, [&str; 3]); 3] = [
    (
        "en-US",
        [
            "Jan 10\u{2009}–\u{2009}16, 2025",
            "Jan 10\u{2009}–\u{2009}Feb 1, 2025",
            "Jan 10, 2025\u{2009}–\u{2009}Feb 1, 2026",
        ],
    ),
    (
        "de-DE",
        [
            "10.–16. Jan. 2025",
            "10. Jan.\u{2009}–\u{2009}1. Feb. 2025",
            "10. Jan. 2025\u{2009}–\u{2009}1. Feb. 2026",
        ],
    ),
    (
        "ko-KR",
        [
            "2025년 1월 10일~16일",
            "2025년 1월 10일~2월 1일",
            "2025년 1월 10일~2026년 2월 1일",
        ],
    ),
];

#[test]
fn a_counted_word_has_the_form_of_its_language() {
    // Recorded with Node 26.13.1.
    for (tag, forms) in [
        ("en", ["other", "one", "other", "other", "other", "other"]),
        ("fr-CA", ["one", "one", "other", "other", "other", "other"]),
        ("ar-EG", ["zero", "one", "two", "few", "many", "other"]),
        ("ru", ["many", "one", "few", "many", "many", "one"]),
        ("ja", ["other"; 6]),
        ("pt", ["one", "one", "other", "other", "other", "other"]),
        (
            "pt-PT",
            ["other", "one", "other", "other", "other", "other"],
        ),
    ] {
        let last = if tag == "ru" { 121. } else { 100. };
        for (number, form) in [0., 1., 2., 10., 11., last].into_iter().zip(forms) {
            assert_eq!(plural(tag, number), Ok(form), "{number} in {tag}");
        }
    }
    assert_eq!(plural("ru", 5021.), Ok("one"));
    for (tag, number) in [
        ("xx", 1.),
        ("pt-AO", 1.),
        ("en", 0.5),
        ("en", -1.),
        ("fr", 1e6),
    ] {
        assert!(plural(tag, number).is_err(), "{number} in {tag}");
    }
}
#[test]
fn a_week_begins_as_in_the_region() {
    for (tag, name, day) in [
        ("en", "US", 7.),
        ("en-GB", "GB", 1.),
        ("ar-u-ca-gregory-nu-arab", "EG", 6.),
        ("zh-Hant-TW", "TW", 7.),
        ("sr-Latn", "RS", 1.),
        ("es-419", "419", 1.),
        ("de-x-a7", "DE", 1.),
    ] {
        assert_eq!(region(tag).as_deref(), Ok(name), "{tag}");
        assert_eq!(first_day(tag), Ok(day), "{tag}");
    }
    for tag in ["xx", "en-Latn", "en-XX", "en-u-fw-mon", "xx-US"] {
        assert!(first_day(tag).is_err(), "{tag}");
    }
}
