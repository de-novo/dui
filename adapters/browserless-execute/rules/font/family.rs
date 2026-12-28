/// CSS Fonts 4 §5.1 uses the Unicode default fold without normalization.
// Uppercasing a lowercase scalar expands ligatures and sharp S. Dotless i
// stays distinct, and Cherokee folds to uppercase for Unicode stability.
pub fn family_key(name: &str) -> String {
    if name.is_ascii() {
        return name.to_ascii_lowercase();
    }
    let mut key = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '\u{131}' => key.push(ch),
            '\u{13a0}'..='\u{13fd}' | '\u{ab70}'..='\u{abbf}' => key.extend(ch.to_uppercase()),
            _ => key.extend(
                ch.to_lowercase()
                    .flat_map(char::to_uppercase)
                    .flat_map(char::to_lowercase),
            ),
        }
    }
    key
}

#[cfg(test)]
mod tests {
    use super::family_key;

    #[test]
    fn default_fold_handles_expansions_without_locale_or_normalization() {
        for (a, b) in [
            ("Straße", "STRASSE"),
            ("STRAẞE", "strasse"),
            ("ΟΣ", "ος"),
            ("ﬃ", "ffi"),
            ("İ", "i\u{307}"),
            ("Ꭰ", "ꭰ"),
        ] {
            assert_eq!(family_key(a), family_key(b));
        }
        for (a, b) in [("I", "ı"), ("É", "E\u{301}"), ("Ａ", "A")] {
            assert_ne!(family_key(a), family_key(b));
        }
    }
}
