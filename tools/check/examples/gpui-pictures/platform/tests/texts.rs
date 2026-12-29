//! The words that a picture shows, against those of its host.
use super::{
    super::{
        native::Native,
        texts::{Place, text_places},
        values::Values,
        words::{Line, Way, compare_words, ways_to_write},
    },
    *,
};

fn place(text: &str, frame: Frame) -> Place {
    Place {
        text: text.into(),
        frame,
        is_said: true,
    }
}
/// A place of the usual size.
fn at(text: &str, x: i32, y: i32) -> Place {
    place(text, frame(x, y, 40, 20))
}
fn line_of(node: &str, text: &str, frame: Frame) -> Line {
    Line {
        node: node.into(),
        text: text.into(),
        frame,
    }
}
fn line(text: &str, x: i32, y: i32, width: i32) -> Line {
    line_of(&format!("{text} {x} {y}"), text, frame(x, y, width, 16))
}
/// The wrong texts, each with what dui paints there.
fn wrong(places: &[Place], painted: &[Line], written: &[Way]) -> Result<Vec<(String, String)>> {
    let places: Vec<&Place> = places.iter().collect();
    let found = compare_words(&places, painted, written)?;
    let wrong = found.wrong.into_iter();
    Ok(wrong
        .map(|one| (one.place.text.clone(), one.ours))
        .collect())
}
/// How many of one text in one line are wrong.
fn wrong_line(text: &str, painted: &str, written: &[Way]) -> Result<usize> {
    Ok(wrong(&[at(text, 0, 0)], &[line(painted, 0, 0, 20)], written)?.len())
}

#[test]
fn a_calendar_with_another_number_in_every_day_is_wrong_in_every_day() -> Result<()> {
    let days = (1..=31).map(|day| (day, (day - 1) % 7 * 44, (day - 1) / 7 * 48));
    let places: Vec<Place> = days
        .clone()
        .map(|(day, x, y)| at(&day.to_string(), x, y))
        .collect();
    let painted = |write: fn(i32) -> i32| -> Vec<Line> {
        let line = |(day, x, y)| line(&write(day).to_string(), x + 10, y + 2, 20);
        days.clone().map(line).collect()
    };
    assert!(wrong(&places, &painted(|day| day), &[])?.is_empty());
    assert_eq!(wrong(&places, &painted(|day| 99 - day), &[])?.len(), 31);
    Ok(())
}

#[test]
fn one_other_letter_is_another_text_and_a_cut_one_has_the_letters_of_the_hosts() -> Result<()> {
    let text = "The quick brown fox jumps over the lazy dog and runs away";
    let long = [place(text, frame(0, 0, 400, 20))];
    assert!(wrong(&long, &[line(text, 0, 2, 390)], &[])?.is_empty());
    let other = line(&text.replace("lazy", "lady"), 0, 2, 390);
    assert_eq!(wrong(&long, &[other], &[])?.len(), 1);
    let cut = [place("Documents and settings", frame(0, 0, 100, 20))];
    for (painted, count) in [
        ("Documents an…", 0),
        ("Docu…ings", 0),
        ("Downloads an…", 1),
        ("…", 1),
    ] {
        assert_eq!(
            wrong(&cut, &[line(painted, 0, 2, 90)], &[])?.len(),
            count,
            "{painted}"
        );
    }
    Ok(())
}

#[test]
fn a_text_in_several_lines_and_parts_is_one_text() -> Result<()> {
    let lines = |texts: [&str; 3]| -> Vec<Line> {
        let numbered = texts.into_iter().zip([0, 20, 40]);
        numbered.map(|(text, y)| line(text, 0, y, 20)).collect()
    };
    let whole = [place("One two three", frame(0, 0, 60, 60))];
    assert!(wrong(&whole, &lines(["One ", "two", "three"]), &[])?.is_empty());
    assert_eq!(
        wrong(&whole, &lines(["One ", "three", "two"]), &[])?.len(),
        1
    );
    // The rest of a text that goes on below its place counts, another text there does not.
    let short = [place("One two three", frame(0, 0, 60, 40))];
    for (node, count) in [("a", 0), ("b", 1)] {
        let part = |node: &str, text, y| line_of(node, text, frame(0, y, 20, 16));
        let lines = [
            part("a", "One ", 0),
            part("a", "two ", 20),
            part(node, "three", 60),
        ];
        assert_eq!(wrong(&short, &lines, &[])?.len(), count, "{node}");
    }
    Ok(())
}

