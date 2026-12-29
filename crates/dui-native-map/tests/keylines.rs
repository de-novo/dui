use dui_native_map::content::widgets::keylines::{Form, Space};
use serde_json::Value;

fn space(room: f64, wish: f64, count: usize, current: usize) -> Space {
    Space {
        room,
        gap: 8.,
        wish,
        least: 40.,
        most: 56.,
        count,
        current,
        padding: [0., 0.],
    }
}

#[test]
fn centered_hero_has_a_small_neighbor_on_each_side_until_the_last_stop() {
    for (at, expected) in [
        (0, [264., 40., 40.]),
        (2, [40., 264., 40.]),
        (4, [40., 40., 264.]),
    ] {
        let row = space(360., 360., 5, at)
            .resting(Form::Centered)
            .expect("centered carousel");
        assert_eq!(row.first, at / 2);
        assert_eq!(row.lengths, expected)
    }
}

#[test]
fn empty_places_leave_the_large_items_at_their_fitted_width() {
    let row = space(412., 200., 2, 0)
        .resting(Form::Browsed)
        .expect("browsing two items");
    assert_eq!(row.first, 0);
    assert_eq!(row.lengths, [162.36, 162.36])
}

#[test]
fn centers_match_the_seven_measured_compose_rows() {
    let measurements: Value = serde_json::from_str(include_str!(
        "../../../rules/controls/measured/compose.v1.json"
    ))
    .expect("host measurements");
    let cases = measurements["cases"].as_object().expect("cases");
    let mut count = 0;
    for (name, item) in cases.iter().filter(|(_, v)| v["numbers"]["resting"] == 1) {
        count += 1;
        let mut keys = name.rsplit('-');
        let current = keys.next().expect("position").parse().expect("number");
        let (form, wish) = match keys.next().expect("form or width") {
            "uncontained" => (Form::Uncontained, 150.),
            width => (Form::Browsed, width.parse().expect("preferred width")),
        };
        let room = item["given"]["width"].as_f64().expect("width");
        let row = space(room, wish, 8, current)
            .resting(form)
            .expect("measured layout");
        let total = row.lengths.iter().fold(-8., |sum, w| sum + w + 8.);
        let mut x = if row.end { room - total } else { 0. };
        for (i, len) in row.lengths.iter().enumerate() {
            let key = format!("item{}", row.first + i);
            let frame = &item["parts"]["frames"][&key];
            let center =
                frame["x"].as_f64().expect("x") + frame["width"].as_f64().expect("item width") / 2.;
            // The pager rounds to whole pixels at each step.
            assert!(
                (center - (x + len / 2.)).abs() <= 0.5 * (i + 1) as f64,
                "{name} {key}"
            );
            x += len + 8.
        }
    }
    assert_eq!(count, 7)
}
