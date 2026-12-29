//! How a tile of a CATiledLayer comes in, against what tile-fade.swift recorded.
use super::*;

fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn rows() -> &'static V {
    &read("fixtures/native-motion/tile-fade.json")["rows"]
}
/// The straight line through points: where it starts, and how long it takes for 1.
fn line_of(points: &V) -> (f64, f64) {
    let points: Vec<_> = list(points)
        .iter()
        .map(|point| (num(&point[0]), num(&point[1])))
        .collect();
    let count = points.len() as f64;
    let x = points.iter().map(|(u, _)| u).sum::<f64>() / count;
    let y = points.iter().map(|(_, v)| v).sum::<f64>() / count;
    let slope = points.iter().map(|(u, v)| (u - x) * (v - y)).sum::<f64>()
        / points.iter().map(|(u, _)| (u - x).powi(2)).sum::<f64>();
    (x - y / slope, 1. / slope)
}
#[test]
fn a_tile_fades_in_evenly_for_as_long_as_the_model_says() {
    for row5 in list(rows()) {
        let made6 = convert_motion(
            json!([{"from": from(), "platform": "iOS", "motion": "widget", "type": "CATiledLayer.fadeDuration", "arguments": (if truthy(&row5["fadeDuration"]) { json!({"fadeDuration": row5["fadeDuration"]}) } else { json!({}) })}]),
            json!({"target": "card"}),
        );
        let made7 = made6["animations"].clone();
        same!(made7[0]["trigger"], {"kind": "presence", "phase": "enter"});
        same!(made7[0]["tracks"], [{"property": "opacity", "keyframes": [{"offset": 0, "value": {"kind": "number", "value": 0}}, {"offset": 1}]}]);
        let (start, length) = line_of(&keep(&row5["at"], |row8| {
            num(&row8[1]) > 0. && num(&row8[1]) < 1.
        }));
        assert!(
            ((length * 1000.) - num(&made7[0]["timing"]["durationMs"])).abs() < 5.,
            "{}: {} s",
            say(&row5["name"]),
            length
        );
        for row10 in list(&slice(&row5["at"], 1, None)) {
            let expected = 1.0_f64.min((num(&row10[0]) - start) / length);
            assert!(
                (num(&row10[1]) - expected).abs() < 0.05,
                "{} at {}: {}, not {expected}",
                say(&row5["name"]),
                say(&row10[0]),
                say(&row10[1])
            );
        }
    }
}
