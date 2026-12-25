//! A compact sample of the recorded calls, one success and one rejection
//! per kind wherever observed. The platform fixtures cover the complete styles.
use dui_native_map::{
    FactUnit, FactValue,
    foundation::{
        color::color,
        fact::present,
        register::{Converted, KindContext},
        rules::Rule,
    },
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Call {
    #[serde(default, deserialize_with = "present")]
    value: Option<FactValue>,
    #[serde(default)]
    unit: FactUnit,
    #[serde(flatten)]
    rule: Rule,
}

#[test]
fn recorded_values() {
    let register = dui_native_map::converter().expect("registered").register;
    for line in include_str!("values.jsonl").lines() {
        let (input, expected): (Call, Value) = serde_json::from_str(line).expect("recorded case");
        let c = KindContext {
            unit: &input.unit,
            rule: &input.rule,
            platform: "",
        };
        let value = input.value.as_ref();
        let kind = input.rule.kind.as_deref().expect("kind");
        let actual = if kind == "color" {
            serde_json::to_value(value.and_then(color)).expect("color")
        } else {
            match register
                .convert_value(kind, value, &c)
                .expect("ported value")
            {
                Converted::Value(value) => serde_json::to_value(value).expect("style"),
                Converted::Unconverted(_) => Value::Null,
                Converted::Nothing | Converted::Writes(_) => panic!("not a single value: {line}"),
            }
        };
        assert_eq!(actual, expected, "{line}");
    }
}