#[test]
fn places_that_overlap_or_share_a_line_are_told_apart() -> Result<()> {
    let places = [at("14", 0, 0), at("2", 6, 4)];
    let two = line("2", 14, 6, 20);
    assert!(wrong(&places, &[line("14", 10, 2, 20), two.clone()], &[])?.is_empty());
    assert_eq!(
        wrong(&places, &[line("15", 10, 2, 20), two], &[])?,
        [("14".to_owned(), "15 2".to_owned())]
    );
    let wide = |text, x, width| place(text, frame(x, 0, width, 20));
    let range = [
        wide("Jan 10", 0, 40),
        wide(" – ", 40, 10),
        wide("Jan 16", 50, 40),
    ];
    assert!(wrong(&range, &[line("Jan 10 – Jan 16", 0, 2, 90)], &[])?.is_empty());
    assert_eq!(
        wrong(&range, &[line("Jan 10 – Jan 17", 0, 2, 90)], &[])?.len(),
        1
    );
    // A place where dui paints no line is not judged by its word.
    let one = at("One", 0, 0);
    let elsewhere = [line("One", 200, 0, 20)];
    let found = compare_words(&[&one], &elsewhere, &[])?;
    assert_eq!((found.wrong.len(), found.unread), (0, vec![&one]));
    Ok(())
}

#[test]
fn a_text_written_otherwise_is_the_hosts_only_where_the_model_writes_it_so() -> Result<()> {
    let list = "One\nTwo";
    let rows: [(&str, &str, &[Way], usize); 17] = [
        ("abc", "●●●", &[Way::Marks], 0),
        ("abc", "●●", &[Way::Marks], 1),
        ("abc", "abd", &[Way::Marks], 1),
        ("abc", "●●●", &[], 1),
        ("Button", "BUTTON", &[Way::Uppercase], 0),
        ("Button", "BUTTER", &[Way::Uppercase], 1),
        ("Button", "BUTTON", &[], 1),
        (list, "1.One2.Two", &[Way::Markers], 0),
        (list, "1.One2.Ten", &[Way::Markers], 1),
        (list, "1.One2.Two3.", &[Way::Markers], 1),
        (list, "1.One2.Two", &[], 1),
        ("one two", "one\u{2423}two", &[Way::Spaces], 0),
        ("one two", "one\u{2423}ten", &[Way::Spaces], 1),
        // A mark for the direction and one for a picture are no letters.
        ("\u{200e}C", "C", &[], 0),
        ("\u{fffc}", "⌘", &[], 0),
        ("C", "C", &[], 0),
        ("C", "D", &[], 1),
    ];
    for (text, painted, written, count) in rows {
        assert_eq!(
            wrong_line(text, painted, written)?,
            count,
            "{text} {painted}"
        );
    }
    let both = [at("\u{200e}C", 0, 0), at("\u{fffc}", 40, 0)];
    assert!(wrong(&both, &[line("C", 0, 0, 20), line("⌘", 50, 0, 20)], &[])?.is_empty());
    Ok(())
}

#[test]
fn a_model_says_how_it_writes_its_texts() {
    let rows: [(&str, &str, &[Way]); 6] = [
        ("textMask", "disc", &[Way::Marks]),
        ("textMask", "none", &[]),
        ("textTransform", "uppercase", &[Way::Uppercase]),
        ("textTransform", "none", &[]),
        ("contentRedaction", "privacy", &[Way::Marks]),
        ("listMarkerFormat", "{decimal}.", &[Way::Markers]),
    ];
    for (property, value, ways) in rows {
        let style = obj! {
            "property" => property, "value" => obj! { "kind" => "keyword", "value" => value },
        };
        let model = obj! { "children" => [obj! { "style" => [style] }] };
        assert_eq!(ways_to_write(&model), ways, "{property}");
    }
    assert!(ways_to_write(&obj! {}).is_empty());
}

fn measured(host: &str) -> Result<Json> {
    let file = format!("rules/controls/measured/{host}.v1.json");
    super::super::json::read(&repo().join(file))
}

