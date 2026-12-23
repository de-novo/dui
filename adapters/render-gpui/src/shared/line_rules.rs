//! Line rules from drafts that Chrome does not implement: hanging punctuation (CSS Text 4
//! `hanging-punctuation`), snapping lines to a grid (CSS Line Grid 1 `line-snap`) and
//! avoiding breaks inside a box (CSS Text 4 `wrap-inside`). The shared layout places and
//! breaks lines as Chrome does, so a value other than the initial one is reported by name
//! instead of being drawn as if it applied.

use super::style_values::{Values, keyword};

/// Whether the painter draws `property` with its value, and why not.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    let (initial, reason) = match property {
        "hangingPunctuation" => ("none", "punctuation does not hang, as in Chrome"),
        "lineGridSnap" => ("none", "lines do not snap to a line grid, as in Chrome"),
        "avoidLineBreakInside" => ("auto", "line breaks inside are not avoided, as in Chrome"),
        _ => return None,
    };
    Some(match keyword(values, property) {
        Some(value) if value != initial => Err(reason),
        Some(_) | None => Ok(()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;

    #[test]
    fn a_value_other_than_the_initial_one_is_reported() {
        let mut values = Values::new();
        values.insert(
            "hangingPunctuation".to_owned(),
            RValue::Keyword("first last".to_owned()),
        );
        values.insert(
            "lineGridSnap".to_owned(),
            RValue::Keyword("none".to_owned()),
        );
        assert!(matches!(
            support(&values, "hangingPunctuation"),
            Some(Err(_))
        ));
        assert_eq!(support(&values, "lineGridSnap"), Some(Ok(())));
        assert_eq!(support(&values, "avoidLineBreakInside"), Some(Ok(())));
        assert_eq!(support(&values, "writingMode"), None);
    }
}
