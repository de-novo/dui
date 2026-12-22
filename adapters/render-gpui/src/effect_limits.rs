//! Why the painter cannot show some drawn platform effects yet: a popover's arrow, the bend
//! of a wheel picker, an enlarging lens and replicated copies. Each is reported by name when
//! it is not at its initial value, so a card never shows a guessed effect.

pub fn reason(property: &str) -> Option<&'static str> {
    Some(match property {
        "popoverArrowEdge" => {
            "the platform draws the popover arrow, and its shape is not published as a formula"
        }
        "wheelCurvature" => "the rows of a wheel picker are not projected onto a wheel yet",
        "lensMagnification" => "the enlarged view under a lens is not drawn yet",
        "repeatedCopies" => {
            "the step that moves and recolors each copy is not in the model, so the copies are \
             not drawn"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_platform_effects_name_their_cause() {
        assert!(reason("repeatedCopies").is_some_and(|text| text.contains("copy")));
        assert!(reason("wheelCurvature").is_some_and(|text| text.contains("wheel")));
        assert_eq!(reason("opacity"), None);
    }
}
