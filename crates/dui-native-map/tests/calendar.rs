use dui_native_map::{
    FactValue as F,
    content::widgets::calendar::{
        Found, Locale,
        date::{DAY, Date},
        weeks, wheels,
    },
};
use serde_json::{Value, json};

fn fact(v: Value) -> F {
    serde_json::from_value(v).expect("calendar facts")
}

fn region(tag: &str, region: &str, first: u8) -> F {
    let key = serde_json::to_string(&("locale", tag, (), ())).expect("locale query");
    fact(json!({key:{"region":region,"language":tag.split('-').next(),"firstDay":first}}))
}

#[test]
fn cldr_week_boundaries() {
    for (tag, country, first, minimum) in [
        ("en-US", "US", 7, 1),
        ("de", "DE", 1, 4),
        ("ko", "KR", 7, 1),
        ("en-GB", "GB", 1, 4),
    ] {
        let input = region(tag, country, first);
        let locale = Locale::new(tag, &input);
        assert_eq!(locale.minimum(tag), minimum);
        assert_eq!(locale.first(tag), Some(i64::from(first % 7)));
    }
    for (tag, country, first, year, start, end) in [
        ("en-US", "US", 7, 2026, "2025-12-28", "2026-01-03"),
        ("de-DE", "DE", 1, 2026, "2025-12-29", "2026-01-04"),
        ("de-DE", "DE", 1, 2027, "2027-01-04", "2027-01-10"),
    ] {
        let input = region(tag, country, first);
        let info = Locale::new(tag, &input);
        let week = fact(json!({"weekOfYear":1,"yearForWeekOfYear":year}));
        let (a, b) = weeks::week(&week, tag, None, &info).expect("week");
        assert_eq!((a.iso().as_str(), b.iso().as_str()), (start, end))
    }
}

#[test]
fn period_spacing_depends_on_language_and_order() {
    for (tag, first, space) in [
        ("en-US", false, "\u{202f}"),
        ("tr", true, "\u{202f}"),
        ("hi", false, " "),
    ] {
        let input = region(tag, "", 1);
        let info = Locale::new(tag, &input);
        let mut parts = vec![
            fact(json!({"type":"hour","value":"12"})),
            fact(json!({"type":"literal","value":" "})),
            fact(json!({"type":"dayPeriod","value":"AM"})),
        ];
        if first {
            parts.reverse()
        }
        assert_eq!(info.period(&parts)[1].string("value"), Some(space))
    }
}

#[test]
fn weekday_names_can_shorten_a_locale_specific_form() {
    for (tag, start, letters, words, expected) in [
        (
            "en-US",
            0,
            "short",
            ["Sun", "Mon", "Tue"],
            ["Su", "Mo", "Tu"],
        ),
        ("de-DE", 1, "narrow", ["M", "D", "M"], ["M", "D", "M"]),
    ] {
        let mut input = region(tag, "", 1);
        for (i, word) in words.into_iter().enumerate() {
            let key = serde_json::to_string(&(
                "date",
                tag,
                Date((3 + start + i as i64) * DAY).value(),
                F::object([
                    ("weekday", F::Text(letters.into())),
                    ("timeZone", F::Text("UTC".into())),
                ]),
            ))
            .expect("day query");
            input.put(&key, fact(json!({"text":word})))
        }
        let info = Locale::new(tag, &input);
        let names = weeks::weekdays(start, &fact(json!({"letters":{"en":2}})), &info);
        assert_eq!(
            &names.to_json().as_array().expect("weekday names")[..3],
            expected
        )
    }
}

#[test]
fn across_month_boundaries() {
    let month = Date::utc(2026, 1, 2);
    let days = weeks::days(&F::Null, month, false, false);
    assert_eq!(
        weeks::around(month, &days, 6, false).to_json(),
        json!({"before":["28","29","30","31"],"after":["1","2","3","4","5","6","7"]})
    );
    let feb = month.next();
    let days = weeks::days(&F::Null, feb, false, false);
    assert!(!weeks::around(feb, &days, 6, false).has("before"));
    let led = weeks::around(feb, &days, 6, true);
    assert_eq!(led.at("before").items().len(), 7);
    assert_eq!(led.at("before").items()[0].text(), Some("25"));
    assert_eq!(led.at("after").items().len(), 7);
    let values = fact(json!({"selected":Date::utc(2024,12,30).0,"end":Date::utc(2025,1,2).0}));
    let jan = Date::utc(2024, 12, 1).next();
    assert_eq!(jan.iso(), "2025-01-01");
    assert_eq!(
        weeks::days(&values, jan, false, false).to_json(),
        json!({"days":31,"firstWeekday":3,"index":-1,"range-end":1})
    );
    assert!(!weeks::days(&values, jan.next(), false, false).has("index"));
    let marks = fact(
        json!([{"date":Date::utc(2026,1,9).0,"decoration":"a"},{"date":Date::utc(2026,2,9).0,"decoration":"b"}]),
    );
    assert_eq!(
        weeks::decorations(month, &marks).to_json(),
        json!({"decoration-9":["a"]})
    );
}

#[test]
fn numeric_wheels_wrap_and_reject_invalid_selections() {
    let wheel = |reach, values| {
        let mut out = Found::new();
        wheels::numbers(
            &mut out,
            &fact(json!({"side":reach,"digits":2})),
            &fact(values),
        );
        out.finish().to_json()
    };
    assert_eq!(
        wheel(3, json!({"count":24,"chosen":23})),
        json!({"slots":{"content":["20","21","22","23","00","01","02"]},"numbers":{"index":3}})
    );
    assert_eq!(
        wheel(1, json!({"count":2}))["slots"]["content"],
        json!(["01", "00", "01"])
    );
    for v in [json!({}), json!({"count":0}), json!({"count":5,"chosen":5})] {
        assert_eq!(wheel(3, v), json!({"slots":{},"numbers":{}}))
    }
}
