//! A length of the model as JSON that may add several units: `{"sum": [length, …]}`.

use serde_json::Value;

/// The lengths that add up to `length`: its terms, or itself.
pub(crate) fn terms(length: &Value) -> &[Value] {
    length
        .get("sum")
        .and_then(Value::as_array)
        .map_or(std::slice::from_ref(length), Vec::as_slice)
}

/// The sum of what `measure` finds for each term; `None` when one of them is unknown.
pub(crate) fn measured(length: &Value, measure: impl FnMut(&Value) -> Option<f32>) -> Option<f32> {
    terms(length).iter().map(measure).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_terms_of_a_sum_add_up_and_one_unknown_term_hides_it() {
        let number = |term: &Value| term["value"].as_f64().map(|value| value as f32);
        assert_eq!(
            measured(&json!({"value": 3, "unit": "px"}), number),
            Some(3.0)
        );
        let sum = json!({"sum": [{"value": 3, "unit": "px"}, {"value": -1, "unit": "percent"}]});
        assert_eq!(measured(&sum, number), Some(2.0));
        assert_eq!(measured(&json!({"sum": [{"value": 3}, {}]}), number), None);
    }
}
