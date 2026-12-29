//! Check recorded surrounding facts with the installed converter.
use super::compose::{dp, reason, style};
use super::*;
mod buttons;
mod defaults;
fn request(facts: V, around: V) -> V {
    json!(["convertCase",[{"platform":"Flutter","facts":facts,"around":around}]])
}
fn values(row: &V, on: &str, fields: &[&str]) -> V {
    V::Array(
        fields
            .iter()
            .map(|key| style(row, on, key).map_or(V::Null, |v| v["value"].clone()))
            .collect(),
    )
}
mod notches;
mod pictures;
mod scroll;

#[test]
fn malformed_draw_calls_are_open_and_conversion_recovers() {
    let draw = |facts: V| json!(["convertCase",[{"platform":"Flutter","facts":facts,"size":{"width":10,"height":10}}]]);
    let rows = run(vec![
        draw(json!([null])),
        draw(json!(false)),
        draw(json!([123])),
        draw(json!([])),
        request(json!([["widgets.Opacity.opacity", 0.6]]), json!([])),
    ]);
    for (row, message) in rows.iter().zip([
        "object null is not iterable (cannot read property Symbol(Symbol.iterator))",
        "facts.map is not a function",
        "number 123 is not iterable (cannot read property Symbol(Symbol.iterator))",
    ]) {
        assert_eq!(row, &json!([{"commands":[],"open":[message]}]))
    }
    assert_eq!(rows[3], json!([]));
    assert_eq!(values(&rows[4], "", &["opacity"])[0], 0.6);
}

mod records;
mod screen;
