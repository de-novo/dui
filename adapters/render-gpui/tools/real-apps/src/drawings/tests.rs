use super::*;

/// A white picture of 20 by 12 with a ring of 6 by 6 at a column and a row.
fn ring((left, top): (usize, usize), ink: u8) -> Picture {
    let mut pixels = vec![[255; 3]; 240];
    for (x, y) in (0..6).flat_map(|y| (0..6).map(move |x| (x, y))) {
        if x == 0 || y == 0 || x == 5 || y == 5 {
            pixels[(top + y) * 20 + left + x] = [ink; 3];
        }
    }
    Picture {
        width: 20,
        height: 12,
        pixels,
    }
}

fn element(tag: &str, xpath: &str, seen: bool) -> Element {
    let one = json!({"xpath": xpath, "tag": tag, "class": "icon", "rect": [5.0, 2.0, 8.0, 8.0], "seen": seen, "css": {}});
    serde_json::from_value(one).expect("element")
}

fn found(dui: &Picture, element: Element) -> Value {
    compare(&[element], (dui, &ring((6, 3), 0)))
}

#[test]
fn an_icon_at_the_same_pixels_is_equal() {
    let found = found(&ring((6, 3), 10), element("svg", "/svg[1]", true));
    assert_eq!(
        (&found["drawn"], &found["equal"]),
        (&json!(1), &json!(true))
    );
}

#[test]
fn an_icon_one_pixel_to_the_right_is_moved() {
    let found = found(&ring((7, 3), 0), element("img", "/img[1]", true));
    assert_eq!(found["wrong"][0]["moved"], json!([1, 0]));
    assert_eq!((&found["moved"], &found["other"]), (&json!(1), &json!(0)));
}

#[test]
fn an_icon_with_much_less_ink_is_another() {
    let found = found(&ring((6, 3), 90), element("svg", "/svg[1]", true));
    assert_eq!((&found["moved"], &found["other"]), (&json!(0), &json!(1)));
}

#[test]
fn only_whole_drawings_that_are_seen_count() {
    let away = ring((12, 5), 0);
    for one in [
        element("svg", "/svg[1]", false),
        element("svg", "/svg[1]/svg[1]", true),
        element("path", "/svg[1]/path[1]", true),
        element("div", "/div[1]", true),
    ] {
        assert_eq!(found(&away, one)["drawn"], json!(0));
    }
}
