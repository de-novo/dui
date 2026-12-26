use dui_native_map::{
    FactValue as F,
    content::{bindings, masks},
};
use serde_json::{Value as V, json};

fn read(value: V) -> F {
    serde_json::from_value(value).expect("control fixture")
}

#[test]
fn masks_accept_named_bits_and_whole_numbers() {
    assert_eq!(
        masks::bits(&read(json!([
            "pushInCellMask",
            "NSCell.StyleMask.changeGrayCellMask"
        ]))),
        Some(6)
    );
    assert_eq!(masks::bits(&read(json!([]))), Some(0));
    assert_eq!(masks::bits(&F::numeric(14.)), Some(14));
    assert_eq!(masks::bits(&read(json!(["other"]))), None);
    assert_eq!(masks::bits(&F::numeric(16.)), None);
}

#[test]
fn content_accumulates_states_in_model_order_and_preserves_first_variant() {
    let control = read(json!({"kind":"button","state":["pressed"],"numbers":{"width":1}}));
    let facts = read(json!([
        {"states":["selected","pressed"],"numbers":{"width":4},"variant":"a"},
        {"states":["disabled"],"variant":"b"}
    ]));
    let merged = bindings::with_facts(&control, facts.items());
    assert_eq!(
        merged.to_json(),
        json!({"kind":"button","variant":"a","state":["disabled","selected","pressed"],"numbers":{"width":4}})
    )
}
