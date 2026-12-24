//! Why the painter cannot show some platform effects: each is reported by name when it is not
//! at its initial value, so a card never shows a guessed effect.

pub fn reason(property: &str) -> Option<&'static str> {
    match property {
        // https://developer.apple.com/documentation/swiftui/view/backgroundextensioneffect()
        "backgroundExtension" => Some(
            "SwiftUI `backgroundExtensionEffect` documents mirrored copies under a blur, but no \
             blur radius and no extent of the copies",
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_undocumented_effect_names_its_cause() {
        assert!(reason("backgroundExtension").is_some_and(|text| text.contains("blur")));
        assert_eq!(reason("opacity"), None);
    }
}
