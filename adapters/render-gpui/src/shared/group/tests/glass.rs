//! Glass against windows of macOS 26.5 (`fixtures/native-glass/colors.json`).

use super::{area, at, draw_on};
use serde_json::{Value, json};

const HOST: &str = include_str!("../../../../../../fixtures/native-glass/colors.json");

/// Glass 320 by 176 over the line between black and white: the blur, the bend of the edge and
/// the wide blur of what is around the glass.
#[test]
fn glass_over_a_line_looks_as_in_a_window_of_macos() {
    let host: Value = serde_json::from_str(HOST).expect("fixture");
    let color = |value: &str| json!({"backgroundColor":{"kind":"color","value":value}});
    let word = |value: &str| json!({"kind":"keyword","value":value});
    let mut wrong = Vec::new();
    for case in host["splits"].as_array().expect("splits") {
        let split = case["split"].as_f64().expect("a number");
        let scheme = if case["dark"] == true {
            "dark"
        } else {
            "light"
        };
        let glass = json!({"surfaceMaterial": word("glass"), "colorScheme": word(scheme),
            "borderRadius":{"kind":"length","value":12,"unit":"px"}});
        let specs = [
            ("g", None, [0.0, 0.0, 560.0, 416.0, 0.0], color("#000000")),
            (
                "w",
                Some("g"),
                [split, 0.0, 560.0 - split, 416.0, 0.0],
                color("#ffffff"),
            ),
            ("m", Some("g"), [120.0, 120.0, 320.0, 176.0, 0.0], glass),
        ];
        let out = draw_on(&specs, area(560.0, 416.0), 2.0, Some(0xffffffff));
        for (index, shown) in case["shown"].as_array().expect("levels").iter().enumerate() {
            let column = index as i32 * 16;
            let got = (at(&out, column, 416)[0] * 255.0).round();
            let wanted = shown.as_f64().expect("a level") as f32;
            // The pixels on the edge and on the line itself change by many levels in a point.
            let steep = matches!(index, 15 | 55) || (f64::from(column) / 2.0 - split).abs() < 17.0;
            let by = if steep { 14.0 } else { 4.0 };
            if (got - wanted).abs() > by {
                wrong.push(format!("{scheme} {split} {column}: {got}, not {wanted}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
