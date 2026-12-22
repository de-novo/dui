//! Visible marks for characters that draw nothing (`invisibleCharacterMarks`), as a native
//! text view shows spaces, tabs, line breaks and control characters. The platforms do not
//! document the substitute glyphs or their advances, so a value other than `none` is
//! reported by name instead of being drawn with marks of the painter's own choosing.

use super::style_values::{Values, keyword};

const PROPERTY: &str = "invisibleCharacterMarks";

/// Whether the painter draws `property` with its value, and why not.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    (property == PROPERTY).then(|| match keyword(values, property) {
        Some(value) if value != "none" => {
            Err("the marks a text view draws for invisible characters are not documented")
        }
        Some(_) | None => Ok(()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;

    #[test]
    fn marks_are_reported() {
        let mut values = Values::new();
        assert_eq!(support(&values, PROPERTY), Some(Ok(())));
        values.insert(
            PROPERTY.to_owned(),
            RValue::Keyword("spaces tabs".to_owned()),
        );
        assert!(matches!(support(&values, PROPERTY), Some(Err(_))));
        assert_eq!(support(&values, "tabStops"), None);
    }
}
