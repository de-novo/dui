//! Where the operating system divides words. Chrome on macOS asks the same function, so its
//! lines end at the same places.

/// The places in `word`, in characters, where a hyphen may be put. `None` when this platform
/// has no such rules of its own.
#[cfg(target_os = "macos")]
pub fn places(word: &str, language: &str) -> Option<Vec<usize>> {
    use objc2_core_foundation::{CFLocale, CFRange, CFString};
    let name = CFString::from_str(&language.replace('-', "_"));
    let locale = CFLocale::new(None, Some(&name))?;
    if !CFString::is_hyphenation_available_for_locale(Some(&locale)) {
        // The browser does not divide words of this language here either.
        return Some(Vec::new());
    }
    let string = CFString::from_str(word);
    let length = string.length();
    let range = CFRange {
        location: 0,
        length,
    };
    let mut before = length;
    let mut found = Vec::new();
    while before > 0 {
        // SAFETY: the locale exists, the range is the whole string, and a null character
        // pointer means that the hyphenation character is not wanted.
        let place = unsafe {
            string.hyphenation_location_before_index(
                before,
                range,
                0,
                Some(&locale),
                std::ptr::null_mut(),
            )
        };
        if place <= 0 || place >= before {
            break;
        }
        found.push(place);
        before = place;
    }
    // The places are UTF-16 offsets.
    let mut offset = 0isize;
    let mut places = Vec::new();
    for (index, ch) in word.chars().enumerate() {
        if found.contains(&offset) {
            places.push(index);
        }
        offset += ch.len_utf16() as isize;
    }
    Some(places)
}

#[cfg(not(target_os = "macos"))]
pub fn places(_: &str, _: &str) -> Option<Vec<usize>> {
    None
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::places;

    #[test]
    fn words_are_divided_where_chrome_divides_them() {
        assert_eq!(places("hyphenation", "en"), Some(vec![2, 6]));
        assert_eq!(places("Kindergarten", "de"), Some(vec![3, 6, 9]));
        assert_eq!(places("hyphenation", "tlh"), Some(Vec::new()));
    }
}
