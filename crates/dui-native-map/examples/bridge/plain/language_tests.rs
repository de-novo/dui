use super::*;

#[test]
fn a_date_has_the_fields_of_the_calendar() {
    let of = |time: f64| {
        let at = fields(time).expect("a date");
        [at.year, at.month, at.day, at.hour, at.minute, at.second, at.weekday]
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
        assert_eq!(midnight(at.year as f64, at.month as f64, at.day as f64), time);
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
    let options = options.iter().map(|(name, value)| (name.to_string(), value.to_string()));
    Writer::new(tag, &options.collect::<Vec<_>>())?.text(time)
}
#[test]
fn a_language_writes_its_own_order_names_and_marks() {
    let time = midnight(2026., 2., 9.) + 47_100_000.;
    let day = [("timeZone", "UTC"), ("year", "numeric"), ("month", "short"), ("day", "numeric")];
    let clock = [("timeZone", "UTC"), ("hour", "numeric"), ("minute", "2-digit")];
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
    assert_eq!(hour("America/New_York", winter), shown("1/4/2026, 19:00:00"));
    assert_eq!(hour("America/New_York", summer), shown("7/4/2026, 20:00:00"));
    assert_eq!(hour("Asia/Seoul", summer), shown("7/5/2026, 09:00:00"));
    for (zone, time) in [("Europe/Paris", 0.), ("Asia/Seoul", -1.), ("Asia/Seoul", 4.2e12)] {
        assert!(hour(zone, time).is_err(), "{zone} at {time}");
    }
}
#[test]
fn what_is_not_recorded_is_an_error_that_names_it() {
    let utc = ("timeZone", "UTC");
    for (tag, options, wanted) in [
        ("ja-JP", vec![utc], "the language ja-JP is not recorded"),
        ("en-u-ca-buddhist", vec![utc], "en-u-ca-buddhist is not recorded"),
        ("en", vec![utc, ("era", "long")], "the date option era is not recorded"),
        ("en", vec![utc, ("day", "2-digit")], "[day:2-digit] of en is not recorded"),
        ("en", vec![("day", "numeric")], "a date needs a time zone"),
    ] {
        let error = written(tag, &options, 0.).expect_err(wanted);
        assert!(error.contains(wanted), "{error}");
    }
    let error = written("en", &[utc], f64::NAN).expect_err("no date");
    assert_eq!(error, "RangeError: Invalid time value");
}
/// Compare with every request that the suites made of the host. TEMPORARY-COMPARE
#[test]
fn compared_with_the_host() {
    let Ok(folder) = std::env::var("INTL_LOGS") else { return };
    let (mut same, mut wrong, mut missing) = (0, vec![], std::collections::BTreeSet::new());
    for file in ["intl.log", "intl-a.log"] {
        for line in std::fs::read_to_string(format!("{folder}/{file}")).expect("log").lines() {
            let row: serde_json::Value = serde_json::from_str(line).expect("row");
            let kind = row[0].as_str().expect("kind");
            if kind == "new" { continue }
            let options = row[2].as_object().expect("options").iter();
            let options: Vec<_> = options.map(|(k, v)| (k.clone(), v.as_str().unwrap_or("?").into())).collect();
            let writer = match Writer::new(row[1].as_str().unwrap_or("?"), &options) {
                Ok(writer) => writer,
                Err(error) => { missing.insert(error); continue }
            };
            let ok = match kind {
                "format" => writer.text(row[3].as_f64().expect("time")).ok().as_deref() == row[4].as_str(),
                "parts" => {
                    let want: Vec<_> = row[4].as_array().expect("parts").iter()
                        .map(|p| (p["type"].as_str().expect("type").to_owned(), p["value"].as_str().expect("value").to_owned())).collect();
                    let kinds = writer.kinds().eq(want.iter().map(|(kind, _)| kind.as_str()));
                    if writer.zone.is_none() { kinds } else {
                        let got = writer.parts(row[3].as_f64().expect("time")).unwrap_or_default();
                        kinds && got.into_iter().map(|(k, v)| (k.to_owned(), v)).eq(want)
                    }
                }
                _ => row[3]["hour12"].as_bool().unwrap_or(false) == writer.is_half_day(),
            };
            if ok { same += 1 } else { wrong.push(line.to_owned()) }
        }
    }
    println!("same {same} wrong {} missing {missing:?}", wrong.len());
    assert!(wrong.is_empty(), "{:?}", &wrong[..wrong.len().min(3)]);
}
