use super::{Action, F};

#[test]
fn android_values_keep_order_and_distinguish_no_write_from_unknown() {
    for (index, line) in include_str!("../../tests/android_values.jsonl")
        .lines()
        .enumerate()
    {
        let (name, input, expected): (String, F, F) =
            serde_json::from_str(line).expect("Android regression case");
        let action = if name == "gap" {
            Action::Gap
        } else {
            Action::Value(
                serde_json::from_value(name.clone().into()).expect("known Android reader"),
            )
        };
        let bytes = action.reply(&input).expect("serialized Android result");
        let actual: F = serde_json::from_slice(&bytes).expect("Android result");
        assert_eq!(
            serde_json::to_string(&actual).expect("actual value"),
            serde_json::to_string(&expected).expect("expected value"),
            "{name} case {}",
            index + 1
        );
    }
}
