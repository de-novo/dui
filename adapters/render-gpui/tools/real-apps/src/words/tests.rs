use super::*;

/// A white picture of 20 by 12 with black strokes: the pixels are given by column and row.
fn strokes(places: &[(usize, usize)]) -> Picture {
    let mut pixels = vec![[255; 3]; 240];
    for (x, y) in places {
        pixels[y * 20 + x] = [0; 3];
    }
    Picture {
        width: 20,
        height: 12,
        pixels,
    }
}

/// An upright stroke of 5 pixels at a column and a row, with a foot to the right.
fn letter(x: usize, y: usize) -> Vec<(usize, usize)> {
    let mut places: Vec<_> = (0..5).map(|down| (x, y + down)).collect();
    places.extend([(x + 1, y + 4), (x + 2, y + 4)]);
    places
}

fn text(rect: [f64; 4], xpath: &str) -> Text {
    let text = json!({"xpath": xpath, "text": "L", "rect": rect, "lines": 1, "seen": true, "font": "10px A"});
    serde_json::from_value(text).expect("text")
}

fn found(dui: &Picture, place: [f64; 4], xpath: &str) -> Value {
    found_as(dui, place, xpath, "L")
}

fn found_as(dui: &Picture, place: [f64; 4], xpath: &str, words: &str) -> Value {
    let chrome = strokes(&letter(6, 4));
    let mut paths = Paths::default();
    paths.of.insert("t".to_owned(), xpath.to_owned());
    let [x, y, width, height] = place;
    let report = json!({"texts": [{"node": "t", "text": words, "x": x, "y": y, "width": width, "height": height}]});
    let texts = [text([5.0, 3.0, 6.0, 7.0], xpath)];
    compare(&texts, &report, &paths, (dui, &chrome))
}

#[test]
fn a_text_with_the_same_box_and_letters_is_equal() {
    let same = strokes(&letter(6, 4));
    let found = found(&same, [5.4, 2.6, 6.2, 8.0], "/p[1]");
    assert_eq!(found["equal"], true, "{found}");
    assert_eq!((&found["texts"], &found["drawn"]), (&json!(1), &json!(1)));
}

#[test]
fn letters_one_pixel_lower_are_moved() {
    let lower = strokes(&letter(6, 5));
    let found = found(&lower, [5.0, 3.0, 6.0, 7.0], "/p[1]");
    assert_eq!(found["wrong"][0]["moved"], json!([0, 1]));
    assert_eq!((&found["moved"], &found["other"]), (&json!(1), &json!(0)));
}

#[test]
fn other_letters_are_no_match_wherever_they_stand() {
    let slash: Vec<_> = (0..5).map(|at| (10 - at, 4 + at)).collect();
    let found = found(&strokes(&slash), [5.0, 3.0, 6.0, 7.0], "/p[1]");
    assert_eq!((&found["moved"], &found["other"]), (&json!(0), &json!(1)));
    assert_eq!(found["equal"], false);
}

#[test]
fn a_box_that_is_more_than_a_pixel_off_is_named() {
    let same = strokes(&letter(6, 4));
    let verdict = |place| found(&same, place, "/p[1]")["wrong"][0]["box"].clone();
    assert_eq!(verdict([5.0, 3.0, 7.5, 7.0]), "width");
    assert_eq!(verdict([5.0, 4.5, 6.0, 7.0]), "place");
    assert_eq!(verdict([3.5, 3.0, 6.0, 7.0]), "place");
    // The box of a line may be higher or lower than that of the font.
    assert_eq!(verdict([5.0, 1.0, 6.0, 10.0]), Value::Null);
    assert_eq!(verdict([5.0, 5.0, 6.0, 3.0]), Value::Null);
}

#[test]
fn a_line_that_is_cut_off_may_be_narrower_than_its_whole_text() {
    let same = strokes(&letter(6, 4));
    let cut = found_as(&same, [5.0, 3.0, 4.0, 7.0], "/p[1]", "L…");
    assert_eq!(cut["equal"], true, "{cut}");
}

#[test]
fn the_text_of_a_drawing_is_judged_by_its_letters() {
    let same = strokes(&letter(6, 4));
    let found = found(&same, [0.0, 0.0, 1.0, 1.0], "/svg[1]/g[1]/text[1]");
    assert_eq!(
        (&found["texts"], &found["equal"]),
        (&json!(0), &json!(true))
    );
}
