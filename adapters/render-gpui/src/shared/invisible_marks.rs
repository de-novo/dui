//! Visible marks for characters that draw nothing (`invisibleCharacterMarks`), as a native
//! text view shows spaces, tabs, line breaks and control characters. The layout writes a
//! space as `␣`, as TextKit does, and the painter draws it like any other glyph. TextKit
//! shows nothing for the others, and no platform documents marks for them, so a value with
//! one of them is reported by name.

use super::style_values::{Values, keyword};

const PROPERTY: &str = "invisibleCharacterMarks";

/// Whether the painter draws `property` with its value, and why not.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    (property == PROPERTY).then(|| match keyword(values, property) {
        Some(value) if !matches!(value, "none" | "spaces") => {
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
        let mut set = |marks: &str| {
            values.insert(PROPERTY.to_owned(), RValue::Keyword(marks.to_owned()));
            support(&values, PROPERTY)
        };
        assert_eq!(set("spaces"), Some(Ok(())));
        assert!(matches!(set("spaces tabs"), Some(Err(_))));
        assert_eq!(support(&values, "tabStops"), None);
    }
}
