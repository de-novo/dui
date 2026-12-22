//! The value bar of `<progress>` and `<meter>` (HTML §4.10.13, §4.10.14).
//!
//! Attribute values are parsed with the HTML rules for floating-point numbers: a number
//! literal or a string holding one, after leading and trailing ASCII whitespace. Anything
//! else is absent and the element's default applies.

use serde_json::Value;

/// A floating-point attribute value.
pub(super) fn number(value: Option<&Value>) -> Option<f64> {
    let parsed = match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text
            .trim_matches(|c: char| c.is_ascii_whitespace())
            .parse::<f64>()
            .ok(),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    };
    parsed.filter(|number| number.is_finite())
}

/// The filled fraction of a progress bar: `value / max`, with `max` 1 unless it is above
/// zero and `value` clamped to `0..=max`. `None` for an indeterminate bar (no value).
pub(super) fn progress(value: Option<f64>, max: Option<f64>) -> Option<f32> {
    let max = max.filter(|max| *max > 0.0).unwrap_or(1.0);
    value.map(|value| (value.clamp(0.0, max) / max) as f32)
}

/// The filled fraction of a meter: `min` 0, `max` 1 but never below `min`, `value` 0 and
/// clamped to `min..=max`.
pub(super) fn meter(value: Option<f64>, min: Option<f64>, max: Option<f64>) -> f32 {
    let min = min.unwrap_or(0.0);
    let max = max.unwrap_or(1.0).max(min);
    if max <= min {
        return 0.0;
    }
    let value = value.unwrap_or(0.0).clamp(min, max);
    ((value - min) / (max - min)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_string_value_is_a_number() {
        // Regression: `value="0.6"` reached the painter as a string and drew no bar.
        assert_eq!(number(Some(&json!("0.6"))), Some(0.6));
        assert_eq!(number(Some(&json!(" 7 "))), Some(7.0));
        assert_eq!(number(Some(&json!(3))), Some(3.0));
        assert_eq!(number(Some(&json!("abc"))), None);
        assert_eq!(number(Some(&json!(true))), None);
    }

    #[test]
    fn progress_clamps_its_value_and_defaults_its_max() {
        assert_eq!(progress(Some(0.6), None), Some(0.6));
        assert_eq!(progress(Some(30.0), Some(60.0)), Some(0.5));
        assert_eq!(progress(Some(2.0), Some(-1.0)), Some(1.0));
        assert_eq!(progress(Some(-3.0), None), Some(0.0));
        assert_eq!(progress(None, Some(5.0)), None);
    }

    #[test]
    fn meter_measures_from_its_minimum() {
        assert_eq!(meter(Some(15.0), Some(10.0), Some(20.0)), 0.5);
        assert_eq!(meter(Some(5.0), Some(10.0), Some(20.0)), 0.0);
        assert_eq!(meter(None, None, None), 0.0);
        assert_eq!(meter(Some(1.0), Some(2.0), Some(1.0)), 0.0);
    }
}