#[test]
fn the_values_of_a_host_are_read_as_it_shows_them() -> Result<()> {
    let native = Native::new(repo());
    let cases = Values::new(&native, "uikit")?.cases(&measured("uikit-values")?)?;
    let bars = |count: usize| "\u{100bb7}".repeat(count);
    let (six, seven, ten, eleven) = (bars(6), bars(7), bars(10), bars(11));
    let decimal = "text-list-decimal";
    let rows: [(&str, &[&str], usize); 16] = [
        (
            decimal,
            &["1.\t", "Harbour", "2.\t", "Bridge", "3.\t", "Lantern"],
            0,
        ),
        (
            decimal,
            &["1.\t", "Harbour", "2.\t", "Bridge", "4.\t", "Lantern"],
            1,
        ),
        (
            decimal,
            &["1.\t", "Harbour", "2.\t", "Badge", "3.\t", "Lantern"],
            1,
        ),
        (decimal, &["Harbour", "Bridge", "Lantern"], 1),
        (
            "text-list-roman",
            &["I)\t", "Harbour", "II)\t", "Bridge", "III)\t", "Lantern"],
            0,
        ),
        // A redacted text shows a bar for each letter, and never its word.
        ("redacted-line", &[&seven], 0),
        ("redacted-line", &[&six], 1),
        ("redacted-line", &["Harbour"], 1),
        ("redacted-lines", &[&eleven, &eleven], 0),
        ("redacted-lines", &[&eleven, &ten], 1),
        ("redacted-private", &["Harbour"], 1),
        ("redacted-private", &[&seven], 0),
        (
            "text-marks-invisible",
            &["one\u{2423}two\t", "three", "four"],
            0,
        ),
        ("text-marks-invisible", &["one two\t", "three", "four"], 1),
        (
            "text-marks-invisible",
            &["one\u{2423}ten\t", "three", "four"],
            1,
        ),
        ("redacted-private", &[&six], 1),
    ];
    for (id, lines, count) in rows {
        let case = &cases["cases"][id];
        assert!(case.truthy(), "{id}");
        let places = text_places(case, 8.0, 1);
        let lines = lines.iter().zip(0..);
        let line = |(text, at): (&&str, i32)| {
            line_of(&at.to_string(), text, frame(20, 10 + 8 * at, 60, 6))
        };
        let painted: Vec<Line> = lines.map(line).collect();
        assert_eq!(
            wrong(&places, &painted, &[])?.len(),
            count,
            "{id} {painted:?}"
        );
    }
    Ok(())
}

#[test]
fn a_phone_keeps_the_default_text_size_of_its_runtime() -> Result<()> {
    let native = Native::new(repo());
    let source = measured("uikit-values")?;
    let title = |host: &'static str| -> Result<Json> {
        let values = Values::new(&native, host)?;
        let id = "text-style-title";
        let cases = values.cases(&source)?;
        let white = Json::from("#ffffff");
        let model = values.model(id, &cases["cases"][id], false, (176, 128), (8.0, &white))?;
        let root = &model["components"][0]["root"];
        let text = &root["children"][0]["children"][0]["children"][0];
        let mut found = obj! {};
        for one in text["style"].items() {
            found.set(one["property"].shown(), &one["value"]["value"]);
        }
        Ok(found)
    };
    let (runtime, phone) = (measured("iphone-values")?, measured("uikit-phone")?);
    for name in ["os", "catalyst"] {
        assert_eq!(phone["system"][name], runtime["system"][name]);
    }
    let (mac, phone) = (title("uikit")?, title("iphone")?);
    let rows = [
        (&mac, "fontSize", Json::from(28)),
        (&mac, "fontLeading", 1.0234.into()),
        (&mac, "fontAscentOverride", Json::Absent),
        (&mac, "fontDescentOverride", Json::Absent),
        (&phone, "fontSize", 28.into()),
        (&phone, "fontAscentOverride", (1950.0 / 2048.0).into()),
        (&phone, "fontDescentOverride", (494.0 / 2048.0).into()),
        (&phone, "fontLeading", 0.5859.into()),
    ];
    for (style, name, value) in rows {
        assert_eq!(style[name], value, "{name}");
    }
    Ok(())
}
