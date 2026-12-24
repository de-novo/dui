//! Owns turning a written answer into the answer of a backend that has nothing to list.

use serde_json::{Value, json};

/// The outermost lists below `value` without their items. False when none of them had an item.
fn empty_lists(value: &mut Value) -> bool {
    match value {
        Value::Array(items) => {
            let had_items = !items.is_empty();
            items.clear();
            had_items
        }
        Value::Object(fields) => fields
            .values_mut()
            .fold(false, |found, field| empty_lists(field) | found),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}

/// `entry`, what answers one address, with empty lists. None when it lists nothing, or no success.
pub(crate) fn emptied(entry: &Value) -> Option<Value> {
    if let Some(choices) = entry.as_array() {
        let changed: Vec<_> = choices.iter().map(emptied).collect();
        changed.iter().any(Option::is_some).then(|| {
            let each = changed.into_iter().zip(choices);
            json!(
                each.map(|(changed, choice)| changed.unwrap_or_else(|| choice.clone()))
                    .collect::<Vec<_>>()
            )
        })
    } else {
        let success = entry
            .get("status")
            .and_then(Value::as_u64)
            .is_none_or(|status| (200..300).contains(&status));
        let mut answer = entry.clone();
        (success && empty_lists(answer.get_mut("body")?)).then_some(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::emptied;
    use serde_json::json;

    #[test]
    fn the_outermost_lists_of_a_success_lose_their_items() {
        for (entry, expected) in [
            (json!({"body":[1,2]}), Some(json!({"body":[]}))),
            (
                json!({"status":201,"body":{"data":{"items":[{"tags":[1]}],"name":"n"}}}),
                Some(json!({"status":201,"body":{"data":{"items":[],"name":"n"}}})),
            ),
            (
                json!([{"request":{"method":"GET"},"body":[1]},{"request":{"method":"PUT"},"body":1}]),
                Some(
                    json!([{"request":{"method":"GET"},"body":[]},{"request":{"method":"PUT"},"body":1}]),
                ),
            ),
            (json!({"body":{"name":"n"}}), None),
            (json!({"body":[]}), None),
            (json!({"status":422,"body":{"errors":[1]}}), None),
            (json!({"status":204}), None),
            (json!("failed"), None),
        ] {
            assert_eq!(emptied(&entry), expected, "{entry}");
        }
    }
}
