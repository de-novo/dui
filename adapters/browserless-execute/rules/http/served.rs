//! The worker owns the wall clock and the response bytes. These rules use
//! the same word boundaries and whitespace as the original header parser.
use super::utf16;

fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}
fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}
fn directives<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> {
    text.match_indices(name)
        .filter(move |&(i, _)| i == 0 || !word(text.as_bytes()[i - 1]))
        .map(move |(i, _)| &text[i + name.len()..])
}
fn max_age(header: &str) -> Option<f64> {
    let text = header.to_lowercase();
    for name in ["no-store", "no-cache"] {
        if directives(&text, name).any(|rest| !rest.bytes().next().is_some_and(word)) {
            return None;
        }
    }
    directives(&text, "max-age").find_map(|rest| {
        let value = rest
            .trim_start_matches(space)
            .strip_prefix('=')?
            .trim_start_matches(space);
        let value = value.strip_prefix('"').unwrap_or(value);
        let length = value.bytes().take_while(u8::is_ascii_digit).count();
        value[..length].parse().ok()
    })
}

/// A negative result leaves the clock unread. An explicit zero still reads it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_served_age() -> f64 {
    utf16::read(|units| max_age(&String::from_utf16_lossy(units)).unwrap_or(-1.0))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_served_separate() -> bool {
    utf16::read(|units| {
        matches!(
            String::from_utf16_lossy(units).as_str(),
            "document" | "style" | "image" | "font"
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_served_check_html(split: usize) -> bool {
    utf16::read(|units| {
        let Some((dest, mime)) = units.split_at_checked(split) else {
            return false;
        };
        matches!(String::from_utf16_lossy(dest).as_str(), "image" | "font")
            && String::from_utf16_lossy(mime)
                .split(';')
                .next()
                .is_some_and(|v| v.trim_matches(space).eq_ignore_ascii_case("text/html"))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_served_html_body() -> bool {
    utf16::read(|units| units.iter().find(|&&c| !matches!(c, 9..=13 | 32 | 160)) == Some(&60))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_precedence_and_partial_numbers() {
        for (header, age) in [
            ("MAX-age\u{feff}=\t\"012.5", 12.0),
            ("no-cachex, max-age=0", 0.0),
            ("_max-age=3, max-age=bad, max-age=4", 4.0),
            ("max-age=10, No-Store", -1.0),
            ("max-age=10,no-CACHE=field", -1.0),
            ("max-age\u{85}=3", -1.0),
            ("max-age=9007199254740993", 9007199254740992.0),
        ] {
            utf16::write(header);
            assert_eq!(dui_served_age(), age, "{header}");
        }
        assert_eq!(
            max_age(&format!("max-age={}", "9".repeat(350))),
            Some(f64::INFINITY)
        );
    }
    #[test]
    fn html_fallback_only_applies_to_images_and_fonts() {
        for destination in ["image", "font", "document", "style", "script", ""] {
            utf16::write(destination);
            assert_eq!(
                dui_served_separate(),
                matches!(destination, "image" | "font" | "document" | "style")
            );
            utf16::write(&format!("{destination} TEXT/HTML ; charset=utf-8"));
            assert_eq!(
                dui_served_check_html(destination.len()),
                matches!(destination, "image" | "font")
            );
        }
        for (body, expected) in [
            ("", false),
            ("\u{a0}\t<", true),
            ("\u{85}<", false),
            ("a<", false),
        ] {
            utf16::write(body);
            assert_eq!(dui_served_html_body(), expected);
        }
    }
}
